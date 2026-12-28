use crate::drivers::{omp, DriverContext, SpawnSpec};
use crate::ipc::protocol::{AgentKind, HookTransition};
use anyhow::Result;
use serde_json::Value;

pub fn prepare_spawn(ctx: &DriverContext) -> Result<SpawnSpec> {
    let (program, args) = default_shell_command();
    Ok(SpawnSpec {
        program,
        args,
        envs: ctx.base_envs(AgentKind::Shell),
        overlay: None,
        hook_mode_desc: "AGENT_MUX_HOOK_CMD env + PTY activity detector".to_string(),
    })
}

pub fn parse_hook(
    event_hint: Option<&str>,
    payload: Option<&Value>,
    raw: &str,
) -> (String, String, HookTransition) {
    omp::parse_hook(event_hint, payload, raw)
}

fn default_shell_command() -> (String, Vec<String>) {
    if cfg!(windows) {
        let utf8_init = "chcp 65001 >$null; [Console]::InputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new(); $OutputEncoding = [Console]::OutputEncoding";
        if command_exists_on_path("pwsh.exe") {
            (
                "pwsh.exe".to_string(),
                vec![
                    "-NoLogo".to_string(),
                    "-NoExit".to_string(),
                    "-Command".to_string(),
                    utf8_init.to_string(),
                ],
            )
        } else if command_exists_on_path("powershell.exe") {
            (
                "powershell.exe".to_string(),
                vec![
                    "-NoLogo".to_string(),
                    "-NoExit".to_string(),
                    "-Command".to_string(),
                    utf8_init.to_string(),
                ],
            )
        } else {
            let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
            (
                comspec,
                vec!["/K".to_string(), "chcp 65001 >nul".to_string()],
            )
        }
    } else {
        (
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string()),
            Vec::new(),
        )
    }
}

pub fn command_exists_on_path(bin: &str) -> bool {
    let Some(path_os) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_os) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return true;
        }
    }
    false
}
