//! Le pagine e le ricerche lette dal log come flusso, dalla riga più vecchia (porta di `log_window.go` di ctop
//! 0.8.19). Ogni raccoglitore tiene al massimo una pagina di righe: la memoria non cresce con la lunghezza del
//! log (REQ-94). `add` restituisce `false` quando il resto del log non serve più e la lettura si può fermare.
//!
//! Il cursore conta le righe caricate con lo stesso orario, così le righe con orari uguali non vengono saltate
//! né ripetute (REQ-93). I connettori veri leggono il log dal motore e passano le righe a questi raccoglitori;
//! il connettore `mock` e i test le generano.

use std::collections::VecDeque;

use super::logs::{LogCursor, LogPage};
use crate::model::LogLine;

/// Il cursore della riga più vecchia (`newest == false`) o più nuova di `lines`, con quante righe al bordo hanno
/// lo stesso orario.
pub fn cursor_of<'a>(lines: impl DoubleEndedIterator<Item = &'a LogLine>, newest: bool) -> Option<LogCursor> {
    let mut it: Box<dyn Iterator<Item = &LogLine>> = if newest { Box::new(lines.rev()) } else { Box::new(lines) };
    let first = it.next()?;
    let same = 1 + it.take_while(|l| l.nanos == first.nanos).count();
    Some(LogCursor { nanos: first.nanos, same })
}

/// Le ultime `n` righe lette.
#[derive(Debug)]
pub struct TailLines {
    n: usize,
    lines: VecDeque<LogLine>,
    dropped: bool,
}

impl TailLines {
    pub fn new(n: usize) -> Self {
        TailLines { n, lines: VecDeque::new(), dropped: false }
    }

    pub fn add(&mut self, line: LogLine) -> bool {
        self.lines.push_back(line);
        if self.lines.len() > self.n {
            self.lines.pop_front();
            self.dropped = true;
        }
        true
    }

    pub fn result(self) -> LogPage {
        LogPage { lines: self.lines.into(), more: self.dropped }
    }
}

/// Le ultime `n` righe prima del cursore: le ultime `cur.same` righe con l'orario del cursore sono quelle già
/// caricate e restano fuori.
#[derive(Debug)]
pub struct PageBefore {
    cur: LogCursor,
    n: usize,
    lines: VecDeque<LogLine>,
    dropped: bool,
}

impl PageBefore {
    pub fn new(cur: LogCursor, n: usize) -> Self {
        PageBefore { cur, n, lines: VecDeque::new(), dropped: false }
    }

    pub fn add(&mut self, line: LogLine) -> bool {
        if line.nanos > self.cur.nanos {
            return false;
        }
        self.lines.push_back(line);
        if self.lines.len() > self.n + self.cur.same {
            self.lines.pop_front();
            self.dropped = true;
        }
        true
    }

    pub fn result(mut self) -> LogPage {
        for _ in 0..self.cur.same {
            match self.lines.back() {
                Some(l) if l.nanos == self.cur.nanos => {
                    self.lines.pop_back();
                }
                _ => break,
            }
        }
        let mut more = self.dropped;
        while self.lines.len() > self.n {
            self.lines.pop_front();
            more = true;
        }
        LogPage { lines: self.lines.into(), more }
    }
}

/// Salta le righe fino al cursore: le più vecchie e le prime `cur.same` con l'orario del cursore.
#[derive(Debug)]
struct AfterCursor {
    cur: Option<LogCursor>,
    seen: usize,
}

impl AfterCursor {
    fn skip(&mut self, line: &LogLine) -> bool {
        let Some(cur) = self.cur else { return false };
        if line.nanos < cur.nanos {
            return true;
        }
        if line.nanos == cur.nanos && self.seen < cur.same {
            self.seen += 1;
            return true;
        }
        false
    }
}

