use crate::config::{
    grid_mode_slot_count, normalize_grid_mode, SavedSessionEntry, TextDensity, Theme, WorkspaceConfig,
};
use crate::drivers::DriverContext;
use crate::ipc::protocol::{
    AgentKind, AgentLaunchProfile, AgentState, HookLogEntry, HookTransition,
};
use crate::ipc::mcp::{self, NameRequest, NameResult};
use crate::ipc::server::IpcServer;
use crate::pty::session::{PtyOutputCallback, PtySession};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

const MAX_HOOK_LOGS: usize = 250;

#[derive(Debug, Clone)]
pub enum DesktopEvent {
    DragWindow,
    DragResize(String),
    Minimize,
    ToggleMaximize,
    ToggleFullscreen,
    CloseWindow,
    Activate(Option<PathBuf>),
    PickProjectFolder {
        initial_dir: Option<PathBuf>,
        lang: String,
    },
}

pub type DesktopEventSender = Arc<dyn Fn(DesktopEvent) + Send + Sync + 'static>;

#[derive(Clone)]
pub enum WsOutFrame {
    Text(Arc<String>),
    Binary(Arc<Vec<u8>>),
    Pong(Vec<u8>),
}

#[derive(Clone, Default)]
pub struct WsBroadcaster {
    clients: Arc<Mutex<Vec<mpsc::Sender<WsOutFrame>>>>,
}

impl WsBroadcaster {
    pub fn register_sender(&self, tx: mpsc::Sender<WsOutFrame>) {
        if let Ok(mut list) = self.clients.lock() {
            list.push(tx);
        }
    }

    pub fn broadcast_text(&self, json: String) {
        let shared = Arc::new(json);
        if let Ok(mut list) = self.clients.lock() {
            list.retain(|tx| tx.send(WsOutFrame::Text(Arc::clone(&shared))).is_ok());
        }
    }

    pub fn broadcast_pty_chunk(&self, session_num: u32, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }
        let frame = encode_pty_out_frame(session_num, chunk);
        let shared = Arc::new(frame);
        if let Ok(mut list) = self.clients.lock() {
            list.retain(|tx| tx.send(WsOutFrame::Binary(Arc::clone(&shared))).is_ok());
        }
    }
}

pub fn encode_pty_out_frame(session_num: u32, chunk: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + chunk.len());
    out.push(0x01);
    out.extend_from_slice(&session_num.to_be_bytes());
    out.extend_from_slice(chunk);
    out
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    Snapshot(UiSnapshot),
    Toast { level: String, message: String },
}

#[derive(Debug, Serialize)]
pub struct UiSnapshot {
    pub ipc_addr: String,
    pub sidebar_width: u16,
    pub show_hook_drawer: bool,
    pub hook_drawer_height: Option<u16>,
    pub language: String,
    pub theme: Theme,
    pub font_family: String,
    pub font_size: u16,
    pub text_density: TextDensity,
    pub is_maximized: bool,
    pub is_fullscreen: bool,
    pub native_window: bool,
    pub grid_mode: String,
    pane_sizes: std::collections::BTreeMap<String, [u16; 3]>,
    pub pane_slots: Vec<Option<u32>>,
    pub main_slot: Option<usize>,
    pub active_session_num: Option<u32>,
    pub selected_project_index: usize,
    pub projects: Vec<UiProject>,
    pub custom_agents: Vec<UiCustomAgent>,
    pub sessions: Vec<UiSession>,
    pub hook_logs: Vec<UiHookLog>,
}

#[derive(Debug, Serialize)]
pub struct UiProject {
    pub index: usize,
    pub name: String,
    pub path: String,
    pub collapsed: bool,
    pub git_branch: Option<String>,
    history: Vec<HistoryRow>,
}

#[derive(Debug, Serialize)]
pub struct UiCustomAgent {
    pub index: usize,
    pub label: String,
    pub driver: String,
    pub command_preview: String,
}

#[derive(Debug, Serialize)]
pub struct UiSession {
    pub num: u32,
    pub id: String,
    pub project_index: usize,
    pub project_name: String,
    pub project_path: String,
    pub label: String,
    pub conversation_title: Option<String>,
    pub has_custom_title: bool,
    pub driver: String,
    pub command_preview: String,
    pub hook_mode_desc: String,
    pub has_hook_telemetry: bool,
    pub state_kind: &'static str,
    pub state_tool: Option<String>,
    pub state_detail: Option<String>,
    pub exit_code: Option<i32>,
    pub is_urgent: bool,
    pub is_active: bool,
    pub is_unread: bool,
    pub is_exited: bool,
    pub elapsed_secs: u64,
    pub osc_title: String,
}

