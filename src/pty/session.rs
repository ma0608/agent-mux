use super::agy::ApprovalScreen;
use super::prompt::{prompt_title, PromptDraft};
use crate::drivers::{self, truncate_chars, DriverContext, SpawnSpec};
use crate::ipc::protocol::{AgentKind, AgentLaunchProfile, AgentState, HookTransition};
use anyhow::{Context, Result};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_HISTORY_BYTES: usize = 256 * 1024;

pub type PtyOutputCallback = Arc<dyn Fn(u32, &[u8]) + Send + Sync + 'static>;

pub struct PtySession {
    pub num: u32,
    pub id: String,
    pub project_index: usize,
    pub project_name: String,
    pub project_dir: PathBuf,
    pub profile: AgentLaunchProfile,
    pub kind: AgentKind,
    pub hook_mode_desc: String,
    pub state: AgentState,
    pub state_since: Instant,
    pub(crate) activity: crate::metrics::Activity,
    pub has_hook_telemetry: bool,
    pub osc_title: String,
    pub auto_title: Option<String>,
    pub agent_title: Option<String>,
    pub resume_id: Option<String>,
    pub context_limit: Option<u64>,
    pub context_used: Option<u64>,
    pub(crate) name_key: String,
    pub custom_title: Option<String>,

    prompt: PromptDraft,
    agy_screen: Option<Arc<Mutex<ApprovalScreen>>>,
    agy_prompt_visible: bool,
    hook_turn_active: bool,
    has_task_title: bool,
    omp_session_prefix: Option<String>,
    omp_session_file: Option<PathBuf>,
    omp_title_revision: Option<(SystemTime, u64)>,
    last_title_probe: Option<Instant>,
    output_history: Arc<Mutex<VecDeque<u8>>>,
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Box<dyn Child + Send + Sync>,
    last_output_ms: Arc<AtomicU64>,
    last_user_submit: Option<Instant>,
    size: (u16, u16),
    _overlay: Option<tempfile::TempDir>,
}

