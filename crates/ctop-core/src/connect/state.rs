//! Stato della connessione e della schermata di connessione (REQ-7 - REQ-11), senza I/O né thread.
//!
//! Il tempo arriva da fuori: `tick` a ogni secondo e `on_event` per ogni evento del motore, entrambi con il
//! tempo dall'avvio. Le regole sono quelle del mockup: un tentativo in corso ha 2 secondi di tolleranza, un
//! errore si mostra al secondo successivo, si riprova 3 secondi dopo ogni errore.

use std::collections::VecDeque;
use std::time::Duration;

use crate::clock::WallTime;
use crate::engine::{ConnectFailure, EngineEvent};

/// Tolleranza prima della schermata di connessione (REQ-7).
pub const GRACE: Duration = Duration::from_secs(2);
/// Attesa prima di un nuovo tentativo dopo un errore (REQ-10).
pub const RETRY: Duration = Duration::from_secs(3);
/// Messaggi tenuti dalla schermata (REQ-10).
pub const MAX_LINES: usize = 24;

/// Cosa dice una riga della schermata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// Tentativo in corso: `connecting to <indirizzo>` o, dopo una caduta, `connection lost, ...` (REQ-8, REQ-9).
    Attempt { endpoint: String, secs: u64, reconnect: bool },
    /// Tentativo fallito (REQ-10).
    Failed(ConnectFailure),
}

/// Una riga della schermata, con l'ora in cui è stata scritta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnLine {
    pub kind: LineKind,
    /// `HH:MM:SS <fuso>`.
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
    Attempt { start: Duration, reconnect: bool },
    Failed(ConnectFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LineKey {
    Attempt(Duration),
    Failed(ConnectFailure),
}

/// Stato della connessione.
#[derive(Clone, Debug, Default)]
pub struct ConnectState {
    connected: bool,
    screen: bool,
    attempt_running: bool,
    pending: Option<Pending>,
    next_attempt: Option<Duration>,
    reconnect: bool,
    endpoint: String,
    lines: VecDeque<ConnLine>,
    last_key: Option<LineKey>,
}

impl ConnectState {
    /// Vero quando il motore ha risposto e la connessione non è caduta.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Vero quando si vede la schermata di connessione invece dell'elenco.
    pub fn showing_screen(&self) -> bool {
        self.screen && !self.lines.is_empty()
    }

    /// Le righe della schermata, la più vecchia per prima.
    pub fn lines(&self) -> impl Iterator<Item = &ConnLine> {
        self.lines.iter()
    }

    /// Vero se l'ultima riga è un errore: titolo e testo diventano gialli (REQ-10).
    pub fn is_error(&self) -> bool {
        matches!(self.lines.back(), Some(ConnLine { kind: LineKind::Failed(_), .. }))
    }

    /// L'indirizzo dell'ultimo tentativo.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Chiede un tentativo; il chiamante deve avviarlo (effetto `Connect`).
    fn request_attempt(&mut self) -> bool {
        self.next_attempt = None;
        self.attempt_running = true;
        true
    }

    /// Avvio del programma: il primo tentativo parte subito. Restituisce vero (avviare un tentativo).
    pub fn start(&mut self) -> bool {
        self.request_attempt()
    }

    /// Un evento del motore. Restituisce vero se va avviato un nuovo tentativo.
    pub fn on_event(&mut self, now: Duration, event: &EngineEvent) -> bool {
        match event {
            EngineEvent::Attempting { endpoint } => {
                self.endpoint = endpoint.clone();
                self.pending = Some(Pending::Attempt { start: now, reconnect: self.reconnect });
                false
            }
            EngineEvent::Connected => {
                self.connected = true;
                self.attempt_running = false;
                self.pending = None;
                self.next_attempt = None;
                // REQ-7, REQ-11: l'elenco torna appena il motore risponde, senza aspettare il secondo dopo.
                self.screen = false;
                false
            }
            EngineEvent::Failed(f) => {
                self.attempt_running = false;
                self.pending = Some(Pending::Failed(f.clone()));
                self.next_attempt = Some(now + RETRY);
                false
            }
            EngineEvent::Lost => {
                if !self.connected {
                    return false;
                }
                self.connected = false;
                self.reconnect = true;
                self.request_attempt()
            }
            EngineEvent::Containers(_)
            | EngineEvent::ActionDone { .. }
            | EngineEvent::Log { .. }
            | EngineEvent::Details { .. } => false,
        }
    }

    /// Il secondo dell'interfaccia. Restituisce vero se va avviato un nuovo tentativo.
    pub fn tick(&mut self, now: Duration, wall: &WallTime) -> bool {
        let mut attempt = false;
        if !self.connected && !self.attempt_running && self.next_attempt.is_some_and(|t| t <= now) {
            attempt = self.request_attempt();
        }
        if self.connected {
            self.screen = false;
            return attempt;
        }
        if self.screen {
            if self.pending.is_none() {
                self.screen = false;
            } else {
                self.push_line(now, wall);
            }
        } else if let Some(p) = &self.pending {
            let in_grace = matches!(p, Pending::Attempt { start, .. } if now.saturating_sub(*start) < GRACE);
            if !in_grace {
                self.screen = true;
                self.push_line(now, wall);
            }
        }
        attempt
    }

    /// Una riga per stato: il tentativo in corso aggiorna la sua riga, un messaggio diverso si aggiunge (REQ-10).
    fn push_line(&mut self, now: Duration, wall: &WallTime) {
        let Some(pending) = &self.pending else { return };
        let (key, kind) = match pending {
            Pending::Attempt { start, reconnect } => (
                LineKey::Attempt(*start),
                LineKind::Attempt {
                    endpoint: self.endpoint.clone(),
                    secs: now.saturating_sub(*start).as_secs(),
                    reconnect: *reconnect,
                },
            ),
            Pending::Failed(f) => (LineKey::Failed(f.clone()), LineKind::Failed(f.clone())),
        };
        if self.last_key.as_ref() == Some(&key) && !self.lines.is_empty() {
            self.lines.pop_back();
        }
        self.last_key = Some(key);
        self.lines.push_back(ConnLine { kind, time: wall.hms_tz() });
        if self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }
}
