use crate::drivers::{shell_quote_exe, truncate_chars, DriverContext, SpawnSpec};
use crate::ipc::protocol::{AgentKind, HookTransition};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::fs;

pub fn prepare_spawn(ctx: &DriverContext) -> Result<SpawnSpec> {
    let overlay = ctx.mcp_overlay()?;
    let settings_path = overlay.path().join("settings.json");
    let mcp_path = overlay.path().join(".mcp.json");
    let exe = shell_quote_exe(&ctx.self_exe);

    let mk_hook = |event: &str, with_matcher: bool| -> Value {
        let cmd = format!("{exe} hook emit --driver claude --event {event}");
        if with_matcher {
            json!([{
                "matcher": "*",
                "hooks": [{ "type": "command", "command": cmd }]
            }])
        } else {
            json!([{
                "hooks": [{ "type": "command", "command": cmd }]
            }])
        }
    };

    let settings_json = json!({
        "hooks": {
            "SessionStart": mk_hook("SessionStart", false),
            "UserPromptSubmit": mk_hook("UserPromptSubmit", false),
            "PreToolUse": mk_hook("PreToolUse", true),
            "PostToolUse": mk_hook("PostToolUse", true),
            "PostToolUseFailure": mk_hook("PostToolUseFailure", true),
            "PermissionRequest": mk_hook("PermissionRequest", true),
            "Notification": mk_hook("Notification", true),
            "Stop": mk_hook("Stop", false),
            "SubagentStop": mk_hook("SubagentStop", false),
            "SessionEnd": mk_hook("SessionEnd", false)
        }
    });

    fs::write(&settings_path, serde_json::to_vec_pretty(&settings_json)?)
        .with_context(|| format!("Failed to write {}", settings_path.display()))?;

    let settings_arg = if cfg!(windows) {
        settings_path.to_string_lossy().replace('\\', "/")
    } else {
        settings_path.to_string_lossy().into_owned()
    };

    Ok(SpawnSpec {
        program: "claude".to_string(),
        args: vec![
            "--mcp-config".into(), mcp_path.to_string_lossy().into_owned(),
            "--settings".into(), settings_arg,
        ],
        envs: ctx.base_envs(AgentKind::Claude),
        overlay: Some(overlay),
        hook_mode_desc: "--settings hooks + MCP".to_string(),
    })
}

pub(super) fn context_usage(event: &str, payload: &Value) -> (Option<u64>, Option<u64>) {
    // Subagents can run a different model with their own context window.
    if event == "SubagentStop" || payload["agent_id"].is_string() {
        return (None, None);
    }
    let window = &payload["context_window"];
    let limit = window["context_window_size"].as_u64().filter(|&n| n > 0);
    // A resumed SessionStart can report usage without a window size.
    let used = payload["context_tokens"].as_u64().or_else(|| {
        // total_input_tokens / total_output_tokens are cumulative across requests.
        let current = &window["current_usage"];
        current["input_tokens"].as_u64()?
            .checked_add(current["cache_read_input_tokens"].as_u64().unwrap_or(0))?
            .checked_add(current["cache_creation_input_tokens"].as_u64().unwrap_or(0))
    });
    (limit, used)
}