impl PtySession {
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        num: u32,
        profile: AgentLaunchProfile,
        project_index: usize,
        project_name: String,
        ctx: &DriverContext,
        cols: u16,
        rows: u16,
        on_output: PtyOutputCallback,
    ) -> Result<Self> {
        // Match xterm's FitAddon limits even for small stacked panes.
        let cols = cols.max(2);
        let rows = rows.max(1);
        let kind = profile.driver;
        let spec: SpawnSpec = drivers::build_spawn_spec(&profile, ctx)?;

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("Failed to allocate ConPTY / PTY")?;

        let resolved_program = resolve_program_on_path(&spec.program);
        let mut cmd = CommandBuilder::new(&resolved_program);
        cmd.args(&spec.args);
        cmd.cwd(&ctx.project_dir);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("PYTHONUTF8", "1");
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("LANG", "en_US.UTF-8");
        for (k, v) in &spec.envs {
            cmd.env(k, v);
        }

        let child = match pair.slave.spawn_command(cmd) {
            Ok(child) => child,
            Err(err) => {
                return Err(err).with_context(|| {
                    format!(
                        "Failed to launch `{}` (resolved `{}`) in {}",
                        spec.program,
                        resolved_program,
                        ctx.project_dir.display()
                    )
                });
            }
        };
        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .context("Failed to clone PTY reader")?;
        let writer = pair
            .master
            .take_writer()
            .context("Failed to acquire PTY writer")?;
        let writer = Arc::new(Mutex::new(writer));

        let output_history = Arc::new(Mutex::new(VecDeque::with_capacity(32 * 1024)));
        let last_output_ms = Arc::new(AtomicU64::new(now_epoch_ms()));

        let agy_screen = (kind == AgentKind::Agy)
            .then(|| Arc::new(Mutex::new(ApprovalScreen::new(rows, cols))));
        let on_output: PtyOutputCallback = if let Some(screen) = agy_screen.clone() {
            Arc::new(move |num, bytes| {
                if let Ok(mut screen) = screen.lock() {
                    screen.process(bytes);
                }
                on_output(num, bytes);
            })
        } else {
            on_output
        };

        spawn_pty_reader_thread(
            num,
            ctx.session_id.clone(),
            reader,
            Arc::clone(&output_history),
            Arc::clone(&last_output_ms),
            on_output,
        )?;

        Ok(Self {
            num,
            id: ctx.session_id.clone(),
            project_index,
            project_name,
            project_dir: ctx.project_dir.clone(),
            profile,
            kind,
            hook_mode_desc: spec.hook_mode_desc,
            state: AgentState::Idle,
            state_since: Instant::now(),
            activity: Default::default(),
            has_hook_telemetry: false,
            osc_title: String::new(),
            auto_title: None,
            agent_title: None,
            resume_id: None,
            context_limit: None,
            context_used: None,
            name_key: ctx.name_key.clone(),
            custom_title: None,
            prompt: PromptDraft::default(),
            agy_screen,
            agy_prompt_visible: false,
            hook_turn_active: false,
            has_task_title: false,
            omp_session_prefix: None,
            omp_session_file: None,
            omp_title_revision: None,
            last_title_probe: None,
            output_history,
            master: pair.master,
            writer,
            child,
            last_output_ms,
            last_user_submit: None,
            size: (cols, rows),
            _overlay: spec.overlay,
        })
    }

    pub(crate) fn live_pid(&self) -> Option<u32> {
        if matches!(self.state, AgentState::Exited { .. }) {
            return None;
        }
        self.child.process_id()
    }

    pub fn label(&self) -> &str {
        &self.profile.label
    }

    pub fn conversation_title(&self) -> Option<&str> {
        self.custom_title
            .as_deref()
            .filter(|s| !s.is_empty())
            .or(self.agent_title.as_deref())
            .or_else(|| self.auto_title.as_deref().filter(|s| !s.is_empty()))
    }

    pub fn set_custom_title(&mut self, title: Option<String>) -> bool {
        let cleaned = title
            .map(|t| truncate_chars(t.trim(), 42))
            .filter(|t| !t.is_empty());
        if self.custom_title != cleaned {
            self.custom_title = cleaned;
            true
        } else {
            false
        }
    }

    pub fn snapshot_history(&self) -> Vec<u8> {
        let Ok(guard) = self.output_history.lock() else {
            return Vec::new();
        };
        let (a, b) = guard.as_slices();
        let mut out = Vec::with_capacity(a.len() + b.len());
        out.extend_from_slice(a);
        out.extend_from_slice(b);
        out
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<bool> {
        if bytes.is_empty() {
            return Ok(false);
        }
        let answered = self.agy_screen.as_ref().is_some_and(|screen| {
            screen.lock().is_ok_and(|mut screen| screen.answer(bytes))
        });
        if answered {
            self.agy_prompt_visible = false;
        }
        let mut state_changed = !answered && self.capture_prompt_title_from_input(bytes);
        if answered || bytes.contains(&b'\r') || bytes.contains(&b'\n') {
            self.last_user_submit = Some(Instant::now());
            if matches!(self.state, AgentState::NeedsApproval { .. })
                && self.set_state(AgentState::Thinking)
            {
                state_changed = true;
            }
        }
        if let Ok(mut w) = self.writer.lock() {
            w.write_all(bytes)?;
            w.flush()?;
        }
        Ok(state_changed)
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(2);
        let rows = rows.max(1);
        if self.size == (cols, rows) {
            return;
        }
        if self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        }).is_ok() {
            self.size = (cols, rows);
            if let Some(screen) = &self.agy_screen
                && let Ok(mut screen) = screen.lock()
            {
                screen.resize(rows, cols);
            }
        }
    }

    pub fn mark_focused(&mut self) -> bool {
        if matches!(self.state, AgentState::CompletedUnread { .. }) {
            return self.set_state(AgentState::Idle);
        }
        false
    }

    pub fn on_osc_title(&mut self, title: String) -> bool {
        if self.osc_title == title {
            return false;
        }
        self.osc_title = title.clone();
        if !self.has_task_title
            && let Some(conv) =
                drivers::extract_conversation_title_from_osc(self.kind, &self.project_name, &title)
        {
            self.auto_title = Some(conv);
        }
        if !self.has_hook_telemetry
            && !matches!(
                self.state,
                AgentState::NeedsApproval { .. }
                    | AgentState::RunningTool { .. }
                    | AgentState::Exited { .. }
            )
            && let Some(trans) = drivers::interpret_osc_title(self.kind, &title)
        {
            match trans {
                HookTransition::ApprovalNeeded { prompt } => {
                    let _ = self.set_state(AgentState::NeedsApproval { prompt });
                }
                HookTransition::Thinking { .. } => {
                    let _ = self.set_state(AgentState::Thinking);
                }
                _ => {}
            }
        }
        true
    }

    pub fn apply_hook(&mut self, transition: &HookTransition, is_focused: bool) -> bool {
        if matches!(self.state, AgentState::Exited { .. }) {
            return false;
        }
        // A startup callback or a legacy notify alone cannot track a whole turn.
        match transition {
            HookTransition::Idle | HookTransition::TurnCompleted { .. } => {
                self.hook_turn_active = false;
                self.last_user_submit = None;
            }
            HookTransition::Info { .. } => return false,
            _ => self.hook_turn_active = true,
        }
        if let Some(screen) = &self.agy_screen
            && let Ok(mut screen) = screen.lock()
        {
            screen.dismiss();
            self.agy_prompt_visible = false;
        }
        match transition {
            HookTransition::Thinking { detail } => {
                let changed = self.accept_prompt(detail.as_deref());
                self.set_state(AgentState::Thinking) || changed
            }
            HookTransition::ToolStarted { tool, detail } => {
                self.set_state(AgentState::RunningTool {
                    tool: tool.clone(),
                    detail: detail.clone(),
                })
            }
            HookTransition::ToolFinished { ok, .. } => {
                self.activity.tools += 1;
                self.activity.failures += u64::from(!ok);
                self.set_state(AgentState::Thinking)
            }
            HookTransition::ApprovalNeeded { prompt } => {
                self.set_state(AgentState::NeedsApproval {
                    prompt: prompt.clone(),
                })
            }
            HookTransition::TurnCompleted { summary } => {
                self.activity.turns += 1;
                let changed = self.accept_prompt(summary.as_deref());
                let st_changed = if is_focused {
                    self.set_state(AgentState::Idle)
                } else {
                    self.set_state(AgentState::CompletedUnread {
                        summary: summary.clone(),
                    })
                };
                st_changed || changed
            }
            HookTransition::Idle => self.set_state(AgentState::Idle),
            HookTransition::Info { .. } => false,
        }
    }

    pub fn poll_lifecycle(&mut self, is_focused: bool) -> bool {
        if !matches!(self.state, AgentState::Exited { .. }) {
            if let Ok(Some(status)) = self.child.try_wait() {
                let code = Some(status.exit_code() as i32);
                return self.set_state(AgentState::Exited { code });
            }
        } else {
            return false;
        }

        if let Some(screen) = &self.agy_screen {
            let prompt = screen.lock().ok().and_then(|mut screen| screen.prompt());
            if let Some(prompt) = prompt {
                self.agy_prompt_visible = true;
                if matches!(&self.state, AgentState::NeedsApproval { prompt: current } if current == prompt) {
                    return false;
                }
                return self.set_state(AgentState::NeedsApproval { prompt: prompt.to_owned() });
            }
            if self.agy_prompt_visible {
                self.agy_prompt_visible = false;
                return self.set_state(AgentState::Thinking);
            }
        }

        let title_synced = self.poll_external_session_title();

        let now_ms = now_epoch_ms();
        let last_out = self.last_output_ms.load(Ordering::Acquire);
        let quiet_ms = now_ms.saturating_sub(last_out);

        if !self.hook_turn_active {
            let recently_submitted = self
                .last_user_submit
                .is_some_and(|t| t.elapsed() < Duration::from_secs(120));
            if quiet_ms < 900 && recently_submitted && matches!(self.state, AgentState::Idle) {
                return self.set_state(AgentState::Thinking) || title_synced;
            } else if quiet_ms > 1800 && matches!(self.state, AgentState::Thinking) {
                let is_plain_shell =
                    self.kind == AgentKind::Shell && self.profile.program.is_none();
                self.last_user_submit = None;
                let st = if is_focused || is_plain_shell {
                    self.set_state(AgentState::Idle)
                } else {
                    self.set_state(AgentState::CompletedUnread { summary: None })
                };
                return st || title_synced;
            }
        }
        title_synced
    }

    pub fn elapsed_secs(&self) -> u64 {
        self.state_since.elapsed().as_secs()
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.try_wait();
    }

    fn accept_prompt(&mut self, text: Option<&str>) -> bool {
        if self.has_task_title || self.agent_title.is_some() {
            return false;
        }
        if let Some(title) = text.and_then(prompt_title) {
            self.auto_title = Some(title);
            self.has_task_title = true;
            return true;
        }
        false
    }

    pub fn capture_prompt_title_from_input(&mut self, bytes: &[u8]) -> bool {
        if self.kind == AgentKind::Shell || self.has_task_title || self.agent_title.is_some() {
            return false;
        }
        if let Ok(text) = std::str::from_utf8(bytes)
            && let Some(title) = self.prompt.feed(text)
        {
            self.auto_title = Some(title);
            self.has_task_title = true;
            self.last_user_submit = Some(Instant::now());
            return true;
        }
        false
    }

    /// For `omp` sessions, detects the printed 13-char UUIDv7 prefix (`01xxxxxx-xxxx`) from PTY output
    /// and syncs `omp`'s official session title (Line 1 `{"type":"title","title":"..."}` or initial user turn)
    /// from `~/.omp/agent/sessions`.
    fn poll_external_session_title(&mut self) -> bool {
        if self.kind != AgentKind::Omp || self.agent_title.is_some() {
            return false;
        }
        if self
            .last_title_probe
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1800))
        {
            return false;
        }
        self.last_title_probe = Some(Instant::now());

        if self.omp_session_prefix.is_none() {
            let tail = self.snapshot_recent_bytes(24 * 1024);
            self.omp_session_prefix = find_omp_uuid_prefix(&tail);
        }

        let Some(prefix) = self.omp_session_prefix.as_deref() else {
            return false;
        };

        if self.omp_session_file.is_none() {
            self.omp_session_file = locate_omp_session_jsonl(prefix);
        }

        let Some(path) = self.omp_session_file.as_deref() else {
            return false;
        };

        let revision = fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if revision.is_some() && self.omp_title_revision == revision {
            return false;
        }
        self.omp_title_revision = revision;
        if let Some(title) = read_omp_jsonl_title(path, !self.has_task_title) {
            self.has_task_title = true;
            if self.auto_title.as_ref() != Some(&title) {
                self.auto_title = Some(title);
                return true;
            }
        }
        false
    }

    fn snapshot_recent_bytes(&self, max_bytes: usize) -> Vec<u8> {
        let Ok(guard) = self.output_history.lock() else {
            return Vec::new();
        };
        let skip = guard.len().saturating_sub(max_bytes);
        guard.iter().skip(skip).copied().collect()
    }

    fn set_state(&mut self, next: AgentState) -> bool {
        if self.state != next {
            self.state = next;
            self.state_since = Instant::now();
            true
        } else {
            false
        }
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn spawn_pty_reader_thread(
    session_num: u32,
    session_id: String,
    mut reader: Box<dyn Read + Send>,
    output_history: Arc<Mutex<VecDeque<u8>>>,
    last_output_ms: Arc<AtomicU64>,
    on_output: PtyOutputCallback,
) -> Result<()> {
    thread::Builder::new()
        .name(format!("pty-read-{session_id}"))
        .spawn(move || {
            let mut buf = [0u8; 16384];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let chunk = &buf[..n];
                        last_output_ms.store(now_epoch_ms(), Ordering::Release);
                        if let Ok(mut hist) = output_history.lock() {
                            if hist.len() + chunk.len() > MAX_HISTORY_BYTES {
                                let overflow =
                                    (hist.len() + chunk.len()).saturating_sub(MAX_HISTORY_BYTES);
                                let drop_n = overflow.min(hist.len());
                                hist.drain(..drop_n);
                            }
                            hist.extend(chunk.iter().copied());
                        }
                        on_output(session_num, chunk);
                    }
                }
            }
        })
        .context("Failed to spawn PTY reader thread")?;
    Ok(())
}

