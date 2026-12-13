//! I container conosciuti dal connettore, tenuti aggiornati come in ctop 0.8.19: l'elenco iniziale, poi gli
//! eventi del motore (stato, salute, creazione, cambio di nome, rimozione) e, per ogni container in
//! esecuzione, il flusso delle statistiche (REQ-20, REQ-21). Il connettore chiede la fotografia ogni secondo
//! ([`Table::snapshot`]); eventi e statistiche arrivano in thread propri.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;

use ctop_core::debuglog::{self, Level};
use ctop_core::model::{Container, Metrics, State};
use serde_json::Value;

use super::events::{ContainerEvent, EventOp, classify};
use super::stats::StatsReader;
use super::{EVENTS_PATH, EngineApi, parse};
use crate::http::Lines;

/// L'ora attuale in nanosecondi UTC.
pub type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Un thread che legge un flusso: `stop` lo ferma, `alive` dice se sta ancora leggendo.
struct Feed {
    stop: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
}

impl Feed {
    fn new() -> Self {
        Feed { stop: Arc::new(AtomicBool::new(false)), alive: Arc::new(AtomicBool::new(true)) }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

struct Stats {
    _feed: Feed,
    latest: Arc<Mutex<Option<Metrics>>>,
}

/// I container del motore.
pub struct Table {
    api: EngineApi,
    now: Now,
    containers: BTreeMap<String, Container>,
    pending: BTreeSet<String>,
    events: Option<(Feed, Receiver<ContainerEvent>)>,
    stats: HashMap<String, Stats>,
}

impl Table {
    pub fn new(api: EngineApi, now: Now) -> Self {
        Table { api, now, containers: BTreeMap::new(), pending: BTreeSet::new(), events: None, stats: HashMap::new() }
    }

    /// I container con le ultime metriche. La prima volta apre il flusso degli eventi e legge l'elenco; un
    /// errore (flusso chiuso, motore che non risponde) vuol dire connessione caduta (REQ-9) e la volta dopo
    /// si riparte da capo.
    pub fn snapshot(&mut self) -> Result<Vec<Container>, String> {
        let result = self.update();
        if result.is_err() {
            self.reset();
        }
        result
    }

    fn update(&mut self) -> Result<Vec<Container>, String> {
        if self.events.is_none() {
            // prima gli eventi, poi l'elenco: un cambiamento nel mezzo non si perde
            self.events = Some(self.open_events()?);
            for v in self.api.list()? {
                if let Some(c) = parse::list_entry(&v) {
                    self.pending.insert(c.id.clone());
                    self.containers.insert(c.id.clone(), c);
                }
            }
        }
        let mut evs = Vec::new();
        if let Some((feed, rx)) = &self.events {
            evs.extend(rx.try_iter());
            if evs.is_empty() && !feed.alive.load(Ordering::SeqCst) {
                return Err("the engine closed the event stream".to_string());
            }
        }
        let ids: Vec<String> = std::mem::take(&mut self.pending).into_iter().collect();
        for id in ids {
            match self.api.inspect(&id) {
                Ok(Some(v)) => self.merge(&v),
                Ok(None) => {
                    self.containers.remove(&id);
                }
                Err(e) => {
                    debuglog::log(Level::Warn, &format!("inspect {id}: {e}"));
                    self.pending.insert(id);
                }
            }
        }
        // gli eventi dopo le letture: sono più recenti dell'inspect fatto ora per i container già in attesa
        for e in evs {
            self.apply(e);
        }
        self.follow_stats();
        Ok(self
            .containers
            .values()
            .map(|c| {
                let mut c = c.clone();
                c.metrics = match (c.state.is_running(), self.stats.get(&c.id)) {
                    (true, Some(s)) => s.latest.lock().map(|m| m.unwrap_or_default()).unwrap_or_default(),
                    _ => Metrics::default(),
                };
                c
            })
            .collect())
    }

    /// Il container `id` si rilegge alla prossima fotografia (dopo un'azione, REQ-70).
    pub fn touch(&mut self, id: &str) {
        self.pending.insert(id.to_string());
    }

    fn reset(&mut self) {
        self.events = None;
        self.stats.clear();
        self.containers.clear();
        self.pending.clear();
    }

    fn apply(&mut self, e: ContainerEvent) {
        if e.id.is_empty() {
            return;
        }
        debuglog::log(Level::Debug, &format!("handling container event: id={} {:?}", e.id, e.op));
        match e.op {
            EventOp::Ignore => {}
            EventOp::Health(h) => {
                if let Some(c) = self.containers.get_mut(&e.id) {
                    c.health = ctop_core::model::Health::parse(&h);
                }
            }
            EventOp::Status(st) => {
                if let Some(c) = self.containers.get_mut(&e.id) {
                    c.state = State::parse(&st);
                }
                self.pending.insert(e.id);
            }
            EventOp::Refresh => {
                if !self.containers.contains_key(&e.id) {
                    let c = Container::new(&e.id, "", State::Created);
                    self.containers.insert(e.id.clone(), c);
                }
                self.pending.insert(e.id);
            }
            EventOp::Delete => {
                self.containers.remove(&e.id);
                self.stats.remove(&e.id);
                self.pending.remove(&e.id);
            }
        }
    }

    /// Unisce l'inspect al container conosciuto: un container che si sta fermando conserva il nome (REQ-20).
    fn merge(&mut self, v: &Value) {
        let mut c = parse::container(v, (self.now)());
        if c.id.is_empty() {
            return;
        }
        if let Some(old) = self.containers.get(&c.id) {
            if c.name.is_empty() {
                c.name = old.name.clone();
            }
            if c.image.is_empty() {
                c.image = old.image.clone();
            }
        }
        self.containers.insert(c.id.clone(), c);
    }

    fn open_events(&self) -> Result<(Feed, Receiver<ContainerEvent>), String> {
        let resp = self.api.stream(EVENTS_PATH)?;
        let feed = Feed::new();
        let (stop, alive) = (feed.stop.clone(), feed.alive.clone());
        let (tx, rx) = channel();
        thread::spawn(move || {
            let mut lines = Lines::new(resp.body);
            while let Some(line) = lines.next_line(&stop) {
                if let Ok(v) = serde_json::from_slice::<Value>(&line)
                    && tx.send(classify(&v)).is_err()
                {
                    break;
                }
            }
            alive.store(false, Ordering::SeqCst);
        });
        Ok((feed, rx))
    }

    /// Un flusso di statistiche per ogni container in esecuzione, chiuso quando il container si ferma.
    fn follow_stats(&mut self) {
        let running: BTreeSet<String> =
            self.containers.values().filter(|c| c.state.is_running()).map(|c| c.id.clone()).collect();
        self.stats.retain(|id, s| running.contains(id) && s._feed.alive.load(Ordering::SeqCst));
        for id in running {
            if self.stats.contains_key(&id) {
                continue;
            }
            let path = format!("/containers/{id}/stats?stream=1");
            let resp = match self.api.stream(&path) {
                Ok(r) => r,
                Err(e) => {
                    debuglog::log(Level::Warn, &format!("stats {id}: {e}"));
                    continue;
                }
            };
            let feed = Feed::new();
            let latest = Arc::new(Mutex::new(None));
            let (stop, alive, out) = (feed.stop.clone(), feed.alive.clone(), latest.clone());
            thread::spawn(move || {
                let mut reader = StatsReader::new();
                let mut lines = Lines::new(resp.body);
                while let Some(line) = lines.next_line(&stop) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                        let m = reader.read(&v);
                        if let Ok(mut l) = out.lock() {
                            *l = Some(m);
                        }
                    }
                }
                alive.store(false, Ordering::SeqCst);
            });
            self.stats.insert(id, Stats { _feed: feed, latest });
        }
    }
}
