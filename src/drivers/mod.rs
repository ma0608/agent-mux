pub(crate) mod agy;
pub mod claude;
pub mod codex;
pub mod generic;
pub mod omp;

use crate::ipc::protocol::{
    AgentKind, AgentLaunchProfile, HookLogEntry, HookTransition, HookWireMessage, ENV_DRIVER,
    ENV_HOOK_CMD, ENV_IPC_ADDR, ENV_IPC_TOKEN, ENV_SESSION_ID,
};
use crate::ipc::server::format_hms_now;
use crate::ipc::mcp::{ENV_NAME_KEY, INSTRUCTIONS};
use anyhow::Result;
use serde_json::Value;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DriverContext {
    pub self_exe: PathBuf,
    pub session_id: String,
    pub project_dir: PathBuf,
    pub ipc_addr: SocketAddr,
    pub ipc_token: String,
    pub name_key: String,
}

#[derive(Debug)]
pub struct SpawnSpec {
    pub program: String,
    pub args: Vec<String>,
    pub envs: Vec<(String, String)>,
    pub overlay: Option<tempfile::TempDir>,
    pub hook_mode_desc: String,
}

impl DriverContext {
    fn mcp_overlay(&self) -> Result<tempfile::TempDir> {
        let dir = tempfile::Builder::new().prefix("mux-").tempdir()?;
        let config = serde_json::json!({"mcpServers":{"agent_mux":{
            "type":"stdio","command":self.self_exe,"args":["mcp"],
            "env":{
                (ENV_IPC_ADDR):format!("${{{ENV_IPC_ADDR}}}"),
                (ENV_NAME_KEY):format!("${{{ENV_NAME_KEY}}}")
            }
        }}});
        std::fs::write(dir.path().join(".mcp.json"), serde_json::to_vec(&config)?)?;
        Ok(dir)
    }

    pub fn base_envs(&self, kind: AgentKind) -> Vec<(String, String)> {
        let exe_quoted = shell_quote_exe(&self.self_exe);
        let hook_cmd = format!("{exe_quoted} hook emit --driver {}", kind.as_str());
        vec![
            (ENV_IPC_ADDR.to_string(), self.ipc_addr.to_string()),
            (ENV_IPC_TOKEN.to_string(), self.ipc_token.clone()),
            (ENV_NAME_KEY.to_string(), self.name_key.clone()),
            (ENV_SESSION_ID.to_string(), self.session_id.clone()),
            (ENV_DRIVER.to_string(), kind.as_str().to_string()),
            (ENV_HOOK_CMD.to_string(), hook_cmd),
        ]
    }
}

pub fn build_spawn_spec(profile: &AgentLaunchProfile, ctx: &DriverContext) -> Result<SpawnSpec> {
    let mut spec = match profile.driver {
        AgentKind::Claude => claude::prepare_spawn(ctx)?,
        AgentKind::Codex => codex::prepare_spawn(ctx)?,
        AgentKind::Omp => omp::prepare_spawn(ctx, &profile.args)?,
        AgentKind::Agy => agy::prepare_spawn(ctx, &profile.args),
        AgentKind::Shell => generic::prepare_spawn(ctx)?,
    };
    if let Some(custom_prog) = &profile.program
        && !custom_prog.trim().is_empty()
    {
        spec.program = custom_prog.clone();
    }
    // Some clients discover MCP tools without including server instructions.
    // Respect an existing prompt override; never replace the user's prompt.
    if matches!(profile.driver, AgentKind::Claude | AgentKind::Omp)
        && !profile.args.iter().any(|arg| {
            arg.starts_with("--append-system-prompt") || arg.starts_with("--system-prompt")
        })
    {
        spec.args.extend(["--append-system-prompt".into(), INSTRUCTIONS.into()]);
    }
    spec.args.extend(profile.args.iter().cloned());
    Ok(spec)
}

