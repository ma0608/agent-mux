use super::*;
use crate::hub::WsBroadcaster;
use std::sync::mpsc::{self, SyncSender};

#[derive(Serialize)]
struct History {
    r#type: &'static str,
    models: Vec<Usage>,
    skipped: usize,
    range: Option<[i64; 2]>,
    undated: bool,
}

type Totals = HashMap<String, Usage>;

fn add(totals: &mut Totals, usage: Usage) {
    let Some(row) = totals.get_mut(&usage.model) else {
        totals.insert(usage.model.clone(), usage);
        return;
    };
    row.accumulate(usage);
}

type Groups = HashMap<(AgentKind, PathBuf), Vec<Source>>;

fn discover(root: PathBuf, driver: AgentKind, groups: &mut Groups, skipped: &mut usize) {
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                *skipped += 1;
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                *skipped += 1;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                *skipped += 1;
                continue;
            };
            if kind.is_dir() {
                if driver != AgentKind::Agy {
                    dirs.push(entry.path());
                }
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let path = entry.path();
            let Some(stem) = path.file_stem().and_then(|v| v.to_str()) else {
                continue;
            };
            let eligible = if driver == AgentKind::Agy {
                path.extension().is_some_and(|ext| ext == "db") && is_valid_uuid(stem)
            } else {
                path.extension().is_some_and(|ext| ext == "jsonl") && !stem.starts_with('.')
            };
            if !eligible {
                continue;
            }
            // Codex resumes can produce several files with cumulative totals for one thread.
            let key = if driver == AgentKind::Codex {
                let original = stem
                    .rsplit_once('_')
                    .filter(|(_, id)| is_valid_uuid(id))
                    .map_or(stem, |(base, _)| base);
                original
                    .get(original.len().saturating_sub(36)..)
                    .filter(|id| is_valid_uuid(id))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| path.clone())
            } else {
                path.clone()
            };
            let Ok(source) = entry.metadata().and_then(|m| Source::new(path, m, driver)) else {
                *skipped += 1;
                continue;
            };
            groups.entry((driver, key)).or_default().push(source);
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Dates {
    range: Option<[i64; 2]>,
    undated: bool,
}

impl Dates {
    fn include(&mut self, ms: i64) {
        let bounds = self.range.get_or_insert([ms, ms]);
        bounds[0] = bounds[0].min(ms);
        bounds[1] = bounds[1].max(ms);
    }

    fn record(&mut self, row: &Value) {
        let timestamp = |v: &Value| {
            if let Some(n) = v.as_i64() {
                return match n {
                    1..=9_999_999_999 => Some(n * 1000),
                    10_000_000_000..=253_402_300_799_999 => Some(n),
                    _ => None,
                };
            }
            let dt = time::OffsetDateTime::parse(
                v.as_str()?,
                &time::format_description::well_known::Rfc3339,
            )
            .ok()?;
            Some((dt.unix_timestamp_nanos() / 1_000_000) as i64)
        };
        if let Some(ms) =
            timestamp(&row["timestamp"]).or_else(|| timestamp(&row["message"]["timestamp"]))
        {
            self.include(ms);
        } else {
            self.undated = true;
        }
    }
}

#[derive(Default)]
struct Conversation {
    omp: HashMap<String, OmpAcc>,
    fallback: String,
    claude: HashMap<String, ClaudeAcc>,
    cost: Option<f64>,
    codex: CodexAcc,
    totals: Totals,
    dates: Dates,
}

