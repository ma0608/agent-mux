mod agy;
mod context;
pub(crate) mod history;
use crate::ipc::protocol::AgentKind;
#[cfg(test)]
pub(crate) use context::ContextParts;
pub(crate) use context::ContextPoint;
use context::{MAX_POINTS, Timeline, native_limit};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const REDISCOVER_INTERVAL: Duration = Duration::from_secs(3);
const MAX_ROOT_DIRS: usize = 512;
const MAX_FILES_PER_DIR: usize = 2048;

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct Usage {
    pub model: String,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub cost: Option<f64>,
    pub requests: Option<u64>,
}

impl Usage {
    fn accumulate(&mut self, usage: Usage) {
        self.input += usage.input;
        self.output += usage.output;
        self.cache_read += usage.cache_read;
        self.cache_write += usage.cache_write;
        self.requests = self.requests.zip(usage.requests).map(|(a, b)| a + b);
        if let Some(cost) = usage.cost {
            *self.cost.get_or_insert(0.0) += cost;
        }
    }
}

#[derive(PartialEq, Eq, Serialize, serde::Deserialize)]
struct Source {
    path: PathBuf,
    len: u64,
    modified: SystemTime,
    wal: Option<(u64, SystemTime)>,
}

impl Source {
    fn new(path: PathBuf, meta: fs::Metadata, driver: AgentKind) -> std::io::Result<Self> {
        let wal = if driver == AgentKind::Agy {
            match fs::metadata(path.with_extension("db-wal")) {
                Ok(m) => Some((m.len(), m.modified()?)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        Ok(Self {
            path,
            len: meta.len(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            wal,
        })
    }
}

#[derive(Default)]
pub(crate) struct UsageReader {
    state: Option<SessionState>,
    agy: Option<Box<agy::Snapshot>>,
}

struct SessionState {
    driver: AgentKind,
    project: PathBuf,
    id: String,
    file: Option<PathBuf>,
    offset: u64,
    last_lookup: Option<Instant>,
    acc: Accumulator,
    timeline: Timeline,
    models: Vec<Usage>,
}

struct Accumulator {
    driver: AgentKind,
    conversation: history::Conversation,
}

#[derive(Default)]
struct OmpAcc {
    model: Option<String>,
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    cost_sum: f64,
    has_cost: bool,
    requests: u64,
    has_record: bool,
}

#[derive(Default)]
struct ClaudeAcc {
    model: Option<String>,
    messages: HashMap<String, ClaudeMsg>,
    anon_input: u64,
    anon_output: u64,
    anon_cache_read: u64,
    anon_cache_write: u64,
    anon_requests: u64,
    anon_cost: f64,
    has_anon_cost: bool,
}

#[derive(Clone, Copy, Default)]
struct ClaudeMsg {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
    cost: Option<f64>,
    done: bool,
    seq: u64,
}

#[derive(Default)]
struct CodexAcc {
    model: Option<String>,
    total: Option<CodexTotals>,
    prev_snapshot: Option<(u64, u64, u64, u64)>,
    requests: u64,
    requests_complete: bool,
}

#[derive(Clone, Copy)]
struct CodexTotals {
    input: u64,
    output: u64,
    cache_read: u64,
    cache_write: u64,
}

impl Accumulator {
    fn new(driver: AgentKind) -> Option<Self> {
        matches!(
            driver,
            AgentKind::Omp | AgentKind::Claude | AgentKind::Codex
        )
        .then(|| Self {
            driver,
            conversation: history::Conversation::default(),
        })
    }

    fn ingest_line(&mut self, line: &str, timeline: &mut Timeline) {
        // Avoid decoding unrelated blobs, progress events, or mirrored Codex events.
        let relevant: &[&str] = match self.driver {
            AgentKind::Omp => &[
                "\"message\"",
                "\"model_change\"",
                "\"custom_message\"",
                "\"compaction\"",
                "\"branch_summary\"",
            ],
            AgentKind::Claude => &["\"assistant\"", "\"user\"", "\"system\"", "\"cost-state\""],
            AgentKind::Codex => &[
                "\"token_count\"",
                "\"turn_context\"",
                "\"response_item\"",
                "\"compacted\"",
                "\"context_compacted\"",
            ],
            _ => return,
        };
        if !relevant.iter().any(|s| line.contains(*s)) {
            return;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            return;
        };
        self.conversation.ingest_live(self.driver, &row, timeline);
    }

    fn snapshot(&self, models: &[Usage]) -> Option<Usage> {
        self.conversation.snapshot(self.driver, models)
    }
}

impl UsageReader {
    pub(crate) fn models(&self) -> Vec<Usage> {
        if let Some(state) = &self.state {
            state.models.clone()
        } else if let Some(snapshot) = &self.agy {
            snapshot.models.values().cloned().collect()
        } else {
            Vec::new()
        }
    }
    pub(crate) fn context(
        &self,
    ) -> impl DoubleEndedIterator<Item = &ContextPoint> + ExactSizeIterator {
        self.state
            .as_ref()
            .map(|s| s.timeline.points.iter())
            .or_else(|| self.agy.as_ref().map(|s| s.points.iter()))
            .unwrap_or_default()
    }

    pub(crate) fn read(&mut self, driver: AgentKind, project: &Path, id: &str) -> Option<Usage> {
        self.read_with_roots(driver, project, id, &DriverRoots::from_env())
    }

    fn read_with_roots(
        &mut self,
        driver: AgentKind,
        project: &Path,
        id: &str,
        roots: &DriverRoots,
    ) -> Option<Usage> {
        let id = id.trim();
        if !is_valid_uuid(id) || driver == AgentKind::Shell {
            *self = Self::default();
            return None;
        }
        if driver == AgentKind::Agy {
            self.state = None;
            let Some(root) = &roots.agy else {
                self.agy = None;
                return None;
            };
            let path = root.join(format!("conversations/{id}.db"));
            return agy::live(&mut self.agy, path);
        }
        self.agy = None;

        let reset = self
            .state
            .as_ref()
            .is_none_or(|s| s.driver != driver || s.id != id || s.project != project);
        if reset {
            self.state = Some(SessionState {
                driver,
                project: project.to_path_buf(),
                id: id.to_owned(),
                file: None,
                offset: 0,
                last_lookup: None,
                acc: Accumulator::new(driver)?,
                timeline: Timeline::default(),
                models: Vec::new(),
            });
        }

        let state = self.state.as_mut()?;
        state.refresh_with_roots(roots);
        state.acc.snapshot(&state.models)
    }
}

impl SessionState {
    fn rewind(&mut self) {
        self.offset = 0;
        self.acc.conversation = history::Conversation::default();
        self.models.clear();
        self.timeline = Timeline::default();
    }

    fn refresh_with_roots(&mut self, roots: &DriverRoots) {
        let now = Instant::now();
        let due_lookup = self
            .last_lookup
            .is_none_or(|t| now.saturating_duration_since(t) >= REDISCOVER_INTERVAL);

        if self.file.is_none() {
            if !due_lookup {
                return;
            }
            self.last_lookup = Some(now);
            self.file = discover_transcript(self.driver, &self.project, &self.id, roots);
        } else if self.driver == AgentKind::Codex && due_lookup {
            // Codex creates a new rollout file `<orig_uuid>_<resume_uuid>.jsonl` on resume
            // whose cumulative `total_token_usage` continues from prior turns.
            self.last_lookup = Some(now);
            if let Some(latest) = discover_transcript(self.driver, &self.project, &self.id, roots)
                && self.file.as_ref() != Some(&latest)
            {
                self.file = Some(latest);
                self.rewind();
            }
        }

        let Some(path) = self.file.as_ref() else {
            return;
        };

        let Ok(file) = File::open(path) else {
            self.file = None;
            self.last_lookup = None;
            self.rewind();
            return;
        };

        if let Ok(meta) = file.metadata() {
            if meta.len() == self.offset {
                return;
            }
            if meta.len() < self.offset {
                self.rewind();
            }
        }

        let mut reader = BufReader::new(file);
        if reader.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }

        let previous_offset = self.offset;
        let mut buf = Vec::with_capacity(4096);
        loop {
            buf.clear();
            let Ok(n) = reader.read_until(b'\n', &mut buf) else {
                break;
            };
            if n == 0 {
                break;
            }
            // Wait until the trailing newline arrives so mid-flush lines are never split.
            if buf.last() != Some(&b'\n') {
                break;
            }
            self.offset += n as u64;
            if let Ok(line) = std::str::from_utf8(&buf) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    self.acc.ingest_line(trimmed, &mut self.timeline);
                }
            }
        }
        if self.offset != previous_offset {
            self.models = self.acc.conversation.models();
        }
    }
}

struct DriverRoots {
    omp: Option<PathBuf>,
    omp_temp: PathBuf,
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
    agy: Option<PathBuf>,
}

impl DriverRoots {
    fn from_env() -> Self {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        let omp = std::env::var_os("PI_CODING_AGENT_DIR")
            .or_else(|| std::env::var_os("OMP_AGENT_DIR"))
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".omp").join("agent")));
        let claude = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".claude")));
        let codex = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".codex")));
        Self {
            omp,
            omp_temp: std::env::temp_dir(),
            claude,
            codex,
            agy: home.map(|h| h.join(".gemini/antigravity-cli")),
        }
    }
}

