//! Registra le risposte vere di un motore per i test di REQ-206 (non è un test: gira solo a mano).
//!
//! ```text
//! CTOP_RS_REGISTRA=npipe:////./pipe/docker_engine CTOP_RS_CARTELLA=docker \
//!     cargo test -p ctop-engine --test registra_risposte -- --ignored --nocapture
//! ```
//!
//! Servono due container di prova con nomi riconoscibili, creati e poi rimossi a mano: `ctop-rs-prova` (senza
//! TTY, con controllo di salute, variabili, etichetta, porta pubblicata, limiti di CPU e memoria) e
//! `ctop-rs-prova-tty` (con TTY). Si leggono solo quei due container: l'elenco è filtrato per nome, così le
//! risposte non contengono gli altri container della macchina. Le azioni toccano solo `ctop-rs-prova`.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ctop_engine::http::dial::{EndpointDialer, parse_endpoint};
use ctop_engine::http::{Conn, Dialer, Request, is_timeout, send};

/// Una connessione che tiene una copia dei byte letti.
struct Tee {
    inner: Box<dyn Conn>,
    seen: Arc<Mutex<Vec<u8>>>,
}

impl Read for Tee {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(b)?;
        self.seen.lock().unwrap().extend_from_slice(&b[..n]);
        Ok(n)
    }
}
impl Write for Tee {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.inner.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
impl Conn for Tee {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        self.inner.set_read_timeout(t)
    }
}

struct Recorder {
    inner: EndpointDialer,
    seen: Arc<Mutex<Vec<u8>>>,
}

impl Dialer for Recorder {
    fn dial(&self) -> io::Result<Box<dyn Conn>> {
        self.seen.lock().unwrap().clear();
        Ok(Box::new(Tee { inner: self.inner.dial()?, seen: self.seen.clone() }))
    }
}

fn dir() -> PathBuf {
    let sub = std::env::var("CTOP_RS_CARTELLA").unwrap_or_else(|_| "docker".into());
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("registrate").join(sub)
}

/// Fa la richiesta, legge il corpo per al più `secs` secondi e salva la risposta grezza in `<nome>.http`.
fn record(rec: &Recorder, name: &str, req: &Request, secs: u64, during: impl FnOnce()) -> String {
    let mut r = send(rec, req, Duration::from_secs(30)).expect(name);
    r.body.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let start = Instant::now();
    let mut during = Some(during);
    let mut buf = [0u8; 8192];
    loop {
        if start.elapsed() > Duration::from_millis(300)
            && let Some(f) = during.take()
        {
            f();
        }
        if start.elapsed() > Duration::from_secs(secs) {
            break;
        }
        match r.body.read(&mut buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) if is_timeout(&e) => {}
            Err(_) => break,
        }
    }
    let raw = rec.seen.lock().unwrap().clone();
    std::fs::create_dir_all(dir()).unwrap();
    std::fs::write(dir().join(format!("{name}.http")), &raw).unwrap();
    println!("{name}: {} byte", raw.len());
    String::from_utf8_lossy(&raw).into_owned()
}

fn body_json(raw: &str) -> serde_json::Value {
    let body = raw.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    let body = body.trim();
    // corpo chunked di un solo blocco: si salta la riga della lunghezza
    let body = if body.starts_with('[') || body.starts_with('{') {
        body.to_string()
    } else {
        body.split_once("\r\n").map(|(_, b)| b).unwrap_or("").split("\r\n").next().unwrap_or("").to_string()
    };
    serde_json::from_str(&body).unwrap_or(serde_json::Value::Null)
}

fn plain(endpoint: &str) -> EndpointDialer {
    let (target, _) = parse_endpoint(endpoint).unwrap();
    EndpointDialer::new(target, None)
}

