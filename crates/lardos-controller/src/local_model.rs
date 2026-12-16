//! Manually invoked, bounded text inference through a trusted local Ollama server.
//! The server is an existing host service. No model pulls or tool calls are supported.
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::{Duration, Instant},
};

const ADDRESS: SocketAddr = SocketAddr::V4(std::net::SocketAddrV4::new(Ipv4Addr::LOCALHOST, 11434));
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
pub const MAX_PROMPT: usize = 16 * 1024;
const TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalModel {
    pub name: String,
    pub digest: String,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// A bounded JSON reader keeps the workspace dependency set unchanged.
#[derive(Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number,
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub(crate) fn field(&self, name: &str) -> Option<&Json> {
        match self {
            Self::Object(map) => map.get(name),
            _ => None,
        }
    }

    pub(crate) fn string(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    fn local_metadata(&self) -> bool {
        ["remote_model", "remote_host"]
            .iter()
            .all(|key| matches!(self.field(key), None | Some(Self::Null)))
    }
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> io::Result<Json> {
        let mut reader = Self { bytes, pos: 0 };
        let value = reader.value(0)?;
        reader.space();
        if reader.pos != bytes.len() {
            return Err(invalid("trailing JSON data"));
        }
        Ok(value)
    }

    fn space(&mut self) {
        while self
            .bytes
            .get(self.pos)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.pos += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&byte) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn literal(&mut self, literal: &[u8]) -> io::Result<()> {
        if self.bytes.get(self.pos..self.pos + literal.len()) == Some(literal) {
            self.pos += literal.len();
            Ok(())
        } else {
            Err(invalid("invalid JSON literal"))
        }
    }

    fn hex4(&mut self) -> io::Result<u16> {
        let bytes = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| invalid("short JSON escape"))?;
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("invalid JSON escape"))?;
        if !bytes.iter().all(u8::is_ascii_hexdigit) {
            return Err(invalid("invalid JSON escape"));
        }
        self.pos += 4;
        u16::from_str_radix(text, 16).map_err(|_| invalid("invalid JSON escape"))
    }

    fn string(&mut self) -> io::Result<String> {
        if !self.take(b'"') {
            return Err(invalid("expected JSON string"));
        }
        let mut out = Vec::new();
        loop {
            let byte = *self
                .bytes
                .get(self.pos)
                .ok_or_else(|| invalid("unterminated JSON string"))?;
            self.pos += 1;
            match byte {
                b'"' => return String::from_utf8(out).map_err(|_| invalid("invalid UTF-8")),
                0..=31 => return Err(invalid("control in JSON string")),
                b'\\' => {
                    let escape = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| invalid("short JSON escape"))?;
                    self.pos += 1;
                    match escape {
                        b'"' | b'\\' | b'/' => out.push(escape),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let scalar = if (0xd800..=0xdbff).contains(&first) {
                                self.literal(b"\\u")?;
                                let second = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&second) {
                                    return Err(invalid("invalid surrogate pair"));
                                }
                                0x10000 + ((u32::from(first) - 0xd800) << 10) + u32::from(second)
                                    - 0xdc00
                            } else {
                                u32::from(first)
                            };
                            let ch = char::from_u32(scalar)
                                .ok_or_else(|| invalid("invalid Unicode scalar"))?;
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => return Err(invalid("invalid JSON escape")),
                    }
                }
                _ => out.push(byte),
            }
        }
    }

    fn value(&mut self, depth: usize) -> io::Result<Json> {
        if depth > 64 {
            return Err(invalid("JSON nesting limit exceeded"));
        }
        self.space();
        match self.bytes.get(self.pos).copied() {
            Some(b'"') => self.string().map(Json::String),
            Some(b'n') => {
                self.literal(b"null")?;
                Ok(Json::Null)
            }
            Some(b't') => {
                self.literal(b"true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal(b"false")?;
                Ok(Json::Bool(false))
            }
            Some(b'[') => {
                self.pos += 1;
                self.space();
                let mut values = Vec::new();
                if !self.take(b']') {
                    loop {
                        values.push(self.value(depth + 1)?);
                        self.space();
                        if self.take(b']') {
                            break;
                        }
                        if !self.take(b',') {
                            return Err(invalid("invalid JSON array"));
                        }
                    }
                }
                Ok(Json::Array(values))
            }
            Some(b'{') => {
                self.pos += 1;
                self.space();
                let mut values = BTreeMap::new();
                if !self.take(b'}') {
                    loop {
                        self.space();
                        let key = self.string()?;
                        self.space();
                        if !self.take(b':') {
                            return Err(invalid("invalid JSON object"));
                        }
                        let value = self.value(depth + 1)?;
                        if values.insert(key, value).is_some() {
                            return Err(invalid("duplicate JSON key"));
                        }
                        self.space();
                        if self.take(b'}') {
                            break;
                        }
                        if !self.take(b',') {
                            return Err(invalid("invalid JSON object"));
                        }
                    }
                }
                Ok(Json::Object(values))
            }
            Some(b'-' | b'0'..=b'9') => {
                let start = self.pos;
                while self
                    .bytes
                    .get(self.pos)
                    .is_some_and(|b| b"0123456789-+.eE".contains(b))
                {
                    self.pos += 1;
                }
                let number = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| invalid("invalid number"))?;
                if number.parse::<f64>().is_err() {
                    return Err(invalid("invalid number"));
                }
                Ok(Json::Number)
            }
            _ => Err(invalid("invalid JSON value")),
        }
    }
}

