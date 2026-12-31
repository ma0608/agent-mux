use crate::hub::{ClientCommand, MuxHub, WsOutFrame};
use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use sha1::{Digest, Sha1};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

const ASSET_INDEX_HTML: &[u8] = include_bytes!("../assets/index.html");
const ASSET_APP_CSS: &[u8] = include_bytes!("../assets/app.css");
const ASSET_APP_JS: &[u8] = include_bytes!("../assets/app.js");
const ASSET_XTERM_CSS: &[u8] = include_bytes!("../assets/vendor/xterm.css");
const ASSET_XTERM_JS: &[u8] = include_bytes!("../assets/vendor/xterm.js");
const ASSET_ADDON_FIT_JS: &[u8] = include_bytes!("../assets/vendor/addon-fit.js");
const ASSET_ADDON_UNICODE11_JS: &[u8] = include_bytes!("../assets/vendor/addon-unicode11.js");
const ASSET_NERD_FONT_WOFF2: &[u8] = include_bytes!("../assets/vendor/PureNerdFont.woff2");
const ASSET_ICON_64_PNG: &[u8] = include_bytes!("../assets/icon-64.png");
const ASSET_ICON_256_PNG: &[u8] = include_bytes!("../assets/icon-256.png");

pub struct UiServer {
    addr: SocketAddr,
    token: String,
}

impl UiServer {
    pub fn start(hub: MuxHub) -> Result<Self> {
        let port = std::env::var("AGENT_MUX_UI_PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        let listener =
            TcpListener::bind(("127.0.0.1", port)).context("Failed to bind UI loopback server")?;
        let addr = listener.local_addr()?;
        let token = std::env::var("AGENT_MUX_UI_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(generate_ui_token);

        let token_clone = token.clone();
        thread::Builder::new()
            .name("ui-http-ws-server".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    let Ok(stream) = incoming else {
                        continue;
                    };
                    let _ = stream.set_nodelay(true);
                    let tok = token_clone.clone();
                    let hub_ref = hub.clone();
                    thread::spawn(move || {
                        let _ = handle_connection(stream, &tok, hub_ref);
                    });
                }
            })
            .context("Failed to spawn UI server thread")?;

        Ok(Self { addr, token })
    }

