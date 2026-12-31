use super::{DriverContext, SpawnSpec, truncate_chars};
use crate::ipc::protocol::{AgentKind, HookTransition};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::Path;

const NAME: &str = "agent-mux-cli";
const EXE: &str = "AGENT_MUX_AGY_EXE";

pub(super) fn prepare_spawn(ctx: &DriverContext, args: &[String]) -> SpawnSpec {
    // A shared server inherits its first client's environment, not this pane's.
    let mut envs = ctx.base_envs(AgentKind::Agy);
    envs.push((EXE.into(), ctx.self_exe.to_string_lossy().into_owned()));
    let mut extra = Vec::new();
    if !args.iter().any(|arg| {
        matches!(arg.as_str(), "--no-server" | "--server") || arg.starts_with("--no-server=")
    }) {
        extra.push("--no-server".into());
    }
    SpawnSpec {
        program: "agy".into(),
        args: extra,
        envs,
        overlay: None,
        hook_mode_desc: "agy · hooks.json + PTY".into(),
    }
}

fn definition() -> Value {
    // The global file is shared with IDEs and standalone agy. Outside this
    // driver's process tree, return a neutral response without launching Mux.
    let command = if cfg!(windows) {
        r#"if defined AGENT_MUX_AGY_EXE ("%AGENT_MUX_AGY_EXE%" hook emit --driver agy) else (echo {})"#
    } else {
        r#"if [ -n "$AGENT_MUX_AGY_EXE" ]; then exec "$AGENT_MUX_AGY_EXE" hook emit --driver agy; else echo '{}'; fi"#
    };
    let handler = json!({"type":"command", "command":command, "timeout":3});
    let tools = json!([{"matcher":".*", "hooks":[handler]}]);
    json!({
        "SessionStart":[handler], "PreInvocation":[handler], "PostInvocation":[handler],
        "PreToolUse":tools, "PostToolUse":tools, "Stop":[handler]
    })
}

pub(crate) fn install() -> Result<()> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .context("Cannot locate Antigravity home")?;
    let dir = home.join(".gemini/config");
    install_in(&dir)
        .with_context(|| format!("Cannot register Antigravity hooks in {}", dir.display()))
}

fn install_in(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".agent-mux.lock"))?;
    lock.try_lock()?;
    let path = dir.join("hooks.json");
    ensure!(!path.is_symlink(), "Refusing to replace a hooks.json link");
    let original = match fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let text = original
        .as_deref()
        .unwrap_or("{}")
        .trim_start_matches('\u{feff}')
        .trim_end();
    let config: Value = serde_json::from_str(text)?;
    let entries = config
        .as_object()
        .context("Expected an object in hooks.json")?;
    let hooks = definition();
    if let Some(existing) = entries.get(NAME) {
        ensure!(
            existing == &hooks,
            "Existing agent-mux-cli definition differs; left untouched"
        );
        return Ok(());
    }
    // Append rather than reserializing user hooks: order, numeric precision and
    // command escaping belong to the user. Never publish a partial document.
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let comma = if entries.is_empty() { "" } else { "," };
    writeln!(
        tmp,
        "{}{comma}\n  \"{NAME}\": {}\n}}",
        &text[..text.len() - 1],
        serde_json::to_string_pretty(&hooks)?
    )?;
    if let Some(prev) = original {
        ensure!(
            fs::read_to_string(&path)? == prev,
            "hooks.json changed while registering"
        );
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}

// Tool output can be megabytes. Never forward arguments, results, or artifact
// paths over IPC. Keep the full event envelope readable even after a big result.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    hook_event_name: String,
    #[serde(alias = "conversation_id")]
    conversation_id: Option<String>,
    root_conversation_id: Option<String>,
    model_name: Option<String>,
    last_user_input: Option<String>,
    termination_reason: Option<String>,
    error: Option<String>,
    tool_call: Option<Tool>,
}

#[derive(serde::Deserialize)]
struct Tool {
    name: Option<String>,
}

