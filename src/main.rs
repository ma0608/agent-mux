#![cfg_attr(not(test), windows_subsystem = "windows")]

pub mod config;
mod definitions;
pub mod drivers;
pub mod hub;
pub mod ipc;
mod metrics;
mod project_files;
mod terminal_link;
mod usage;
pub mod pty;
pub mod server;

use crate::config::WorkspaceConfig;
use crate::hub::{DesktopEvent, DesktopEventSender, MuxHub};
use crate::ipc::server::run_hook_cli;
use crate::server::UiServer;
use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, ResizeDirection, Theme, WindowBuilder};
use wry::WebViewBuilder;

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowBuilderExtWindows;

const ICON_32_RGBA: &[u8] = include_bytes!("../assets/icon-32.rgba");
#[cfg(target_os = "windows")]
const ICON_128_RGBA: &[u8] = include_bytes!("../assets/icon-128.rgba");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("mcp") {
        std::process::exit(i32::from(ipc::mcp::serve().is_err()));
    }
    if args.first().map(String::as_str) == Some("hook") {
        std::process::exit(run_hook_cli(&args[1..]));
    }

    let restore_sessions = !args
        .iter()
        .any(|a| a == "--fresh" || a == "--no-restore");
    let headless = args.iter().any(|a| a == "--headless");
    let url_file = parse_flag_value(&args, "--url-file").map(PathBuf::from);

    let project = parse_flag_value(&args, "--project").map(PathBuf::from);
    let launcher = args.iter().any(|arg| arg == "--launcher");
    if let Err(err) = run_desktop(restore_sessions, headless, url_file, project, launcher) {
        eprintln!("agent-mux error: {err:#}");
        std::process::exit(1);
    }
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == flag {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn run_desktop(
    restore_sessions: bool,
    headless: bool,
    url_file: Option<PathBuf>,
    project: Option<PathBuf>,
    launcher: bool,
) -> Result<()> {
    let project = project.map(|dir| -> Result<PathBuf> {
        anyhow::ensure!(dir.is_dir(), "Not a project directory: {}", dir.display());
        Ok(config::dunce_normalize(&dir))
    }).transpose()?;
    let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
    let start_hub = |desktop_tx| -> Result<MuxHub> {
        let workspace = WorkspaceConfig::load_or_init(project.as_deref().unwrap_or(&cwd), !launcher);
        let hub = MuxHub::start(workspace, restore_sessions, desktop_tx)?;
        // Restoration can refocus the last session from a different project.
        if let Some(folder) = &project {
            hub.add_picked_folder(folder.clone());
        }
        Ok(hub)
    };

    if headless {
        let hub = start_hub(None)?;
        let server = UiServer::start(hub)?;
        let launch_url = server.launch_url();
        if let Some(path) = url_file {
            let _ = fs::write(path, &launch_url);
        }
        println!("{launch_url}");
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }

    // Claim the workspace before loading it: Explorer can launch us several
    // times while the first window is still restoring its PTYs.
    #[cfg(windows)]
    let claim = {
        use instance_handoff::{AppId, Builder, ElevatedOwner, Started, State};
        let payload = project.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let app = Builder::new(AppId::windowed("AgentMux.Desktop"), State::none())
            .scope(WorkspaceConfig::config_file_path())
            .elevated_owner(ElevatedOwner::Allow);
        match app.start(&payload) {
            Started::Owner(claim) => claim,
            Started::HandedOff(_) => return Ok(()),
            Started::Alone(reason) => anyhow::bail!("Cannot open workspace: {reason}"),
        }
    };

    let event_loop = EventLoopBuilder::<DesktopEvent>::with_user_event().build();
    #[cfg(windows)]
    let _owner = {
        let proxy = event_loop.create_proxy();
        claim.serve(move |request| {
            let path = request.into_payload();
            let project = (!path.is_empty()).then(|| PathBuf::from(path));
            proxy.send_event(DesktopEvent::Activate(project)).is_ok()
        })
    };
    let proxy = event_loop.create_proxy();
    let desktop_tx: DesktopEventSender = Arc::new(move |ev| {
        let _ = proxy.send_event(ev);
    });

    let hub = start_hub(Some(desktop_tx))?;
    let server = UiServer::start(hub.clone())?;
    let launch_url = server.launch_url();

    if let Some(path) = url_file {
        let _ = fs::write(path, &launch_url);
    }

    let small_icon = Icon::from_rgba(ICON_32_RGBA.to_vec(), 32, 32).ok();
    let win_builder = WindowBuilder::new()
        .with_title("Agent Mux")
        .with_window_icon(small_icon)
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1380.0, 860.0))
        .with_min_inner_size(LogicalSize::new(880.0, 540.0))
        .with_theme(Some(Theme::Dark));

    #[cfg(target_os = "windows")]
    let win_builder = {
        let big_icon = Icon::from_rgba(ICON_128_RGBA.to_vec(), 128, 128).ok();
        win_builder
            .with_undecorated_shadow(true)
            .with_taskbar_icon(big_icon)
    };

    let window = win_builder
        .build(&event_loop)
        .context("Failed to create frameless native desktop window")?;

    let builder = WebViewBuilder::new()
        .with_background_color((11, 17, 32, 255))
        .with_url(&launch_url)
        // Clipboard permission belongs only to this local UI, not external links.
        .with_navigation_handler(move |url| url == launch_url)
        .with_clipboard(true);

    #[cfg(not(target_os = "linux"))]
    let webview = builder
        .build(&window)
        .context("Failed to initialize Edge WebView2 / native WebView")?;

    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder
            .build_gtk(window.gtk_window())
            .context("Failed to initialize GTK WebView")?
    };

    let _ = webview.focus();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                hub.shutdown_all();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                let _ = webview.focus();
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                hub.set_window_bounds_state(
                    window.is_maximized(),
                    window.fullscreen().is_some(),
                );
            }
            Event::UserEvent(user_ev) => match user_ev {
                DesktopEvent::DragWindow => {
                    if window.fullscreen().is_none() {
                        let _ = window.drag_window();
                    }
                }
                DesktopEvent::DragResize(dir_code) => {
                    if window.fullscreen().is_none()
                        && let Some(dir) = parse_resize_direction(&dir_code)
                    {
                        let _ = window.drag_resize_window(dir);
                    }
                }
                DesktopEvent::Minimize => {
                    window.set_minimized(true);
                }
                DesktopEvent::ToggleMaximize => {
                    if window.fullscreen().is_some() {
                        window.set_fullscreen(None);
                    }
                    let next = !window.is_maximized();
                    window.set_maximized(next);
                    hub.set_window_bounds_state(next, false);
                }
                DesktopEvent::ToggleFullscreen => {
                    let entering_fs = window.fullscreen().is_none();
                    if entering_fs {
                        window.set_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
                    } else {
                        window.set_fullscreen(None);
                    }
                    hub.set_window_bounds_state(window.is_maximized(), entering_fs);
                }
                DesktopEvent::CloseWindow => {
                    hub.shutdown_all();
                    *control_flow = ControlFlow::Exit;
                }
                DesktopEvent::Activate(folder) => {
                    if let Some(folder) = folder {
                        hub.add_picked_folder(folder);
                    }
                    if window.is_minimized() {
                        window.set_minimized(false);
                    }
                    window.set_focus();
                    let _ = webview.focus();
                }
                DesktopEvent::PickProjectFolder { initial_dir, lang } => {
                    let title = if lang == "en" {
                        "Select Project Directory"
                    } else {
                        "选择项目文件夹"
                    };
                    if let Some(folder) =
                        pick_folder_native(&window, title, initial_dir.as_deref())
                    {
                        hub.add_picked_folder(folder);
                    }
                }
            },
            _ => {}
        }
    });
}

