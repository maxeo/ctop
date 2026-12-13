//! Le chiamate al connettore, che possono bloccare, fatte in thread separati. I risultati tornano al ciclo
//! principale come [`EngineEvent`] dentro [`Msg::Engine`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ctop_core::debuglog::{self, Level};
use ctop_core::engine::{ActionRequest, Connector, EngineEvent, LogEvent, LogRequest, ShellExec};
use ctop_core::model::{LogLine, format_stamp};

use super::Msg;

/// Ritmo con cui si rileggono i container (REQ-20).
const POLL_EVERY: Duration = Duration::from_secs(1);

/// Esegue le richieste del nucleo verso il connettore.
pub struct EngineWorker {
    connector: Arc<Mutex<Box<dyn Connector>>>,
    connected: Arc<AtomicBool>,
    tx: Sender<Msg>,
    /// I flussi dei log aperti, per vista, con il segnale per fermarli.
    streams: Mutex<HashMap<u64, Arc<AtomicBool>>>,
}

/// Righe del flusso mandate insieme al più ogni tanto, per non ridisegnare a ogni riga.
const LOG_BATCH: Duration = Duration::from_millis(50);

/// Lo scarto del fuso locale, in secondi, nell'istante `nanos`.
fn local_offset(nanos: i64) -> i64 {
    jiff::Timestamp::from_nanosecond(i128::from(nanos))
        .map(|t| i64::from(jiff::tz::TimeZone::system().to_offset(t).seconds()))
        .unwrap_or(0)
}

/// L'orario della riga in ora locale (REQ-85).
fn localize(mut line: LogLine) -> LogLine {
    line.stamp = format_stamp(line.nanos, local_offset(line.nanos));
    line
}

impl EngineWorker {
    /// Il worker per questo connettore; il thread che rilegge i container parte subito e lavora solo da collegato.
    pub fn new(connector: Box<dyn Connector>, tx: Sender<Msg>) -> Self {
        let w = EngineWorker {
            connector: Arc::new(Mutex::new(connector)),
            connected: Arc::new(AtomicBool::new(false)),
            tx,
            streams: Mutex::new(HashMap::new()),
        };
        w.spawn_poller();
        w
    }

    /// Un tentativo di connessione (effetto `Connect`): indirizzo, ping, esito.
    pub fn connect(&self) {
        let (conn, connected, tx) = (self.connector.clone(), self.connected.clone(), self.tx.clone());
        thread::spawn(move || {
            let mut c = conn.lock().unwrap_or_else(|e| e.into_inner());
            let endpoint = match c.resolve() {
                Ok(ep) => ep,
                Err(f) => {
                    debuglog::log(Level::Warn, &format!("connector {}: {f:?}", c.name()));
                    let _ = tx.send(Msg::Engine(EngineEvent::Failed(f)));
                    return;
                }
            };
            debuglog::log(Level::Info, &format!("connector {}: connecting to {endpoint}", c.name()));
            let _ = tx.send(Msg::Engine(EngineEvent::Attempting { endpoint: endpoint.clone() }));
            match c.ping(&endpoint) {
                Ok(()) => {
                    debuglog::log(Level::Info, &format!("connector {}: connected", c.name()));
                    let _ = tx.send(Msg::Engine(EngineEvent::Connected));
                    // REQ-7: l'elenco si riempie appena il motore risponde.
                    match c.containers() {
                        Ok(list) => {
                            let _ = tx.send(Msg::Engine(EngineEvent::Containers(list)));
                        }
                        Err(e) => debuglog::log(Level::Warn, &format!("containers: {e}")),
                    }
                    connected.store(true, Ordering::SeqCst);
                }
                Err(f) => {
                    debuglog::log(Level::Warn, &format!("connector {}: {f:?}", c.name()));
                    let _ = tx.send(Msg::Engine(EngineEvent::Failed(f)));
                }
            }
        });
    }

    /// Un'azione sul container (effetto `Action`); dopo un'azione riuscita l'elenco si rilegge subito (REQ-70).
    pub fn action(&self, id: String, request: ActionRequest) {
        let (conn, tx) = (self.connector.clone(), self.tx.clone());
        thread::spawn(move || {
            let mut c = conn.lock().unwrap_or_else(|e| e.into_inner());
            let result = c.action(&id, &request);
            if let Err(e) = &result {
                debuglog::log(Level::Warn, &format!("action {request:?} on {id}: {e:?}"));
            }
            let list = if result.is_ok() { c.containers().ok() } else { None };
            drop(c);
            let _ = tx.send(Msg::Engine(EngineEvent::ActionDone { id, request, result }));
            if let Some(list) = list {
                let _ = tx.send(Msg::Engine(EngineEvent::Containers(list)));
            }
        });
    }