pub fn normalize_hook_message(msg: HookWireMessage) -> HookLogEntry {
    let parsed_json: Option<Value> = if msg.raw_payload.trim().is_empty() {
        None
    } else {
        serde_json::from_str(msg.raw_payload.trim()).ok()
    };

    let (event_name, summary, transition) = match msg.driver {
        AgentKind::Claude => {
            claude::parse_hook(msg.event_hint.as_deref(), parsed_json.as_ref(), &msg.raw_payload)
        }
        AgentKind::Codex => {
            codex::parse_hook(msg.event_hint.as_deref(), parsed_json.as_ref(), &msg.raw_payload)
        }
        AgentKind::Omp => {
            omp::parse_hook(msg.event_hint.as_deref(), parsed_json.as_ref(), &msg.raw_payload)
        }
        AgentKind::Agy => agy::parse(parsed_json.as_ref().unwrap_or(&Value::Null)),
        AgentKind::Shell => {
            generic::parse_hook(msg.event_hint.as_deref(), parsed_json.as_ref(), &msg.raw_payload)
        }
    };

    let resume_id = parsed_json.as_ref().and_then(|v| match msg.driver {
        AgentKind::Omp | AgentKind::Claude => v.get("session_id"),
        AgentKind::Codex => v.get("thread-id").or_else(|| v.get("session_id")),
        AgentKind::Agy => agy::conversation(v),
        AgentKind::Shell => None,
    }).and_then(Value::as_str)
        .filter(|id| id.len() == 36 && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }
        }))
        .map(str::to_owned);

    let (context_limit, context_used) = match (msg.driver, parsed_json.as_ref()) {
        (AgentKind::Omp, Some(v)) => (
            v["context_limit"].as_u64().filter(|&n| n > 0),
            v["context_used"].as_u64(),
        ),
        (AgentKind::Claude, Some(v)) => claude::context_usage(&event_name, v),
        _ => (None, None),
    };

    HookLogEntry {
        resume_id,
        context_limit,
        context_used,
        timestamp: format_hms_now(),
        session_id: msg.session_id,
        driver: msg.driver,
        event_name,
        summary,
        transition,
    }
}

