use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

pub const ENV_IPC_ADDR: &str = "AGENT_MUX_IPC_ADDR";
pub const ENV_IPC_TOKEN: &str = "AGENT_MUX_TOKEN";
pub const ENV_SESSION_ID: &str = "AGENT_MUX_SESSION_ID";
pub const ENV_DRIVER: &str = "AGENT_MUX_DRIVER";
pub const ENV_HOOK_CMD: &str = "AGENT_MUX_HOOK_CMD";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    Claude,
    Omp,
    Codex,
    #[serde(alias = "antigravity")]
    Agy,
    #[serde(alias = "generic")]
    Shell,
}

impl AgentKind {
    pub const ALL: [AgentKind; 5] = [
        AgentKind::Claude,
        AgentKind::Omp,
        AgentKind::Codex,
        AgentKind::Agy,
        AgentKind::Shell,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Omp => "omp",
            Self::Codex => "codex",
            Self::Agy => "agy",
            Self::Shell => "shell",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Omp => "omp",
            Self::Codex => "Codex CLI",
            Self::Agy => "Antigravity CLI",
            Self::Shell => "Terminal Shell",
        }
    }

    pub fn hook_driver_label(self) -> &'static str {
        match self {
            Self::Claude => "claude (--settings)",
            Self::Omp => "omp (--hook)",
            Self::Codex => "codex (--config hooks)",
            Self::Agy => "agy (hooks.json + PTY)",
            Self::Shell => "generic (ENV + PTY)",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "claude" | "claude-code" => Self::Claude,
            "omp" => Self::Omp,
            "codex" => Self::Codex,
            "agy" | "antigravity" => Self::Agy,
            _ => Self::Shell,
        }
    }
}

impl fmt::Display for AgentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Unified launch profile covering built-in agents, saved custom presets,
/// ad-hoc custom commands, and persisted session snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentLaunchProfile {
    pub label: String,
    pub driver: AgentKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

impl AgentLaunchProfile {
    pub fn builtin(kind: AgentKind) -> Self {
        Self {
            label: kind.as_str().to_string(),
            driver: kind,
            program: None,
            args: Vec::new(),
        }
    }

    pub fn from_command_line(
        custom_label: Option<&str>,
        cmd_line: &str,
        driver_override: Option<AgentKind>,
    ) -> Result<Self> {
        let tokens = split_command_line(cmd_line)?;
        let Some((program, rest)) = tokens.split_first() else {
            bail!("Command cannot be empty");
        };

        let detected_driver = driver_override.unwrap_or_else(|| detect_driver_from_program(program));
        let default_label = Path::new(program)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(program.as_str());

        let label = custom_label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(default_label)
            .to_string();

        Ok(Self {
            label,
            driver: detected_driver,
            program: Some(program.clone()),
            args: rest.to_vec(),
        })
    }

    pub fn command_preview(&self) -> String {
        let prog = self.program.as_deref().unwrap_or_else(|| self.driver.as_str());
        if self.args.is_empty() {
            prog.to_string()
        } else {
            format!("{prog} {}", self.args.join(" "))
        }
    }
}

/// Quote-aware command tokenizer that preserves Windows path backslashes (`D:\tools\agent.exe`).
pub fn split_command_line(input: &str) -> Result<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.trim().chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == '\\' && q == '"' && chars.peek() == Some(&'"') {
                    current.push(chars.next().unwrap());
                } else if c == q {
                    quote = None;
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    in_token = true;
                } else if c.is_whitespace() {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else {
                    current.push(c);
                    in_token = true;
                }
            }
        }
    }

    if let Some(q) = quote {
        bail!("Unclosed quote `{q}` in command line");
    }
    if in_token {
        tokens.push(current);
    }
    Ok(tokens)
}

pub fn detect_driver_from_program(program: &str) -> AgentKind {
    let stem = Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_ascii_lowercase();

    if stem == "claude" || stem.starts_with("claude-") || stem.starts_with("claude_") {
        AgentKind::Claude
    } else if stem == "omp" || stem.starts_with("omp-") || stem.starts_with("omp_") {
        AgentKind::Omp
    } else if stem == "codex" || stem.starts_with("codex-") || stem.starts_with("codex_") {
        AgentKind::Codex
    } else if stem == "agy" {
        AgentKind::Agy
    } else {
        AgentKind::Shell
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentState {
    Idle,
    Thinking,
    RunningTool { tool: String, detail: String },
    NeedsApproval { prompt: String },
    CompletedUnread { summary: Option<String> },
    Exited { code: Option<i32> },
}

impl AgentState {
    pub fn badge_symbol(&self) -> &'static str {
        match self {
            Self::Idle => "○",
            Self::Thinking => "●",
            Self::RunningTool { .. } => "⚙",
            Self::NeedsApproval { .. } => "▲",
            Self::CompletedUnread { .. } => "★",
            Self::Exited { .. } => "✕",
        }
    }

    pub fn short_label(&self) -> String {
        match self {
            Self::Idle => "Idle".to_string(),
            Self::Thinking => "Thinking...".to_string(),
            Self::RunningTool { tool, detail } => {
                if detail.is_empty() {
                    tool.clone()
                } else {
                    format!("{tool}: {detail}")
                }
            }
            Self::NeedsApproval { prompt } => {
                if prompt.is_empty() {
                    "Approval Needed".to_string()
                } else {
                    format!("Approve: {prompt}")
                }
            }
            Self::CompletedUnread { summary } => match summary {
                Some(s) if !s.is_empty() => format!("Done · {s}"),
                _ => "Done (unread)".to_string(),
            },
            Self::Exited { code } => match code {
                Some(c) => format!("Exited ({c})"),
                None => "Exited".to_string(),
            },
        }
    }

    pub fn is_urgent(&self) -> bool {
        matches!(self, Self::NeedsApproval { .. })
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Thinking | Self::RunningTool { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookTransition {
    Thinking { detail: Option<String> },
    ToolStarted { tool: String, detail: String },
    ToolFinished { tool: String, ok: bool, detail: Option<String> },
    ApprovalNeeded { prompt: String },
    TurnCompleted { summary: Option<String> },
    Idle,
    Info { label: String, detail: String },
}

#[derive(Debug, Clone)]
pub struct HookLogEntry {
    pub resume_id: Option<String>,
    pub context_limit: Option<u64>,
    pub context_used: Option<u64>,
    pub timestamp: String,
    pub session_id: String,
    pub driver: AgentKind,
    pub event_name: String,
    pub summary: String,
    pub transition: HookTransition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookWireMessage {
    pub token: String,
    pub session_id: String,
    pub driver: AgentKind,
    pub event_hint: Option<String>,
    pub raw_payload: String,
}