fn find_omp_uuid_prefix(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 13 {
        return None;
    }
    // Scan backwards so the newest printed status bar UUIDv7 prefix (`01xxxxxx-xxxx`) wins
    for i in (0..=bytes.len() - 13).rev() {
        let win = &bytes[i..i + 13];
        if win[0] == b'0'
            && win[1] == b'1'
            && win[8] == b'-'
            && win[2..8].iter().all(|b| b.is_ascii_hexdigit())
            && win[9..13].iter().all(|b| b.is_ascii_hexdigit())
        {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
            let next_ok = i + 13 == bytes.len()
                || (!bytes[i + 13].is_ascii_hexdigit() && bytes[i + 13] != b'-');
            if prev_ok && next_ok
                && let Ok(s) = std::str::from_utf8(win)
            {
                return Some(s.to_ascii_lowercase());
            }
        }
    }
    None
}

fn locate_omp_session_jsonl(prefix: &str) -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    let sessions_root = home.join(".omp").join("agent").join("sessions");
    let needle = format!("_{prefix}");
    let entries = fs::read_dir(sessions_root).ok()?;
    for dir_entry in entries.flatten() {
        let sub = dir_entry.path();
        if !sub.is_dir() {
            continue;
        }
        let Ok(files) = fs::read_dir(&sub) else {
            continue;
        };
        for f in files.flatten() {
            let fname = f.file_name();
            let Some(name_str) = fname.to_str() else {
                continue;
            };
            if name_str.ends_with(".jsonl") && name_str.to_ascii_lowercase().contains(&needle) {
                return Some(f.path());
            }
        }
    }
    None
}

