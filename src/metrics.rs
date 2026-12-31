use crate::hub::WsBroadcaster;
use crate::ipc::protocol::AgentKind;
use crate::pty::session::PtySession;
use crate::usage::{ContextPoint, Usage, UsageReader};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::Duration;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Copy, Default, Serialize)]
pub(crate) struct Activity {
    pub tools: u64,
    pub failures: u64,
    pub turns: u64,
}

pub(crate) struct Target {
    num: u32,
    pid: Option<Pid>,
    driver: AgentKind,
    project: PathBuf,
    id: Option<String>,
    activity: Activity,
    inspect: bool,
    context_limit: Option<u64>,
    context_used: Option<u64>,
}

impl Target {
    pub(crate) fn new(s: &PtySession, selected: Option<u32>) -> Self {
        Self {
            num: s.num,
            pid: s.live_pid().map(Pid::from_u32),
            driver: s.kind,
            project: s.project_dir.clone(),
            id: s.resume_id.clone(),
            activity: s.activity,
            inspect: selected == Some(s.num),
            context_limit: s.context_limit,
            context_used: s.context_used,
        }
    }
}

#[derive(Default, Serialize)]
struct Resources {
    cpu: Option<f32>,
    memory: Option<u64>,
    processes: usize,
    uptime: Option<u64>,
}

#[derive(Serialize)]
struct Sample {
    num: u32,
    #[serde(flatten)]
    resources: Resources,
    #[serde(flatten)]
    activity: Activity,
    usage_owner: u32,
    usage: Option<Usage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    models: Vec<Usage>,
}

#[derive(Serialize)]
struct ContextSeries<'a> {
    num: u32,
    id: Option<String>,
    limit: Option<u64>,
    used: Option<u64>,
    points: Vec<&'a ContextPoint>,
}

#[derive(Serialize)]
struct Report<'a> {
    r#type: &'static str,
    sessions: Vec<Sample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<ContextSeries<'a>>,
}

#[derive(Default)]
struct Sampler {
    system: Option<System>,
    readers: HashMap<u32, UsageReader>,
    previous: HashMap<Pid, u64>,
}

impl Sampler {
    fn collect(&mut self, targets: Vec<Target>) -> Report<'_> {
        let mut children: HashMap<Pid, Vec<Pid>> = HashMap::new();
        let mut current = HashMap::new();
        if let Some(system) = self.system.as_mut()
            && targets.iter().any(|t| t.pid.is_some())
        {
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
            for (&pid, process) in system.processes() {
                if let Some(parent) = process.parent()
                    && let Some(owner) = system.process(parent)
                    && owner.start_time() <= process.start_time()
                {
                    children.entry(parent).or_default().push(pid);
                }
            }
        }
        self.readers
            .retain(|num, _| targets.iter().any(|t| t.num == *num));
        let mut sessions: Vec<Sample> = Vec::with_capacity(targets.len());
        let mut conversations = HashMap::new();
        let mut selected = None;
        for target in targets {
            let mut resources = Resources::default();
            if let Some(pid) = target.pid
                && let Some(system) = self.system.as_ref()
                && let Some(root) = system.process(pid)
            {
                resources.uptime = Some(root.run_time());
                let mut stack = vec![pid];
                let mut seen = HashSet::new();
                let mut cpu = 0.0;
                let mut memory = 0;
                while let Some(child) = stack.pop() {
                    if !seen.insert(child) {
                        continue;
                    }
                    let proc = &system.processes()[&child];
                    current.insert(child, proc.start_time());
                    memory += proc.memory();
                    if self.previous.get(&child) == Some(&proc.start_time()) {
                        cpu += proc.cpu_usage();
                    }
                    if let Some(descendants) = children.get(&child) {
                        stack.extend(descendants);
                    }
                }
                resources.processes = seen.len();
                resources.memory = Some(memory);
                // CPU is a delta: the first observation isn't an idle sample.
                if self.previous.get(&pid) == Some(&root.start_time()) {
                    resources.cpu = Some(cpu);
                }
            }
            // Two panes may resume the same conversation. Charge its usage once.
            let mut usage_owner = target.num;
            let mut models = Vec::new();
            let usage = target.id.as_ref().and_then(|id| {
                let index = *conversations
                    .entry((target.driver, id.clone()))
                    .or_insert(sessions.len());
                if let Some(first) = sessions.get(index) {
                    usage_owner = first.num;
                    return first.usage.clone();
                }
                let reader = self.readers.entry(target.num).or_default();
                let total = reader.read(target.driver, &target.project, id);
                models = reader.models();
                total
            });
            if target.inspect {
                selected = Some((target.num, target.id, usage_owner, target.context_limit, target.context_used));
            }
            sessions.push(Sample {
                num: target.num,
                resources,
                activity: target.activity,
                usage_owner,
                usage,
                models,
            });
        }
        self.previous = current;
        // Only send the requested timeline. A second pane on the same conversation
        // shares the first pane's reader, but keeps its own live window limits.
        let context = selected.map(|(num, id, owner, limit, used)| {
            let points = id.as_ref().and_then(|_| self.readers.get(&owner))
                .map(|reader| reader.context().collect()).unwrap_or_default();
            ContextSeries { num, id, limit, used, points }
        });
        Report {
            r#type: "metrics",
            sessions,
            context,
        }
    }
}

// Keep process enumeration and transcript I/O off both the PTY and hub locks.
// A stalled read can queue at most one request. Release OS handles when idle.
pub(crate) fn worker(bus: WsBroadcaster) -> std::io::Result<SyncSender<Vec<Target>>> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("mux-metrics".into())
        .spawn(move || {
            while let Ok(mut targets) = rx.recv() {
                let mut sampler = Sampler {
                    system: System::new().ok(),
                    ..Default::default()
                };
                loop {
                    if let Ok(json) = serde_json::to_string(&sampler.collect(targets)) {
                        bus.broadcast_text(json);
                    }
                    let Ok(next) = rx.recv_timeout(Duration::from_secs(10)) else {
                        break;
                    };
                    targets = next;
                }
            }
        })?;
    Ok(tx)
}