#[cfg(test)]
#[test]
fn context_usage_distinguishes_empty_unknown_and_child_windows() {
    let usage = |driver, event: &str, raw: &str| {
        let entry = normalize_hook_message(HookWireMessage {
            token: String::new(),
            session_id: String::new(),
            driver,
            event_hint: Some(event.into()),
            raw_payload: raw.into(),
        });
        (entry.context_limit, entry.context_used)
    };
    assert_eq!(
        usage(AgentKind::Omp, "Stop", r#"{"context_limit":12345,"context_used":0}"#),
        (Some(12345), Some(0)),
    );
    assert_eq!(
        usage(AgentKind::Omp, "Stop", r#"{"context_limit":0,"context_used":-1}"#),
        (None, None),
    );
    assert_eq!(
        usage(AgentKind::Claude, "SessionStart", r#"{"context_tokens":4321}"#),
        (None, Some(4321)),
    );
    let window = r#"{"context_window":{"context_window_size":98765}}"#;
    assert_eq!(usage(AgentKind::Claude, "Stop", window), (Some(98765), None));
    assert_eq!(usage(AgentKind::Claude, "SubagentStop", window), (None, None));
    assert_eq!(
        usage(AgentKind::Claude, "Stop", r#"{"context_window":{"total_input_tokens":90000,"total_output_tokens":8000}}"#),
        (None, None),
    );
    assert_eq!(
        usage(AgentKind::Claude, "Stop", r#"{"context_window":{"current_usage":{"input_tokens":100,"cache_read_input_tokens":42,"cache_creation_input_tokens":7}}}"#),
        (None, Some(149)),
    );
}

/// Fallback signal extractor for terminal OSC window titles (`\x1b]0;...\x07`).
pub fn interpret_osc_title(kind: AgentKind, title: &str) -> Option<HookTransition> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();

    if lower.contains("approval")
        || lower.contains("permission")
        || lower.contains("confirm")
        || lower.contains("waiting for input")
    {
        return Some(HookTransition::ApprovalNeeded {
            prompt: truncate_chars(trimmed, 48),
        });
    }

    const SPINNER_CHARS: &[char] = &[
        '⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏', '✳', '✻', '✽', '✶', '✢', '●',
    ];
    let has_spinner = trimmed.chars().next().is_some_and(|c| SPINNER_CHARS.contains(&c));

    if has_spinner || lower.contains("thinking") || lower.contains("working") {
        let cleaned = trimmed
            .trim_start_matches(SPINNER_CHARS)
            .trim()
            .to_string();
        if matches!(kind, AgentKind::Omp | AgentKind::Codex) && !cleaned.is_empty() {
            return Some(HookTransition::Thinking {
                detail: Some(truncate_chars(&cleaned, 48)),
            });
        }
        return Some(HookTransition::Thinking { detail: None });
    }

    None
}

/// Extracts a clean human-readable conversation/session title from raw terminal OSC 0/2 titles,
/// filtering out Windows executable paths (`C:\...\omp.exe`), shell defaults, `>_ <project>`,
/// bare project directory names, and spinner prefixes.
pub fn extract_conversation_title_from_osc(
    _kind: AgentKind,
    project_name: &str,
    raw_title: &str,
) -> Option<String> {
    let mut s = raw_title.trim();
    if s.is_empty() {
        return None;
    }

    // Strip Windows console prefix like "Administrator: " / "管理员: " / "Select "
    for pfx in ["Administrator:", "管理员:", "Select "] {
        if let Some(rest) = s.strip_prefix(pfx) {
            s = rest.trim();
        }
    }

    let lower = s.to_ascii_lowercase();
    // Ignore raw OS executable paths emitted by Windows conhost on process startup
    if lower.ends_with(".exe")
        || lower.ends_with(".cmd")
        || lower.ends_with(".bat")
        || (s.len() > 3 && s.as_bytes()[1] == b':' && (s.as_bytes()[2] == b'\\' || s.as_bytes()[2] == b'/'))
        || s.starts_with("\\\\?\\")
        || s.starts_with("/usr/")
        || s.starts_with("/bin/")
    {
        return None;
    }

    // Strip leading prompt badges (`>_`, `>`, PUA terminal glyphs) and spinner / status glyphs
    const STRIP_LEADING: &[char] = &[
        'π', '⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏', '✳', '✻', '✽', '✶', '✢', '●', '○',
        '⚙', '▶', '▸', '❯', '>', '_',
    ];
    loop {
        let before = s;
        s = s.trim_start_matches(STRIP_LEADING).trim();
        if s == before {
            break;
        }
    }

    // Strip leading agent brand prefix ("Claude Code - ...", "omp : ...", "Codex — ...")
    for brand in ["Claude Code", "claude code", "OpenAI Codex", "Codex", "codex", "Claude", "claude", "omp",
        "Antigravity CLI", "Antigravity", "agy"] {
        if let Some(rest) = s.strip_prefix(brand) {
            let rest_trim = rest.trim_start();
            if let Some(after_sep) = rest_trim.strip_prefix([':', '-', '–', '—', '·', '|']) {
                s = after_sep.trim();
                break;
            } else if rest_trim.is_empty() {
                return None;
            }
        }
    }

    // Strip leading punctuation separator left after `π : Title` and any prompt glyph
    if let Some(after_sep) = s.strip_prefix([':', '-', '–', '—', '·', '|']) {
        s = after_sep.trim();
    }
    s = s.trim_start_matches(STRIP_LEADING).trim();

    // Strip trailing agent brand suffix ("... - Claude Code", "... — omp")
    for suffix in [
        " - Claude Code",
        " — Claude Code",
        " · Claude Code",
        " - Claude",
        " — Claude",
        " - omp",
        " — omp",
        " · omp",
        " - Codex",
        " — Codex",
        " - OpenAI Codex",
        " - Antigravity CLI",
        " - Antigravity",
    ] {
        if s.len() > suffix.len() && s.to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()) {
            s = s[..s.len() - suffix.len()].trim();
            break;
        }
    }

    // Also strip leading Nerd Font Private Use Area icons when checking for bare project-name titles
    // (e.g. omp idle OSC title `\u{ebca} tui` or `\u{e795} tui` or `> tui`).
    let without_pua = s
        .trim_start_matches(|c: char| {
            STRIP_LEADING.contains(&c)
                || ('\u{e000}'..='\u{f8ff}').contains(&c)
                || ('\u{f0000}'..='\u{ffffd}').contains(&c)
        })
        .trim();

    // Ignore bare project directory names or trailing path segments (`>_ tui`, `> tui`, `⠋ tui`, `~/tui`)
    let proj_clean = project_name.trim();
    if without_pua.is_empty()
        || (!proj_clean.is_empty()
            && (without_pua.eq_ignore_ascii_case(proj_clean)
                || without_pua
                    .strip_prefix("~/")
                    .is_some_and(|tail| tail.eq_ignore_ascii_case(proj_clean))
                || without_pua.rsplit(['/', '\\']).next().is_some_and(|base| {
                    (without_pua.contains('/') || without_pua.contains('\\'))
                        && base.eq_ignore_ascii_case(proj_clean)
                })))
    {
        return None;
    }

    let check = s.to_ascii_lowercase();
    if s.is_empty()
        || matches!(
            check.as_str(),
            "omp"
                | ">_"
                | ">"
                | "claude"
                | "claude code"
                | "codex"
                | "openai codex"
                | "antigravity"
                | "antigravity cli"
                | "agy"
                | "windows powershell"
                | "powershell"
                | "pwsh"
                | "cmd"
                | "command prompt"
                | "bash"
                | "zsh"
                | "sh"
                | "thinking"
                | "thinking..."
                | "working"
                | "working..."
                | "idle"
        )
    {
        return None;
    }

    Some(truncate_chars(s, 42))
}

pub fn shell_quote_exe(path: &Path) -> String {
    let normalized = if cfg!(windows) {
        path.to_string_lossy().replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    };
    format!("\"{normalized}\"")
}

pub fn truncate_chars(input: &str, max_chars: usize) -> String {
    let single_line = input
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let count = single_line.chars().count();
    if count <= max_chars {
        single_line.to_string()
    } else {
        let mut out: String = single_line.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