fn read_omp_jsonl_title(path: &Path, fallback_first_user_msg: bool) -> Option<String> {
    // Current omp builds may write more than 50 KiB of metadata before the
    // first prompt. Stream records instead of cutting a JSON line at 32 KiB.
    let file = fs::File::open(path).ok()?;
    let mut reader = BufReader::new(file.take(4 * 1024 * 1024));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    if let Ok(header) = serde_json::from_str::<serde_json::Value>(&line)
        && header["type"] == "title"
        && let Some(title) = header["title"].as_str().map(str::trim).filter(|s| !s.is_empty())
    {
        return Some(truncate_chars(title, 42));
    }
    if !fallback_first_user_msg {
        return None;
    }
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if !line.contains("\"user\"") {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let msg = val.get("message").unwrap_or(&val);
        if msg["role"] != "user" {
            continue;
        }
        let content = &msg["content"];
        if let Some(s) = content.as_str() {
            if let Some(title) = prompt_title(strip_leading_xml_reminders(s)) {
                return Some(title);
            }
        } else if let Some(parts) = content.as_array() {
            for part in parts {
                if let Some(text) = part["text"].as_str()
                    && let Some(title) = prompt_title(strip_leading_xml_reminders(text))
                {
                    return Some(title);
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn omp_resume_title_after_large_metadata_prefers_native_title() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    writeln!(file, r#"{{"type":"title","title":""}}"#).unwrap();
    writeln!(file, r#"{{"type":"custom","data":"{}"}}"#, "a".repeat(55000)).unwrap();
    writeln!(file, r#"{{"message":{{"role":"user","content":[{{"text":"帮我修复终端切换"}}]}}}}"#).unwrap();
    assert_eq!(read_omp_jsonl_title(file.path(), true).as_deref(), Some("修复终端切换"));
    assert_eq!(read_omp_jsonl_title(file.path(), false), None);
    fs::write(file.path(), r#"{"type":"title","title":"切换后恢复终端"}"#).unwrap();
    assert_eq!(read_omp_jsonl_title(file.path(), false).as_deref(), Some("切换后恢复终端"));
}

fn strip_leading_xml_reminders(mut s: &str) -> &str {
    s = s.trim();
    while s.starts_with("<system-reminder>") {
        if let Some(end) = s.find("</system-reminder>") {
            s = s[end + "</system-reminder>".len()..].trim();
        } else {
            break;
        }
    }
    s
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn resolve_program_on_path(program: &str) -> String {
    let p = Path::new(program);
    if p.is_absolute() || program.contains('/') || program.contains('\\') {
        return program.to_string();
    }

    let Some(path_os) = std::env::var_os("PATH") else {
        return program.to_string();
    };

    if cfg!(windows) {
        let has_ext = p.extension().is_some();
        let exts: Vec<String> = if has_ext {
            vec![String::new()]
        } else {
            std::env::var("PATHEXT")
                .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
                .split(';')
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .collect()
        };

        for dir in std::env::split_paths(&path_os) {
            if has_ext {
                let candidate = dir.join(program);
                if candidate.is_file() {
                    return candidate.to_string_lossy().into_owned();
                }
            } else {
                for ext in &exts {
                    let candidate = dir.join(format!("{program}{ext}"));
                    if candidate.is_file() {
                        return candidate.to_string_lossy().into_owned();
                    }
                }
            }
        }
        // A running desktop process may predate the CLI installer's PATH update.
        if program.eq_ignore_ascii_case("agy") || program.eq_ignore_ascii_case("agy.exe") {
            for (base, relative) in [
                ("USERPROFILE", ".gemini/bin/agy.exe"),
                ("LOCALAPPDATA", "agy/bin/agy.exe"),
            ] {
                let Some(dir) = std::env::var_os(base) else { continue };
                let agy = Path::new(&dir).join(relative);
                if agy.is_file() {
                    return agy.to_string_lossy().into_owned();
                }
            }
        }
    } else {
        for dir in std::env::split_paths(&path_os) {
            let candidate = dir.join(program);
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }

    program.to_string()
}
