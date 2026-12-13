//! Un motore finto che risponde con le risposte registrate (REQ-206): Docker Desktop 29 (`registrate/docker`) e
//! Podman 4.9 rootful e rootless (`registrate/podman-rootful`, `registrate/podman-rootless`), registrate con
//! `tests/registra_risposte.rs`. Nessun test ha bisogno di un motore acceso.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ctop_engine::endpoint::{HostProbe, Os};
use ctop_engine::http::{Conn, Dialer};

/// I tre motori registrati.
pub const ENGINES: [&str; 3] = ["docker", "podman-rootful", "podman-rootless"];

/// La cartella delle risposte di un motore.
pub fn folder(engine: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("registrate").join(engine)
}

/// Una risposta registrata.
pub fn recorded(engine: &str, name: &str) -> Vec<u8> {
    std::fs::read(folder(engine).join(format!("{name}.http"))).unwrap_or_else(|e| panic!("{engine}/{name}: {e}"))
}

/// Gli ID dei due container di prova: `ctop-rs-prova` (senza TTY) e `ctop-rs-prova-tty`.
pub fn ids(engine: &str) -> (String, String) {
    let t = std::fs::read_to_string(folder(engine).join("id.txt")).unwrap();
    let mut l = t.lines();
    (l.next().unwrap().to_string(), l.next().unwrap().to_string())
}

/// Una risposta scritta nel test: stato e corpo JSON (per i casi che non si possono registrare senza toccare
/// altri container, come stop o una rimozione riuscita).
pub fn reply(status: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len())
        .into_bytes()
}

/// Un flusso a blocchi con le righe date (eventi o statistiche scritti nel test).
pub fn chunked(lines: &[String]) -> Vec<u8> {
    let mut out = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for l in lines {
        let data = format!("{l}\n");
        out.extend_from_slice(format!("{:x}\r\n{data}\r\n", data.len()).as_bytes());
    }
    out
}

#[derive(Clone)]
struct Route {
    method: String,
    prefix: String,
    response: Vec<u8>,
    /// Dopo la risposta la connessione resta aperta (flusso che aspetta nuovi dati).
    hold: bool,
}

/// Il motore finto: un elenco di risposte per metodo e inizio del percorso; registra le richieste ricevute.
#[derive(Clone, Default)]
pub struct Replay {
    routes: Arc<Mutex<Vec<Route>>>,
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Replay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Risponde a `method` + percorso che comincia con `prefix`; l'ultima regola aggiunta vince.
    pub fn on(&self, method: &str, prefix: &str, response: Vec<u8>) -> &Self {
        self.routes.lock().unwrap().push(Route { method: method.into(), prefix: prefix.into(), response, hold: false });
        self
    }

    /// Come [`Replay::on`], ma la connessione resta aperta dopo la risposta.
    pub fn stream(&self, method: &str, prefix: &str, response: Vec<u8>) -> &Self {
        self.routes.lock().unwrap().push(Route { method: method.into(), prefix: prefix.into(), response, hold: true });
        self
    }

    /// Le risposte registrate di un motore, con l'elenco, gli inspect, le statistiche, i log e gli eventi.
    pub fn engine(engine: &str) -> Self {
        let r = Replay::new();
        let (id, tty) = ids(engine);
        r.on("GET", "/containers/", recorded(engine, "inspect-assente"));
        r.on("GET", "/_ping", recorded(engine, "ping"));
        r.on("GET", "/containers/json?all=1", recorded(engine, "elenco"));
        r.on("GET", &format!("/containers/{id}/json"), recorded(engine, "inspect"));
        r.on("GET", &format!("/containers/{tty}/json"), recorded(engine, "inspect-tty"));
        r.stream("GET", &format!("/containers/{id}/stats"), recorded(engine, "stats"));
        r.stream("GET", &format!("/containers/{tty}/stats"), recorded(engine, "stats"));
        r.on("GET", &format!("/containers/{id}/logs"), recorded(engine, "log"));
        r.on("GET", &format!("/containers/{tty}/logs"), recorded(engine, "log-tty"));
        r.stream(
            "GET",
            &format!("/containers/{id}/logs?stdout=1&stderr=1&timestamps=1&follow=1"),
            recorded(engine, "log-segui"),
        );
        r.stream("GET", "/events", recorded(engine, "eventi"));
        r
    }

    /// Le richieste ricevute (`METODO percorso`).
    pub fn seen(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Dialer for Replay {
    fn dial(&self) -> io::Result<Box<dyn Conn>> {
        Ok(Box::new(ReplayConn { replay: self.clone(), written: Vec::new(), out: None, pos: 0, hold: false }))
    }
}

struct ReplayConn {
    replay: Replay,
    written: Vec<u8>,
    out: Option<Vec<u8>>,
    pos: usize,
    hold: bool,
}

impl ReplayConn {
    fn answer(&mut self) {
        let text = String::from_utf8_lossy(&self.written).into_owned();
        let line = text.lines().next().unwrap_or("").to_string();
        let mut parts = line.split(' ');
        let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        self.replay.requests.lock().unwrap().push(format!("{method} {path}"));
        let routes = self.replay.routes.lock().unwrap();
        let found = routes.iter().rev().find(|r| r.method == method && path.starts_with(&r.prefix));
        match found {
            Some(r) => {
                self.out = Some(r.response.clone());
                self.hold = r.hold;
            }
            None => {
                self.out = Some(reply("404 Not Found", &format!("{{\"message\":\"no route for {method} {path}\"}}")))
            }
        }
    }
}

impl Read for ReplayConn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.out.is_none() {
            self.answer();
        }
        let out = self.out.as_ref().unwrap();
        if self.pos >= out.len() {
            if self.hold {
                std::thread::sleep(Duration::from_millis(5));
                return Err(io::Error::new(io::ErrorKind::TimedOut, "no new data"));
            }
            return Ok(0);
        }
        let n = (out.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&out[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Write for ReplayConn {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.written.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Conn for ReplayConn {
    fn set_read_timeout(&mut self, _t: Option<Duration>) -> io::Result<()> {
        Ok(())
    }
}

/// Un sistema finto per la ricerca dell'indirizzo.
pub struct FakeHost {
    pub os: Os,
    pub uid: i64,
    pub env: BTreeMap<String, String>,
    pub sockets: BTreeSet<String>,
}

impl FakeHost {
    pub fn linux() -> Self {
        FakeHost { os: Os::Linux, uid: 1000, env: BTreeMap::new(), sockets: BTreeSet::new() }
    }
    pub fn env(mut self, k: &str, v: &str) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }
    pub fn socket(mut self, p: &str) -> Self {
        self.sockets.insert(p.into());
        self
    }
}

impl HostProbe for FakeHost {
    fn os(&self) -> Os {
        self.os
    }
    fn uid(&self) -> i64 {
        self.uid
    }
    fn env(&self, key: &str) -> Option<String> {
        self.env.get(key).cloned()
    }
    fn is_socket(&self, path: &str) -> bool {
        self.sockets.contains(path)
    }
}