pub(crate) fn compact(input: impl std::io::Read) -> Result<String> {
    // Serde skips unknown fields directly in the stream, including tool results.
    let event: Event = serde_json::from_reader(input)?;
    let mut out = json!({"hookEventName": truncate_chars(&event.hook_event_name, 48)});
    for (key, value) in [
        ("conversationId", event.conversation_id),
        ("rootConversationId", event.root_conversation_id),
        ("modelName", event.model_name),
        ("lastUserInput", event.last_user_input),
        ("terminationReason", event.termination_reason),
    ] {
        if let Some(s) = value {
            out[key] = truncate_chars(&s, 120).into();
        }
    }
    if event.error.is_some_and(|s| !s.is_empty()) {
        out["error"] = "error".into();
    }
    if let Some(name) = event.tool_call.and_then(|tool| tool.name) {
        out["toolCall"] = json!({"name":truncate_chars(&name, 80)});
    }
    Ok(serde_json::to_string(&out)?)
}

pub(super) fn conversation(v: &Value) -> Option<&Value> {
    v.get("rootConversationId")
        .filter(|id| id.as_str().is_some_and(|s| !s.is_empty()))
        .or_else(|| v.get("conversationId"))
        .or_else(|| v.get("conversation_id"))
}

pub(super) fn parse(v: &Value) -> (String, String, HookTransition) {
    use HookTransition::*;
    let field = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty());
    let event = field("hookEventName").unwrap_or("Antigravity");
    let model = field("modelName").unwrap_or("Antigravity");
    let tool = v
        .pointer("/toolCall/name")
        .and_then(Value::as_str)
        .unwrap_or("tool");
    let error = field("error");
    let (summary, transition) = match event {
        "SessionStart" => (model.into(), Idle),
        "PreInvocation" => (
            model.into(),
            Thinking {
                detail: field("lastUserInput").map(|s| truncate_chars(s, 80)),
            },
        ),
        "PreToolUse" => (
            tool.into(),
            ToolStarted {
                tool: tool.into(),
                detail: String::new(),
            },
        ),
        "PostToolUse" => (
            format!("{tool} · {}", if error.is_some() { "error" } else { "ok" }),
            ToolFinished {
                tool: tool.into(),
                ok: error.is_none(),
                detail: None,
            },
        ),
        "Stop" => {
            let reason = field("terminationReason").unwrap_or("Stop");
            let state = if error.is_some()
                || !matches!(
                    reason,
                    "NO_TOOL_CALL" | "TERMINAL_STEP_TYPE" | "INJECTED_RESPONSE" | "Stop"
                ) {
                Idle
            } else {
                TurnCompleted { summary: None }
            };
            (reason.into(), state)
        }
        _ => (
            model.into(),
            Info {
                label: event.into(),
                detail: model.into(),
            },
        ),
    };
    // Child events are informative; their Stop must not end the parent turn.
    if v.get("conversationId").is_some() && conversation(v) != v.get("conversationId") {
        return (
            event.into(),
            format!("subagent · {summary}"),
            Info {
                label: event.into(),
                detail: summary,
            },
        );
    }
    (event.into(), summary, transition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_preserves_user_hooks_and_refuses_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.json");
        let user = r#"{"formatter":{"Stop":[{"type":"command","command":"my formatter"}]}}"#;
        fs::write(&path, user).unwrap();
        install_in(dir.path()).unwrap();
        let first = fs::read(&path).unwrap();
        let result: Value = serde_json::from_slice(&first).unwrap();
        assert_eq!(result["formatter"]["Stop"][0]["command"], "my formatter");
        install_in(dir.path()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), first);
        for invalid in ["{", "[]", r#"{"agent-mux-cli":{"Stop":[]}}"#] {
            fs::write(&path, invalid).unwrap();
            assert!(install_in(dir.path()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
    }

    #[test]
    fn oversized_results_and_subagent_stop() {
        let mut input = json!({"hookEventName":"PostToolUse", "toolCall":{"name":"run_command"},
            "result":"x".repeat(300000), "error":"nonzero exit", "conversationId":"main"});
        let wire = compact(input.to_string().as_bytes()).unwrap();
        assert!(wire.len() < 512);
        assert!(matches!(
            parse(&serde_json::from_str(&wire).unwrap()).2,
            HookTransition::ToolFinished { ok: false, .. }
        ));
        input["hookEventName"] = "Stop".into();
        input["error"] = "".into();
        input["rootConversationId"] = "root".into();
        assert_eq!(conversation(&input).unwrap(), "root");
        assert!(matches!(parse(&input).2, HookTransition::Info { .. }));
        input["rootConversationId"] = "main".into();
        assert!(matches!(
            parse(&input).2,
            HookTransition::TurnCompleted { .. }
        ));
        input["terminationReason"] = "USER_CANCELED".into();
        assert_eq!(parse(&input).2, HookTransition::Idle);
    }
}
