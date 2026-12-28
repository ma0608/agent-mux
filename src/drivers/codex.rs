use crate::drivers::{claude, shell_quote_exe, truncate_chars, DriverContext, SpawnSpec};
use crate::ipc::mcp::ENV_NAME_KEY;
use crate::ipc::protocol::{AgentKind, HookTransition, ENV_IPC_ADDR};
use anyhow::Result;
use serde_json::Value;

pub fn prepare_spawn(ctx: &DriverContext) -> Result<SpawnSpec> {
    // Current Codex releases have a full lifecycle hook engine. Keep `notify`
    // alongside it so older Codex builds still report completed turns.
    let exe = shell_quote_exe(&ctx.self_exe);
    let mut args = vec![
        "-c".into(),
        format!("mcp_servers.agent_mux={{command={exe},args=['mcp'],env_vars=['{ENV_IPC_ADDR}','{ENV_NAME_KEY}']}}"),
        "-c".into(),
        format!("notify=[{exe},'hook','emit','--driver','codex']"),
    ];
    // Leave approval to Codex's /hooks UI. Do not change global hook trust.
    for event in ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest"] {
        let command = toml::Value::String(format!("{exe} hook emit --driver codex --event {event}"));
        args.extend([
            "-c".into(),
            format!("hooks.{event}=[{{hooks=[{{type='command',command={command},timeout=3}}]}}]"),
        ]);
    }
    Ok(SpawnSpec {
        program: "codex".to_string(),
        args,
        envs: ctx.base_envs(AgentKind::Codex),
        overlay: None,
        hook_mode_desc: "--config hooks + notify + MCP".to_string(),
    })
}

pub fn parse_hook(
    event_hint: Option<&str>,
    payload: Option<&Value>,
    raw: &str,
) -> (String, String, HookTransition) {
    let ev_type = payload
        .and_then(|v| v.get("hook_event_name").or_else(|| v.get("type")).and_then(Value::as_str))
        .or(event_hint)
        .unwrap_or("CodexNotify")
        .to_string();

    match ev_type.as_str() {
        "agent-turn-complete" | "turn-complete" | "turn_complete" => {
            let msg = payload
                .and_then(|v| {
                    v.get("last-assistant-message")
                        .or_else(|| v.get("last_assistant_message"))
                        .and_then(Value::as_str)
                })
                .map(|s| truncate_chars(s, 52));
            let user_prompt = payload
                .and_then(|v| v.get("input-messages").or_else(|| v.get("input_messages")))
                .and_then(Value::as_array)
                .and_then(|arr| arr.iter().rev().find_map(Value::as_str))
                .map(|s| truncate_chars(s, 42));
            let summary = msg
                .clone()
                .or_else(|| user_prompt.clone())
                .unwrap_or_else(|| "Agent turn complete".to_string());
            (
                ev_type,
                summary,
                HookTransition::TurnCompleted {
                    summary: user_prompt.or(msg),
                },
            )
        }
        "approval-requested" | "approval_requested" | "permission-requested" => {
            let prompt = payload
                .and_then(|v| {
                    v.get("command")
                        .or_else(|| v.get("message"))
                        .or_else(|| v.get("reason"))
                        .and_then(Value::as_str)
                })
                .map(|s| truncate_chars(s, 52))
                .unwrap_or_else(|| "Approval required".to_string());
            (
                ev_type,
                prompt.clone(),
                HookTransition::ApprovalNeeded { prompt },
            )
        }
        "SessionStart" | "SessionEnd" | "UserPromptSubmit" | "PreToolUse" | "PostToolUse"
        | "PostToolUseFailure" | "PermissionRequest" | "Stop" | "SubagentStop" => {
            return claude::parse_hook(Some(&ev_type), payload, raw);
        }
        "tool-start" | "exec-command-begin" => {
            let tool = payload
                .and_then(|v| v.get("tool").and_then(Value::as_str))
                .unwrap_or("exec")
                .to_string();
            let detail = payload
                .and_then(|v| v.get("command").and_then(Value::as_str))
                .map(|s| truncate_chars(s, 44))
                .unwrap_or_default();
            (
                ev_type,
                format!("{tool} ({detail})"),
                HookTransition::ToolStarted { tool, detail },
            )
        }
        _ => {
            let lower = ev_type.to_ascii_lowercase();
            if lower.contains("approval") || lower.contains("confirm") {
                let prompt = truncate_chars(raw, 48);
                return (
                    ev_type,
                    prompt.clone(),
                    HookTransition::ApprovalNeeded { prompt },
                );
            }
            let detail = truncate_chars(raw, 56);
            (
                ev_type.clone(),
                detail.clone(),
                HookTransition::Info {
                    label: ev_type,
                    detail,
                },
            )
        }
    }
}