pub fn parse_hook(
    event_hint: Option<&str>,
    payload: Option<&Value>,
    raw: &str,
) -> (String, String, HookTransition) {
    let event = payload
        .and_then(|v| v.get("hook_event_name").and_then(Value::as_str))
        .or(event_hint)
        .unwrap_or("ClaudeHook")
        .to_string();

    match event.as_str() {
        "SessionStart" => (event, "Hook ready".into(), HookTransition::Idle),
        "SessionEnd" => (event, "Session closed".into(), HookTransition::Idle),
        "PermissionRequest" => {
            let tool = payload.and_then(|v| v["tool_name"].as_str()).unwrap_or("tool");
            let detail = extract_tool_detail(payload);
            let prompt = if detail.is_empty() {
                tool.to_string()
            } else {
                format!("{tool}: {detail}")
            };
            (event, prompt.clone(), HookTransition::ApprovalNeeded { prompt })
        }
        "UserPromptSubmit" => {
            let prompt = payload
                .and_then(|v| v.get("prompt").and_then(Value::as_str))
                .map(|p| truncate_chars(p, 56))
                .unwrap_or_else(|| "Prompt submitted".to_string());
            (
                event,
                prompt.clone(),
                HookTransition::Thinking {
                    detail: Some(prompt),
                },
            )
        }
        "PreToolUse" => {
            let tool = payload
                .and_then(|v| v.get("tool_name").and_then(Value::as_str))
                .unwrap_or("tool")
                .to_string();
            let detail = extract_tool_detail(payload);

            if tool.eq_ignore_ascii_case("AskUserQuestion") {
                return (
                    event,
                    format!("{tool} ({detail})"),
                    HookTransition::ApprovalNeeded {
                        prompt: if detail.is_empty() {
                            "Question waiting user answer".to_string()
                        } else {
                            detail
                        },
                    },
                );
            }

            let summary = if detail.is_empty() {
                tool.clone()
            } else {
                format!("{tool} ({detail})")
            };
            (
                event,
                summary,
                HookTransition::ToolStarted { tool, detail },
            )
        }
        "PostToolUse" => {
            let tool = payload
                .and_then(|v| v.get("tool_name").and_then(Value::as_str))
                .unwrap_or("tool")
                .to_string();
            let detail = extract_tool_detail(payload);
            let summary = if detail.is_empty() {
                format!("{tool} · ok")
            } else {
                format!("{tool} ({detail}) · ok")
            };
            (
                event,
                summary,
                HookTransition::ToolFinished {
                    tool,
                    ok: true,
                    detail: if detail.is_empty() { None } else { Some(detail) },
                },
            )
        }
        "PostToolUseFailure" => {
            let tool = payload
                .and_then(|v| v.get("tool_name").and_then(Value::as_str))
                .unwrap_or("tool")
                .to_string();
            let err = payload
                .and_then(|v| v.get("error").and_then(Value::as_str))
                .map(|s| truncate_chars(s, 48))
                .unwrap_or_else(|| "failed".to_string());
            (
                event,
                format!("{tool} · {err}"),
                HookTransition::ToolFinished {
                    tool,
                    ok: false,
                    detail: Some(err),
                },
            )
        }
        "Notification" => {
            let notif_type = payload
                .and_then(|v| v.get("notification_type").and_then(Value::as_str))
                .unwrap_or("");
            let message = payload
                .and_then(|v| v.get("message").and_then(Value::as_str))
                .or_else(|| payload.and_then(|v| v.get("title").and_then(Value::as_str)))
                .unwrap_or("Notification");
            let lower_msg = message.to_ascii_lowercase();

            if notif_type == "permission_prompt"
                || notif_type == "elicitation_dialog"
                || lower_msg.contains("permission")
                || lower_msg.contains("approval")
                || lower_msg.contains("confirm")
            {
                let prompt = truncate_chars(message, 52);
                (
                    event,
                    prompt.clone(),
                    HookTransition::ApprovalNeeded { prompt },
                )
            } else if notif_type == "idle_prompt" {
                (
                    event,
                    truncate_chars(message, 52),
                    HookTransition::Idle,
                )
            } else {
                let text = truncate_chars(message, 56);
                (
                    event.clone(),
                    text.clone(),
                    HookTransition::Info {
                        label: event,
                        detail: text,
                    },
                )
            }
        }
        "Stop" => (
            event,
            "Turn finished".to_string(),
            HookTransition::TurnCompleted { summary: None },
        ),
        "SubagentStop" => (
            event.clone(),
            "Subagent completed".to_string(),
            HookTransition::Info {
                label: event,
                detail: "Subagent completed".to_string(),
            },
        ),
        _ => {
            let fallback = truncate_chars(raw, 56);
            (
                event.clone(),
                fallback.clone(),
                HookTransition::Info {
                    label: event,
                    detail: fallback,
                },
            )
        }
    }
}

fn extract_tool_detail(payload: Option<&Value>) -> String {
    let Some(input) = payload.and_then(|v| v.get("tool_input")) else {
        return String::new();
    };
    for key in [
        "command",
        "file_path",
        "path",
        "pattern",
        "description",
        "query",
        "url",
    ] {
        if let Some(val) = input.get(key).and_then(Value::as_str) {
            return truncate_chars(val, 44);
        }
    }
    String::new()
}