/// Le prime `n` righe dopo il cursore (`None`: dall'inizio del log).
#[derive(Debug)]
pub struct PageAfter {
    after: AfterCursor,
    n: usize,
    lines: Vec<LogLine>,
    more: bool,
}

impl PageAfter {
    pub fn new(cur: Option<LogCursor>, n: usize) -> Self {
        PageAfter { after: AfterCursor { cur, seen: 0 }, n, lines: Vec::new(), more: false }
    }

    pub fn add(&mut self, line: LogLine) -> bool {
        if self.after.skip(&line) {
            return true;
        }
        if self.lines.len() == self.n {
            self.more = true;
            return false;
        }
        self.lines.push(line);
        true
    }

    pub fn result(self) -> LogPage {
        LogPage { lines: self.lines, more: self.more }
    }
}

/// La riga più nuova prima del cursore che corrisponde, con fino a `half` righe prima e dopo.
pub struct FindBefore<'m> {
    cur: LogCursor,
    matches: &'m dyn Fn(&str) -> bool,
    half: usize,
    ring: VecDeque<LogLine>,
    delay: VecDeque<LogLine>,
    win: Vec<LogLine>,
    tail: usize,
    found: bool,
}

impl<'m> FindBefore<'m> {
    pub fn new(cur: LogCursor, matches: &'m dyn Fn(&str) -> bool, half: usize) -> Self {
        FindBefore {
            cur,
            matches,
            half,
            ring: VecDeque::new(),
            delay: VecDeque::new(),
            win: Vec::new(),
            tail: 0,
            found: false,
        }
    }

    pub fn add(&mut self, line: LogLine) -> bool {
        if line.nanos > self.cur.nanos {
            return false;
        }
        // le ultime cur.same righe sono quelle caricate: una riga si guarda solo dopo averne lette cur.same
        let line = if self.cur.same > 0 {
            self.delay.push_back(line);
            if self.delay.len() <= self.cur.same {
                return true;
            }
            match self.delay.pop_front() {
                Some(l) => l,
                None => return true,
            }
        } else {
            line
        };
        if (self.matches)(&line.text) {
            self.win = self.ring.iter().cloned().collect();
            self.win.push(line.clone());
            self.tail = self.half;
            self.found = true;
        } else if self.tail > 0 {
            self.win.push(line.clone());
            self.tail -= 1;
        }
        self.ring.push_back(line);
        if self.ring.len() > self.half {
            self.ring.pop_front();
        }
        true
    }

    pub fn result(self) -> Option<Vec<LogLine>> {
        self.found.then_some(self.win)
    }
}

/// La riga più vecchia dopo il cursore che corrisponde, con fino a `half` righe prima e dopo.
pub struct FindAfter<'m> {
    after: AfterCursor,
    matches: &'m dyn Fn(&str) -> bool,
    half: usize,
    ring: VecDeque<LogLine>,
    win: Vec<LogLine>,
    tail: usize,
    found: bool,
}

impl<'m> FindAfter<'m> {
    pub fn new(cur: LogCursor, matches: &'m dyn Fn(&str) -> bool, half: usize) -> Self {
        FindAfter {
            after: AfterCursor { cur: Some(cur), seen: 0 },
            matches,
            half,
            ring: VecDeque::new(),
            win: Vec::new(),
            tail: 0,
            found: false,
        }
    }

    pub fn add(&mut self, line: LogLine) -> bool {
        if self.after.skip(&line) {
            return true;
        }
        if self.found {
            if self.tail == 0 {
                return false;
            }
            self.win.push(line);
            self.tail -= 1;
            return true;
        }
        if (self.matches)(&line.text) {
            self.win = self.ring.iter().cloned().collect();
            self.win.push(line);
            self.tail = self.half;
            self.found = true;
            return true;
        }
        self.ring.push_back(line);
        if self.ring.len() > self.half {
            self.ring.pop_front();
        }
        true
    }

    pub fn result(self) -> Option<Vec<LogLine>> {
        self.found.then_some(self.win)
    }
}