#[derive(Debug, Serialize)]
pub struct UiHookLog {
    pub timestamp: String,
    pub session_id: String,
    pub session_num: Option<u32>,
    pub label: String,
    pub driver: String,
    pub event_name: String,
    pub level: &'static str,
    pub summary: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientCommand {
    RequestMetrics { context_session: Option<u32> },
    RequestModelHistory,
    ActivateHistory { id: u32, target_slot: Option<usize>, cols: u16, rows: u16 },
    ForgetHistory { id: u32 },
    SpawnBuiltin {
        project_index: usize,
        driver: String,
        #[serde(default)]
        target_slot: Option<usize>,
        #[serde(default = "default_cols")]
        cols: u16,
        #[serde(default = "default_rows")]
        rows: u16,
    },
    SpawnPreset {
        project_index: usize,
        preset_index: usize,
        #[serde(default)]
        target_slot: Option<usize>,
        #[serde(default = "default_cols")]
        cols: u16,
        #[serde(default = "default_rows")]
        rows: u16,
    },
    SpawnCustom {
        project_index: usize,
        command: String,
        label: Option<String>,
        driver: Option<String>,
        #[serde(default)]
        save_preset: bool,
        #[serde(default)]
        target_slot: Option<usize>,
        #[serde(default = "default_cols")]
        cols: u16,
        #[serde(default = "default_rows")]
        rows: u16,
    },
    CloseSession {
        session_num: u32,
    },
    RespawnSession {
        session_num: u32,
        #[serde(default = "default_cols")]
        cols: u16,
        #[serde(default = "default_rows")]
        rows: u16,
    },
    SelectSession {
        session_num: u32,
    },
    SelectProject {
        project_index: usize,
    },
    SetProjectCollapsed {
        project_index: usize,
        collapsed: bool,
    },
    OpenLink {
        session_num: Option<u32>,
        target: String,
    },
    ResizePty {
        session_num: u32,
        cols: u16,
        rows: u16,
    },
    OscTitle {
        session_num: u32,
        title: String,
    },
    RenameSession {
        session_num: u32,
        title: String,
    },
    PickProjectFolder,
    AddProject {
        path: String,
    },
    RemoveProject {
        project_index: usize,
    },
    DeletePreset {
        preset_index: usize,
    },
    SetLanguage {
        language: String,
    },
    SetTheme {
        theme: Theme,
    },
    SetFont {
        font_family: String,
        font_size: u16,
        text_density: TextDensity,
    },
    SetGridMode {
        mode: String,
    },
    SetMainPane {
        slot: Option<usize>,
    },
    AssignPaneSlot {
        slot: usize,
        session_num: Option<u32>,
    },
    ResizePanes { layout: String, sizes: [u16; 3] },
    ResizeHookDrawer { height: Option<u16> },
    UpdateLayout {
        sidebar_width: u16,
        show_hook_drawer: bool,
    },
    WindowControl {
        action: String,
        #[serde(default)]
        direction: Option<String>,
    },
}

fn default_cols() -> u16 {
    110
}

fn default_rows() -> u16 {
    30
}

#[derive(Debug, Serialize)]
struct HistoryRow {
    id: u32,
    title: Option<String>,
    label: String,
    command: String,
    picker: bool,
}

struct PendingSession {
    id: u32,
    saved: SavedSessionEntry,
    slot: Option<usize>,
    main: bool,
}

fn activation_profile(saved: &SavedSessionEntry) -> AgentLaunchProfile {
    let mut profile = saved.profile.clone();
    let args = &mut profile.args;
    // Preserve model/config flags while replacing the launcher's picker or
    // "continue latest" mode. Never add a second resume argument to a command.
    let id = saved.resume_id.as_deref();
    match profile.driver {
        AgentKind::Shell => return profile,
        AgentKind::Agy => {
            if let Some(id) = id {
                if args.iter().any(|s| matches!(s.as_str(), "-p" | "--print" | "--prompt" | "-i" | "--prompt-interactive" | "--")) {
                    return profile;
                }
                // /resume can switch away from the ID originally passed at launch.
                let mut skip_id = false;
                args.retain(|arg| {
                    if std::mem::take(&mut skip_id) { return false; }
                    skip_id = matches!(arg.as_str(), "--conversation" | "--resume" | "-r");
                    !skip_id && !matches!(arg.as_str(), "--continue" | "-c")
                        && !arg.starts_with("--conversation=") && !arg.starts_with("--resume=")
                        && !arg.starts_with("-r=")
                });
                args.extend(["--conversation".into(), id.into()]);
            } else if args.is_empty() {
                args.push("-c".into());
            }
            return profile;
        }
        AgentKind::Omp | AgentKind::Claude if id.is_some() => {
            if args.iter().any(|a| matches!(a.as_str(), "-p" | "--print" | "--session-id") || a.starts_with("--session-id=")) {
                return profile;
            }
            // A saved picker/continue flag can precede model or other options.
            // Bind the target to the flag so optional-value parsers cannot open a picker.
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--" => break,
                    "-c" | "--continue" => { args.remove(i); }
                    "-r" | "--resume" | "--session" => {
                        args.remove(i);
                        if args.get(i).is_some_and(|arg| !arg.starts_with('-')) {
                            args.remove(i);
                        }
                    }
                    arg if arg.starts_with("--resume=") || arg.starts_with("--session=") => {
                        args.remove(i);
                    }
                    _ => i += 1,
                }
            }
            args.insert(i, format!("--resume={}", id.unwrap()));
            return profile;
        }
        AgentKind::Codex => {
            if args.last().is_some_and(|s| s == "--last") && args.iter().any(|s| s == "resume") {
                args.pop();
            }
            if args.is_empty() || (id.is_some() && !args.iter().any(|s| s == "resume" || s == "exec")) {
                args.push("resume".into());
            }
            if !args.last().is_some_and(|s| s == "resume") {
                return profile;
            }
        }
        AgentKind::Claude | AgentKind::Omp => {
            if args.last().is_some_and(|s| matches!(s.as_str(), "-r" | "-c" | "--continue" | "--resume")) {
                args.pop();
            } else if !args.is_empty() && (id.is_none() || args.iter().any(|s| matches!(
                s.as_str(), "-r" | "--resume" | "--session" | "--session-id" | "-p" | "--print"
            ) || s.starts_with("--resume=") || s.starts_with("--session="))) {
                return profile;
            }
            args.push("--resume".into());
        }
    }
    args.extend(saved.resume_id.iter().cloned());
    profile
}

#[cfg(test)]
#[test]
fn history_targets_saved_conversation_even_with_launcher_options() {
    let id = "019abcde-1234-7000-8000-123456789012";
    let mut agy = SavedSessionEntry {
        profile: AgentLaunchProfile::builtin(AgentKind::Agy), project_path: PathBuf::new(),
        resume_id: None, auto_title: None, agent_title: None, custom_title: None,
    };
    assert_eq!(activation_profile(&agy).args, ["-c"]);
    agy.resume_id = Some(id.into());
    assert_eq!(activation_profile(&agy).args, ["--conversation", id]);
    agy.profile.args = vec!["--conversation".into(), "old".into(), "--mode".into(), "plan".into()];
    assert_eq!(activation_profile(&agy).args, ["--mode", "plan", "--conversation", id]);
    for driver in [AgentKind::Omp, AgentKind::Claude] {
        for flag in ["-r", "-c", "--resume=old"] {
            let mut profile = AgentLaunchProfile::builtin(driver);
            profile.args = vec![flag.into(), "--model".into(), "test".into()];
            let saved = SavedSessionEntry {
                profile, project_path: PathBuf::new(), resume_id: Some(id.into()),
                auto_title: None, agent_title: None, custom_title: None,
            };
            assert_eq!(activation_profile(&saved).args, ["--model", "test", &format!("--resume={id}")]);
        }
    }
}

fn saved_entry(s: &PtySession) -> SavedSessionEntry {
    SavedSessionEntry {
        project_path: s.project_dir.clone(),
        profile: s.profile.clone(),
        resume_id: s.resume_id.clone(),
        auto_title: s.auto_title.clone(),
        agent_title: s.agent_title.clone(),
        custom_title: s.custom_title.clone(),
    }
}

struct HubInner {
    workspace: WorkspaceConfig,
    sessions: Vec<PtySession>,
    pending: Vec<PendingSession>,
    pane_session_nums: [Option<u32>; 4],
    active_session_num: Option<u32>,
    selected_project_index: usize,
    is_maximized: bool,
    is_fullscreen: bool,
    hook_logs: VecDeque<HookLogEntry>,
    next_session_num: u32,
    self_exe: PathBuf,
    ipc_addr: SocketAddr,
    ipc_token: String,
    desktop_tx: Option<DesktopEventSender>,
}

#[derive(Clone)]
pub struct MuxHub {
    inner: Arc<Mutex<HubInner>>,
    metrics: mpsc::SyncSender<Vec<crate::metrics::Target>>,
    model_history: mpsc::SyncSender<()>,
    broadcaster: WsBroadcaster,
    _ipc_server: Arc<IpcServer>,
}