#[cfg(target_os = "windows")]
fn pick_folder_native(
    window: &tao::window::Window,
    title: &str,
    initial_dir: Option<&std::path::Path>,
) -> Option<PathBuf> {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PWSTR};

    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        let _ = dialog.SetTitle(&HSTRING::from(title));

        if let Some(dir) = initial_dir
            && dir.exists()
        {
            let h_dir = HSTRING::from(dir.as_os_str());
            if let Ok(folder_item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&h_dir, None)
            {
                let _ = dialog.SetFolder(&folder_item);
            }
        }

        let owner = HWND(window.hwnd() as *mut core::ffi::c_void);
        if dialog.Show(Some(owner)).is_err() {
            return None;
        }

        let result: IShellItem = dialog.GetResult().ok()?;
        let raw_pwstr: PWSTR = result.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let picked = raw_pwstr.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw_pwstr.0 as *const core::ffi::c_void));
        picked
    }
}

#[cfg(not(target_os = "windows"))]
fn pick_folder_native(
    _window: &tao::window::Window,
    title: &str,
    _initial_dir: Option<&std::path::Path>,
) -> Option<PathBuf> {
    let output = if cfg!(target_os = "macos") {
        std::process::Command::new("osascript")
            .args(["-e", &format!("POSIX path of (choose folder with prompt \"{title}\")")])
            .output()
            .ok()?
    } else {
        std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title", title])
            .output()
            .ok()?
    };
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn parse_resize_direction(code: &str) -> Option<ResizeDirection> {
    match code {
        "n" => Some(ResizeDirection::North),
        "s" => Some(ResizeDirection::South),
        "e" => Some(ResizeDirection::East),
        "w" => Some(ResizeDirection::West),
        "ne" => Some(ResizeDirection::NorthEast),
        "nw" => Some(ResizeDirection::NorthWest),
        "se" => Some(ResizeDirection::SouthEast),
        "sw" => Some(ResizeDirection::SouthWest),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{LayoutState, SavedSessionEntry, WorkspaceConfig};
    use crate::drivers::{self, DriverContext};
    use crate::hub::{ClientCommand, MuxHub};
    use crate::ipc::protocol::{AgentKind, AgentLaunchProfile, HookTransition};
    use crate::ipc::server::{run_hook_cli, IpcServer};
    use crate::server::UiServer;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn ipc_roundtrip_and_driver_normalization() {
        let (tx, rx) = mpsc::channel();
        let server = IpcServer::start(
            move |entry| {
                let _ = tx.send(entry);
            },
            |_| unreachable!(),
        )
        .expect("IPC server bind");

        let addr = server.addr().to_string();
        let token = server.token().to_string();

        let conversation = "019abcde-1234-7000-8000-123456789012";
        for (event, expected) in [
            ("SessionStart", HookTransition::Idle),
            ("PreInvocation", HookTransition::Thinking { detail: Some("test".into()) }),
            ("PreToolUse", HookTransition::ToolStarted { tool: "read_file".into(), detail: String::new() }),
            ("PostToolUse", HookTransition::ToolFinished { tool: "read_file".into(), ok: true, detail: None }),
            ("Stop", HookTransition::TurnCompleted { summary: None }),
        ] {
            run_hook_cli(&[
                "emit".into(), "--addr".into(), addr.clone(), "--token".into(), token.clone(),
                "--session".into(), "s2".into(), "--driver".into(), "agy".into(),
                "--payload".into(), serde_json::json!({
                    "hookEventName":event, "conversationId":conversation,
                    "lastUserInput":"test", "toolCall":{"name":"read_file"}
                }).to_string(),
            ]);
            let entry = rx.recv_timeout(Duration::from_secs(1)).unwrap();
            assert_eq!(entry.resume_id.as_deref(), Some(conversation));
            assert_eq!(entry.transition, expected);
        }

        let code = run_hook_cli(&[
            "emit".into(),
            "--addr".into(),
            addr.clone(),
            "--token".into(),
            "wrong-token".into(),
            "--session".into(),
            "s1".into(),
            "--driver".into(),
            "claude".into(),
            "--event".into(),
            "PreToolUse".into(),
            r#"{"tool_name":"Bash","tool_input":{"command":"cargo test"}}"#.into(),
        ]);
        assert_eq!(code, 0);
        assert!(rx.recv_timeout(Duration::from_millis(80)).is_err());

        run_hook_cli(&[
            "emit".into(),
            "--addr".into(),
            addr.clone(),
            "--token".into(),
            token.clone(),
            "--session".into(),
            "s1".into(),
            "--driver".into(),
            "claude".into(),
            "--event".into(),
            "PreToolUse".into(),
            r#"{"tool_name":"Bash","tool_input":{"command":"cargo check"}}"#.into(),
        ]);
        let ev1 = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("claude PreToolUse hook");
        assert_eq!(ev1.session_id, "s1");
        assert_eq!(ev1.driver, AgentKind::Claude);
        assert_eq!(
            ev1.transition,
            HookTransition::ToolStarted {
                tool: "Bash".into(),
                detail: "cargo check".into()
            }
        );

        run_hook_cli(&[
            "emit".into(),
            "--addr".into(),
            addr.clone(),
            "--token".into(),
            token.clone(),
            "--session".into(),
            "s1".into(),
            "--driver".into(),
            "claude".into(),
            "--event".into(),
            "Notification".into(),
            r#"{"notification_type":"permission_prompt","message":"Allow rm -rf target?"}"#.into(),
        ]);
        let ev2 = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("claude Notification hook");
        assert_eq!(
            ev2.transition,
            HookTransition::ApprovalNeeded {
                prompt: "Allow rm -rf target?".into()
            }
        );

        run_hook_cli(&[
            "emit".into(),
            "--addr".into(),
            addr,
            "--token".into(),
            token,
            "--session".into(),
            "s2".into(),
            "--driver".into(),
            "codex".into(),
            r#"{"type":"agent-turn-complete","last-assistant-message":"All tests green"}"#.into(),
        ]);
        let ev3 = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("codex notify hook");
        assert_eq!(ev3.driver, AgentKind::Codex);
        assert_eq!(
            ev3.transition,
            HookTransition::TurnCompleted {
                summary: Some("All tests green".into())
            }
        );
    }

    #[test]
    fn driver_overlays_and_custom_agent_commands_preserve_hooks() {
        let ctx = DriverContext {
            self_exe: PathBuf::from(r"D:\tui\target\debug\agent-mux.exe"),
            session_id: "test-s99".into(),
            project_dir: std::env::temp_dir(),
            ipc_addr: "127.0.0.1:49152".parse().unwrap(),
            ipc_token: "deadbeef".into(),
            name_key: "test-session-capability".into(),
        };

        let agy = AgentLaunchProfile::from_command_line(None, "agy --mode plan", None).unwrap();
        assert_eq!(agy.driver, AgentKind::Agy);
        let agy_spec = drivers::build_spawn_spec(&agy, &ctx).unwrap();
        assert_eq!(agy_spec.program, "agy");
        assert_eq!(agy_spec.args, ["--no-server", "--mode", "plan"]);
        assert!(agy_spec.envs.iter().any(|(k, v)| k == "AGENT_MUX_DRIVER" && v == "agy"));

        let custom_claude = AgentLaunchProfile::from_command_line(
            Some("claude-auto"),
            r#""D:\tools\claude-wrapper.cmd" --model opus --append-system-prompt "be concise""#,
            None,
        )
        .unwrap();
        assert_eq!(custom_claude.label, "claude-auto");
        assert_eq!(custom_claude.driver, AgentKind::Claude);

        let claude_spec = drivers::build_spawn_spec(&custom_claude, &ctx).unwrap();
        assert_eq!(claude_spec.program, r"D:\tools\claude-wrapper.cmd");
        assert!(claude_spec.args.ends_with(&custom_claude.args));
        let settings = fs::read_to_string(&claude_spec.args[3]).unwrap();
        assert!(settings.contains("UserPromptSubmit"));
        let claude_mcp = fs::read_to_string(&claude_spec.args[1]).unwrap();
        assert!(!claude_mcp.contains(&ctx.name_key));
        let omp_spec = drivers::build_spawn_spec(&AgentLaunchProfile::builtin(AgentKind::Omp), &ctx).unwrap();
        let plugin = PathBuf::from(&omp_spec.args[1]);
        assert_eq!(omp_spec.args[2], "--hook");
        assert!(PathBuf::from(&omp_spec.args[3]).is_file());
        assert_eq!(fs::read_to_string(plugin.join(".mcp.json")).unwrap(), claude_mcp);
        drop(omp_spec);
        assert!(!plugin.exists());

        for args in ["omp --no-tools", "omp --trusted-extension local.js"] {
            let restricted = AgentLaunchProfile::from_command_line(None, args, None).unwrap();
            let spec = drivers::build_spawn_spec(&restricted, &ctx).unwrap();
            assert!(!spec.args.iter().any(|arg| arg == "--hook"));
            assert!(spec.args.ends_with(&restricted.args));
        }

        let custom_codex =
            AgentLaunchProfile::from_command_line(None, "codex --full-auto", None).unwrap();
        let codex_spec = drivers::build_spawn_spec(&custom_codex, &ctx).unwrap();
        let injected = codex_spec.args.strip_suffix(custom_codex.args.as_slice()).unwrap();
        assert_eq!(injected.len() % 2, 0);
        let overrides: String = injected.chunks_exact(2)
            .map(|pair| {
                assert_eq!(pair[0], "-c");
                format!("{}\n", pair[1])
            })
            .collect();
        let config: toml::Value = toml::from_str(&overrides).unwrap();
        assert_eq!(config["mcp_servers"]["agent_mux"]["args"][0].as_str(), Some("mcp"));
        assert_eq!(config["notify"][1].as_str(), Some("hook"));
        assert!(config["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str().unwrap().contains("--event PreToolUse"));
    }

    #[test]
    fn workspace_layout_language_and_saved_sessions_persist_to_toml() {
        let profile =
            AgentLaunchProfile::from_command_line(Some("aider-sonnet"), "aider --model sonnet", None)
                .unwrap();
        let cfg = WorkspaceConfig {
            file_path: WorkspaceConfig::config_file_path(),
            layout: LayoutState {
                sidebar_width: 310,
                show_hook_drawer: false,
                hook_drawer_height: Some(234),
                language: "en".to_string(),
                theme: crate::config::Theme::Light,
                font_family: "JetBrainsMono NF".to_string(),
                font_size: 15,
                text_density: crate::config::TextDensity::Roomy,
                grid_mode: "grid-4".into(),
                pane_sizes: Default::default(),
                pane_slots: vec![0, 0, 1, 0],
                main_slot: Some(2),
                active_session: Some(0),
                sidebar_cursor: 0,
            },
            projects: Vec::new(),
            custom_agents: vec![profile.clone()],
            saved_sessions: vec![SavedSessionEntry {
                project_path: PathBuf::from("D:/tui"),
                resume_id: None,
                profile: profile.clone(),
                auto_title: Some("鉴权中间件重构".into()),
                agent_title: Some("重构登录鉴权".into()),
                custom_title: None,
            }],
        };

        let serialized = toml::to_string_pretty(&cfg).unwrap();
        let reloaded: WorkspaceConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(reloaded.layout.sidebar_width, 310);
        assert_eq!(reloaded.layout.grid_mode, "grid-4");
        assert_eq!(reloaded.layout.pane_slots, [0, 0, 1, 0]);
        assert_eq!(reloaded.layout.main_slot, Some(2));
        assert!(!reloaded.layout.show_hook_drawer);
        assert_eq!(reloaded.layout.hook_drawer_height, Some(234));
        assert_eq!(reloaded.layout.language, "en");
        assert_eq!(reloaded.layout.theme, crate::config::Theme::Light);
        assert_eq!(reloaded.layout.text_density, crate::config::TextDensity::Roomy);
        let legacy: LayoutState = toml::from_str("language = 'en'").unwrap();
        assert_eq!(legacy.theme, crate::config::Theme::Dark);
        assert_eq!(legacy.text_density, crate::config::TextDensity::Comfortable);
        assert_eq!(reloaded.custom_agents, vec![profile.clone()]);
        assert_eq!(reloaded.saved_sessions[0].profile, profile);
        assert_eq!(reloaded.saved_sessions[0].agent_title.as_deref(), Some("重构登录鉴权"));
        assert_eq!(
            reloaded.saved_sessions[0].auto_title.as_deref(),
            Some("鉴权中间件重构")
        );
    }

    #[test]
    fn osc_conversation_title_extractor_filters_noise_and_extracts_topics() {
        // Windows startup executable paths, shell defaults, and `>_ <project>` must be ignored
        assert_eq!(
            drivers::extract_conversation_title_from_osc(
                AgentKind::Omp,
                "tui",
                r"C:\Users\example\AppData\Local\omp\omp.exe"
            ),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Omp, "tui", ">_ tui"),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Omp, "tui", "> tui"),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Omp, "tui", "\u{ebca} tui"),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Omp, "tui", "⠋ tui"),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Omp, "tui", "π - tui"),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(
                AgentKind::Shell,
                "tui",
                "Administrator: Windows PowerShell"
            ),
            None
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(AgentKind::Claude, "tui", "Claude Code"),
            None
        );

        // Real omp, Claude Code, and Codex OSC titles extract clean conversation topics
        assert_eq!(
            drivers::extract_conversation_title_from_osc(
                AgentKind::Omp,
                "tui",
                "π ⠋ 修复终端字体与上下选择"
            )
            .as_deref(),
            Some("修复终端字体与上下选择")
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(
                AgentKind::Omp,
                "tui",
                "π : 登录接口重构 — omp"
            )
            .as_deref(),
            Some("登录接口重构")
        );
        assert_eq!(
            drivers::extract_conversation_title_from_osc(
                AgentKind::Claude,
                "tui",
                "✳ Implement OAuth2 refresh flow - Claude Code"
            )
            .as_deref(),
            Some("Implement OAuth2 refresh flow")
        );
    }

    #[test]
    fn grid_slots_swap_vacate_and_restore_without_duplicates() {
        let tmp = std::env::temp_dir().join(format!("agent-mux-grid-{}.toml", std::process::id()));
        let cwd = std::env::current_dir().unwrap();
        let hub = MuxHub::start(
            WorkspaceConfig {
                file_path: tmp.clone(),
                layout: LayoutState {
                    grid_mode: "main-stack".into(),
                    ..LayoutState::default()
                },
                projects: vec![crate::config::ProjectEntry::from_path(&cwd)],
                custom_agents: Vec::new(),
                saved_sessions: Vec::new(),
            },
            false,
            None,
        )
        .unwrap();

        for target_slot in [Some(2), Some(0)] {
            hub.handle_command(ClientCommand::SpawnBuiltin {
                project_index: 0,
                driver: "shell".into(),
                target_slot,
                cols: 80,
                rows: 24,
            });
        }
        let snap = || match &hub.initial_client_frames()[0] {
            crate::hub::WsOutFrame::Text(text) => serde_json::from_str::<serde_json::Value>(text).unwrap(),
            _ => panic!("expected snapshot frame"),
        };
        assert_eq!(snap()["pane_slots"], serde_json::json!([2, null, 1]));

        hub.handle_command(ClientCommand::ResizePanes {
            layout: "main-stack".into(), sizes: [650, 420, 1000],
        });
        hub.handle_command(ClientCommand::SetMainPane { slot: Some(0) });
        hub.handle_command(ClientCommand::SelectSession { session_num: 1 });
        assert_eq!(snap()["main_slot"], 0);
        assert_eq!(snap()["active_session_num"], 1);
        hub.handle_command(ClientCommand::SetMainPane { slot: Some(1) });
        assert_eq!(snap()["main_slot"], 0);

        hub.handle_command(ClientCommand::AssignPaneSlot { slot: 0, session_num: Some(1) });
        assert_eq!(snap()["pane_slots"], serde_json::json!([1, null, 2]));

        hub.handle_command(ClientCommand::AssignPaneSlot { slot: 0, session_num: None });
        assert_eq!(snap()["pane_slots"], serde_json::json!([null, null, 2]));
        assert_eq!(snap()["main_slot"], 2);
        assert_eq!(snap()["active_session_num"], serde_json::json!(2));
        hub.shutdown_all();
        let saved: WorkspaceConfig = toml::from_str(&fs::read_to_string(&tmp).unwrap()).unwrap();
        assert_eq!(saved.layout.pane_slots, [0, 0, 2]);
        assert_eq!(saved.layout.main_slot, Some(2));

        let mut saved = saved;
        saved.file_path = tmp.clone();
        let reopened = MuxHub::start(saved, true, None).unwrap();
        let snapshot = || match &reopened.initial_client_frames()[0] {
            crate::hub::WsOutFrame::Text(text) => serde_json::from_str::<serde_json::Value>(text).unwrap(),
            _ => panic!("expected snapshot frame"),
        };
        let before = snapshot();
        assert_eq!(before["pane_sizes"]["main-stack"], serde_json::json!([650, 420, 1000]));
        assert_eq!(before["sessions"], serde_json::json!([]));
        let history = before["projects"][0]["history"].as_array().unwrap();
        assert_eq!(history.len(), 2);
        let id = history[1]["id"].as_u64().unwrap() as u32;
        for _ in 0..2 {
            reopened.handle_command(ClientCommand::ActivateHistory { id, target_slot: None, cols: 80, rows: 24 });
        }
        let active = snapshot();
        assert_eq!(active["sessions"].as_array().unwrap().len(), 1);
        assert_eq!(active["pane_slots"][2], active["active_session_num"]);
        assert_eq!(active["main_slot"], 2);
        let other = history[0]["id"].as_u64().unwrap() as u32;
        let activate = |slot| reopened.handle_command(ClientCommand::ActivateHistory {
            id: other, target_slot: Some(slot), cols: 80, rows: 24,
        });
        activate(3);
        assert_eq!(snapshot()["sessions"].as_array().unwrap().len(), 1);
        activate(2);
        let replaced = snapshot();
        assert_eq!(replaced["sessions"].as_array().unwrap().len(), 2);
        assert_ne!(replaced["active_session_num"], active["active_session_num"]);
        assert_eq!(replaced["pane_slots"][2], replaced["active_session_num"]);
        assert_eq!(replaced["main_slot"], 2);
        reopened.shutdown_all();
        let saved: WorkspaceConfig = toml::from_str(&fs::read_to_string(&tmp).unwrap()).unwrap();
        assert_eq!(saved.saved_sessions.len(), 2);
        let _ = fs::remove_file(tmp);
    }

    #[test]
    fn project_files_http_requires_auth_and_the_selected_project() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("demo");
        fs::create_dir(&project).unwrap();
        fs::write(project.join("中文.md"), "# test").unwrap();
        let workspace = WorkspaceConfig {
            file_path: dir.path().join("workspace.toml"),
            layout: LayoutState::default(),
            projects: vec![crate::config::ProjectEntry::from_path(&project)],
            custom_agents: vec![],
            saved_sessions: vec![],
        };
        let hub = MuxHub::start(workspace, false, None).unwrap();
        let server = UiServer::start(hub.clone()).unwrap();
        let fetch = |name: &str, token: &str| {
            let query = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("token", token)
                .append_pair("project", name)
                .append_pair("op", "read")
                .append_pair("path", "中文.md")
                .finish();
            let mut socket = TcpStream::connect(server.addr()).unwrap();
            write!(socket, "GET /api/files?{query} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut response = String::new();
            socket.read_to_string(&mut response).unwrap();
            response
        };
        let name = hub.selected_project_dir().unwrap();
        assert!(fetch(name.to_str().unwrap(), "").starts_with("HTTP/1.1 403"));
        assert!(fetch(dir.path().to_str().unwrap(), server.token()).contains("project_changed"));
        assert!(fetch(name.to_str().unwrap(), server.token()).contains("# test"));
        hub.shutdown_all();
    }

    #[test]
    fn ui_server_authenticates_and_serves_embedded_desktop_assets() {
        let tmp = std::env::temp_dir().join(format!("agent-mux-http-{}.toml", std::process::id()));
        let cwd = std::env::current_dir().unwrap();
        let ws_cfg = WorkspaceConfig {
            file_path: tmp.clone(),
            layout: LayoutState::default(),
            projects: vec![crate::config::ProjectEntry::from_path(&cwd)],
            custom_agents: Vec::new(),
            saved_sessions: Vec::new(),
        };
        let hub = MuxHub::start(ws_cfg, false, None).unwrap();
        let server = UiServer::start(hub.clone()).unwrap();

        let mut s_unauth = TcpStream::connect(server.addr()).unwrap();
        s_unauth
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut resp_unauth = String::new();
        s_unauth.read_to_string(&mut resp_unauth).unwrap();
        assert!(resp_unauth.starts_with("HTTP/1.1 403"));

        let mut s_ok = TcpStream::connect(server.addr()).unwrap();
        let req = format!(
            "GET /?token={} HTTP/1.1\r\nHost: localhost\r\n\r\n",
            server.token()
        );
        s_ok.write_all(req.as_bytes()).unwrap();
        let mut resp_ok = String::new();
        s_ok.read_to_string(&mut resp_ok).unwrap();
        assert!(resp_ok.starts_with("HTTP/1.1 200 OK"));
        assert!(resp_ok.contains("Set-Cookie: mux_tok="));
        assert!(resp_ok.contains("AGENT MUX"));

        hub.handle_command(ClientCommand::SetLanguage {
            language: "en".into(),
        });
        hub.handle_command(ClientCommand::SpawnBuiltin {
            project_index: 0,
            driver: "shell".into(),
            target_slot: None,
            cols: 80,
            rows: 24,
        });
        let frames = hub.initial_client_frames();
        assert!(!frames.is_empty());
        hub.shutdown_all();
        let _ = fs::remove_file(tmp);
    }
}
