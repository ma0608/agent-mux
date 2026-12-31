use super::*;
use prost::Message;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashSet, VecDeque};

// Observed agy 1.2.7 wire format. Only gen_metadata accounts for requests;
// steps repeat the usage and are consulted solely to date history entries.
#[derive(Message)]
struct Metadata {
    #[prost(message, optional, tag = "1")]
    generation: Option<Generation>,
}

#[derive(Message)]
struct Generation {
    #[prost(message, optional, tag = "4")]
    usage: Option<Tokens>,
    #[prost(string, tag = "19")]
    model: String,
    #[prost(map = "string, bytes", tag = "20")]
    attributes: HashMap<String, Vec<u8>>,
}

#[derive(Message)]
struct Tokens {
    #[prost(uint32, tag = "2")]
    input: u32,
    // Includes thinking; don't add fields 9 and 10 again.
    #[prost(uint32, tag = "3")]
    output: u32,
    #[prost(uint32, tag = "4")]
    cache_write: u32,
    #[prost(uint32, tag = "5")]
    cache_read: u32,
    #[prost(string, tag = "7")]
    message_id: String,
}

#[derive(Message)]
struct Step {
    #[prost(message, optional, tag = "1")]
    created: Option<Timestamp>,
    #[prost(message, optional, tag = "9")]
    usage: Option<Tokens>,
}

#[derive(Message)]
struct Timestamp {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(int32, tag = "2")]
    nanos: i32,
}

#[derive(Default)]
struct StepDates {
    messages: HashMap<String, i64>,
    indices: HashMap<i64, i64>,
}

impl StepDates {
    fn load(db: &Connection) -> rusqlite::Result<Self> {
        let mut dates = Self::default();
        let has_steps: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name = 'steps')",
            [],
            |row| row.get(0),
        )?;
        if !has_steps {
            return Ok(dates);
        }
        let mut stmt = db.prepare("SELECT idx, metadata FROM steps ORDER BY idx")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let Ok(blob) = row.get_ref(1)?.as_blob() else {
                continue;
            };
            let Ok(Step {
                created: Some(ts),
                usage,
            }) = Step::decode(blob)
            else {
                continue;
            };
            if !(1..=253_402_300_799).contains(&ts.seconds)
                || !(0..1_000_000_000).contains(&ts.nanos)
            {
                continue;
            }
            let ms = ts.seconds * 1000 + i64::from(ts.nanos / 1_000_000);
            dates.indices.insert(row.get(0)?, ms);
            if let Some(tokens) = usage
                && !tokens.message_id.is_empty()
            {
                dates.messages.entry(tokens.message_id).or_insert(ms);
            }
        }
        Ok(dates)
    }

    fn resolve(&self, id: &str, attributes: &HashMap<String, Vec<u8>>) -> Option<i64> {
        self.messages.get(id).copied().or_else(|| {
            let value = attributes.get("last_step_index")?;
            let index = std::str::from_utf8(value).ok()?.parse::<i64>().ok()?;
            self.indices.get(&index).copied()
        })
    }
}

fn open(source: &Source) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // Even a read-only WAL connection can create sidecars. Use immutable only
    // for closed databases: an active WAL may contain the latest commits.
    let db = if source.wal.is_none() && !source.path.with_extension("db-shm").exists() {
        let mut uri = url::Url::from_file_path(&source.path)
            .map_err(|_| rusqlite::Error::InvalidPath(source.path.clone()))?;
        uri.set_query(Some("immutable=1"));
        Connection::open_with_flags(uri.as_str(), flags | OpenFlags::SQLITE_OPEN_URI)?
    } else {
        Connection::open_with_flags(&source.path, flags)?
    };
    db.busy_timeout(Duration::ZERO)?;
    Ok(db)
}

pub(super) fn calls(
    source: &Source,
    dated: bool,
    mut visit: impl FnMut(Usage, Option<i64>),
) -> rusqlite::Result<()> {
    if source.len == 0 && source.wal.is_none() {
        return Ok(());
    }
    let mut db = open(source)?;
    let tx = db.transaction()?;
    let dates = dated.then(|| StepDates::load(&tx)).transpose()?;
    // Newest first: keep the latest version of a repeated message, and use
    // the latest model as the label for the session-wide live total.
    let mut stmt = tx.prepare("SELECT data FROM gen_metadata ORDER BY idx DESC")?;
    let mut rows = stmt.query([])?;
    let mut seen = HashSet::new();
    while let Some(row) = rows.next()? {
        let Ok(blob) = row.get_ref(0)?.as_blob() else {
            continue;
        };
        let Some(generation) = Metadata::decode(blob).ok().and_then(|m| m.generation) else {
            continue;
        };
        let Some(u) = generation.usage else { continue };
        if (u.input | u.output | u.cache_read | u.cache_write) == 0 {
            continue;
        }
        let ms = dates
            .as_ref()
            .and_then(|d| d.resolve(&u.message_id, &generation.attributes));
        if !u.message_id.is_empty() && !seen.insert(u.message_id) {
            continue;
        }
        visit(
            Usage {
                model: generation.model,
                input: u.input.into(),
                output: u.output.into(),
                cache_read: u.cache_read.into(),
                cache_write: u.cache_write.into(),
                requests: Some(1),
                cost: None,
            },
            ms,
        );
    }
    Ok(())
}

pub(super) struct Snapshot {
    source: Source,
    usage: Option<Usage>,
    pub(super) points: VecDeque<ContextPoint>,
    pub(super) models: HashMap<String, Usage>,
}

pub(super) fn live(cache: &mut Option<Box<Snapshot>>, path: PathBuf) -> Option<Usage> {
    if cache.as_ref().is_some_and(|s| s.source.path != path) {
        *cache = None;
    }
    let Ok(meta) = fs::metadata(&path) else {
        *cache = None;
        return None;
    };
    let source = Source::new(path, meta, AgentKind::Agy).ok()?;
    if let Some(prev) = cache
        && prev.source == source
    {
        return prev.usage.clone();
    }
    let mut usage: Option<Usage> = None;
    let mut models = HashMap::new();
    let mut points = VecDeque::new();
    if calls(&source, false, |row, _| {
        if points.len() < MAX_POINTS {
            let mut point = ContextPoint::new(row.input, row.cache_read, row.cache_write, row.output);
            point.model = row.model.clone();
            points.push_front(point);
        }
        history::add(&mut models, row.clone());
        match &mut usage {
            Some(total) => total.accumulate(row),
            None => usage = Some(row),
        }
    })
    .is_err()
    {
        // A busy writer must not erase a valid reading or poison the cache.
        return cache
            .as_ref()
            .filter(|prev| prev.source.path == source.path)?
            .usage
            .clone();
    }
    if let Some(count) = usage.as_ref().and_then(|u| u.requests) {
        for (index, point) in points.iter_mut().rev().enumerate() {
            point.seq = count - index as u64;
        }
    }
    *cache = Some(Box::new(Snapshot {
        source,
        usage: usage.clone(),
        points,
        models,
    }));
    usage
}