impl MuxHub {
    pub fn start(
        workspace: WorkspaceConfig,
        restore_sessions: bool,
        desktop_tx: Option<DesktopEventSender>,
    ) -> Result<Self> {
        let broadcaster = WsBroadcaster::default();
        let hub_slot: Arc<Mutex<Option<MuxHub>>> = Arc::new(Mutex::new(None));
        let slot_for_hook = Arc::clone(&hub_slot);

        let slot_for_name = Arc::clone(&hub_slot);
        let ipc_server = Arc::new(IpcServer::start(
            move |entry| {
                let hub = slot_for_hook.lock().ok().and_then(|g| g.clone());
                if let Some(hub) = hub {
                    hub.on_hook_event(entry);
                }
            },
            move |req| {
                let hub = slot_for_name.lock().ok().and_then(|g| g.clone());
                hub.map_or(NameResult::Unavailable, |h| h.on_session_name(req))
            },
        )?);

        let self_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("agent-mux"));
        let mut workspace = workspace;
        workspace.layout.grid_mode =
            normalize_grid_mode(&workspace.layout.grid_mode).to_string();
        crate::drivers::omp::recover_history(&mut workspace.saved_sessions);
        let mut pending = Vec::with_capacity(workspace.saved_sessions.len());
        for index in 0..workspace.saved_sessions.len() {
            let saved = workspace.saved_sessions[index].clone();
            if !workspace.projects.iter().any(|p| crate::config::paths_equal(&p.path, &saved.project_path)) {
                workspace.ensure_project_path(&saved.project_path);
            }
            let slot = workspace.layout.pane_slots.iter().position(|&n| n == index + 1);
            pending.push(PendingSession {
                id: index as u32 + 1,
                main: slot.is_some() && slot == workspace.layout.main_slot,
                slot,
                saved,
            });
        }
        workspace.layout.main_slot = None;
        let selected_project_index = if restore_sessions {
            workspace.layout.sidebar_cursor.min(workspace.projects.len().saturating_sub(1))
        } else {
            0
        };
        let inner = Arc::new(Mutex::new(HubInner {
            workspace,
            sessions: Vec::new(),
            pane_session_nums: [None; 4],
            active_session_num: None,
            selected_project_index,
            is_maximized: false,
            is_fullscreen: false,
            hook_logs: VecDeque::with_capacity(MAX_HOOK_LOGS),
            next_session_num: pending.len() as u32 + 1,
            pending,
            self_exe,
            ipc_addr: ipc_server.addr(),
            ipc_token: ipc_server.token().to_string(),
            desktop_tx,
        }));

        let hub = Self {
            inner,
            metrics: crate::metrics::worker(broadcaster.clone())?,
            model_history: crate::usage::history::worker(broadcaster.clone())?,
            broadcaster,
            _ipc_server: ipc_server,
        };

        if let Ok(mut slot) = hub_slot.lock() {
            *slot = Some(hub.clone());
        }


