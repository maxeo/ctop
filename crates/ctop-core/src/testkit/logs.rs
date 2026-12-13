//! Un log in memoria per i test della vista log: risponde agli effetti `LogOpen` e `LogLoad` con gli stessi
//! raccoglitori dei connettori (pagine di 200 righe, ricerche con 100 righe intorno).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::app::Effect;
use crate::engine::{
    EngineEvent, FindAfter, FindBefore, LogCursor, LogEvent, LogPage, LogRequest, LogSource, LogStream, PAGE_LINES,
    PageAfter, PageBefore, TailLines,
};
use crate::model::{LogLine, nanos_utc};
use crate::screens::log::Matcher;

/// Orario della prima riga dei log di prova: 2026-12-12 20:00:00 UTC.
pub fn log_epoch() -> i64 {
    nanos_utc(2026, 12, 12, 20, 0, 0, 0)
}

/// `n` righe con il testo dato dall'indice, un secondo l'una dall'altra.
pub fn numbered_lines(n: usize, text: impl Fn(usize) -> String) -> Vec<LogLine> {
    (0..n).map(|i| LogLine::utc(log_epoch() + i as i64 * 1_000_000_000, &text(i))).collect()
}

/// Un log in memoria; le righe nuove si aggiungono con [`MemLog::push`].
#[derive(Clone, Debug, Default)]
pub struct MemLog {
    pub lines: Vec<LogLine>,
    /// Richieste ricevute, in ordine (per controllare che la ricerca legga il log come flusso).
    pub requests: Vec<LogRequest>,
}

impl MemLog {
    pub fn new(lines: Vec<LogLine>) -> Self {
        MemLog { lines, requests: Vec::new() }
    }

    fn read(&self, mut add: impl FnMut(LogLine) -> bool) {
        for l in &self.lines {
            if !add(l.clone()) {
                break;
            }
        }
    }

    /// La risposta a un effetto della vista log, come evento del motore; `None` per gli altri effetti.
    pub fn answer(&mut self, effect: &Effect) -> Option<EngineEvent> {
        match effect {
            Effect::LogOpen { view, tail, .. } => {
                let from = self.lines.len().saturating_sub(*tail);
                Some(EngineEvent::Log { view: *view, event: LogEvent::Lines(self.lines[from..].to_vec()) })
            }
            Effect::LogLoad { view, job, request, .. } => {
                self.requests.push(request.clone());
                let event = match request.clone() {
                    LogRequest::Older { before, skip } => {
                        LogEvent::Page { job: *job, result: self.older(before, skip) }
                    }
                    LogRequest::Newer { after } => LogEvent::Page { job: *job, result: self.newer(after) },
                    LogRequest::FindOlder { before, matcher } => {
                        LogEvent::Found { job: *job, result: self.find_older(before, &matcher) }
                    }
                    LogRequest::FindNewer { after, matcher } => {
                        LogEvent::Found { job: *job, result: self.find_newer(after, &matcher) }
                    }
                };
                Some(EngineEvent::Log { view: *view, event })
            }
            _ => None,
        }
    }
}

struct NoStream;

impl LogStream for NoStream {
    fn next_line(&mut self) -> Option<LogLine> {
        None
    }
}

impl LogSource for MemLog {
    fn follow(&mut self, _tail: usize, _stop: Arc<AtomicBool>) -> Result<Box<dyn LogStream>, String> {
        Ok(Box::new(NoStream))
    }

    fn older(&mut self, before: Option<LogCursor>, _skip: Option<usize>) -> Result<LogPage, String> {
        Ok(match before {
            None => {
                let mut t = TailLines::new(PAGE_LINES);
                self.read(|l| t.add(l));
                t.result()
            }
            Some(cur) => {
                let mut p = PageBefore::new(cur, PAGE_LINES);
                self.read(|l| p.add(l));
                p.result()
            }
        })
    }

    fn newer(&mut self, after: Option<LogCursor>) -> Result<LogPage, String> {
        let mut p = PageAfter::new(after, PAGE_LINES);
        self.read(|l| p.add(l));
        Ok(p.result())
    }

    fn find_older(&mut self, before: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        let m = |s: &str| matcher.is_match(s);
        let mut f = FindBefore::new(before, &m, PAGE_LINES / 2);
        self.read(|l| f.add(l));
        Ok(f.result())
    }

    fn find_newer(&mut self, after: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        let m = |s: &str| matcher.is_match(s);
        let mut f = FindAfter::new(after, &m, PAGE_LINES / 2);
        self.read(|l| f.add(l));
        Ok(f.result())
    }
}