    pub fn launch_url(&self) -> String {
        format!("http://{}/?token={}", self.addr, self.token)
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

fn handle_connection(stream: TcpStream, expected_token: &str, hub: MuxHub) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let raw_target = parts[1];
    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let mut is_ws_upgrade = false;
    let mut ws_key: Option<String> = None;
    let mut cookie_header: Option<String> = None;

    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, val)) = line.split_once(':') {
            let name_lower = name.trim().to_ascii_lowercase();
            let val_trimmed = val.trim();
            match name_lower.as_str() {
                "upgrade" if val_trimmed.eq_ignore_ascii_case("websocket") => {
                    is_ws_upgrade = true;
                }
                "sec-websocket-key" => {
                    ws_key = Some(val_trimmed.to_string());
                }
                "cookie" => {
                    cookie_header = Some(val_trimmed.to_string());
                }
                _ => {}
            }
        }
    }

    let authed = query_has_token(query, expected_token)
        || cookie_has_token(cookie_header.as_deref(), expected_token);

    if is_ws_upgrade && path == "/ws" {
        if !authed {
            write_http_response(stream, "403 Forbidden", "text/plain", b"Forbidden", None)?;
            return Ok(());
        }
        let Some(sec_key) = ws_key else {
            return Ok(());
        };
        return serve_websocket(reader, stream, &sec_key, hub);
    }

    if method != "GET" {
        write_http_response(
            stream,
            "405 Method Not Allowed",
            "text/plain",
            b"Method Not Allowed",
            None,
        )?;
        return Ok(());
    }

    if !authed {
        write_http_response(
            stream,
            "403 Forbidden",
            "text/plain",
            b"Invalid session token",
            None,
        )?;
        return Ok(());
    }

    let set_cookie = if path == "/" {
        Some(format!(
            "mux_tok={expected_token}; Path=/; HttpOnly; SameSite=Strict"
        ))
    } else {
        None
    };

    match path {
        "/api/files" => {
            // Check against the live selection; never use a client-supplied root.
            // Release the hub lock before directory traversal or symbol lookup.
            let root = hub.selected_project_dir();
            let project = url::form_urlencoded::parse(query.as_bytes())
                .find(|(key, _)| key == "project")
                .map(|(_, value)| value);
            let result = match (root, project) {
                (Some(root), Some(name)) if root.to_string_lossy() == name => {
                    crate::project_files::request(&root, query)
                }
                _ => Err("project_changed"),
            };
            let body = result.unwrap_or_else(|error| serde_json::json!({ "error": error }));
            write_http_response(stream, "200 OK", "application/json", &serde_json::to_vec(&body)?, None)
        }
        "/files.css" => write_http_response(
            stream, "200 OK", "text/css; charset=utf-8", include_bytes!("../assets/files.css"), None,
        ),
        "/context.css" => write_http_response(
            stream, "200 OK", "text/css; charset=utf-8", include_bytes!("../assets/context.css"), None,
        ),
        "/context.js" | "/files.js" | "/file-renderer.js" | "/vendor/highlight.min.js"
        | "/vendor/mermaid.min.js" | "/vendor/mermaid-hand-drawn.min.js"
        | "/vendor/markdown-it.min.js" => {
            let script: &[u8] = match path {
                "/context.js" => include_bytes!("../assets/context.js"),
                "/files.js" => include_bytes!("../assets/files.js"),
                "/file-renderer.js" => include_bytes!("../assets/file-renderer.js"),
                "/vendor/highlight.min.js" => include_bytes!("../assets/vendor/highlight.min.js"),
                "/vendor/mermaid.min.js" => include_bytes!("../assets/vendor/mermaid.min.js"),
                "/vendor/mermaid-hand-drawn.min.js" => include_bytes!("../assets/vendor/mermaid-hand-drawn.min.js"),
                _ => include_bytes!("../assets/vendor/markdown-it.min.js"),
            };
            write_http_response(stream, "200 OK", "application/javascript; charset=utf-8", script, None)
        }
        "/" | "/index.html" => write_http_response(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            ASSET_INDEX_HTML,
            set_cookie.as_deref(),
        ),
        "/app.css" => write_http_response(
            stream,
            "200 OK",
            "text/css; charset=utf-8",
            ASSET_APP_CSS,
            None,
        ),
        "/app.js" => write_http_response(
            stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            ASSET_APP_JS,
            None,
        ),
        "/vendor/xterm.css" => write_http_response(
            stream,
            "200 OK",
            "text/css; charset=utf-8",
            ASSET_XTERM_CSS,
            None,
        ),
        "/vendor/xterm.js" => write_http_response(
            stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            ASSET_XTERM_JS,
            None,
        ),
        "/vendor/addon-fit.js" => write_http_response(
            stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            ASSET_ADDON_FIT_JS,
            None,
        ),
        "/vendor/addon-unicode11.js" => write_http_response(
            stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            ASSET_ADDON_UNICODE11_JS,
            None,
        ),
        "/vendor/PureNerdFont.woff2" => write_http_response(
            stream,
            "200 OK",
            "font/woff2",
            ASSET_NERD_FONT_WOFF2,
            None,
        ),
        "/icon.png" => write_http_response(
            stream,
            "200 OK",
            "image/png",
            ASSET_ICON_64_PNG,
            None,
        ),
        "/icon-256.png" => write_http_response(
            stream,
            "200 OK",
            "image/png",
            ASSET_ICON_256_PNG,
            None,
        ),
        _ => write_http_response(stream, "404 Not Found", "text/plain", b"Not Found", None),
    }
}

fn write_http_response(
    mut stream: TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    set_cookie: Option<&str>,
) -> Result<()> {
    let cookie_line = set_cookie
        .map(|c| format!("Set-Cookie: {c}\r\n"))
        .unwrap_or_default();
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{cookie_line}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    Ok(())
}