pub(crate) fn quote(value: &str) -> String {
    let mut result = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            c if c <= '\u{1f}' => result.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => result.push(c),
        }
    }
    result.push('"');
    result
}

fn decode_chunks(mut data: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = data
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or_else(|| invalid("invalid HTTP chunk"))?;
        let line = std::str::from_utf8(&data[..end]).map_err(|_| invalid("invalid HTTP chunk"))?;
        let size = usize::from_str_radix(line.split(';').next().unwrap_or(""), 16)
            .map_err(|_| invalid("invalid HTTP chunk size"))?;
        data = &data[end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if size > MAX_RESPONSE - out.len()
            || data.len() < size + 2
            || &data[size..size + 2] != b"\r\n"
        {
            return Err(invalid("invalid or oversized HTTP chunk"));
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size + 2..];
    }
}

fn response_body(response: &[u8]) -> io::Result<Vec<u8>> {
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| invalid("invalid HTTP response"))?;
    let headers =
        std::str::from_utf8(&response[..split]).map_err(|_| invalid("invalid HTTP headers"))?;
    let mut lines = headers.split("\r\n");
    let status = lines.next().unwrap_or("");
    if !status.split_whitespace().nth(1).is_some_and(|s| s == "200") {
        return Err(io::Error::other("local model server returned an error"));
    }
    let mut chunked = false;
    let mut length = None;
    for line in lines {
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| invalid("invalid HTTP header"))?;
        if key.eq_ignore_ascii_case("transfer-encoding") {
            if !value.trim().eq_ignore_ascii_case("chunked") {
                return Err(invalid("unsupported transfer encoding"));
            }
            chunked = true;
        }
        if key.eq_ignore_ascii_case("content-length") {
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| invalid("invalid content length"))?,
            );
        }
    }
    let body = &response[split + 4..];
    if chunked {
        return decode_chunks(body);
    }
    if length.is_some_and(|n| n != body.len()) {
        return Err(invalid("incomplete HTTP body"));
    }
    Ok(body.to_vec())
}

fn request_cancellable(
    address: SocketAddr,
    path: &str,
    body: Option<&str>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Json> {
    if cancel.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire)) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "local inference stopped",
        ));
    }
    if address.ip() != Ipv4Addr::LOCALHOST {
        return Err(invalid("only the IPv4 loopback server is permitted"));
    }
    let deadline = Instant::now() + TIMEOUT;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    if cancel.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire)) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "local inference stopped",
        ));
    }
    let payload = body.unwrap_or("");
    let method = if body.is_some() { "POST" } else { "GET" };
    write!(stream, "{method} {path} HTTP/1.0\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", payload.len())?;
    stream.write_all(payload.as_bytes())?;
    let mut response = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::TimedOut, "local inference deadline exceeded")
            })?;
        if cancel.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire)) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "local inference stopped",
            ));
        }
        stream.set_read_timeout(Some(if cancel.is_some() {
            remaining.min(Duration::from_millis(200))
        } else {
            remaining
        }))?;
        let count = match stream.read(&mut buffer) {
            Err(error)
                if cancel.is_some()
                    && matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
            {
                continue
            }
            result => result?,
        };
        if count == 0 {
            break;
        }
        if response.len() + count > MAX_RESPONSE {
            return Err(invalid("local response too large"));
        }
        response.extend_from_slice(&buffer[..count]);
    }
    Reader::parse(&response_body(&response)?)
}

