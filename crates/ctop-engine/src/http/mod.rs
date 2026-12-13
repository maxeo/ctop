//! Un client HTTP/1.1 minimo, quanto serve per parlare con l'API di Docker e di Podman (ping, elenco,
//! inspect, eventi, statistiche, log, azioni, exec con hijack) e con GitHub per `update` (capitolo 9).
//!
//! La connessione arriva da un [`Dialer`]: quello vero ([`dial::EndpointDialer`]) apre socket Unix, TCP, TLS e
//! named pipe di Windows; i test ne usano uno che serve risposte registrate (REQ-206), così nessun test ha
//! bisogno di un motore acceso o della rete.
//!
//! - `body.rs`: il corpo della risposta (lunghezza nota, `chunked`, fino alla chiusura), letto anche a pezzi;
//! - `dial.rs`: le connessioni vere;
//! - `tls.rs`: TLS di `DOCKER_TLS_VERIFY`/`DOCKER_CERT_PATH` (REQ-2) e verso GitHub.

mod body;
pub mod dial;
pub mod tls;

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use body::Body;

/// Una connessione aperta verso il server.
pub trait Conn: Read + Write + Send {
    /// Attesa massima di una lettura; scaduta, la lettura dà `WouldBlock` o `TimedOut` e si può riprovare.
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()>;
}

/// Apre le connessioni verso un server.
pub trait Dialer: Send + Sync {
    /// Una connessione nuova.
    fn dial(&self) -> io::Result<Box<dyn Conn>>;
    /// Il valore dell'intestazione `Host`.
    fn host(&self) -> String {
        "docker".to_string()
    }
}

/// Vero per l'errore di una lettura scaduta (si può riprovare).
pub fn is_timeout(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

/// Una richiesta.
#[derive(Clone, Debug, Default)]
pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    /// Intestazioni in più.
    pub headers: Vec<(&'a str, String)>,
    /// Corpo JSON, se c'è.
    pub json: Option<String>,
}

impl<'a> Request<'a> {
    pub fn get(path: &'a str) -> Self {
        Request { method: "GET", path, ..Default::default() }
    }

    pub fn post(path: &'a str) -> Self {
        Request { method: "POST", path, ..Default::default() }
    }

    pub fn with_json(mut self, body: String) -> Self {
        self.json = Some(body);
        self
    }

    pub fn header(mut self, name: &'a str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// La richiesta come la manda il client: `Connection: close`, un'unica richiesta per connessione.
    pub fn encode(&self, host: &str) -> Vec<u8> {
        let mut s = format!("{} {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: ctop-rs\r\n", self.method, self.path);
        for (k, v) in &self.headers {
            s.push_str(&format!("{k}: {v}\r\n"));
        }
        if !self.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("connection")) {
            s.push_str("Connection: close\r\n");
        }
        match &self.json {
            Some(b) => s.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", b.len())),
            None if self.method == "POST" => s.push_str("Content-Length: 0\r\n\r\n"),
            None => s.push_str("\r\n"),
        }
        s.into_bytes()
    }
}

/// Una risposta: riga di stato, intestazioni e corpo da leggere.
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Response {
    /// Il valore di un'intestazione, senza distinzione tra maiuscole e minuscole nel nome.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// Vero per uno stato 2xx.
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Tutto il corpo.
    pub fn read_all(mut self) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        self.body.read_to_end(&mut out)?;
        Ok(out)
    }

    /// Tutto il corpo come testo.
    pub fn text(self) -> io::Result<String> {
        Ok(String::from_utf8_lossy(&self.read_all()?).into_owned())
    }
}

/// Manda la richiesta su una connessione nuova e legge la riga di stato e le intestazioni.
pub fn send(dialer: &dyn Dialer, req: &Request, timeout: Duration) -> io::Result<Response> {
    let mut conn = dialer.dial()?;
    conn.set_read_timeout(Some(timeout))?;
    conn.write_all(&req.encode(&dialer.host()))?;
    conn.flush()?;
    read_head(conn, req.method == "HEAD")
}

/// Legge la riga di stato e le intestazioni; il resto della connessione diventa il corpo.
pub fn read_head(mut conn: Box<dyn Conn>, head_only: bool) -> io::Result<Response> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "response header too long"));
        }
        let n = conn.read(&mut chunk)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "EOF"));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let rest = buf[end + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let mut parts = status_line.splitn(3, ' ');
    let proto = parts.next().unwrap_or("");
    if !proto.starts_with("HTTP/") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("malformed HTTP response {status_line:?}")));
    }
    let status = parts
        .next()
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("malformed HTTP status {status_line:?}")))?;
    let reason = parts.next().unwrap_or("").to_string();
    let headers: Vec<(String, String)> =
        lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    let get = |n: &str| headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());
    let body = if head_only || status == 204 || status == 304 || status == 101 {
        if status == 101 { Body::eof(conn, rest) } else { Body::length(conn, rest, 0) }
    } else if get("Transfer-Encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        Body::chunked(conn, rest)
    } else if let Some(n) = get("Content-Length").and_then(|v| v.parse::<u64>().ok()) {
        Body::length(conn, rest, n)
    } else {
        Body::eof(conn, rest)
    };
    Ok(Response { status, reason, headers, body })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Le righe di un flusso (eventi, statistiche, log), lette a pezzi: una lettura scaduta non perde nulla e fa
/// controllare `stop`.
pub struct Lines<R: Read> {
    reader: R,
    buf: Vec<u8>,
    eof: bool,
}

impl<R: Read> Lines<R> {
    pub fn new(reader: R) -> Self {
        Lines { reader, buf: Vec::new(), eof: false }
    }

    /// La riga successiva senza `\n`; `None` a fine flusso, su un errore o quando `stop` vale `true`.
    pub fn next_line(&mut self, stop: &AtomicBool) -> Option<Vec<u8>> {
        let mut chunk = [0u8; 8192];
        loop {
            if let Some(i) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).take(i).collect();
                return Some(line);
            }
            if self.eof {
                return (!self.buf.is_empty()).then(|| std::mem::take(&mut self.buf));
            }
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            match self.reader.read(&mut chunk) {
                Ok(0) => self.eof = true,
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if is_timeout(&e) || e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => self.eof = true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_6_requests_close_the_connection_and_carry_json() {
        let r = Request::get("/_ping").encode("docker");
        assert_eq!(
            String::from_utf8(r).unwrap(),
            "GET /_ping HTTP/1.1\r\nHost: docker\r\nUser-Agent: ctop-rs\r\nConnection: close\r\n\r\n"
        );
        let p = Request::post("/x").with_json("{}".into()).encode("docker");
        assert!(String::from_utf8(p).unwrap().ends_with("Content-Length: 2\r\n\r\n{}"));
    }
}