impl Conversation {
    fn ingest(&mut self, driver: AgentKind, row: &Value) {
        let kind = row["type"].as_str().unwrap_or_default();
        match driver {
            AgentKind::Omp => {
                if kind == "model_change" {
                    if let Some(m) = non_empty_model(row.get("model")) {
                        self.fallback = strip_provider_prefix(m).to_owned();
                    }
                    return;
                }
                let msg = match kind {
                    "message" if row["message"]["role"] == "assistant" => &row["message"],
                    // Standalone helpers (titles, recaps, etc.) have no assistant message.
                    "model_usage" if row["purpose"].is_string() => row,
                    _ => return,
                };
                let u = &msg["usage"];
                if !["input", "output", "cacheRead", "cacheWrite"]
                    .iter()
                    .any(|k| u64_field(u, k) > 0)
                    && u["cost"]["total"].as_f64().unwrap_or_default() == 0.0
                {
                    return;
                }
                let model = non_empty_model(msg.get("model")).unwrap_or(&self.fallback);
                let acc = self.omp.entry(model.to_owned()).or_default();
                acc.model.get_or_insert_with(|| model.to_owned());
                acc.add_usage(u);
                self.dates.record(row);
            }
            AgentKind::Claude if kind == "assistant" => {
                let Some(model) = non_empty_model(row["message"].get("model")) else {
                    return;
                };
                let usage = &row["message"]["usage"];
                if [
                    "input_tokens",
                    "output_tokens",
                    "cache_read_input_tokens",
                    "cache_creation_input_tokens",
                ]
                .iter()
                .any(|k| u64_field(usage, k) > 0)
                {
                    self.dates.record(row);
                }
                self.claude
                    .entry(model.to_owned())
                    .or_default()
                    .ingest_row(row);
            }
            AgentKind::Claude if kind == "cost-state" => {
                if let Some(cost) = row["totalCostUSD"].as_f64() {
                    self.cost = Some(cost);
                }
            }
            AgentKind::Codex => {
                let before = self.codex.total;
                self.codex.ingest_row(row);
                let Some(now) = self.codex.total else { return };
                let prev = before.unwrap_or(CodexTotals {
                    input: 0,
                    output: 0,
                    cache_read: 0,
                    cache_write: 0,
                });
                let delta = Usage {
                    model: self.codex.model.clone().unwrap_or_default(),
                    input: now.input.saturating_sub(prev.input),
                    output: now.output.saturating_sub(prev.output),
                    cache_read: now.cache_read.saturating_sub(prev.cache_read),
                    cache_write: now.cache_write.saturating_sub(prev.cache_write),
                    cost: None,
                    requests: self.codex.requests_complete.then_some(1),
                };
                if now.input + now.cache_read + now.cache_write + now.output
                    <= prev.input + prev.cache_read + prev.cache_write + prev.output
                {
                    self.codex.total = before;
                } else {
                    add(&mut self.totals, delta);
                    self.dates.record(row);
                }
            }
            _ => {}
        }
    }

    fn finish(mut self) -> Vec<Usage> {
        for acc in self.omp.into_values() {
            if let Some(u) = acc.snapshot() {
                add(&mut self.totals, u);
            }
        }
        // A conversation-wide price cannot be assigned to one of several models.
        if self.claude.len() == 1 {
            self.claude.values_mut().next().unwrap().cost_state = self.cost;
        }
        for acc in self.claude.into_values() {
            if let Some(u) = acc.snapshot() {
                add(&mut self.totals, u);
            }
        }
        self.totals.into_values().collect()
    }
}

struct Summary {
    dates: Dates,
    rows: Vec<Usage>,
}

fn parse(driver: AgentKind, files: &[Source]) -> std::io::Result<Summary> {
    let mut conversation = Conversation::default();
    let mut line = String::new();
    for file in files {
        if driver == AgentKind::Agy {
            agy::calls(file, true, |usage, timestamp| {
                add(&mut conversation.totals, usage);
                match timestamp {
                    Some(ms) => conversation.dates.include(ms),
                    None => conversation.dates.undated = true,
                }
            })
            .map_err(std::io::Error::other)?;
            continue;
        }
        let mut reader = BufReader::new(File::open(&file.path)?);
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            if !line.contains("\"usage\"")
                && !line.contains("\"model_change\"")
                && !line.contains("\"cost-state\"")
                && !line.contains("\"turn_context\"")
                && !line.contains("\"token_count\"")
            {
                continue;
            }
            if let Ok(row) = serde_json::from_str(&line) {
                conversation.ingest(driver, &row);
            }
        }
    }
    Ok(Summary {
        dates: conversation.dates,
        rows: conversation.finish(),
    })
}