        hub.spawn_lifecycle_poller();
        Ok(hub)
    }

    pub fn broadcaster(&self) -> &WsBroadcaster {
        &self.broadcaster
    }

    pub(crate) fn selected_project_dir(&self) -> Option<PathBuf> {
        let guard = self.inner.lock().ok()?;
        let project = guard.workspace.projects.get(guard.selected_project_index)?;
        Some(project.path.clone())
    }

    pub fn set_window_bounds_state(&self, maximized: bool, fullscreen: bool) {
        let mut changed = false;
        if let Ok(mut guard) = self.inner.lock()
            && (guard.is_maximized != maximized || guard.is_fullscreen != fullscreen)
        {
            guard.is_maximized = maximized;
            guard.is_fullscreen = fullscreen;
            changed = true;
        }
        if changed {
            self.push_snapshot();
        }
    }

    pub fn add_picked_folder(&self, folder: PathBuf) {
        let mut toast: Option<(String, String)> = None;
        if let Ok(mut guard) = self.inner.lock() {
            let lang = guard.workspace.layout.language.clone();
            match guard.workspace.add_project(&folder.to_string_lossy()) {
                Ok(idx) => {
                    if let Some(num) = guard.sessions.iter()
                        .filter(|s| s.project_index == idx)
                        .max_by_key(|s| (Some(s.num) == guard.active_session_num, guard.pane_session_nums.contains(&Some(s.num))))
                        .map(|s| s.num)
                    {
                        focus_or_place_session(&mut guard, num, None);
                    } else {
                        guard.selected_project_index = idx;
                    }
                    persist_inner(&mut guard);
                    let name = &guard.workspace.projects[idx].name;
                    let msg = if lang == "en" {
                        format!("Added project: {name}")
                    } else {
                        format!("已添加项目：{name}")
                    };
                    toast = Some(("success".into(), msg));
                }
                Err(e) => {
                    toast = Some(("error".into(), e.to_string()));
                }
            }
        }
        self.push_snapshot();
        if let Some((level, message)) = toast {
            self.push_toast(level, message);
        }
    }

    pub fn initial_client_frames(&self) -> Vec<WsOutFrame> {
        let mut frames = Vec::new();
        let Ok(guard) = self.inner.lock() else {
            return frames;
        };
        let snap = build_snapshot(&guard);
        if let Ok(json) = serde_json::to_string(&ServerEvent::Snapshot(snap)) {
            frames.push(WsOutFrame::Text(Arc::new(json)));
        }
        for sess in &guard.sessions {
            let hist = sess.snapshot_history();
            if !hist.is_empty() {
                frames.push(WsOutFrame::Binary(Arc::new(encode_pty_out_frame(
                    sess.num, &hist,
                ))));
            }
        }
        frames
    }

    pub fn handle_pty_input(&self, session_num: u32, bytes: &[u8]) {
        let mut should_broadcast = false;
        if let Ok(mut guard) = self.inner.lock() {
            let mut title_changed = false;
            if let Some(sess) = guard.sessions.iter_mut().find(|s| s.num == session_num) {
                let before = sess.conversation_title().map(str::to_owned);
                if let Ok(changed) = sess.write_bytes(bytes) {
                    should_broadcast = changed;
                }
                if sess.conversation_title() != before.as_deref() {
                    title_changed = true;
                }
            }
            if title_changed {
                persist_inner(&mut guard);
            }
        }
        if should_broadcast {
            self.push_snapshot();
        }
    }

    pub fn handle_command(&self, cmd: ClientCommand) {
        let mut toast: Option<(String, String)> = None;
        let mut broadcast_snap = true;

        match cmd {
            ClientCommand::RequestModelHistory => {
                let _ = self.model_history.try_send(());
                return;
            }
            ClientCommand::RequestMetrics { context_session } => {
                if let Ok(guard) = self.inner.lock() {
                    let targets = guard.sessions.iter()
                        .map(|s| crate::metrics::Target::new(s, context_session)).collect();
                    let _ = self.metrics.try_send(targets);
                }
                return;
            }
            ClientCommand::SpawnBuiltin {
                project_index,
                driver,
                target_slot,
                cols,
                rows,
            } => {
                let kind = AgentKind::from_str_loose(&driver);
                let profile = AgentLaunchProfile::builtin(kind);
                if let Err(e) =
                    self.spawn_profile(project_index, profile, cols, rows, target_slot)
                {
                    toast = Some(("error".into(), format!("Launch failed: {e:#}")));
                }
            }
            ClientCommand::SpawnPreset {
                project_index,
                preset_index,
                target_slot,
                cols,
                rows,
            } => {
                let preset = self
                    .inner
                    .lock()
                    .ok()
                    .and_then(|g| g.workspace.custom_agents.get(preset_index).cloned());
                if let Some(profile) = preset
                    && let Err(e) =
                        self.spawn_profile(project_index, profile, cols, rows, target_slot)
                {
                    toast = Some(("error".into(), format!("Launch failed: {e:#}")));
                }
            }
            ClientCommand::SpawnCustom {
                project_index,
                command,
                label,
                driver,
                save_preset,
                target_slot,
                cols,
                rows,
            } => {
                let driver_override = driver
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
                    .map(AgentKind::from_str_loose);

                match AgentLaunchProfile::from_command_line(
                    label.as_deref(),
                    &command,
                    driver_override,
                ) {
                    Ok(profile) => {
                        if save_preset
                            && let Ok(mut guard) = self.inner.lock()
                        {
                            guard.workspace.upsert_custom_agent(profile.clone());
                        }
                        if let Err(e) = self.spawn_profile(
                            project_index,
                            profile,
                            cols,
                            rows,
                            target_slot,
                        ) {
                            toast = Some(("error".into(), format!("Launch failed: {e:#}")));
                        }
                    }
                    Err(e) => {
                        toast = Some(("error".into(), e.to_string()));
                    }
                }
            }
            ClientCommand::ActivateHistory { id, target_slot, cols, rows } => {
                if let Err(err) = self.activate_history(id, target_slot, cols, rows) {
                    toast = Some(("error".into(), format!("Launch failed: {err:#}")));
                }
            }
            ClientCommand::ForgetHistory { id } => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.pending.retain(|p| p.id != id);
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::CloseSession { session_num } => {
                if let Ok(mut guard) = self.inner.lock()
                    && let Some(pos) = guard.sessions.iter().position(|s| s.num == session_num)
                {
                    let mut removed = guard.sessions.remove(pos);
                    let slot = guard.pane_session_nums.iter().position(|&n| n == Some(session_num));
                    let main = slot.is_some() && slot == guard.workspace.layout.main_slot;
                    guard.pending.insert(0, PendingSession {
                        id: session_num, saved: saved_entry(&removed), slot, main,
                    });
                    removed.kill();
                    for slot in &mut guard.pane_session_nums {
                        if *slot == Some(session_num) {
                            *slot = None;
                        }
                    }
                    if guard.active_session_num == Some(session_num) {
                        let fallback = visible_session(&guard)
                            .or_else(|| guard.sessions.get(pos.saturating_sub(1)).map(|s| s.num));
                        guard.active_session_num = None;
                        if let Some(num) = fallback {
                            focus_or_place_session(&mut guard, num, None);
                        }
                    }
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::RespawnSession {
                session_num,
                cols,
                rows,
            } => {
                let target = self.inner.lock().ok().and_then(|g| {
                    g.sessions
                        .iter()
                        .position(|s| s.num == session_num)
                        .map(|idx| {
                            (
                                idx,
                                g.sessions[idx].project_index,
                                saved_entry(&g.sessions[idx]),
                            )
                        })
                });
                if let Some((slot_idx, project_index, saved)) = target {
                    let profile = if saved.resume_id.is_some() {
                        activation_profile(&saved)
                    } else {
                        saved.profile.clone()
                    };
                    match self.create_pty_session(project_index, profile, cols, rows) {
                        Ok(mut new_sess) => {
                            new_sess.profile = saved.profile;
                            new_sess.resume_id = saved.resume_id;
                            new_sess.auto_title = saved.auto_title;
                            new_sess.custom_title = saved.custom_title;
                            new_sess.agent_title = saved.agent_title;
                            let new_num = new_sess.num;
                            if let Ok(mut guard) = self.inner.lock()
                                && guard.sessions.get(slot_idx).is_some_and(|s| s.num == session_num)
                            {
                                let mut old =
                                    std::mem::replace(&mut guard.sessions[slot_idx], new_sess);
                                let old_num = old.num;
                                old.kill();
                                for slot in &mut guard.pane_session_nums {
                                    if *slot == Some(old_num) {
                                        *slot = Some(new_num);
                                    }
                                }
                                focus_or_place_session(&mut guard, new_num, None);
                                persist_inner(&mut guard);
                            }
                        }
                        Err(e) => {
                            toast = Some(("error".into(), format!("Respawn failed: {e:#}")));
                        }
                    }
                }
            }
            ClientCommand::SelectSession { session_num } => {
                if let Ok(mut guard) = self.inner.lock()
                    && guard.sessions.iter().any(|s| s.num == session_num)
                {
                    focus_or_place_session(&mut guard, session_num, None);
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::SetProjectCollapsed { project_index, collapsed } => {
                broadcast_snap = false;
                if let Ok(mut guard) = self.inner.lock()
                    && let Some(project) = guard.workspace.projects.get_mut(project_index)
                    && project.collapsed != collapsed
                {
                    project.collapsed = collapsed;
                    broadcast_snap = true;
                    if !persist_inner(&mut guard) {
                        toast = Some(("error".into(), "Failed to save workspace".into()));
                    }
                }
            }
            ClientCommand::SelectProject { project_index } => {
                if let Ok(mut guard) = self.inner.lock()
                    && project_index < guard.workspace.projects.len()
                {
                    guard.selected_project_index = project_index;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::OpenLink { session_num, target } => {
                broadcast_snap = false;
                let context = self.inner.lock().ok().and_then(|g| {
                    let project = if let Some(num) = session_num {
                        g.sessions.iter().find(|s| s.num == num)?.project_dir.clone()
                    } else if target.starts_with("https://") || target.starts_with("http://") {
                        g.workspace.projects.get(g.selected_project_index)?.path.clone()
                    } else {
                        return None;
                    };
                    Some((project, g.desktop_tx.is_some(), g.workspace.layout.language == "en"))
                });
                if let Some((project, desktop, en)) = context
                    && (!desktop || crate::terminal_link::open(&project, &target).is_err())
                {
                    let message = match (desktop, en) {
                        (false, true) => "Opening links requires the desktop app",
                        (false, false) => "请在桌面应用中打开链接",
                        (true, true) => "Cannot open link: check the path or protocol",
                        (true, false) => "无法打开链接，请检查路径或协议",
                    };
                    toast = Some(("error".into(), message.into()));
                }
            }
            ClientCommand::ResizePty {
                session_num,
                cols,
                rows,
            } => {
                broadcast_snap = false;
                if let Ok(mut guard) = self.inner.lock()
                    && let Some(sess) = guard.sessions.iter_mut().find(|s| s.num == session_num)
                {
                    sess.resize(cols, rows);
                }
            }
            ClientCommand::OscTitle { session_num, title } => {
                let mut changed = false;
                if let Ok(mut guard) = self.inner.lock() {
                    let mut title_changed = false;
                    if let Some(sess) = guard.sessions.iter_mut().find(|s| s.num == session_num) {
                        let before = sess.conversation_title().map(str::to_owned);
                        changed = sess.on_osc_title(title);
                        if sess.conversation_title() != before.as_deref() {
                            title_changed = true;
                        }
                    }
                    if title_changed {
                        persist_inner(&mut guard);
                    }
                }
                broadcast_snap = changed;
            }
            ClientCommand::RenameSession { session_num, title } => {
                let mut changed = false;
                if let Ok(mut guard) = self.inner.lock()
                    && let Some(sess) = guard.sessions.iter_mut().find(|s| s.num == session_num)
                {
                    let opt = if title.trim().is_empty() {
                        None
                    } else {
                        Some(title)
                    };
                    changed = sess.set_custom_title(opt);
                    if changed {
                        persist_inner(&mut guard);
                    }
                }
                broadcast_snap = changed;
            }
            ClientCommand::PickProjectFolder => {
                broadcast_snap = false;
                let pick_req = self.inner.lock().ok().and_then(|g| {
                    let tx = g.desktop_tx.clone()?;
                    let initial_dir = g
                        .workspace
                        .projects
                        .get(g.selected_project_index)
                        .and_then(|p| p.path.parent().map(|pp| pp.to_path_buf()));
                    let lang = g.workspace.layout.language.clone();
                    Some((tx, initial_dir, lang))
                });
                if let Some((tx, initial_dir, lang)) = pick_req {
                    tx(DesktopEvent::PickProjectFolder { initial_dir, lang });
                }
            }
            ClientCommand::AddProject { path } => {
                if let Ok(mut guard) = self.inner.lock() {
                    let lang = guard.workspace.layout.language.clone();
                    match guard.workspace.add_project(&path) {
                        Ok(idx) => {
                            guard.selected_project_index = idx;
                            persist_inner(&mut guard);
                            let name = &guard.workspace.projects[idx].name;
                            let msg = if lang == "en" {
                                format!("Added project: {name}")
                            } else {
                                format!("已添加项目：{name}")
                            };
                            toast = Some(("success".into(), msg));
                        }
                        Err(e) => {
                            toast = Some(("error".into(), e.to_string()));
                        }
                    }
                }
            }
            ClientCommand::RemoveProject { project_index } => {
                if let Ok(mut guard) = self.inner.lock() {
                    let lang = guard.workspace.layout.language.clone();
                    let has_open = guard
                        .sessions
                        .iter()
                        .any(|s| s.project_index == project_index);
                    if has_open {
                        let msg = if lang == "en" {
                            "Close active sessions in this project before removing it"
                        } else {
                            "请先关闭该项目下正在运行的会话"
                        };
                        toast = Some(("error".into(), msg.into()));
                    } else if guard.workspace.projects.len() > 1
                        && project_index < guard.workspace.projects.len()
                    {
                        let path = guard.workspace.projects[project_index].path.clone();
                        guard.pending.retain(|p| !crate::config::paths_equal(&p.saved.project_path, &path));
                        guard.workspace.remove_project(project_index);
                        for s in &mut guard.sessions {
                            if s.project_index > project_index {
                                s.project_index -= 1;
                            }
                        }
                        guard.selected_project_index = guard
                            .selected_project_index
                            .min(guard.workspace.projects.len().saturating_sub(1));
                        persist_inner(&mut guard);
                    }
                }
            }
            ClientCommand::DeletePreset { preset_index } => {
                if let Ok(mut guard) = self.inner.lock() {
                    let lang = guard.workspace.layout.language.clone();
                    if let Some(removed) = guard.workspace.remove_custom_agent(preset_index) {
                        let msg = if lang == "en" {
                            format!("Deleted preset `{}`", removed.label)
                        } else {
                            format!("已删除预设 `{}`", removed.label)
                        };
                        toast = Some(("info".into(), msg));
                    }
                }
            }
            ClientCommand::SetTheme { theme } => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.workspace.layout.theme = theme;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::SetLanguage { language } => {
                let normalized = if language.eq_ignore_ascii_case("en") {
                    "en".to_string()
                } else {
                    "zh".to_string()
                };
                if let Ok(mut guard) = self.inner.lock() {
                    guard.workspace.layout.language = normalized;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::SetFont {
                font_family,
                font_size,
                text_density,
            } => {
                if let Ok(mut guard) = self.inner.lock() {
                    let trimmed = font_family.trim();
                    if !trimmed.is_empty() {
                        guard.workspace.layout.font_family = trimmed.to_string();
                    }
                    guard.workspace.layout.font_size = font_size.clamp(10, 28);
                    guard.workspace.layout.text_density = text_density;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::SetGridMode { mode } => {
                let norm = normalize_grid_mode(&mode).to_string();
                if let Ok(mut guard) = self.inner.lock() {
                    if guard.workspace.layout.grid_mode != norm {
                        guard.workspace.layout.main_slot = None;
                    }
                    guard.workspace.layout.grid_mode = norm;
                    auto_populate_visible_slots(&mut guard);
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::SetMainPane { slot } => {
                if let Ok(mut guard) = self.inner.lock() {
                    let count = grid_mode_slot_count(&guard.workspace.layout.grid_mode);
                    if count == 1 {
                        return;
                    }
                    if let Some(index) = slot {
                        let Some(&Some(num)) = guard.pane_session_nums[..count].get(index) else {
                            return;
                        };
                        focus_or_place_session(&mut guard, num, None);
                    }
                    guard.workspace.layout.main_slot = slot;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::AssignPaneSlot { slot, session_num } => {
                if let Ok(mut guard) = self.inner.lock()
                    && slot < grid_mode_slot_count(&guard.workspace.layout.grid_mode)
                {
                    if let Some(num) = session_num {
                        focus_or_place_session(&mut guard, num, Some(slot));
                    } else if guard.workspace.layout.grid_mode != "single"
                        && guard.pane_session_nums[slot].take() == guard.active_session_num
                    {
                        guard.active_session_num = None;
                        if let Some(num) = visible_session(&guard) {
                            focus_or_place_session(&mut guard, num, None);
                        }
                    }
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::ResizePanes { layout, sizes } => {
                if let Ok(mut guard) = self.inner.lock()
                    && matches!(layout.as_str(), "split-h" | "split-v" | "main-stack" | "grid-4" | "grid-stack")
                    && sizes.iter().all(|&v| v <= 1000)
                {
                    guard.workspace.layout.pane_sizes.insert(layout, sizes);
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::ResizeHookDrawer { height } => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.workspace.layout.hook_drawer_height = height;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::UpdateLayout {
                sidebar_width,
                show_hook_drawer,
            } => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.workspace.layout.sidebar_width = sidebar_width.clamp(200, 560);
                    guard.workspace.layout.show_hook_drawer = show_hook_drawer;
                    persist_inner(&mut guard);
                }
            }
            ClientCommand::WindowControl { action, direction } => {
                broadcast_snap = false;
                let tx = self.inner.lock().ok().and_then(|g| g.desktop_tx.clone());
                if let Some(send_desktop) = tx {
                    match action.as_str() {
                        "drag" => send_desktop(DesktopEvent::DragWindow),
                        "resize" => {
                            if let Some(dir) = direction {
                                send_desktop(DesktopEvent::DragResize(dir));
                            }
                        }
                        "minimize" => send_desktop(DesktopEvent::Minimize),
                        "toggle_maximize" => send_desktop(DesktopEvent::ToggleMaximize),
                        "toggle_fullscreen" => send_desktop(DesktopEvent::ToggleFullscreen),
                        "close" => send_desktop(DesktopEvent::CloseWindow),
                        _ => {}
                    }
                }
            }
        }

        if broadcast_snap {
            self.push_snapshot();
        }
        if let Some((level, message)) = toast {
            self.push_toast(level, message);
        }
    }

    pub fn shutdown_all(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            persist_inner(&mut guard);
            for sess in &mut guard.sessions {
                sess.kill();
            }
        }
    }

    fn push_toast(&self, level: String, message: String) {
        if let Ok(json) = serde_json::to_string(&ServerEvent::Toast { level, message }) {
            self.broadcaster.broadcast_text(json);
        }
    }

    fn activate_history(&self, id: u32, target: Option<usize>, cols: u16, rows: u16) -> Result<()> {
        let mut guard = self.inner.lock().map_err(|_| anyhow::anyhow!("Hub lock poisoned"))?;
        let Some(index) = guard.pending.iter().position(|p| p.id == id) else {
            return Ok(());
        };
        let count = grid_mode_slot_count(&guard.workspace.layout.grid_mode);
        anyhow::ensure!(target.is_none_or(|slot| slot < count), "Invalid pane");
        let saved = &guard.pending[index].saved;
        let project = guard.workspace.projects.iter()
            .position(|p| crate::config::paths_equal(&p.path, &saved.project_path))
            .ok_or_else(|| anyhow::anyhow!("Project not found"))?;
        let profile = activation_profile(saved);
        // Consume the history row only after PTY creation succeeds.
        let mut session = self.create_locked(&mut guard, project, profile, cols, rows)?;
        let pending = guard.pending.remove(index);
        let num = session.num;
        session.profile = pending.saved.profile;
        session.resume_id = pending.saved.resume_id;
        session.auto_title = pending.saved.auto_title;
        session.agent_title = pending.saved.agent_title.filter(|name| mcp::valid_name(name));
        session.custom_title = pending.saved.custom_title;
        guard.sessions.push(session);
        let slot = target.or_else(|| pending.slot.filter(|&i| i < count && guard.pane_session_nums[i].is_none()));
        guard.workspace.projects[project].collapsed = false;
        focus_or_place_session(&mut guard, num, slot);
        if target.is_none() && pending.main && slot.is_some() {
            guard.workspace.layout.main_slot = slot;
        }
        persist_inner(&mut guard);
        Ok(())
    }

    fn spawn_profile(
        &self,
        project_index: usize,
        profile: AgentLaunchProfile,
        cols: u16,
        rows: u16,
        target_slot: Option<usize>,
    ) -> Result<u32> {
        let session = self.create_pty_session(project_index, profile, cols, rows)?;
        let num = session.num;
        if let Ok(mut guard) = self.inner.lock() {
            guard.sessions.push(session);
            guard.workspace.projects[project_index].collapsed = false;
            focus_or_place_session(&mut guard, num, target_slot);
            persist_inner(&mut guard);
        }
        Ok(num)
    }

    fn create_pty_session(
        &self,
        project_index: usize,
        profile: AgentLaunchProfile,
        cols: u16,
        rows: u16,
    ) -> Result<PtySession> {
        let mut guard = self.inner.lock().map_err(|_| anyhow::anyhow!("Hub lock poisoned"))?;
        self.create_locked(&mut guard, project_index, profile, cols, rows)
    }

    fn create_locked(
        &self,
        guard: &mut HubInner,
        project_index: usize,
        profile: AgentLaunchProfile,
        cols: u16,
        rows: u16,
    ) -> Result<PtySession> {
        let (num, proj, self_exe, ipc_addr, ipc_token) = {
            let proj = guard
                .workspace
                .projects
                .get(project_index)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("Invalid project index"))?;
            let num = guard.next_session_num;
            guard.next_session_num += 1;
            (
                num,
                proj,
                guard.self_exe.clone(),
                guard.ipc_addr,
                guard.ipc_token.clone(),
            )
        };

        if profile.driver == AgentKind::Agy {
            anyhow::ensure!(!profile.args.iter().any(|a| a == "--server" || a == "--no-server=false"),
                "Antigravity shared server cannot isolate pane hooks. Remove --server or --no-server=false.");
            crate::drivers::agy::install()?;
        }
        let sid = format!("s{num}");
        let mut key = [0u8; 32];
        getrandom::fill(&mut key)?;
        let ctx = DriverContext {
            self_exe,
            session_id: sid,
            project_dir: proj.path.clone(),
            ipc_addr,
            ipc_token,
            name_key: base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, key),
        };

        let bc = self.broadcaster.clone();
        let on_output: PtyOutputCallback = Arc::new(move |s_num, chunk| {
            bc.broadcast_pty_chunk(s_num, chunk);
        });

        PtySession::spawn(
            num,
            profile,
            project_index,
            proj.name,
            &ctx,
            cols,
            rows,
            on_output,
        )
    }

    fn on_session_name(&self, req: NameRequest) -> NameResult {
        if !mcp::valid_name(&req.name) {
            return NameResult::Invalid;
        }
        let Ok(mut guard) = self.inner.lock() else {
            return NameResult::Unavailable;
        };
        let Some(index) = guard.sessions.iter().position(|s| s.name_key == req.key) else {
            return NameResult::Unavailable;
        };
        let session = &mut guard.sessions[index];
        if matches!(session.state, AgentState::Exited { .. }) {
            return NameResult::Unavailable;
        }
        if session.custom_title.is_some() {
            return NameResult::Manual;
        }
        let name = req.name.trim();
        if session.agent_title.as_deref() == Some(name) {
            return NameResult::Applied;
        }
        let previous = session.agent_title.replace(name.to_owned());
        if !persist_inner(&mut guard) {
            guard.sessions[index].agent_title = previous.clone();
            guard.workspace.saved_sessions[index].agent_title = previous;
            return NameResult::SaveFailed;
        }
        drop(guard);
        self.push_snapshot();
        NameResult::Applied
    }

    fn on_hook_event(&self, entry: HookLogEntry) {
        if let Ok(mut guard) = self.inner.lock() {
            let active_num = guard.active_session_num;
            let mut title_changed = false;
            for sess in &mut guard.sessions {
                if sess.id == entry.session_id {
                    let before = sess.conversation_title().map(str::to_owned);
                    let is_focused = active_num == Some(sess.num);
                    // Codex notify works even before the user approves native hooks.
                    sess.has_hook_telemetry |= !matches!(
                        entry.event_name.as_str(),
                        "agent-turn-complete" | "turn-complete" | "turn_complete"
                    );
                    if let Some(id) = &entry.resume_id
                        && entry.driver == sess.kind
                        && sess.resume_id.as_ref() != Some(id)
                    {
                        sess.resume_id = Some(id.clone());
                        sess.context_used = None;
                        sess.context_limit = None;
                        title_changed = true;
                    }
                    if entry.driver == sess.kind {
                        if entry.context_limit.is_some() || sess.kind == AgentKind::Omp {
                            sess.context_limit = entry.context_limit;
                        }
                        // A resume snapshot is stale once the next turn starts.
                        if entry.context_used.is_some() || sess.kind == AgentKind::Omp
                            || matches!(entry.event_name.as_str(), "UserPromptSubmit" | "Stop")
                        {
                            sess.context_used = entry.context_used;
                        }
                    }
                    sess.apply_hook(&entry.transition, is_focused);
                    if sess.conversation_title() != before.as_deref() {
                        title_changed = true;
                    }
                    break;
                }
            }
            if title_changed {
                persist_inner(&mut guard);
            }
            if guard.hook_logs.len() >= MAX_HOOK_LOGS {
                guard.hook_logs.pop_front();
            }
            guard.hook_logs.push_back(entry);
        }
        self.push_snapshot();
    }

    fn push_snapshot(&self) {
        let json = self.inner.lock().ok().and_then(|guard| {
            let snap = build_snapshot(&guard);
            serde_json::to_string(&ServerEvent::Snapshot(snap)).ok()
        });
        if let Some(j) = json {
            self.broadcaster.broadcast_text(j);
        }
    }

    fn spawn_lifecycle_poller(&self) {
        let hub = self.clone();
        let _ = thread::Builder::new()
            .name("hub-lifecycle".into())
            .spawn(move || {
                let mut tick_count: u64 = 0;
                loop {
                    thread::sleep(Duration::from_millis(500));
                    tick_count = tick_count.wrapping_add(1);
                    let mut changed = false;
                    let mut has_active = false;
                    if let Ok(mut guard) = hub.inner.lock() {
                        let active_num = guard.active_session_num;
                        let mut title_changed = false;
                        let HubInner { sessions, hook_logs, .. } = &mut *guard;
                        for sess in sessions {
                            let before = sess.conversation_title().map(str::to_owned);
                            let is_focused = active_num == Some(sess.num);
                            let was_urgent = sess.state.is_urgent();
                            if sess.poll_lifecycle(is_focused) {
                                changed = true;
                                if sess.kind == AgentKind::Agy && !was_urgent
                                    && let AgentState::NeedsApproval { prompt } = &sess.state
                                {
                                    if hook_logs.len() >= MAX_HOOK_LOGS { hook_logs.pop_front(); }
                                    hook_logs.push_back(HookLogEntry {
                                        timestamp: crate::ipc::server::format_hms_now(),
                                        session_id: sess.id.clone(),
                                        resume_id: None,
                                        driver: sess.kind,
                                        context_limit: None,
                                        context_used: None,
                                        event_name: "PTY Approval".into(),
                                        summary: prompt.clone(),
                                        transition: HookTransition::ApprovalNeeded { prompt: prompt.clone() },
                                    });
                                }
                            }
                            if sess.conversation_title() != before.as_deref() {
                                title_changed = true;
                            }
                            if sess.state.is_active() || sess.state.is_urgent() {
                                has_active = true;
                            }
                        }
                        if title_changed {
                            persist_inner(&mut guard);
                        }
                    }
                    if changed || (has_active && tick_count.is_multiple_of(4)) {
                        hub.push_snapshot();
                    }
                }
            });
    }
}

fn visible_session(inner: &HubInner) -> Option<u32> {
    inner.pane_session_nums.iter().flatten().next().copied()
}

fn auto_populate_visible_slots(inner: &mut HubInner) {
    let count = grid_mode_slot_count(&inner.workspace.layout.grid_mode);
    inner.pane_session_nums[count..].fill(None);
    if let Some(active) = inner.active_session_num {
        focus_or_place_session(inner, active, None);
    }
    let slots = &mut inner.pane_session_nums[..count];
    for same_project in [true, false] {
        for session in inner.sessions.iter().rev() {
            let Some(empty) = slots.iter().position(Option::is_none) else {
                break;
            };
            if (session.project_index == inner.selected_project_index) == same_project
                && !slots.contains(&Some(session.num))
            {
                slots[empty] = Some(session.num);
            }
        }
    }
    if inner.active_session_num.is_none()
        && let Some(num) = visible_session(inner)
    {
        focus_or_place_session(inner, num, None);
    }
}

fn focus_or_place_session(inner: &mut HubInner, num: u32, target: Option<usize>) {
    let Some(session) = inner.sessions.iter_mut().find(|s| s.num == num) else {
        return;
    };
    let count = grid_mode_slot_count(&inner.workspace.layout.grid_mode);
    let slots = &mut inner.pane_session_nums[..count];
    let current = slots.iter().position(|&slot| slot == Some(num));
    let destination = target.filter(|&slot| slot < count)
        .or(current)
        .or_else(|| slots.iter().position(Option::is_none))
        .or_else(|| slots.iter().position(|&slot| slot == inner.active_session_num))
        .unwrap_or(0);
    if let Some(src) = current {
        slots.swap(src, destination);
    } else {
        slots[destination] = Some(num);
    }
    session.mark_focused();
    inner.active_session_num = Some(num);
    inner.selected_project_index = session.project_index;
}

fn persist_inner(inner: &mut HubInner) -> bool {
    inner.workspace.layout.sidebar_cursor = inner.selected_project_index;
    inner.workspace.layout.active_session = inner
        .active_session_num
        .and_then(|num| inner.sessions.iter().position(|s| s.num == num));
    let slot_count = grid_mode_slot_count(&inner.workspace.layout.grid_mode);
    // Pin the pane, not keyboard focus. A vacated pane must not retain the large area.
    let slots = &inner.pane_session_nums[..slot_count];
    let layout = &mut inner.workspace.layout;
    layout.main_slot = layout.main_slot.filter(|&i| {
        slot_count > 1 && slots.get(i).is_some_and(Option::is_some)
    });
    if layout.grid_mode == "main-stack" && layout.main_slot.is_none() {
        layout.main_slot = slots.iter().position(Option::is_some);
    }
    layout.pane_slots = slots
        .iter()
        .map(|opt| {
            opt.and_then(|num| inner.sessions.iter().position(|s| s.num == num))
                .map_or(0, |idx| idx + 1)
        })
        .collect();
    inner.workspace.saved_sessions = inner.sessions.iter().map(saved_entry).collect();
    let live_main = layout.main_slot;
    for pending in &inner.pending {
        inner.workspace.saved_sessions.push(pending.saved.clone());
        if let Some(i) = pending.slot
            && let Some(slot) = layout.pane_slots.get_mut(i)
            && *slot == 0
        {
            *slot = inner.workspace.saved_sessions.len();
            if pending.main && layout.main_slot.is_none() {
                layout.main_slot = Some(i);
            }
        }
    }
    let result = inner.workspace.save();
    inner.workspace.layout.main_slot = live_main;
    result.is_ok()
}

fn build_snapshot(inner: &HubInner) -> UiSnapshot {
    let projects = inner
        .workspace
        .projects
        .iter()
        .enumerate()
        .map(|(index, p)| UiProject {
            index,
            name: p.name.clone(),
            path: p.path.display().to_string(),
            collapsed: p.collapsed,
            git_branch: p.git_branch(),
            history: inner.pending.iter()
                .filter(|entry| crate::config::paths_equal(&p.path, &entry.saved.project_path))
                .map(|entry| {
                    let saved = &entry.saved;
                    let profile = activation_profile(saved);
                    HistoryRow {
                        id: entry.id,
                        title: saved.custom_title.as_ref().or(saved.agent_title.as_ref())
                            .or(saved.auto_title.as_ref()).cloned(),
                        label: profile.label.clone(),
                        picker: matches!(profile.args.as_slice(), [flag] if flag == "--resume" || flag == "resume"),
                        command: profile.command_preview(),
                    }
                }).collect(),
        })
        .collect();

    let custom_agents = inner
        .workspace
        .custom_agents
        .iter()
        .enumerate()
        .map(|(index, a)| UiCustomAgent {
            index,
            label: a.label.clone(),
            driver: a.driver.as_str().to_string(),
            command_preview: a.command_preview(),
        })
        .collect();

    let sessions = inner
        .sessions
        .iter()
        .map(|s| {
            let (state_kind, state_tool, state_detail, exit_code) = match &s.state {
                AgentState::Idle => ("idle", None, None, None),
                AgentState::Thinking => ("thinking", None, None, None),
                AgentState::RunningTool { tool, detail } => (
                    "running_tool",
                    Some(tool.clone()),
                    if detail.is_empty() {
                        None
                    } else {
                        Some(detail.clone())
                    },
                    None,
                ),
                AgentState::NeedsApproval { prompt } => (
                    "needs_approval",
                    None,
                    if prompt.is_empty() {
                        None
                    } else {
                        Some(prompt.clone())
                    },
                    None,
                ),
                AgentState::CompletedUnread { summary } => {
                    ("completed_unread", None, summary.clone(), None)
                }
                AgentState::Exited { code } => ("exited", None, None, *code),
            };
            UiSession {
                num: s.num,
                id: s.id.clone(),
                project_index: s.project_index,
                project_name: s.project_name.clone(),
                project_path: s.project_dir.display().to_string(),
                label: s.label().to_string(),
                conversation_title: s.conversation_title().map(str::to_string),
                has_custom_title: s.custom_title.is_some(),
                driver: s.kind.as_str().to_string(),
                command_preview: s.profile.command_preview(),
                hook_mode_desc: s.hook_mode_desc.clone(),
                has_hook_telemetry: s.has_hook_telemetry,
                state_kind,
                state_tool,
                state_detail,
                exit_code,
                is_urgent: s.state.is_urgent(),
                is_active: s.state.is_active(),
                is_unread: matches!(s.state, AgentState::CompletedUnread { .. }),
                is_exited: matches!(s.state, AgentState::Exited { .. }),
                elapsed_secs: s.elapsed_secs(),
                osc_title: s.osc_title.clone(),
            }
        })
        .collect();

    let hook_logs = inner
        .hook_logs
        .iter()
        .map(|e| {
            let matched = inner.sessions.iter().find(|s| s.id == e.session_id);
            let level = match &e.transition {
                HookTransition::ApprovalNeeded { .. } => "warn",
                HookTransition::ToolStarted { .. } => "active",
                HookTransition::ToolFinished { ok: true, .. }
                | HookTransition::TurnCompleted { .. } => "ok",
                HookTransition::ToolFinished { ok: false, .. } => "error",
                HookTransition::Thinking { .. } => "thinking",
                HookTransition::Idle | HookTransition::Info { .. } => "info",
            };
            UiHookLog {
                timestamp: e.timestamp.clone(),
                session_id: e.session_id.clone(),
                session_num: matched.map(|s| s.num),
                label: matched
                    .map(|s| s.label().to_string())
                    .unwrap_or_else(|| e.driver.as_str().to_string()),
                driver: e.driver.as_str().to_string(),
                event_name: e.event_name.clone(),
                level,
                summary: e.summary.clone(),
            }
        })
        .collect();

    let slot_count = grid_mode_slot_count(&inner.workspace.layout.grid_mode);
    let pane_slots = if slot_count == 1 {
        vec![inner.active_session_num]
    } else {
        inner.pane_session_nums[..slot_count].to_vec()
    };

    UiSnapshot {
        ipc_addr: inner.ipc_addr.to_string(),
        sidebar_width: inner.workspace.layout.sidebar_width,
        show_hook_drawer: inner.workspace.layout.show_hook_drawer,
        hook_drawer_height: inner.workspace.layout.hook_drawer_height,
        language: inner.workspace.layout.language.clone(),
        theme: inner.workspace.layout.theme,
        font_family: inner.workspace.layout.font_family.clone(),
        font_size: inner.workspace.layout.font_size,
        text_density: inner.workspace.layout.text_density,
        is_maximized: inner.is_maximized,
        is_fullscreen: inner.is_fullscreen,
        native_window: inner.desktop_tx.is_some(),
        grid_mode: inner.workspace.layout.grid_mode.clone(),
        pane_sizes: inner.workspace.layout.pane_sizes.clone(),
        main_slot: inner.workspace.layout.main_slot,
        pane_slots,
        active_session_num: inner.active_session_num,
        selected_project_index: inner.selected_project_index,
        projects,
        custom_agents,
        sessions,
        hook_logs,
    }
}
