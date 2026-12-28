use super::protocol::ENV_IPC_ADDR;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub const ENV_NAME_KEY: &str = "AGENT_MUX_NAME_KEY";
const TOOL: &str = "set_session_name";
pub(crate) const INSTRUCTIONS: &str = "At the start of the first task, call the Agent Mux set_session_name tool with a concise task title in the user's language. Rename only if the task changes substantially. Never include secrets. Respect manual titles.";
const MAX_TITLE: usize = 42;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameRequest {
    pub key: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub enum NameResult {
    Applied,
    Manual,
    Invalid,
    Unavailable,
    SaveFailed,
}

pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_TITLE && !name.contains(char::is_control)
}

// The capability is inherited by the MCP child, never supplied by the model. The
// hub looks up exactly one live PTY by capability, not by a caller-provided ID.
fn send_name(name: &str) -> Result<NameResult> {
    let addr: SocketAddr = std::env::var(ENV_IPC_ADDR)?.parse()?;
    ensure!(addr.ip().is_loopback(), "Expected local Agent Mux IPC");
    let req = NameRequest {
        key: std::env::var(ENV_NAME_KEY)?,
        name: name.to_owned(),
    };
    let timeout = Duration::from_secs(2);
    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    stream.set_write_timeout(Some(timeout))?;
    stream.set_read_timeout(Some(timeout))?;
    let mut bytes = serde_json::to_vec(&req)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    let mut line = String::new();
    BufReader::new(stream.take(256)).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

fn call(params: &Value) -> Value {
    let args = &params["arguments"];
    let name = args["name"].as_str().unwrap_or_default();
    let result = if !args.as_object().is_some_and(|obj| obj.len() == 1) || !valid_name(name) {
        NameResult::Invalid
    } else {
        send_name(name.trim()).unwrap_or(NameResult::Unavailable)
    };
    let (error, text) = match result {
        NameResult::Applied => (false, "Session name set."),
        NameResult::Manual => (
            false,
            "Unchanged: the user set a manual title. Do not retry.",
        ),
        NameResult::Invalid => (
            true,
            "Supply only name: a non-empty single line of up to 42 characters.",
        ),
        NameResult::Unavailable => (true, "Agent Mux session unavailable."),
        NameResult::SaveFailed => (true, "Could not save the session name."),
    };
    json!({"isError":error,"content":[{"type":"text","text":text}]})
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn respond(msg: &Value) -> Option<Value> {
    let method = msg["method"].as_str()?;
    let id = msg.get("id")?; // notifications (including initialized) have no response
    if msg["jsonrpc"] != "2.0" {
        return Some(error(id, -32600, "Invalid Request"));
    }
    let params = &msg["params"];
    let result = match method {
        "initialize" => {
            let version = match params["protocolVersion"].as_str() {
                Some(v @ ("2024-11-05" | "2025-03-26" | "2025-06-18")) => v,
                _ => "2025-11-25",
            };
            json!({
                "protocolVersion":version,"capabilities":{"tools":{}},
                "serverInfo":{"name":"agent-mux","version":env!("CARGO_PKG_VERSION")},
                "instructions":INSTRUCTIONS
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":[{
            "name":TOOL,"description":"Set this Agent Mux pane's task title. Use a short, non-sensitive title in the user's language.",
            "inputSchema":{"type":"object","properties":{"name":{"type":"string","minLength":1,"maxLength":MAX_TITLE}},"required":["name"],"additionalProperties":false},
            "annotations":{"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
        }]}),
        "tools/call" if params["name"] == TOOL => call(params),
        "tools/call" => return Some(error(id, -32602, "Unknown tool")),
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn serve() -> Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let reply = match serde_json::from_str(&line) {
            Ok(msg) => respond(&msg),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply {
            serde_json::to_writer(&mut output, &reply)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}