pub(crate) fn valid_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 200 || name.to_ascii_lowercase().contains("cloud") {
        return false;
    }
    let (path, tag) = name
        .rsplit_once(':')
        .map_or((name, None), |(p, t)| (p, Some(t)));
    let valid_part = |part: &str| {
        part.as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    path.split('/').all(valid_part) && tag.is_none_or(valid_part)
}

pub(crate) fn valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
}

fn models_at(
    address: SocketAddr,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Vec<LocalModel>> {
    let data = request_cancellable(address, "/api/tags", None, cancel)?;
    let Some(Json::Array(models)) = data.field("models") else {
        return Err(invalid("invalid model list"));
    };
    let mut result = Vec::new();
    for model in models {
        let Some(name) = model.field("name").and_then(Json::string) else {
            continue;
        };
        let Some(digest) = model.field("digest").and_then(Json::string) else {
            continue;
        };
        let format = model
            .field("details")
            .and_then(|d| d.field("format"))
            .and_then(Json::string);
        if valid_name(name)
            && valid_digest(digest)
            && model.local_metadata()
            && format == Some("gguf")
        {
            result.push(LocalModel {
                name: name.to_owned(),
                digest: digest.to_ascii_lowercase(),
            });
        }
    }
    Ok(result)
}

pub fn list() -> io::Result<Vec<LocalModel>> {
    models_at(ADDRESS, None)
}

fn verify(
    address: SocketAddr,
    selected: &LocalModel,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<()> {
    if !valid_name(&selected.name) || !valid_digest(&selected.digest) {
        return Err(invalid("invalid model name or digest"));
    }
    if !models_at(address, cancel)?
        .iter()
        .any(|model| model == selected)
    {
        return Err(invalid(
            "installed local model does not match the selected digest",
        ));
    }
    let show = request_cancellable(
        address,
        "/api/show",
        Some(&format!("{{\"model\":{}}}", quote(&selected.name))),
        cancel,
    )?;
    let format = show
        .field("details")
        .and_then(|d| d.field("format"))
        .and_then(Json::string);
    if !show.local_metadata()
        || format != Some("gguf")
        || !matches!(show.field("model_info"), Some(Json::Object(info)) if !info.is_empty())
    {
        return Err(invalid("model lacks verified local GGUF metadata"));
    }
    Ok(())
}

/// One explicit text generation. Output is inert text and never dispatched as an action.
pub fn generate(selected: &LocalModel, prompt: &str) -> io::Result<String> {
    generate_at(ADDRESS, selected, prompt)
}

/// Cancellation closes the client connection. Server-side cleanup remains unverified.
pub fn generate_cancellable(
    selected: &LocalModel,
    prompt: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> io::Result<String> {
    generate_inner(ADDRESS, selected, prompt, Some(cancel))
}

fn generate_at(address: SocketAddr, selected: &LocalModel, prompt: &str) -> io::Result<String> {
    generate_inner(address, selected, prompt, None)
}

fn generate_inner(
    address: SocketAddr,
    selected: &LocalModel,
    prompt: &str,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<String> {
    if cancel.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire)) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "local inference stopped",
        ));
    }
    if prompt.trim().is_empty() || prompt.len() > MAX_PROMPT || prompt.contains('\0') {
        return Err(invalid("prompt is empty or exceeds the limit"));
    }
    verify(address, selected, cancel)?;
    let body = format!(
        "{{\"model\":{},\"prompt\":{},\"stream\":false,\"think\":false,\"keep_alive\":0,\"options\":{{\"num_ctx\":2048,\"num_predict\":256}}}}",
        quote(&selected.name), quote(prompt)
    );
    let data = request_cancellable(address, "/api/generate", Some(&body), cancel)?;
    if cancel.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire)) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "local inference stopped",
        ));
    }
    if data.field("model").and_then(Json::string) != Some(selected.name.as_str())
        || !matches!(data.field("done"), Some(Json::Bool(true)))
        || !data.local_metadata()
    {
        return Err(invalid("unexpected generation response"));
    }
    let output = data
        .field("response")
        .and_then(Json::string)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| invalid("missing or empty generated text"))?;
    verify(address, selected, cancel)?;
    Ok(output
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, thread};

    fn mock_server(cloud: bool) -> (SocketAddr, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let digest = "a".repeat(64);
            let mut paths = Vec::new();
            for _ in 0..if cloud { 1 } else { 5 } {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut header = Vec::new();
                let mut byte = [0];
                while !header.ends_with(b"\r\n\r\n") {
                    stream.read_exact(&mut byte).unwrap();
                    header.push(byte[0]);
                    assert!(header.len() < 8192);
                }
                let header = String::from_utf8(header).unwrap();
                let path = header.split_whitespace().nth(1).unwrap().to_owned();
                let size: usize = header
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("Content-Length: ")
                            .map(|s| s.parse().unwrap())
                    })
                    .unwrap_or(0);
                let mut body = vec![0; size];
                stream.read_exact(&mut body).unwrap();
                if !body.is_empty() {
                    Reader::parse(&body).unwrap();
                }
                let response = match path.as_str() {
                    "/api/tags" => format!(
                        r#"{{"models":[{{"name":"{}","digest":"{}","details":{{"format":"gguf"}}{}}}]}}"#,
                        "fixture:latest", digest, if cloud { r#","remote_host":"https://example.invalid""# } else { "" }
                    ),
                    "/api/show" => r#"{"details":{"format":"gguf"},"model_info":{"general.architecture":"fixture"}}"#.to_owned(),
                    "/api/generate" => r#"{"model":"fixture:latest","response":"Hello \uD83D\uDE00","done":true}"#.to_owned(),
                    _ => panic!("unexpected path"),
                };
                paths.push(path);
                write!(
                    stream,
                    "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                    response.len(),
                    response
                )
                .unwrap();
            }
            paths
        });
        (address, handle)
    }

    #[test]
    fn synthetic_generation_checks_model_before_and_after() {
        let (address, server) = mock_server(false);
        let model = LocalModel {
            name: "fixture:latest".into(),
            digest: "a".repeat(64),
        };
        assert_eq!(
            generate_at(address, &model, "Hello \"world\"\n").unwrap(),
            "Hello 😀"
        );
        assert_eq!(
            server.join().unwrap(),
            [
                "/api/tags",
                "/api/show",
                "/api/generate",
                "/api/tags",
                "/api/show"
            ]
        );
    }

    #[test]
    fn cloud_metadata_blocks_generation() {
        let (address, server) = mock_server(true);
        let model = LocalModel {
            name: "fixture:latest".into(),
            digest: "a".repeat(64),
        };
        assert!(generate_at(address, &model, "Hello").is_err());
        assert_eq!(server.join().unwrap(), ["/api/tags"]);
    }

    #[test]
    fn rejects_invalid_input_without_network() {
        let model = LocalModel {
            name: "example:cloud".into(),
            digest: "a".repeat(64),
        };
        assert!(generate_at(ADDRESS, &model, "").is_err());
        assert!(verify(ADDRESS, &model, None).is_err());
        assert!(Reader::parse(br#"{"a":1,"a":2}"#).is_err());
        assert!(Reader::parse(br#""\uD800""#).is_err());
        assert_eq!(
            Reader::parse(quote("a\n\"b\\").as_bytes()).unwrap(),
            Json::String("a\n\"b\\".into())
        );
        assert!(response_body(b"HTTP/1.0 200 OK\r\nContent-Length: 4\r\n\r\nabc").is_err());
        assert_eq!(decode_chunks(b"3\r\nabc\r\n0\r\n\r\n").unwrap(), b"abc");
    }
}