// Retain only file fingerprints and numeric summaries, never conversation content.
#[derive(Default)]
struct Index(HashMap<(AgentKind, PathBuf), (Vec<Source>, Summary)>);
impl Index {
    fn scan(&mut self, roots: &DriverRoots) -> History {
        let mut groups = Groups::new();
        let mut skipped = 0;
        for (driver, root, subdir) in [
            (AgentKind::Omp, &roots.omp, "sessions"),
            (AgentKind::Claude, &roots.claude, "projects"),
            (AgentKind::Codex, &roots.codex, "sessions"),
            (AgentKind::Codex, &roots.codex, "archived_sessions"),
            (AgentKind::Agy, &roots.agy, "conversations"),
        ] {
            if let Some(root) = root {
                discover(root.join(subdir), driver, &mut groups, &mut skipped);
            }
        }
        self.0.retain(|key, _| groups.contains_key(key));
        let mut totals = Totals::new();
        let mut dates = Dates::default();
        for (key, mut files) in groups {
            files.sort_by(|a, b| a.path.file_name().cmp(&b.path.file_name()));
            let summary = if let Some((prev, rows)) = self.0.get(&key)
                && prev == &files
            {
                rows
            } else {
                let Ok(rows) = parse(key.0, &files) else {
                    skipped += 1;
                    continue;
                };
                &self.0.entry(key).insert_entry((files, rows)).into_mut().1
            };
            if let Some([first, last]) = summary.dates.range {
                dates.include(first);
                dates.include(last);
            }
            dates.undated |= summary.dates.undated;
            for row in &summary.rows {
                add(&mut totals, row.clone());
            }
        }
        let mut models: Vec<_> = totals.into_values().collect();
        models
            .sort_by_key(|u| std::cmp::Reverse(u.input + u.output + u.cache_read + u.cache_write));
        History {
            r#type: "model_history",
            range: dates.range,
            undated: dates.undated,
            models,
            skipped,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn across_projects_and_model_switches() {
        let tmp = tempfile::tempdir().unwrap();
        let roots = DriverRoots {
            omp: Some(tmp.path().to_owned()),
            omp_temp: tmp.path().to_owned(),
            claude: None,
            codex: None,
            agy: None,
        };
        let mut index = Index::default();
        for dir in ["a", "b"] {
            let folder = tmp.path().join("sessions").join(dir);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("history.jsonl"), concat!(
                "{\"type\":\"message\",\"message\":{\"role\":\"assistant\",\"model\":\"one\",\"usage\":{\"input\":10}}}\n",
                "{\"type\":\"message\",\"message\":{\"role\":\"assistant\",\"model\":\"two\",\"usage\":{\"cacheRead\":20}}}\n"
            )).unwrap();
        }
        let first = index.scan(&roots);
        assert_eq!(
            (first.models[0].model.as_str(), first.models[0].cache_read),
            ("two", 40)
        );
        assert_eq!(
            (first.models[1].model.as_str(), first.models[1].input),
            ("one", 20)
        );
        fs::remove_dir_all(tmp.path().join("sessions/a")).unwrap();
        assert_eq!(index.scan(&roots).models[0].cache_read, 20);
    }

    #[test]
    fn agy_reads_committed_wal_calls_once_and_dates_each_model() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("profile #1/.gemini/antigravity-cli");
        let dir = root.join("conversations");
        fs::create_dir_all(&dir).unwrap();
        let roots = DriverRoots {
            omp: None,
            omp_temp: tmp.path().into(),
            claude: None,
            codex: None,
            agy: Some(root),
        };
        let id = "409b0775-a631-47d9-9b81-e6b455ea61db";
        let other = "641a2aec-71e4-4009-8d45-415cc56a5b41";
        let path = dir.join(format!("{id}.db"));
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA wal_autocheckpoint=0;
             CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB, size INTEGER);
             CREATE TABLE steps(idx INTEGER PRIMARY KEY, metadata BLOB, step_type INTEGER);
             INSERT INTO gen_metadata VALUES (1, X'ff', 1), (2, X'0a00', 2);
             INSERT INTO steps VALUES (1, X'0a0a0880e2cfaa0610c0843d4a073a05626f742d61', 3),
                                      (2, X'0a060882e2cfaa06', 3);",
        )
        .unwrap();
        let mut reader = UsageReader::default();
        let mut index = Index::default();
        let mut live = |id: &str| reader.read_with_roots(AgentKind::Agy, tmp.path(), id, &roots);
        assert_eq!(live(id), None);
        assert!(index.scan(&roots).models.is_empty());

        // Independent wire fixture: bot-a has 100 uncached + 80 cached input,
        // 5 cache writes, and 7 output (3 + 4). Its message ID beats step 2.
        let first = b"\x0a\x35\x22\x13\x10\x64\x18\x07\x20\x05\x28\x50\x3a\x05bot-a\x48\x03\x50\x04\
                      \x9a\x01\x06gemini\xa2\x01\x14\x0a\x0flast_step_index\x12\x012";
        let second = b"\x0a\x26\x22\x04\x10\x0a\x18\x01\x9a\x01\x06claude\
                       \xa2\x01\x14\x0a\x0flast_step_index\x12\x012";
        for data in [first.as_slice(), first.as_slice(), second.as_slice()] {
            db.execute(
                "INSERT INTO gen_metadata(data,size) VALUES (?1,length(?1))",
                [data],
            )
            .unwrap();
        }
        let total = Usage {
            model: "claude".into(),
            input: 110,
            output: 8,
            cache_read: 80,
            cache_write: 5,
            requests: Some(2),
            cost: None,
        };
        assert_eq!(live(id).as_ref(), Some(&total));
        assert_eq!(live(id).as_ref(), Some(&total));
        assert_eq!(live(other), None);
        let report = index.scan(&roots);
        assert_eq!(report.skipped, 0);
        assert_eq!(report.range, Some([1_700_000_000_001, 1_700_000_002_000]));
        assert!(!report.undated);
        assert_eq!(report.models.len(), 2);
        assert_eq!(report.models[0].model, "gemini");
        assert_eq!(report.models[0].input, 100);
        assert_eq!(report.models[0].requests, Some(1));
        assert_eq!(report.models[1].model, "claude");
        assert_eq!(report.models[1].output, 1);

        db.execute_batch("DELETE FROM steps WHERE idx=2").unwrap();
        assert!(index.scan(&roots).undated);
        drop(db);
        fs::copy(&path, dir.join("backup.db")).unwrap();
        assert_eq!(live(id), Some(total));
        assert_eq!(index.scan(&roots).models, report.models);
        assert!(!path.with_extension("db-wal").exists());
        assert!(!path.with_extension("db-shm").exists());

        let other_db = rusqlite::Connection::open(dir.join(format!("{other}.db"))).unwrap();
        other_db
            .execute_batch("CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB)")
            .unwrap();
        other_db
            .execute("INSERT INTO gen_metadata(data) VALUES (?)", [second.as_slice()])
            .unwrap();
        drop(other_db);
        assert_eq!(live(other).unwrap().input, 10);
        let both = index.scan(&roots);
        assert!(both.undated);
        assert_eq!(both.models[1].input, 20);
        assert_eq!(both.models[1].requests, Some(2));
    }

    #[test]
    fn codex_repeated_snapshot_after_model_change_does_not_rebill() {
        let mut c = Conversation::default();
        for (model, input) in [("a", 100), ("b", 100), ("b", 120)] {
            c.ingest(
                AgentKind::Codex,
                &serde_json::json!({"type":"turn_context","payload":{"model":model}}),
            );
            c.ingest(AgentKind::Codex,&serde_json::json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":input}}}}));
        }
        assert_eq!(c.totals["a"].input, 100);
        assert_eq!(c.totals["b"].input, 20);
    }
}

pub(crate) fn worker(bus: WsBroadcaster) -> std::io::Result<SyncSender<()>> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("model-history".into())
        .spawn(move || {
            let mut index = Index::default();
            while rx.recv().is_ok() {
                let report = index.scan(&DriverRoots::from_env());
                if let Ok(json) = serde_json::to_string(&report) {
                    bus.broadcast_text(json);
                }
            }
        })?;
    Ok(tx)
}