#[test]
#[ignore = "registra le risposte di un motore vero, si lancia a mano"]
fn registra() {
    let Ok(endpoint) = std::env::var("CTOP_RS_REGISTRA") else { return };
    let rec = Recorder { inner: plain(&endpoint), seen: Arc::new(Mutex::new(Vec::new())) };

    record(&rec, "ping", &Request::get("/_ping"), 5, || {});
    let filter = "/containers/json?all=1&filters=%7B%22name%22%3A%5B%22ctop-rs-prova%22%5D%7D";
    let list = body_json(&record(&rec, "elenco", &Request::get(filter), 5, || {}));
    let id_of = |name: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|c| c["Names"][0].as_str() == Some(&format!("/{name}")))
            .map(|c| c["Id"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("manca {name}"))
    };
    let (id, tty) = (id_of("ctop-rs-prova"), id_of("ctop-rs-prova-tty"));
    std::fs::write(dir().join("id.txt"), format!("{id}\n{tty}\n")).unwrap();

    record(&rec, "inspect", &Request::get(&format!("/containers/{id}/json")), 5, || {});
    record(&rec, "inspect-tty", &Request::get(&format!("/containers/{tty}/json")), 5, || {});
    record(&rec, "inspect-assente", &Request::get("/containers/ctop-rs-non-esiste/json"), 5, || {});
    record(&rec, "stats", &Request::get(&format!("/containers/{id}/stats?stream=1")), 12, || {});
    let logs = "/logs?stdout=1&stderr=1&timestamps=1&tail=all";
    record(&rec, "log", &Request::get(&format!("/containers/{id}{logs}")), 5, || {});
    record(&rec, "log-tty", &Request::get(&format!("/containers/{tty}{logs}")), 5, || {});
    record(
        &rec,
        "log-segui",
        &Request::get(&format!("/containers/{id}/logs?stdout=1&stderr=1&timestamps=1&follow=1&tail=5")),
        3,
        || {},
    );
    let events = "/events?filters=%7B%22type%22%3A%5B%22container%22%5D%7D";
    record(&rec, "eventi", &Request::get(events), 14, || {
        let side = plain(&endpoint);
        let p = |path: String| {
            let _ = send(&side, &Request::post(&path), Duration::from_secs(30)).map(|r| r.read_all());
        };
        p(format!("/containers/{id}/pause"));
        p(format!("/containers/{id}/unpause"));
        p(format!("/containers/{tty}/rename?name=ctop-rs-prova-tty-2"));
        p(format!("/containers/{tty}/rename?name=ctop-rs-prova-tty"));
        p(format!("/containers/{tty}/restart?t=1"));
    });
    record(&rec, "pausa", &Request::post(&format!("/containers/{id}/pause")), 5, || {});
    record(&rec, "riprendi", &Request::post(&format!("/containers/{id}/unpause")), 5, || {});
    let del = format!("/containers/{id}");
    record(&rec, "rimuovi-in-esecuzione", &Request { method: "DELETE", path: &del, ..Default::default() }, 5, || {});
    record(&rec, "commit", &Request::post(&format!("/commit?container={id}&repo=ctop-rs-prova-img&tag=t")), 30, || {});
    let exec = body_json(&record(
        &rec,
        "exec-crea",
        &Request::post(&format!("/containers/{id}/exec")).with_json(
            r#"{"AttachStdin":true,"AttachStdout":true,"AttachStderr":true,"Tty":true,"Cmd":["sh","-c","echo ciao; exit 3"],"Env":["TERM=xterm"]}"#
                .into(),
        ),
        5,
        || {},
    ));
    let eid = exec["Id"].as_str().unwrap().to_string();
    record(
        &rec,
        "exec-avvia",
        &Request::post(&format!("/exec/{eid}/start"))
            .header("Connection", "Upgrade")
            .header("Upgrade", "tcp")
            .with_json(r#"{"Detach":false,"Tty":true}"#.into()),
        5,
        || {},
    );
    std::thread::sleep(Duration::from_millis(500));
    record(&rec, "exec-esito", &Request::get(&format!("/exec/{eid}/json")), 5, || {});
    record(
        &rec,
        "exec-fermo",
        &Request::post("/containers/ctop-rs-non-esiste/exec").with_json(r#"{"Cmd":["sh"],"Tty":true}"#.into()),
        5,
        || {},
    );
}

/// Prova a mano del connettore `docker` contro il motore della macchina (Docker Desktop): elenco con metriche,
/// dettagli e log dei soli container `ctop-rs-prova*`.
#[test]
#[ignore = "usa il motore vero della macchina, si lancia a mano"]
fn prova_motore_vero() {
    use ctop_core::engine::Connector;
    use ctop_engine::docker::EngineConnector;
    use ctop_engine::endpoint::{EngineKind, SystemProbe};
    let mut c = EngineConnector::new(EngineKind::Docker, Box::new(SystemProbe));
    let ep = c.resolve().unwrap();
    let t = Instant::now();
    c.ping(&ep).unwrap();
    println!("ping {ep}: {:?}", t.elapsed());
    let t = Instant::now();
    let first = c.containers().unwrap();
    println!("first list: {} containers in {:?}", first.len(), t.elapsed());
    for _ in 0..3 {
        std::thread::sleep(Duration::from_secs(1));
        let list = c.containers().unwrap();
        for k in list.iter().filter(|k| k.name.starts_with("ctop-rs-prova")) {
            println!(
                "{} {:?} {:?} up={:?} cpu={:.1}% mem={}/{} net={}/{} pids={} ports={:?}",
                k.name,
                k.state,
                k.health,
                k.uptime_secs,
                k.metrics.cpu_pct,
                k.metrics.mem_used,
                k.metrics.mem_limit,
                k.metrics.net_rx,
                k.metrics.net_tx,
                k.metrics.pids,
                k.ports
            );
        }
    }
    let list = c.containers().unwrap();
    let p = list.iter().find(|k| k.name == "ctop-rs-prova").expect("ctop-rs-prova");
    let d = c.details(&p.id).unwrap().unwrap();
    println!("details: started={:?} cmd={:?} health={:?}", d.started, d.cmd, d.health);
    let page = c.logs(&p.id).older(None, None).unwrap();
    println!("log: {} lines, last {:?}", page.lines.len(), page.lines.last());
}