fn is_valid_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn discover_transcript(
    driver: AgentKind,
    project: &Path,
    id: &str,
    roots: &DriverRoots,
) -> Option<PathBuf> {
    match driver {
        AgentKind::Omp => discover_omp(roots.omp.as_deref()?, &roots.omp_temp, project, id),
        AgentKind::Claude => discover_claude(roots.claude.as_deref()?, project, id),
        AgentKind::Codex => discover_codex(roots.codex.as_deref()?, id),
        AgentKind::Agy | AgentKind::Shell => None,
    }
}

fn omp_folder_name(project: &Path, temp_dir: &Path) -> String {
    let key = |p: &Path| p.to_string_lossy().replace([':', '/', '\\'], "-");
    match project.strip_prefix(temp_dir) {
        Ok(rel) if rel.as_os_str().is_empty() => "-tmp".to_string(),
        Ok(rel) => format!("-tmp-{}", key(rel)),
        Err(_) => format!("--{}--", key(project)),
    }
}

fn discover_omp(root: &Path, temp_dir: &Path, project: &Path, id: &str) -> Option<PathBuf> {
    let sessions_dir = root.join("sessions");
    let expected = sessions_dir.join(omp_folder_name(project, temp_dir));
    if let Some(found) = find_omp_in_dir(&expected, id) {
        return Some(found);
    }
    let norm = crate::config::dunce_normalize(project);
    if norm != project {
        let alt = sessions_dir.join(omp_folder_name(&norm, temp_dir));
        if alt != expected
            && let Some(found) = find_omp_in_dir(&alt, id)
        {
            return Some(found);
        }
    }
    // Bounded fallback across session directories when cwd normalization differed.
    let entries = fs::read_dir(&sessions_dir).ok()?;
    for entry in entries.flatten().take(MAX_ROOT_DIRS) {
        let path = entry.path();
        if path != expected
            && path.is_dir()
            && let Some(found) = find_omp_in_dir(&path, id)
        {
            return Some(found);
        }
    }
    None
}

