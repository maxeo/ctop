//! Lo stato della vista log: le righe caricate (una parte del log), le righe nuove tenute da parte, lo
//! scorrimento, la ricerca e il caricamento in corso. Le righe hanno un numero progressivo (`seq`) che non cambia
//! quando se ne aggiungono prima o dopo, così la corrispondenza attuale e il punto di partenza della ricerca
//! restano validi; si riparte da 0 solo quando le righe si sostituiscono tutte.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};

use super::search::{Matcher, SearchMode};
use crate::engine::{LogCursor, cursor_of};
use crate::i18n::Lang;
use crate::model::LogLine;

/// Righe mostrate all'apertura (REQ-81) e lasciate a schermo scendendo oltre l'ultima (REQ-88).
pub const FIRST_LINES: usize = 20;
/// Righe tenute al massimo, più il 10% prima di scartare (REQ-94).
pub const MAX_LINES: usize = 50_000;
pub const SLACK_LINES: usize = 5_000;
/// Righe nuove tenute da parte mentre si guarda una parte vecchia del log (REQ-94).
pub const MAX_PENDING: usize = 10_000;
/// Righe di uno scatto della rotella (REQ-86).
pub const WHEEL_ROWS: i64 = 3;
/// Scorrimento "fino in cima" e "fino in fondo".
pub const FAR: i64 = 1_000_000_000;

/// Il campo di ricerca aperto (REQ-99 - REQ-107).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    pub query: String,
    /// Una riga caricata corrisponde al testo.
    pub matched: bool,
    /// Perché il testo non si può cercare (espressione non valida), vuoto se si può.
    pub bad: String,
    /// La vista è stata fatta scorrere mentre si scriveva: la ricerca riparte da lì.
    pub moved: bool,
    /// La riga da cui parte la ricerca e lo scorrimento all'apertura del campo.
    pub anchor: i64,
    pub anchor_scroll: i64,
}

/// Che cosa sta caricando la vista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    /// La pagina prima della riga più vecchia (REQ-87).
    Prepend,
    /// La pagina dopo la riga più nuova, con la vista staccata dalla coda (REQ-90).
    Append,
    /// L'inizio del log (`Home`, REQ-90).
    Head,
    /// La fine del log (`End`, REQ-91).
    Tail,
    /// Una corrispondenza fuori dalle righe caricate (REQ-105, REQ-109); `any`: cercata da `Enter` nel campo,
    /// prima tra le righe più vecchie e poi tra le più nuove.
    Find { older: bool, any: bool },
}

/// Un caricamento in corso: uno alla volta, come in ctop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub id: u64,
    pub kind: JobKind,
}

impl Job {
    /// Il caricamento appartiene alla ricerca e si annulla se la ricerca cambia.
    pub fn is_search(&self) -> bool {
        matches!(self.kind, JobKind::Find { .. })
    }

    /// Mostra ` (loading...)` nel titolo (REQ-92).
    pub fn shows_loading(&self) -> bool {
        matches!(self.kind, JobKind::Head | JobKind::Tail | JobKind::Find { .. })
    }
}

/// Un messaggio della riga di stato della vista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogMsg {
    NoOlderMatch,
    NoNewerMatch,
    NoMatch,
    NotValidRegex(String),
}

/// Quante righe di schermo occupa ogni riga, per una larghezza e con o senza orari.
#[derive(Clone, Debug, Default)]
pub struct WrapCache {
    pub width: u16,
    pub stamps: bool,
    pub rows: HashMap<i64, usize>,
}

/// La vista log aperta.
#[derive(Clone, Debug)]
pub struct LogView {
    /// Identificativo della vista negli effetti e negli eventi.
    pub view: u64,
    /// Container mostrato.
    pub id: String,
    pub name: String,
    pub lang: Lang,
    /// Righe caricate; `lines[k]` ha numero `lo + k`.
    pub lines: VecDeque<LogLine>,
    pub lo: i64,
    /// La prima riga del log è `lines[0]` (non serve caricare più nulla salendo).
    pub start_loaded: bool,
    /// La vista mostra una parte vecchia del log e non segue le righe nuove.
    pub detached: bool,
    /// Righe nuove tenute da parte mentre la vista è staccata.
    pub pending: VecDeque<LogLine>,
    /// Righe di schermo sotto il bordo in basso dello schermo (negativo: righe vuote sotto l'ultima).
    pub scroll: i64,
    /// Orari del motore davanti alle righe (`t`, REQ-85).
    pub stamps: bool,
    pub prompt: Option<Prompt>,
    pub mode: SearchMode,
    pub selecting: bool,
    pub search: Option<Matcher>,
    /// La riga della corrispondenza attuale (evidenziata in verde).
    pub current: Option<i64>,
    /// L'ultimo spostamento era verso le righe più vecchie (REQ-109).
    pub older: bool,
    pub msg: Option<LogMsg>,
    pub job: Option<Job>,
    pub next_job: u64,
    /// Ricerca nell'intero log chiesta durante un caricamento: parte alla fine, se la ricerca non cambia.
    pub queued: Option<u64>,
    pub search_gen: u64,
    /// Prima e ultima riga a schermo all'ultimo calcolo.
    pub shown: Option<(i64, i64)>,
    /// Dimensione del terminale all'ultimo disegno.
    pub size: Cell<(u16, u16)>,
    pub wraps: RefCell<WrapCache>,
}

