//! I log del connettore `mock` (REQ-16): ogni container riceve una riga di testo fisso ogni 250 ms dall'avvio del
//! connettore. La cronologia si genera dall'orologio, senza tenerla in memoria; pagine e ricerche usano gli
//! stessi raccoglitori dei connettori veri (`ctop_core::engine::logwindow`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ctop_core::clock::Clock;
use ctop_core::engine::{
    FindAfter, FindBefore, LogCursor, LogPage, LogSource, LogStream, PAGE_LINES, PageAfter, PageBefore, TailLines,
};
use ctop_core::model::LogLine;
use ctop_core::screens::log::Matcher;

use crate::mock::{LOG_PERIOD, MOCK_LOG_LINE};

/// Il log finto di un container.
#[derive(Clone)]
pub struct MockLogs {
    clock: Arc<dyn Clock>,
    /// Tempo dell'orologio all'avvio del connettore.
    origin: Duration,
    /// Orario della prima riga, in nanosecondi dal 1970.
    epoch_nanos: i64,
}

impl MockLogs {
    pub fn new(clock: Arc<dyn Clock>, origin: Duration, epoch_nanos: i64) -> Self {
        MockLogs { clock, origin, epoch_nanos }
    }

    /// Righe scritte finora.
    pub fn count(&self) -> u64 {
        let el = self.clock.elapsed().saturating_sub(self.origin);
        (el.as_millis() / LOG_PERIOD.as_millis()) as u64
    }

    fn line(&self, i: u64) -> LogLine {
        let nanos = self.epoch_nanos + (i as i64 + 1) * LOG_PERIOD.as_nanos() as i64;
        LogLine::utc(nanos, MOCK_LOG_LINE)
    }

    /// Le righe dalla prima, come le legge un connettore vero dal motore.
    fn read(&self, mut add: impl FnMut(LogLine) -> bool) {
        for i in 0..self.count() {
            if !add(self.line(i)) {
                break;
            }
        }
    }
}

/// Il flusso delle righe nuove del log finto.
struct MockStream {
    logs: MockLogs,
    next: u64,
    stop: Arc<AtomicBool>,
}

impl LogStream for MockStream {
    fn next_line(&mut self) -> Option<LogLine> {
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return None;
            }
            if self.next < self.logs.count() {
                self.next += 1;
                return Some(self.logs.line(self.next - 1));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl LogSource for MockLogs {
    fn follow(&mut self, tail: usize, stop: Arc<AtomicBool>) -> Result<Box<dyn LogStream>, String> {
        let next = self.count().saturating_sub(tail as u64);
        Ok(Box::new(MockStream { logs: self.clone(), next, stop }))
    }

    fn older(&mut self, before: Option<LogCursor>, _skip: Option<usize>) -> Result<LogPage, String> {
        match before {
            None => {
                let mut t = TailLines::new(PAGE_LINES);
                self.read(|l| t.add(l));
                Ok(t.result())
            }
            Some(cur) => {
                let mut p = PageBefore::new(cur, PAGE_LINES);
                self.read(|l| p.add(l));
                Ok(p.result())
            }
        }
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
