//! Registro di debug (REQ-195 - REQ-199): formato dei messaggi, ultimi 1024 messaggi, chi ascolta e file.
//!
//! Il registro non scrive mai sullo schermo (REQ-199): i messaggi vanno al buffer circolare, a chi si è
//! collegato al socket (aperto dall'eseguibile, `runtime/debug_server.rs`) e al file di `CTOP_DEBUG_FILE`.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Mutex, OnceLock};

use crate::model::Container;
use crate::redact::redact_pairs;

/// Quanti messaggi tiene il registro per chi si collega (REQ-195).
pub const RING_SIZE: usize = 1024;

/// Livello di un messaggio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    /// Il livello in 4 lettere (REQ-198).
    pub fn tag(self) -> &'static str {
        match self {
            Level::Debug => "DEBU",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERRO",
        }
    }
}

/// Una riga del registro: `HH:MM:SS.mmm ▶ <livello> <messaggio>` (REQ-198).
pub fn format_line(time: &str, level: Level, msg: &str) -> String {
    format!("{time} ▶ {} {msg}", level.tag())
}

/// Ora per le righe del registro, nella forma `HH:MM:SS.mmm`.
pub type TimeFn = Box<dyn Fn() -> String + Send + Sync>;

struct Inner {
    ring: VecDeque<String>,
    listeners: Vec<SyncSender<String>>,
    file: Option<Box<dyn Write + Send>>,
    closed: bool,
}

/// Il registro: con `debug` falso tiene solo i messaggi informativi e più gravi (REQ-197).
pub struct DebugLog {
    debug: bool,
    time: TimeFn,
    inner: Mutex<Inner>,
}

impl DebugLog {
    /// Un registro nuovo; `file` riceve una copia di ogni messaggio (REQ-197).
    pub fn new(debug: bool, time: TimeFn, file: Option<Box<dyn Write + Send>>) -> Self {
        DebugLog {
            debug,
            time,
            inner: Mutex::new(Inner { ring: VecDeque::new(), listeners: Vec::new(), file, closed: false }),
        }
    }

    /// Vero con `CTOP_DEBUG=1`.
    pub fn is_debug(&self) -> bool {
        self.debug
    }

    /// Scrive un messaggio, se il livello è attivo.
    pub fn log(&self, level: Level, msg: &str) {
        if level == Level::Debug && !self.debug {
            return;
        }
        let line = format_line(&(self.time)(), level, msg);
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.closed {
            return;
        }
        if inner.ring.len() == RING_SIZE {
            inner.ring.pop_front();
        }
        inner.ring.push_back(line.clone());
        inner.listeners.retain(|tx| !matches!(tx.try_send(line.clone()), Err(TrySendError::Disconnected(_))));
        if let Some(f) = inner.file.as_mut() {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }

    /// Un nuovo ascoltatore: riceve gli ultimi messaggi e poi quelli nuovi; il canale si chiude con
    /// [`DebugLog::close`], e chi ascolta scrive allora `bye` (REQ-195).
    pub fn subscribe(&self) -> Receiver<String> {
        let (tx, rx) = sync_channel(RING_SIZE + 256);
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for line in &inner.ring {
            let _ = tx.try_send(line.clone());
        }
        if !inner.closed {
            inner.listeners.push(tx);
        }
        rx
    }

    /// Chiude il registro alla fine del programma: gli ascoltatori ricevono la fine del canale.
    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.closed = true;
        inner.listeners.clear();
        if let Some(f) = inner.file.as_mut() {
            let _ = f.flush();
        }
    }
}

static GLOBAL: OnceLock<DebugLog> = OnceLock::new();

/// Installa il registro del programma (una volta sola, all'avvio).
pub fn install(log: DebugLog) -> &'static DebugLog {
    let _ = GLOBAL.set(log);
    global().expect("registro appena installato")
}

/// Il registro del programma, se installato.
pub fn global() -> Option<&'static DebugLog> {
    GLOBAL.get()
}

/// Scrive nel registro del programma, se c'è.
pub fn log(level: Level, msg: &str) {
    if let Some(l) = global() {
        l.log(level, msg);
    }
}

/// Lo stato di un container per il tasto `D` (REQ-198): metadati e metriche, con le variabili d'ambiente e le
/// etichette oscurate (REQ-194).
pub fn dump_container(c: &Container) -> String {
    let env = redact_pairs(&c.env);
    let labels = redact_pairs(&c.labels);
    format!(
        "container {} name={} image={} state={} health={} created={:?} uptime={:?} restarts={:?} ports={:?} ips={:?} env={:?} labels={:?} metrics={:?}",
        c.short_id(),
        c.name,
        c.image,
        c.state.as_str(),
        c.health.map_or("-", |h| h.as_str()),
        c.created,
        c.uptime_secs,
        c.restarts,
        c.ports,
        c.ips,
        env,
        labels,
        c.metrics,
    )
}