impl LogView {
    /// Una vista vuota per il container: le righe arrivano dal flusso.
    pub fn new(view: u64, id: &str, name: &str, lang: Lang) -> Self {
        LogView {
            view,
            id: id.to_string(),
            name: name.to_string(),
            lang,
            lines: VecDeque::new(),
            lo: 0,
            start_loaded: false,
            detached: false,
            pending: VecDeque::new(),
            scroll: 0,
            stamps: false,
            prompt: None,
            mode: SearchMode::Base,
            selecting: false,
            search: None,
            current: None,
            older: false,
            msg: None,
            job: None,
            next_job: 1,
            queued: None,
            search_gen: 0,
            shown: None,
            size: Cell::new((0, 0)),
            wraps: RefCell::new(WrapCache::default()),
        }
    }

    /// Numero della riga dopo l'ultima caricata.
    pub fn hi(&self) -> i64 {
        self.lo + self.lines.len() as i64
    }

    /// La riga con questo numero, se è caricata.
    pub fn line(&self, seq: i64) -> Option<&LogLine> {
        if seq < self.lo {
            return None;
        }
        self.lines.get((seq - self.lo) as usize)
    }

    /// Il cursore della riga più vecchia o più nuova caricata.
    pub fn cursor(&self, newest: bool) -> Option<LogCursor> {
        cursor_of(self.lines.iter(), newest)
    }

    /// Righe nuove dal flusso (REQ-81, REQ-89, REQ-94).
    pub fn arrive(&mut self, lines: Vec<LogLine>) {
        if self.detached {
            for l in lines {
                if self.pending.len() >= MAX_PENDING {
                    self.pending.pop_front();
                }
                self.pending.push_back(l);
            }
        } else {
            self.append(lines);
        }
    }

    /// Aggiunge righe in fondo; la vista resta ferma se non è in fondo, riempie le righe vuote e poi segue le
    /// nuove se è in fondo (REQ-88, REQ-89). Oltre il limite scarta le più vecchie (REQ-94).
    pub fn append(&mut self, lines: Vec<LogLine>) {
        let from = self.hi();
        self.lines.extend(lines);
        let to = self.hi();
        if self.lines.len() > MAX_LINES + SLACK_LINES {
            self.drop_oldest(self.lines.len() - MAX_LINES);
        }
        if self.scroll == 0 && !self.detached {
            return;
        }
        let added = self.rows_between(from.max(self.lo), to);
        if self.scroll < 0 && !self.detached {
            self.scroll = (self.scroll + added).min(0);
        } else {
            self.scroll += added;
        }
    }

    /// Aggiunge una pagina prima della riga più vecchia: lo schermo resta fermo (REQ-87). Oltre il limite scarta
    /// le più nuove e stacca la vista dalla coda (REQ-94).
    pub fn prepend(&mut self, lines: Vec<LogLine>) {
        for l in lines.into_iter().rev() {
            self.lines.push_front(l);
            self.lo -= 1;
        }
        if self.lines.len() > MAX_LINES + SLACK_LINES {
            let n = self.lines.len() - MAX_LINES;
            let hi = self.hi();
            self.scroll = (self.scroll - self.rows_between(hi - n as i64, hi)).max(0);
            for _ in 0..n {
                self.lines.pop_back();
            }
            self.detached = true;
            let hi = self.hi();
            if self.current.is_some_and(|m| m >= hi) {
                self.current = None;
            }
        }
    }

    fn drop_oldest(&mut self, n: usize) {
        for _ in 0..n {
            self.lines.pop_front();
        }
        self.lo += n as i64;
        self.start_loaded = false;
        if self.current.is_some_and(|m| m < self.lo) {
            self.current = None;
        }
        if let Some(p) = self.prompt.as_mut() {
            p.anchor = p.anchor.max(self.lo);
        }
        self.wraps.borrow_mut().rows.retain(|k, _| *k >= self.lo);
    }

    /// Sostituisce tutte le righe caricate.
    pub fn replace(&mut self, lines: Vec<LogLine>) {
        self.lines = lines.into();
        self.lo = 0;
        self.current = None;
        self.shown = None;
        self.wraps.borrow_mut().rows.clear();
        if let Some(p) = self.prompt.as_mut() {
            p.anchor = 0;
        }
    }

    /// Aggiunge l'ultima pagina di una vista staccata e poi le righe nuove arrivate nel frattempo, e torna a
    /// seguire la coda (REQ-90, REQ-91).
    pub fn attach(&mut self, page: Vec<LogLine>) {
        let after = page.last().map(|l| l.nanos).or_else(|| self.lines.back().map(|l| l.nanos));
        let pending: Vec<LogLine> =
            std::mem::take(&mut self.pending).into_iter().filter(|l| after.is_none_or(|a| l.nanos > a)).collect();
        self.append(page);
        self.detached = false;
        self.append(pending);
    }
}