fn serve_websocket(
    mut reader: BufReader<TcpStream>,
    mut write_stream: TcpStream,
    sec_key: &str,
    hub: MuxHub,
) -> Result<()> {
    let accept_val = derive_ws_accept(sec_key);
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept_val}\r\n\r\n"
    );
    write_stream.write_all(handshake.as_bytes())?;
    write_stream.flush()?;

    let (tx, rx) = mpsc::channel::<WsOutFrame>();

    // Queue initial UI snapshot + active PTY histories BEFORE registering live broadcasts
    for frame in hub.initial_client_frames() {
        let _ = tx.send(frame);
    }
    hub.broadcaster().register_sender(tx.clone());

    // Dedicated writer thread (zero lock contention with reader!)
    thread::Builder::new()
        .name("ws-client-writer".into())
        .spawn(move || {
            let mut writer = BufWriter::new(write_stream);
            while let Ok(frame) = rx.recv() {
                let res = match frame {
                    WsOutFrame::Text(s) => write_ws_frame(&mut writer, 0x1, s.as_bytes()),
                    WsOutFrame::Binary(b) => write_ws_frame(&mut writer, 0x2, &b),
                    WsOutFrame::Pong(p) => write_ws_frame(&mut writer, 0xA, &p),
                };
                if res.is_err() {
                    break;
                }
            }
        })?;

    // Dedicated reader loop decoding RFC 6455 client frames
    let mut message_buf = Vec::new();
    let mut message_opcode = 0u8;

    loop {
        let mut hdr = [0u8; 2];
        if reader.read_exact(&mut hdr).is_err() {
            break;
        }
        let fin = (hdr[0] & 0x80) != 0;
        let opcode = hdr[0] & 0x0F;
        let masked = (hdr[1] & 0x80) != 0;
        let mut len = (hdr[1] & 0x7F) as usize;

        if len == 126 {
            let mut ext = [0u8; 2];
            reader.read_exact(&mut ext)?;
            len = u16::from_be_bytes(ext) as usize;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            reader.read_exact(&mut ext)?;
            len = (u64::from_be_bytes(ext) as usize).min(4 * 1024 * 1024);
        }

        if len > 4 * 1024 * 1024 {
            break;
        }

        let mut mask = [0u8; 4];
        if masked {
            reader.read_exact(&mut mask)?;
        }

        let mut payload = vec![0u8; len];
        if len > 0 {
            reader.read_exact(&mut payload)?;
            if masked {
                for (i, byte) in payload.iter_mut().enumerate() {
                    *byte ^= mask[i & 3];
                }
            }
        }

        match opcode {
            0x8 => break, // Close
            0x9 => {
                // Ping -> Pong
                let _ = tx.send(WsOutFrame::Pong(payload));
            }
            0xA => {} // Pong
            0x0 => {
                // Continuation
                if message_buf.len() + payload.len() <= 4 * 1024 * 1024 {
                    message_buf.extend_from_slice(&payload);
                }
                if fin {
                    dispatch_ws_message(message_opcode, &message_buf, &hub);
                    message_buf.clear();
                }
            }
            0x1 | 0x2 => {
                if fin {
                    dispatch_ws_message(opcode, &payload, &hub);
                } else {
                    message_opcode = opcode;
                    message_buf.clear();
                    message_buf.extend_from_slice(&payload);
                }
            }
            _ => {}
        }
    }

    Ok(())
}

fn dispatch_ws_message(opcode: u8, payload: &[u8], hub: &MuxHub) {
    match opcode {
        0x2 => {
            // Binary PTY input: `[0x02, session_num_be32, ...raw_bytes]`
            if payload.len() > 5 && payload[0] == 0x02 {
                let s_num = u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]);
                hub.handle_pty_input(s_num, &payload[5..]);
            }
        }
        0x1 => {
            if let Ok(text) = std::str::from_utf8(payload)
                && let Ok(cmd) = serde_json::from_str::<ClientCommand>(text)
            {
                hub.handle_command(cmd);
            }
        }
        _ => {}
    }
}

fn write_ws_frame<W: Write>(writer: &mut W, opcode: u8, payload: &[u8]) -> Result<()> {
    let first = 0x80 | (opcode & 0x0F);
    writer.write_all(&[first])?;
    let len = payload.len();
    if len < 126 {
        writer.write_all(&[len as u8])?;
    } else if len <= 65_535 {
        writer.write_all(&[126])?;
        writer.write_all(&(len as u16).to_be_bytes())?;
    } else {
        writer.write_all(&[127])?;
        writer.write_all(&(len as u64).to_be_bytes())?;
    }
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

fn derive_ws_accept(sec_key: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(sec_key.trim().as_bytes());
    hasher.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    BASE64_STD.encode(hasher.finalize())
}

fn query_has_token(query: &str, expected: &str) -> bool {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == "token"
            && v == expected
        {
            return true;
        }
    }
    false
}

fn cookie_has_token(cookie_hdr: Option<&str>, expected: &str) -> bool {
    let Some(hdr) = cookie_hdr else {
        return false;
    };
    for part in hdr.split(';') {
        if let Some((k, v)) = part.trim().split_once('=')
            && k.trim() == "mux_tok"
            && v.trim() == expected
        {
            return true;
        }
    }
    false
}

fn generate_ui_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u128(now);
    h1.write_u32(std::process::id());
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(h1.finish().rotate_right(19));
    format!("{:016x}{:016x}", h1.finish(), h2.finish())
}
