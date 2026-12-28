use crate::drivers::{truncate_chars, DriverContext, SpawnSpec};
use crate::ipc::protocol::{AgentKind, HookTransition};
use anyhow::Result;
use serde_json::Value;
use crate::config::{paths_equal, SavedSessionEntry};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

// Old workspaces stored the launch command (often `omp -r`) but not the UUID.
// Match only native titles from the same project, never folder recency.
pub(crate) fn recover_history(saved: &mut [SavedSessionEntry]) {
    let root = std::env::var_os("PI_CODING_AGENT_DIR")
        .or_else(|| std::env::var_os("OMP_AGENT_DIR"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
            .map(|home| PathBuf::from(home).join(".omp/agent")));
    let Some(root) = root else { return };
    for entry in saved {
        if entry.profile.driver != AgentKind::Omp || entry.resume_id.is_some() {
            continue;
        }
        let Some(title) = entry.auto_title.as_deref().filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        let key = |path: &Path| path.to_string_lossy().replace([':', '/', '\\'], "-");
        let tmp = std::env::temp_dir();
        let folder_name = match entry.project_path.strip_prefix(tmp) {
            Ok(relative) => format!("-tmp-{}", key(relative)),
            Err(_) => format!("--{}--", key(&entry.project_path)),
        };
        let folder = root.join("sessions").join(folder_name);
        entry.resume_id = match_history(&folder, &entry.project_path, title);
    }
}

fn match_history(folder: &Path, project: &Path, title: &str) -> Option<String> {
    let mut found = None;
    for file in std::fs::read_dir(folder).ok()?.flatten() {
        let path = file.path();
        if !path.extension().is_some_and(|ext| ext == "jsonl") {
            continue;
        }
        let Ok(stream) = std::fs::File::open(path) else { continue };
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        let mut id = None;
        let mut matches = false;
        loop {
            line.clear();
            if reader.read_line(&mut line).ok()? == 0 { break; }
            // Most lines contain tool results or messages. Do not deserialize them.
            if id.is_some() && !line.starts_with(r#"{"type":"title_change""#) {
                continue;
            }
            let Ok(row) = serde_json::from_str::<Value>(&line) else { break };
            match row["type"].as_str() {
                Some("session") => {
                    let Some(cwd) = row["cwd"].as_str() else { break };
                    if !paths_equal(Path::new(cwd), project) { break; }
                    id = row["id"].as_str().filter(|s| s.len() == 36 &&
                        s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')).map(str::to_owned);
                    if id.is_none() { break; }
                }
                Some("title" | "title_change") => {}
                _ => break,
            }
            matches |= row["title"].as_str().is_some_and(|s| truncate_chars(s, 42) == title);
            if matches && let Some(candidate) = id.take() {
                if found.as_ref().is_some_and(|prev| prev != &candidate) {
                    return None;
                }
                found = Some(candidate);
                break;
            }
        }
    }
    found
}

#[cfg(test)]
#[test]
fn omp_history_requires_unique_project_and_title() {
    let tmp = tempfile::tempdir().unwrap();
    let project = Path::new("D:/work");
    let record = |name: &str, cwd: &str, id: &str| {
        let header = serde_json::json!({"type":"session","cwd":cwd,"id":id});
        std::fs::write(tmp.path().join(name), format!(
            "{header}\n{{\"type\":\"message\",\"text\":\"test\"}}\n{{\"type\":\"title_change\",\"title\":\"历史任务\"}}\n"
        )).unwrap();
    };
    let id = "019abcde-1234-7000-8000-123456789012";
    let other = "019abcde-1234-7000-8000-123456789013";
    record("a.jsonl", "D:/work", id);
    record("b.jsonl", "D:/other", other);
    assert_eq!(match_history(tmp.path(), project, "历史任务").as_deref(), Some(id));
    assert_eq!(match_history(tmp.path(), project, "test"), None);
    record("c.jsonl", "D:/work", other);
    assert_eq!(match_history(tmp.path(), project, "历史任务"), None);
}

pub(super) fn prepare_spawn(ctx: &DriverContext, args: &[String]) -> Result<SpawnSpec> {
    let overlay = ctx.mcp_overlay()?;
    let mut launch = vec!["--plugin-dir".into(), overlay.path().to_string_lossy().into_owned()];
    // omp rejects --hook alongside an explicit extension allowlist or --no-tools.
    let restricted = args.iter().any(|arg| {
        matches!(arg.as_str(), "--no-tools" | "--trusted-extension")
            || arg.starts_with("--trusted-extension=")
    });
    if !restricted {
        let hook = overlay.path().join("agent-mux-hook.js");
        std::fs::write(&hook, include_str!("omp-hook.js"))?;
        launch.extend(["--hook".into(), hook.to_string_lossy().into_owned()]);
    }
    Ok(SpawnSpec {
        program: "omp".to_string(),
        args: launch,
        envs: ctx.base_envs(AgentKind::Omp),
        overlay: Some(overlay),
        hook_mode_desc: if restricted { "PTY + MCP" } else { "--hook extension + MCP" }.into(),
    })
}

pub fn parse_hook(
    event_hint: Option<&str>,
    payload: Option<&Value>,
    raw: &str,
) -> (String, String, HookTransition) {
    let event = payload
        .and_then(|v| {
            v.get("event")
                .or_else(|| v.get("type"))
                .or_else(|| v.get("hook_event_name"))
                .and_then(Value::as_str)
        })
        .or(event_hint)
        .unwrap_or("OmpEvent")
        .to_string();

    if event == "SessionStart" {
        return (event, "Hook ready".into(), HookTransition::Idle);
    }
    if event == "SessionEnd" {
        return (event, "Session closed".into(), HookTransition::Idle);
    }
    let lower = event.to_ascii_lowercase();
    if lower.contains("pretool") || lower == "tool_start" || lower == "tool.start" {
        let tool = payload
            .and_then(|v| {
                v.get("tool")
                    .or_else(|| v.get("tool_name"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("tool")
            .to_string();
        let detail = payload
            .and_then(|v| {
                v.get("detail")
                    .or_else(|| v.get("intent"))
                    .or_else(|| v.get("i"))
                    .or_else(|| v.get("command"))
                    .or_else(|| v.get("path"))
                    .and_then(Value::as_str)
            })
            .map(|s| truncate_chars(s, 44))
            .unwrap_or_default();
        let summary = if detail.is_empty() {
            tool.clone()
        } else {
            format!("{tool} ({detail})")
        };
        return (
            event,
            summary,
            HookTransition::ToolStarted { tool, detail },
        );
    }

    if lower.contains("posttool") || lower == "tool_end" || lower == "tool.end" {
        let tool = payload
            .and_then(|v| {
                v.get("tool")
                    .or_else(|| v.get("tool_name"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("tool")
            .to_string();
        let ok = payload
            .and_then(|v| v.get("ok").and_then(Value::as_bool))
            .unwrap_or(true);
        return (
            event,
            format!("{tool} · {}", if ok { "ok" } else { "err" }),
            HookTransition::ToolFinished {
                tool,
                ok,
                detail: None,
            },
        );
    }

    if lower == "ask"
        || lower.contains("approval")
        || lower.contains("permission")
        || lower.contains("confirm")
    {
        let prompt = payload
            .and_then(|v| {
                v.get("prompt")
                    .or_else(|| v.get("message"))
                    .or_else(|| v.get("detail"))
                    .and_then(Value::as_str)
            })
            .map(|s| truncate_chars(s, 52))
            .unwrap_or_else(|| "Waiting for user answer".to_string());
        return (
            event,
            prompt.clone(),
            HookTransition::ApprovalNeeded { prompt },
        );
    }

    if lower == "thinking"
        || lower == "turn_start"
        || lower == "turn.start"
        || lower.contains("prompt")
    {
        let detail = payload
            .and_then(|v| {
                v.get("prompt")
                    .or_else(|| v.get("title"))
                    .or_else(|| v.get("topic"))
                    .or_else(|| v.get("detail"))
                    .or_else(|| v.get("message"))
                    .and_then(Value::as_str)
            })
            .map(|s| truncate_chars(s, 48));
        return (
            event,
            detail.clone().unwrap_or_else(|| "Thinking".to_string()),
            HookTransition::Thinking { detail },
        );
    }

    if lower == "stop" || lower == "turn_end" || lower == "complete" || lower == "done" {
        let summary = payload
            .and_then(|v| v.get("summary").and_then(Value::as_str))
            .map(|s| truncate_chars(s, 52));
        return (
            event,
            summary
                .clone()
                .unwrap_or_else(|| "Turn complete".to_string()),
            HookTransition::TurnCompleted { summary },
        );
    }

    let detail = truncate_chars(raw, 56);
    (
        event.clone(),
        detail.clone(),
        HookTransition::Info {
            label: event,
            detail,
        },
    )
}