fn find_omp_in_dir(dir: &Path, id: &str) -> Option<PathBuf> {
    let exact_suffix = format!("_{}.jsonl", id.to_ascii_lowercase());
    let exact_name = format!("{}.jsonl", id.to_ascii_lowercase());
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(dir).ok()?.flatten().take(MAX_FILES_PER_DIR) {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        // Ignore hidden atomic write tempfiles (e.g. `.2026-...jsonl.<hex>.tmp`).
        if s.starts_with('.') || !s.ends_with(".jsonl") {
            continue;
        }
        let lower = s.to_ascii_lowercase();
        if lower == exact_name || lower.ends_with(&exact_suffix) {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(prev, _)| mtime >= *prev) {
                best = Some((mtime, entry.path()));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn claude_folder_name(project: &Path) -> String {
    project
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn discover_claude(root: &Path, project: &Path, id: &str) -> Option<PathBuf> {
    let projects_dir = root.join("projects");
    let filename = format!("{id}.jsonl");

    let expected = projects_dir
        .join(claude_folder_name(project))
        .join(&filename);
    if expected.is_file() {
        return Some(expected);
    }

    let norm = crate::config::dunce_normalize(project);
    if norm != project {
        let alt = projects_dir.join(claude_folder_name(&norm)).join(&filename);
        if alt.is_file() {
            return Some(alt);
        }
    }

    // Bounded direct probe `<projects>/<dir>/<id>.jsonl` without enumerating file lists.
    for entry in fs::read_dir(&projects_dir)
        .ok()?
        .flatten()
        .take(MAX_ROOT_DIRS)
    {
        let candidate = entry.path().join(&filename);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn discover_codex(root: &Path, id: &str) -> Option<PathBuf> {
    let sessions_dir = root.join("sessions");
    let years = sorted_subdirs_desc(&sessions_dir, 8)?;
    let mut scanned_files = 0usize;
    let mut best: Option<(SystemTime, String, PathBuf)> = None;

    'walk: for year in years {
        let Some(months) = sorted_subdirs_desc(&year, 16) else {
            continue;
        };
        for month in months {
            let Some(days) = sorted_subdirs_desc(&month, 36) else {
                continue;
            };
            for day in days {
                let Ok(files) = fs::read_dir(&day) else {
                    continue;
                };
                for entry in files.flatten() {
                    scanned_files += 1;
                    if scanned_files > MAX_FILES_PER_DIR {
                        break 'walk;
                    }
                    let name = entry.file_name();
                    let Some(s) = name.to_str() else { continue };
                    if s.starts_with('.') || !s.ends_with(".jsonl") {
                        continue;
                    }
                    if codex_filename_matches(s, id) {
                        let mtime = entry
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(SystemTime::UNIX_EPOCH);
                        let key = s.to_owned();
                        let replace = best
                            .as_ref()
                            .is_none_or(|(prev_m, prev_k, _)| (mtime, &key) >= (*prev_m, prev_k));
                        if replace {
                            best = Some((mtime, key, entry.path()));
                        }
                    }
                }
                if best.is_some() {
                    // Sessions resumed on a newer day live in that newer day's directory;
                    // scanning newest-first means the first day containing matches has the latest rollout.
                    break 'walk;
                }
            }
        }
    }
    best.map(|(_, _, p)| p)
}

fn codex_filename_matches(filename: &str, id: &str) -> bool {
    let Some(stem) = filename.strip_suffix(".jsonl") else {
        return false;
    };
    // A resume UUID identifies a rollout, not a second conversation.
    let base = match stem.rsplit_once('_') {
        Some((original, resume)) if is_valid_uuid(resume) => original,
        _ => stem,
    };
    let Some(offset) = base.len().checked_sub(id.len()) else {
        return false;
    };
    (offset == 0 || base.as_bytes()[offset - 1] == b'-')
        && base.as_bytes()[offset..].eq_ignore_ascii_case(id.as_bytes())
}

fn sorted_subdirs_desc(dir: &Path, cap: usize) -> Option<Vec<PathBuf>> {
    let mut dirs: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .take(cap * 2)
        .filter_map(|e| {
            let ft = e.file_type().ok()?;
            if !ft.is_dir() {
                return None;
            }
            let name = e.file_name().into_string().ok()?;
            Some((name, e.path()))
        })
        .collect();
    dirs.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    dirs.truncate(cap);
    Some(dirs.into_iter().map(|(_, p)| p).collect())
}

impl OmpAcc {
    fn add_usage(&mut self, usage: &Value) -> (u64, u64, u64, u64) {
        let input = u64_field(usage, "input");
        let output = u64_field(usage, "output");
        let cache_read = u64_field(usage, "cacheRead");
        let cache_write = u64_field(usage, "cacheWrite");

        self.input = self.input.saturating_add(input);
        self.output = self.output.saturating_add(output);
        self.cache_read = self.cache_read.saturating_add(cache_read);
        self.cache_write = self.cache_write.saturating_add(cache_write);
        self.requests = self.requests.saturating_add(1);
        self.has_record = true;

        if let Some(total_cost) = usage
            .get("cost")
            .and_then(|c| c.get("total"))
            .and_then(Value::as_f64)
            .filter(|c| c.is_finite() && *c >= 0.0)
        {
            self.cost_sum += total_cost;
            self.has_cost = true;
        }
        (input, cache_read, cache_write, output)
    }

    fn snapshot(&self) -> Option<Usage> {
        if !self.has_record {
            return None;
        }
        let model = self.model.clone()?;
        Some(Usage {
            model,
            input: self.input,
            output: self.output,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            cost: self.has_cost.then_some(self.cost_sum),
            requests: Some(self.requests),
        })
    }
}

impl ClaudeMsg {
    fn counted(&self) -> bool {
        self.done || (self.input | self.output | self.cache_read | self.cache_write) != 0
    }
}

impl ClaudeAcc {
    fn ingest_row(&mut self, row: &Value, timeline: Option<&mut Timeline>) {
        let msg = &row["message"];
        let Some(usage) = msg.get("usage").filter(|u| u.is_object()) else {
            return;
        };

        let input = u64_field(usage, "input_tokens");
        let output = u64_field(usage, "output_tokens");
        let cache_read = u64_field(usage, "cache_read_input_tokens");
        let cache_write = u64_field(usage, "cache_creation_input_tokens");
        let done = msg.get("stop_reason").is_some_and(|v| !v.is_null());
        let msg_cost = row
            .get("costUSD")
            .or_else(|| msg.get("costUSD"))
            .and_then(Value::as_f64)
            .filter(|c| c.is_finite() && *c >= 0.0);

        if let Some(msg_id) = msg
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let entry = self.messages.entry(msg_id.to_owned()).or_default();
            // Replace partial streaming rows (`stop_reason: null` with 0 tokens) and
            // deduplicate repeated content-block rows sharing the same `message.id`.
            if done || !entry.done {
                entry.input = entry.input.max(input);
                entry.output = entry.output.max(output);
                entry.cache_read = entry.cache_read.max(cache_read);
                entry.cache_write = entry.cache_write.max(cache_write);
                if done {
                    entry.input = input;
                    entry.output = output;
                    entry.cache_read = cache_read;
                    entry.cache_write = cache_write;
                    entry.done = true;
                }
            }
            if let Some(c) = msg_cost {
                entry.cost = Some(c);
            }
            if let Some(timeline) = timeline
                && entry.counted()
            {
                timeline.claude_request(entry, self.model.as_deref(), msg, usage);
            }
        } else if done || (input | output | cache_read | cache_write) > 0 {
            self.anon_input = self.anon_input.saturating_add(input);
            self.anon_output = self.anon_output.saturating_add(output);
            self.anon_cache_read = self.anon_cache_read.saturating_add(cache_read);
            self.anon_cache_write = self.anon_cache_write.saturating_add(cache_write);
            self.anon_requests = self.anon_requests.saturating_add(1);
            if let Some(timeline) = timeline {
                let mut point = ContextPoint::new(input, cache_read, cache_write, output);
                point.model = self.model.clone().unwrap_or_default();
                point.limit = native_limit(msg, usage);
                timeline.push(point);
            }
            if let Some(c) = msg_cost {
                self.anon_cost += c;
                self.has_anon_cost = true;
            }
        }
    }

    fn snapshot(&self) -> Option<Usage> {
        let model = self.model.clone()?;
        let mut input = self.anon_input;
        let mut output = self.anon_output;
        let mut cache_read = self.anon_cache_read;
        let mut cache_write = self.anon_cache_write;
        let mut requests = self.anon_requests;
        let mut msg_cost_sum = self.anon_cost;
        let mut any_msg_cost = self.has_anon_cost;

        for m in self.messages.values() {
            // Skip pure streaming placeholder frames (`stop_reason: null` and all token counts 0).
            if !m.counted() {
                continue;
            }
            input = input.saturating_add(m.input);
            output = output.saturating_add(m.output);
            cache_read = cache_read.saturating_add(m.cache_read);
            cache_write = cache_write.saturating_add(m.cache_write);
            requests = requests.saturating_add(1);
            if let Some(c) = m.cost {
                msg_cost_sum += c;
                any_msg_cost = true;
            }
        }

        if requests == 0 {
            return None;
        }

        let cost = any_msg_cost.then_some(msg_cost_sum);
        Some(Usage {
            model,
            input,
            output,
            cache_read,
            cache_write,
            cost,
            requests: Some(requests),
        })
    }
}

impl CodexAcc {
    fn ingest_row(&mut self, row: &Value) {
        match row.get("type").and_then(Value::as_str) {
            Some("turn_context") => {
                if let Some(m) = row
                    .get("payload")
                    .and_then(|p| non_empty_model(p.get("model")))
                    .or_else(|| non_empty_model(row.get("model")))
                {
                    self.model = Some(m.to_owned());
                }
            }
            Some("event_msg") => {
                let Some(payload) = row.get("payload") else {
                    return;
                };
                if payload.get("type").and_then(Value::as_str) != Some("token_count") {
                    return;
                }
                let Some(info) = payload.get("info").filter(|i| i.is_object()) else {
                    return;
                };
                let Some(total) = info.get("total_token_usage").filter(|u| u.is_object()) else {
                    return;
                };

                let raw_input = u64_field(total, "input_tokens");
                let cached = u64_field(total, "cached_input_tokens");
                let cache_write = u64_field(total, "cache_write_input_tokens");
                let output = u64_field(total, "output_tokens");

                if self.prev_snapshot.is_none() {
                    // Resumed rollouts carry forward cumulative `total_token_usage` from prior files;
                    // only mark request count as known if the first snapshot starts from step 1
                    // (`total_token_usage` matches `last_token_usage`).
                    self.requests_complete =
                        match info.get("last_token_usage").filter(|u| u.is_object()) {
                            Some(last) => {
                                u64_field(last, "input_tokens") == raw_input
                                    && u64_field(last, "output_tokens") == output
                            }
                            None => false,
                        };
                }

                // OpenAI / Codex `input_tokens` includes `cached_input_tokens` (and any cache writes);
                // contract `input` is uncached input tokens.
                let uncached_input = raw_input.saturating_sub(cached).saturating_sub(cache_write);

                self.total = Some(CodexTotals {
                    input: uncached_input,
                    output,
                    cache_read: cached,
                    cache_write,
                });

                let snap = (raw_input, cached, cache_write, output);
                if self.prev_snapshot != Some(snap) {
                    self.prev_snapshot = Some(snap);
                    self.requests = self.requests.saturating_add(1);
                }
            }
            _ => {}
        }
    }

    fn snapshot(&self) -> Option<Usage> {
        let model = self.model.clone()?;
        let total = self.total?;
        Some(Usage {
            model,
            input: total.input,
            output: total.output,
            cache_read: total.cache_read,
            cache_write: total.cache_write,
            cost: None,
            requests: (self.requests_complete && self.requests > 0).then_some(self.requests),
        })
    }
}

fn non_empty_model(v: Option<&Value>) -> Option<&str> {
    let s = v?.as_str()?.trim();
    if s.is_empty() || s.starts_with('<') {
        None
    } else {
        Some(s)
    }
}

fn strip_provider_prefix(model: &str) -> &str {
    model.rsplit_once('/').map_or(model, |(_, m)| m)
}

fn u64_field(obj: &Value, key: &str) -> u64 {
    obj.get(key)
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const ID_A: &str = "019abcde-1234-7000-8000-123456789012";
    const ID_B: &str = "019abcde-1234-7000-8000-123456789999";

    fn test_roots(base: &Path) -> DriverRoots {
        DriverRoots {
            omp: Some(base.join("omp")),
            omp_temp: base.join("sys_tmp"),
            claude: Some(base.join("claude")),
            codex: Some(base.join("codex")),
            agy: Some(base.join(".gemini/antigravity-cli")),
        }
    }

    #[test]
    fn omp_counts_assistant_messages_and_ignores_model_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = test_roots(tmp.path());
        let project = Path::new("D:/work/demo");
        let dir = roots
            .omp
            .as_ref()
            .unwrap()
            .join("sessions")
            .join(omp_folder_name(project, &roots.omp_temp));
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join(format!("2026-12-29T01-00-00-000Z_{ID_A}.jsonl"));
        let mut f = File::create(&file_path).unwrap();
        writeln!(
            f,
            r#"{{"type":"session","id":"{ID_A}","cwd":"D:\\work\\demo"}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"model_change","model":"google-ai-ultra/gemini-4-carbon"}}"#
        )
        .unwrap();
        // Empty / user message alone must return None (not fake zeros).
        writeln!(
            f,
            r#"{{"type":"message","message":{{"role":"user","content":"hi"}}}}"#
        )
        .unwrap();

        let mut reader = UsageReader::default();
        assert_eq!(
            reader.read_with_roots(AgentKind::Omp, project, ID_A, &roots),
            None
        );

        // Append assistant usage + duplicate/background model_usage record + partial trailing line.
        writeln!(
            f,
            r#"{{"type":"message","message":{{"role":"assistant","model":"gemini-4-carbon","usage":{{"input":1200,"output":80,"cacheRead":5000,"cacheWrite":300,"cost":{{"total":0.05}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"model_usage","purpose":"title","model":"gemini-4-neon","usage":{{"input":999,"output":50,"cacheRead":0,"cacheWrite":0,"cost":{{"total":0.99}}}}}}"#
        )
        .unwrap();
        write!(
            f,
            r#"{{"type":"message","message":{{"role":"assistant","model":"gpt-6.3-astra","usage":{{"input":400,"output":120,"cacheRead":6200,"cacheWrite":0,"cost":{{"total":0.15}}}}}}}}"#
        )
        .unwrap();
        f.flush().unwrap();

        // Trailing line without '\n' must not be consumed yet.
        let u1 = reader
            .read_with_roots(AgentKind::Omp, project, ID_A, &roots)
            .unwrap();
        assert_eq!(u1.model, "gemini-4-carbon");
        assert_eq!(u1.input, 1200);
        assert_eq!(u1.output, 80);
        assert_eq!(u1.cache_read, 5000);
        assert_eq!(u1.cache_write, 300);
        assert_eq!(u1.requests, Some(1));
        assert!((u1.cost.unwrap() - 0.05).abs() < 1e-9);
        assert_eq!(reader.context().len(), 1);
        let first = reader.context().next().unwrap();
        assert_eq!(
            (first.seq, first.input, first.cached, first.written),
            (1, 6500, 5000, 300)
        );
        assert_eq!(first.parts.user, 1);

        // Complete the trailing line and read incrementally.
        writeln!(f).unwrap();
        f.flush().unwrap();

        let u2 = reader
            .read_with_roots(AgentKind::Omp, project, ID_A, &roots)
            .unwrap();
        assert_eq!(u2.model, "gpt-6.3-astra");
        assert_eq!(u2.input, 1600);
        assert_eq!(u2.output, 200);
        assert_eq!(u2.cache_read, 11200);
        assert_eq!(u2.cache_write, 300);
        assert_eq!(u2.requests, Some(2));
        assert!((u2.cost.unwrap() - 0.20).abs() < 1e-9);
        let second = reader.context().next_back().unwrap();
        assert_eq!((second.seq, second.input, second.output), (2, 6600, 120));
        assert_eq!(second.model, "gpt-6.3-astra");
        let models = reader.models();
        assert_eq!(models.len(), 2);
        let gemini = models
            .iter()
            .find(|u| u.model == "gemini-4-carbon")
            .unwrap();
        assert_eq!(
            (gemini.input, gemini.cache_read, gemini.cost),
            (1200, 5000, Some(0.05))
        );
        let gpt = models.iter().find(|u| u.model == "gpt-6.3-astra").unwrap();
        assert_eq!(
            (gpt.output, gpt.cache_read, gpt.requests),
            (120, 6200, Some(1))
        );

        fs::write(&file_path, concat!(
            r#"{"type":"message","message":{"role":"assistant","model":"new","usage":{"input":7}}}"#,
            "\n"
        )).unwrap();
        reader.read_with_roots(AgentKind::Omp, project, ID_A, &roots);
        let reset = reader.context().next().unwrap();
        assert_eq!((reset.seq, reset.input, reset.parts.user), (1, 7, 0));
        assert_eq!(reader.models().len(), 1);
        assert_eq!(reader.models()[0].model, "new");
    }

    #[test]
    fn claude_deduplicates_streaming_and_repeated_message_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = test_roots(tmp.path());
        let project = Path::new("D:/gx");
        let dir = roots
            .claude
            .as_ref()
            .unwrap()
            .join("projects")
            .join(claude_folder_name(project));
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join(format!("{ID_A}.jsonl"));
        let mut f = File::create(&file_path).unwrap();
        // Pure streaming placeholder with 0 tokens -> must not produce fake-zero snapshot.
        writeln!(
            f,
            r#"{{"type":"assistant","message":{{"id":"msg_1","model":"claude-opus-5","stop_reason":null,"usage":{{"input_tokens":0,"output_tokens":0}}}}}}"#
        )
        .unwrap();

        let mut reader = UsageReader::default();
        assert_eq!(
            reader.read_with_roots(AgentKind::Claude, project, ID_A, &roots),
            None
        );

        // Completed msg_1 emitted twice (e.g. text block + tool_use block) -> count once.
        writeln!(
            f,
            r#"{{"type":"assistant","message":{{"id":"msg_1","model":"claude-opus-5","stop_reason":"tool_use","usage":{{"input_tokens":500,"output_tokens":120,"cache_read_input_tokens":10000,"cache_creation_input_tokens":250}}}}}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"assistant","message":{{"id":"msg_1","model":"claude-opus-5","stop_reason":"tool_use","usage":{{"input_tokens":500,"output_tokens":120,"cache_read_input_tokens":10000,"cache_creation_input_tokens":250}}}}}}"#
        )
        .unwrap();
        // Second distinct message + cost-state.
        writeln!(
            f,
            r#"{{"type":"assistant","message":{{"id":"msg_2","model":"claude-opus-5","stop_reason":"end_turn","usage":{{"input_tokens":300,"output_tokens":80,"cache_read_input_tokens":10500,"cache_creation_input_tokens":0}}}}}}"#
        )
        .unwrap();
        writeln!(f, r#"{{"type":"cost-state","totalCostUSD":0.42}}"#).unwrap();

        let u = reader
            .read_with_roots(AgentKind::Claude, project, ID_A, &roots)
            .unwrap();
        assert_eq!(u.model, "claude-opus-5");
        assert_eq!(u.input, 800);
        assert_eq!(u.output, 200);
        assert_eq!(u.cache_read, 20500);
        assert_eq!(u.cache_write, 250);
        assert_eq!(u.requests, Some(2));
        assert_eq!(u.cost, Some(0.42));
        assert_eq!(reader.models(), vec![u]);
        assert_eq!(reader.context().len(), 2);
        let first = reader.context().next().unwrap();
        assert_eq!((first.seq, first.input, first.output), (1, 10750, 120));
        assert_eq!(reader.context().next_back().unwrap().input, 10800);
    }

    #[test]
    fn codex_computes_uncached_input_and_handles_resumed_rollout_and_session_reset() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = test_roots(tmp.path());
        let project = Path::new("D:/tui");
        let day_dir = roots
            .codex
            .as_ref()
            .unwrap()
            .join("sessions")
            .join("2026")
            .join("12")
            .join("29");
        fs::create_dir_all(&day_dir).unwrap();

        let rollout1 = day_dir.join(format!("rollout-2026-12-29T10-00-00-{ID_A}.jsonl"));
        fs::write(
            &rollout1,
            concat!(
                r#"{"type":"turn_context","payload":{"model":"gpt-6.3-astra"}}"#,
                "\n",
                r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":14000,"cached_input_tokens":11000,"cache_write_input_tokens":0,"output_tokens":250},"last_token_usage":{"input_tokens":14000,"cached_input_tokens":11000,"cache_write_input_tokens":0,"output_tokens":250}}}}"#,
                "\n",
                // Duplicate identical token_count snapshot must not bump request count.
                r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":14000,"cached_input_tokens":11000,"cache_write_input_tokens":0,"output_tokens":250},"last_token_usage":{"input_tokens":14000,"cached_input_tokens":11000,"cache_write_input_tokens":0,"output_tokens":250}}}}"#,
                "\n",
                r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":30000,"cached_input_tokens":25000,"cache_write_input_tokens":0,"output_tokens":600},"last_token_usage":{"input_tokens":16000,"cached_input_tokens":14000,"cache_write_input_tokens":0,"output_tokens":350}}}}"#,
                "\n"
            ),
        )
        .unwrap();

        let mut reader = UsageReader::default();
        let u1 = reader
            .read_with_roots(AgentKind::Codex, project, ID_A, &roots)
            .unwrap();
        assert_eq!(u1.model, "gpt-6.3-astra");
        assert_eq!(u1.input, 5000); // 30000 - 25000 uncached
        assert_eq!(u1.cache_read, 25000);
        assert_eq!(u1.cache_write, 0);
        assert_eq!(u1.output, 600);
        assert_eq!(u1.cost, None);
        assert_eq!(u1.requests, Some(2));
        assert_eq!(reader.context().len(), 2);
        let latest = reader.context().next_back().unwrap();
        assert_eq!(
            (latest.input, latest.cached, latest.output),
            (16000, 14000, 350)
        );

        // Resumed rollout `<orig_uuid>_<resume_uuid>.jsonl` starts with prior cumulative totals.
        let rollout2 = day_dir.join(format!("rollout-2026-12-29T11-00-00-{ID_A}_{ID_B}.jsonl"));
        fs::write(
            &rollout2,
            concat!(
                r#"{"type":"turn_context","payload":{"model":"gpt-6.3-astra"}}"#,
                "\n",
                r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":48000,"cached_input_tokens":40000,"cache_write_input_tokens":0,"output_tokens":900},"last_token_usage":{"input_tokens":18000,"cached_input_tokens":15000,"cache_write_input_tokens":0,"output_tokens":300}}}}"#,
                "\n"
            ),
        )
        .unwrap();

        // Force rediscovery window expiry to switch to newer resumed rollout.
        reader.state.as_mut().unwrap().last_lookup = None;
        let u2 = reader
            .read_with_roots(AgentKind::Codex, project, ID_A, &roots)
            .unwrap();
        assert_eq!(u2.input, 8000);
        assert_eq!(u2.cache_read, 40000);
        assert_eq!(u2.output, 900);
        // Prior rollout request count is not stored in the resumed file -> None rather than partial count.
        assert_eq!(u2.requests, None);
        let rows = reader.models();
        let carried = rows.iter().find(|r| r.model.is_empty()).unwrap();
        assert_eq!(
            (carried.input, carried.cache_read, carried.output),
            (5000, 25000, 600)
        );
        let current = rows.iter().find(|r| r.model == "gpt-6.3-astra").unwrap();
        assert_eq!(
            (current.input, current.cache_read, current.output),
            (3000, 15000, 300)
        );
        assert_eq!(reader.context().len(), 1);
        let resumed = reader.context().next().unwrap();
        assert_eq!(
            (resumed.seq, resumed.input, resumed.output),
            (1, 18000, 300)
        );

        // Changing session UUID resets reader state cleanly; unknown ID returns None.
        assert_eq!(
            reader.read_with_roots(AgentKind::Codex, project, ID_B, &roots),
            None
        );
        assert_eq!(reader.context().len(), 0);
        // Invalid UUID or Shell driver returns None.
        assert_eq!(
            reader.read_with_roots(AgentKind::Omp, project, "../not-a-uuid", &roots),
            None
        );
        assert_eq!(
            reader.read_with_roots(AgentKind::Shell, project, ID_A, &roots),
            None
        );
    }
}