    /// Apre il flusso dei log della vista `view` (effetto `LogOpen`).
    pub fn log_open(&self, view: u64, id: &str, tail: usize) {
        let stop = Arc::new(AtomicBool::new(false));
        self.streams.lock().unwrap_or_else(|e| e.into_inner()).insert(view, stop.clone());
        let mut source = self.connector.lock().unwrap_or_else(|e| e.into_inner()).logs(id);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let send = |event| tx.send(Msg::Engine(EngineEvent::Log { view, event })).is_ok();
            let mut stream = match source.follow(tail, stop.clone()) {
                Ok(s) => s,
                Err(e) => {
                    debuglog::log(Level::Warn, &format!("log stream: {e}"));
                    send(LogEvent::Ended);
                    return;
                }
            };
            let mut batch = Vec::new();
            let mut since = Instant::now();
            while let Some(line) = stream.next_line() {
                batch.push(localize(line));
                if since.elapsed() >= LOG_BATCH || batch.len() >= 500 {
                    if !send(LogEvent::Lines(std::mem::take(&mut batch))) {
                        return;
                    }
                    since = Instant::now();
                }
            }
            if !batch.is_empty() {
                send(LogEvent::Lines(batch));
            }
            if !stop.load(Ordering::SeqCst) {
                send(LogEvent::Ended);
            }
        });
    }

    /// Una richiesta della vista log (effetto `LogLoad`), fatta fuori dal lucchetto del connettore.
    pub fn log_load(&self, view: u64, id: &str, job: u64, request: LogRequest) {
        let mut source = self.connector.lock().unwrap_or_else(|e| e.into_inner()).logs(id);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let local = |lines: Vec<LogLine>| lines.into_iter().map(localize).collect::<Vec<_>>();
            let event = match request {
                LogRequest::Older { before, skip } => LogEvent::Page {
                    job,
                    result: source.older(before, skip).map(|mut p| {
                        p.lines = local(p.lines);
                        p
                    }),
                },
                LogRequest::Newer { after } => LogEvent::Page {
                    job,
                    result: source.newer(after).map(|mut p| {
                        p.lines = local(p.lines);
                        p
                    }),
                },
                LogRequest::FindOlder { before, matcher } => {
                    LogEvent::Found { job, result: source.find_older(before, &matcher).map(|f| f.map(local)) }
                }
                LogRequest::FindNewer { after, matcher } => {
                    LogEvent::Found { job, result: source.find_newer(after, &matcher).map(|f| f.map(local)) }
                }
            };
            let _ = tx.send(Msg::Engine(EngineEvent::Log { view, event }));
        });
    }

    /// Ferma il flusso dei log della vista `view` (effetto `LogClose`).
    pub fn log_close(&self, view: u64) {
        if let Some(stop) = self.streams.lock().unwrap_or_else(|e| e.into_inner()).remove(&view) {
            stop.store(true, Ordering::SeqCst);
        }
    }

    /// Legge i dettagli del container per la vista singola (effetto `Inspect`), con le date in ora locale
    /// (REQ-138).
    pub fn inspect(&self, id: String) {
        let (conn, tx) = (self.connector.clone(), self.tx.clone());
        thread::spawn(move || {
            let result = conn.lock().unwrap_or_else(|e| e.into_inner()).details(&id);
            let result = result.map(|d| {
                d.map(|mut d| {
                    d.localize(local_offset);
                    Box::new(d)
                })
            });
            let _ = tx.send(Msg::Engine(EngineEvent::Details { id, result }));
        });
    }

    /// La shell del container `id` (effetto `Shell`), da eseguire fuori dal lucchetto del connettore.
    pub fn shell(&self, id: &str) -> Box<dyn ShellExec> {
        self.connector.lock().unwrap_or_else(|e| e.into_inner()).shell(id)
    }

    fn spawn_poller(&self) {
        let (conn, connected, tx) = (self.connector.clone(), self.connected.clone(), self.tx.clone());
        thread::spawn(move || {
            loop {
                thread::sleep(POLL_EVERY);
                if !connected.load(Ordering::SeqCst) {
                    continue;
                }
                let result = conn.lock().unwrap_or_else(|e| e.into_inner()).containers();
                let msg = match result {
                    Ok(list) => EngineEvent::Containers(list),
                    Err(e) => {
                        debuglog::log(Level::Warn, &format!("connection lost: {e}"));
                        connected.store(false, Ordering::SeqCst);
                        EngineEvent::Lost
                    }
                };
                if tx.send(Msg::Engine(msg)).is_err() {
                    return;
                }
            }
        });
    }
}
