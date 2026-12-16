//! Foreground loopback bridge for the unchanged Revision 7 preview.
//! This development bridge is not an authenticated production GUI service.
use crate::local_model::{self, LocalModel, MAX_PROMPT};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

const PREVIEW: &str = include_str!("../../../ui-preview/LardOS-Dev0.0.01.html");
const BRIDGE: &str = include_str!("local_ui.js");
const MAX_CONNECTIONS: usize = 16;

#[derive(Default)]
struct Gate {
    stopped: bool,
    active: Option<Arc<AtomicBool>>,
}

struct ConnectionGuard(Arc<AtomicUsize>);
impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn token() -> io::Result<String> {
    let mut bytes = [0; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'\r\n\r\n{body}", body.len())
}

fn handle(mut stream: TcpStream, host: &str, secret: &str, gate: &Mutex<Gate>) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut header = Vec::new();
    let mut byte = [0];
    while !header.ends_with(b"\r\n\r\n") {
        if header.len() >= 8192 {
            return reply(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "Invalid request",
            );
        }
        stream.read_exact(&mut byte)?;
        header.push(byte[0]);
    }
    let header = std::str::from_utf8(&header).map_err(|_| io::Error::other("invalid headers"))?;
    let mut lines = header.split("\r\n");
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("");
    let path = first.next().unwrap_or("");
    let mut request_host = None;
    let mut origin = None;
    let mut supplied = None;
    let mut length = None;
    for line in lines.filter(|line| !line.is_empty()) {
        let Some((key, value)) = line.split_once(':') else {
            return reply(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "Invalid headers",
            );
        };
        let value = value.trim();
        let slot = if key.eq_ignore_ascii_case("host") {
            &mut request_host
        } else if key.eq_ignore_ascii_case("origin") {
            &mut origin
        } else if key.eq_ignore_ascii_case("x-lardos-session") {
            &mut supplied
        } else if key.eq_ignore_ascii_case("content-length") {
            &mut length
        } else if key.eq_ignore_ascii_case("transfer-encoding") {
            return reply(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "Unsupported transfer encoding",
            );
        } else {
            continue;
        };
        if slot.replace(value).is_some() {
            return reply(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "Duplicate header",
            );
        }
    }
    if request_host != Some(host) {
        return reply(&mut stream, "403 Forbidden", "text/plain", "Invalid host");
    }
    if method == "GET" && path == "/" {
        let script = BRIDGE.replace("__SESSION_TOKEN__", secret);
        // The frozen preview forbids connections. Permit same-origin bridge calls
        // only in the served copy, leaving the archived HTML byte-identical.
        let page = PREVIEW
            .replace(
                "script-src 'unsafe-inline'; base-uri",
                "script-src 'unsafe-inline'; connect-src 'self'; base-uri",
            )
            .replace("</body>", &format!("<script>{script}</script></body>"));
        return reply(&mut stream, "200 OK", "text/html; charset=utf-8", &page);
    }
    let expected_origin = format!("http://{host}");
    if method != "POST" || origin != Some(expected_origin.as_str()) || supplied != Some(secret) {
        return reply(&mut stream, "403 Forbidden", "text/plain", "Request denied");
    }
    let size = match length.unwrap_or("0").parse::<usize>() {
        Ok(size) if size <= MAX_PROMPT + 512 => size,
        _ => {
            return reply(
                &mut stream,
                "413 Payload Too Large",
                "text/plain",
                "Request too large",
            )
        }
    };
    let mut body = vec![0; size];
    stream.read_exact(&mut body)?;
    let body = match String::from_utf8(body) {
        Ok(body) => body,
        Err(_) => {
            return reply(
                &mut stream,
                "400 Bad Request",
                "text/plain",
                "Invalid UTF-8",
            )
        }
    };
    match path {
        "/api/models" if body.is_empty() => match local_model::list() {
            Ok(models) => {
                let rows = models
                    .iter()
                    .map(|m| {
                        format!(
                            "{{\"name\":{},\"digest\":{}}}",
                            local_model::quote(&m.name),
                            local_model::quote(&m.digest)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                reply(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    &format!("[{rows}]"),
                )
            }
            Err(error) => reply(
                &mut stream,
                "503 Service Unavailable",
                "text/plain",
                &error.to_string(),
            ),
        },
        "/api/stop" if body.is_empty() => {
            let mut state = gate
                .lock()
                .map_err(|_| io::Error::other("gate unavailable"))?;
            state.stopped = true;
            if let Some(cancel) = &state.active {
                cancel.store(true, Ordering::Release);
            }
            reply(&mut stream, "200 OK", "text/plain", "Stopped")
        }
        "/api/generate" => {
            let mut parts = body.splitn(3, '\n');
            let model = LocalModel {
                name: parts.next().unwrap_or("").to_owned(),
                digest: parts.next().unwrap_or("").to_owned(),
            };
            let prompt = parts.next().unwrap_or("");
            let cancel = Arc::new(AtomicBool::new(false));
            {
                let mut state = gate
                    .lock()
                    .map_err(|_| io::Error::other("gate unavailable"))?;
                if state.stopped || state.active.is_some() {
                    return reply(
                        &mut stream,
                        "409 Conflict",
                        "text/plain",
                        "Controller stopped or busy",
                    );
                }
                state.active = Some(Arc::clone(&cancel));
            }
            let result = local_model::generate_cancellable(&model, prompt, &cancel);
            let mut state = gate
                .lock()
                .map_err(|_| io::Error::other("gate unavailable"))?;
            state.active = None;
            if state.stopped || cancel.load(Ordering::Acquire) {
                return reply(&mut stream, "409 Conflict", "text/plain", "Stopped");
            }
            drop(state);
            match result {
                Ok(text) => reply(&mut stream, "200 OK", "text/plain; charset=utf-8", &text),
                Err(error) => reply(
                    &mut stream,
                    "503 Service Unavailable",
                    "text/plain",
                    &error.to_string(),
                ),
            }
        }
        _ => reply(
            &mut stream,
            "404 Not Found",
            "text/plain",
            "Unknown operation",
        ),
    }
}

/// Run until interrupted. Only loopback connections are accepted.
pub fn serve() -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let host = listener.local_addr()?.to_string();
    let secret = token()?;
    let gate = Arc::new(Mutex::new(Gate::default()));
    let count = Arc::new(AtomicUsize::new(0));
    println!("LardOS graphical prototype http://{host}/#workspace");
    println!("Press Ctrl+C here to close the interface.");
    for connection in listener.incoming() {
        let stream = connection?;
        if count.fetch_add(1, Ordering::AcqRel) >= MAX_CONNECTIONS {
            count.fetch_sub(1, Ordering::AcqRel);
            continue;
        }
        let guard = ConnectionGuard(Arc::clone(&count));
        let gate = Arc::clone(&gate);
        let host = host.clone();
        let secret = secret.clone();
        thread::spawn(move || {
            let _guard = guard;
            if let Err(error) = handle(stream, &host, &secret, &gate) {
                eprintln!("Graphical connection closed: {error}");
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_rejects_cross_origin_and_latches_stop() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let active = Arc::new(AtomicBool::new(false));
        let gate = Arc::new(Mutex::new(Gate {
            stopped: false,
            active: Some(Arc::clone(&active)),
        }));
        let server_gate = Arc::clone(&gate);
        let server_host = host.clone();
        let server = thread::spawn(move || {
            for _ in 0..3 {
                let (stream, _) = listener.accept().unwrap();
                handle(stream, &server_host, "test-token", &server_gate).unwrap();
            }
        });
        for (origin, expected) in [
            ("http://evil.invalid".to_owned(), "403"),
            (format!("http://{host}"), "200"),
        ] {
            let mut stream = TcpStream::connect(&host).unwrap();
            write!(stream, "POST /api/stop HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nX-LardOS-Session: test-token\r\nContent-Length: 0\r\n\r\n").unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            assert!(response.starts_with(&format!("HTTP/1.1 {expected}")));
        }
        assert!(active.load(Ordering::Acquire));
        let mut stream = TcpStream::connect(&host).unwrap();
        write!(stream, "POST /api/generate HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nX-LardOS-Session: test-token\r\nContent-Length: 0\r\n\r\n").unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 409"));
        server.join().unwrap();
        assert!(gate.lock().unwrap().stopped);
    }

    #[test]
    fn token_is_random_hex() {
        let first = token().unwrap();
        assert_eq!(first.len(), 64);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, token().unwrap());
    }
}
