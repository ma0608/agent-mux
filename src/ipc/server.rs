use crate::drivers;
use super::mcp::{NameRequest, NameResult};
use crate::ipc::protocol::{
    AgentKind, HookLogEntry, HookWireMessage, ENV_DRIVER, ENV_IPC_ADDR, ENV_IPC_TOKEN,
    ENV_SESSION_ID,
};
use anyhow::{Context, Result};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct IpcServer {
    addr: SocketAddr,
    token: String,
    shutdown: Arc<AtomicBool>,
}

impl IpcServer {
    pub(crate) fn start<F, N>(on_hook: F, on_name: N) -> Result<Self>
    where
        F: Fn(HookLogEntry) + Send + 'static,
        N: Fn(NameRequest) -> NameResult + Send + 'static,
    {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).context("Failed to bind local Hook IPC socket")?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(false)?;

        let token = generate_session_token();
        let token_clone = token.clone();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_flag = Arc::clone(&shutdown);

        thread::Builder::new()
            .name("agent-mux-ipc".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if shutdown_flag.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(stream) = stream else {
                        continue;
                    };
                    let _ = handle_client(stream, &token_clone, &on_hook, &on_name);
                }
            })
            .context("Failed to spawn IPC listener thread")?;

        Ok(Self {
            addr,
            token,
            shutdown,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(20));
    }
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Request {
    Hook(HookWireMessage),
    Name(NameRequest),
}

fn handle_client(
    mut stream: TcpStream,
    expected_token: &str,
    on_hook: &impl Fn(HookLogEntry),
    on_name: &impl Fn(NameRequest) -> NameResult,
) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut reader = BufReader::new((&stream).take(512 * 1024));
    let mut line = String::new();
    let bytes = reader.read_line(&mut line)?;
    if bytes == 0 {
        return Ok(());
    }
    match serde_json::from_str(line.trim())? {
        Request::Hook(msg) => {
            if constant_time_eq(msg.token.as_bytes(), expected_token.as_bytes()) {
                on_hook(drivers::normalize_hook_message(msg));
            }
        }
        Request::Name(req) => {
            stream.set_write_timeout(Some(Duration::from_millis(500)))?;
            serde_json::to_writer(&mut stream, &on_name(req))?;
            stream.write_all(b"\n")?;
        }
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn generate_session_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u128(now);
    h1.write_u32(pid);
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(h1.finish().rotate_left(17));
    format!("{:016x}{:016x}", h1.finish(), h2.finish())
}

/// Fast synchronous CLI entrypoint for `agent-mux hook emit ...`.
/// Never fails with a non-zero exit code on network/parse glitches so host agents are never blocked.
pub fn run_hook_cli(args: &[String]) -> i32 {
    let _ = try_emit_hook(args);
    if args.windows(2).any(|pair| pair == ["--driver", "agy"]) {
        // A telemetry failure must never authorize, deny, or retry an action.
        let _ = std::io::stdout().write_all(b"{}\n");
    }
    0
}

fn try_emit_hook(args: &[String]) -> Result<()> {
    let mut addr_str = std::env::var(ENV_IPC_ADDR).unwrap_or_default();
    let mut token = std::env::var(ENV_IPC_TOKEN).unwrap_or_default();
    let mut session_id = std::env::var(ENV_SESSION_ID).unwrap_or_default();
    let mut driver = std::env::var(ENV_DRIVER)
        .map(|s| AgentKind::from_str_loose(&s))
        .unwrap_or(AgentKind::Shell);
    let mut event_hint: Option<String> = None;
    let mut positional_payload: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "emit" => {
                i += 1;
            }
            "--driver" | "-d" if i + 1 < args.len() => {
                driver = AgentKind::from_str_loose(&args[i + 1]);
                i += 2;
            }
            "--event" | "-e" if i + 1 < args.len() => {
                event_hint = Some(args[i + 1].clone());
                i += 2;
            }
            "--session" | "-s" if i + 1 < args.len() => {
                session_id = args[i + 1].clone();
                i += 2;
            }
            "--addr" if i + 1 < args.len() => {
                addr_str = args[i + 1].clone();
                i += 2;
            }
            "--token" if i + 1 < args.len() => {
                token = args[i + 1].clone();
                i += 2;
            }
            "--payload" if i + 1 < args.len() => {
                positional_payload = Some(args[i + 1].clone());
                i += 2;
            }
            other if !other.starts_with('-') => {
                positional_payload = Some(other.to_string());
                i += 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    if addr_str.is_empty() || token.is_empty() || session_id.is_empty() {
        return Ok(());
    }

    let raw_payload = if driver == AgentKind::Agy {
        match positional_payload {
            Some(p) => drivers::agy::compact(p.as_bytes())?,
            None if !std::io::stdin().is_terminal() => drivers::agy::compact(std::io::stdin().lock())?,
            None => return Ok(()),
        }
    } else if let Some(p) = positional_payload {
        p
    } else if !std::io::stdin().is_terminal() {
        let mut buf = String::new();
        let _ = std::io::stdin().take(256 * 1024).read_to_string(&mut buf);
        buf
    } else {
        String::new()
    };

    let addr: SocketAddr = addr_str.parse()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))?;
    stream.set_write_timeout(Some(Duration::from_millis(250)))?;

    let wire = HookWireMessage {
        token,
        session_id,
        driver,
        event_hint,
        raw_payload,
    };
    let mut encoded = serde_json::to_vec(&wire)?;
    encoded.push(b'\n');
    stream.write_all(&encoded)?;
    stream.flush()?;
    Ok(())
}

pub fn format_hms_now() -> String {
    // Civil local-ish wall clock HH:MM:SS without pulling chrono/time crates
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let day_secs = secs % 86_400;
    let h = day_secs / 3600;
    let m = (day_secs % 3600) / 60;
    let s = day_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}
