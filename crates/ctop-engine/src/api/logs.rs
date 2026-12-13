//! I log di un container letti dal motore come flusso (capitolo 5), porta di `docker_logs.go` di ctop 0.8.19.
//! Senza TTY il motore mette davanti a ogni blocco un'intestazione di 8 byte (tolta da [`Demux`], REQ-82); con
//! il TTY il testo arriva com'è. `timestamps=1` dà l'orario di ogni riga (REQ-85), che serve anche al
//! cursore delle pagine (REQ-93).

use std::io::{self, Read};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ctop_core::engine::{
    FindAfter, FindBefore, LogCursor, LogPage, LogSource, LogStream, PAGE_LINES, PageAfter, PageBefore, TailLines,
    clean_log_text, split_engine_timestamp,
};
use ctop_core::model::LogLine;
use ctop_core::screens::log::Matcher;

use super::EngineApi;
use crate::demux::Demux;
use crate::http::{Body, Lines};

/// Il corpo dei log senza le intestazioni dei blocchi: il primo byte dice se ci sono (0, 1 o 2 sono il tipo
/// di flusso di un blocco; un log con TTY comincia con l'orario).
pub struct LogBody<R: Read> {
    inner: R,
    framed: Option<bool>,
    demux: Demux,
    out: Vec<u8>,
    pos: usize,
}

impl<R: Read> LogBody<R> {
    pub fn new(inner: R) -> Self {
        LogBody { inner, framed: None, demux: Demux::new(), out: Vec::new(), pos: 0 }
    }
}

impl<R: Read> Read for LogBody<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.pos < self.out.len() {
                let n = (self.out.len() - self.pos).min(buf.len());
                buf[..n].copy_from_slice(&self.out[self.pos..self.pos + n]);
                self.pos += n;
                return Ok(n);
            }
            let mut raw = [0u8; 16 * 1024];
            let n = self.inner.read(&mut raw)?;
            if n == 0 {
                return Ok(0);
            }
            let framed = *self.framed.get_or_insert(raw[0] <= 2);
            self.out = if framed { self.demux.feed(&raw[..n]) } else { raw[..n].to_vec() };
            self.pos = 0;
        }
    }
}

/// Una riga del log: orario del motore e testo ripulito. Una riga senza orario prende quello della riga prima.
pub fn parse_line(raw: &[u8], last: &mut i64) -> LogLine {
    let text = String::from_utf8_lossy(raw);
    let text = text.trim_end_matches('\r');
    let (nanos, rest) = match split_engine_timestamp(text) {
        Some((n, rest)) => (n, rest),
        None => (*last, text),
    };
    *last = nanos;
    LogLine::utc(nanos, &clean_log_text(rest))
}

/// Il log di un container.
#[derive(Clone)]
pub struct EngineLogs {
    api: EngineApi,
    id: String,
}

impl EngineLogs {
    pub fn new(api: EngineApi, id: &str) -> Self {
        EngineLogs { api, id: id.to_string() }
    }

    fn path(&self, follow: bool, tail: Option<usize>, since: Option<i64>) -> String {
        let mut p = format!("/containers/{}/logs?stdout=1&stderr=1&timestamps=1", self.id);
        if follow {
            p.push_str("&follow=1");
        }
        match tail {
            Some(n) => p.push_str(&format!("&tail={n}")),
            None => p.push_str("&tail=all"),
        }
        if let Some(s) = since {
            p.push_str(&format!("&since={s}"));
        }
        p
    }

    fn open(&self, follow: bool, tail: Option<usize>, since: Option<i64>) -> Result<Lines<LogBody<Body>>, String> {
        let resp = self.api.stream(&self.path(follow, tail, since))?;
        Ok(Lines::new(LogBody::new(resp.body)))
    }

    /// Legge il log senza seguirlo (le ultime `tail` righe, dal secondo di `since`), dalla riga più vecchia;
    /// si ferma appena `add` restituisce `false`. Restituisce le righe lette.
    fn read(
        &self,
        tail: Option<usize>,
        since: Option<i64>,
        mut add: impl FnMut(LogLine) -> bool,
    ) -> Result<usize, String> {
        let mut lines = self.open(false, tail, since)?;
        let never = AtomicBool::new(false);
        let (mut last, mut read) = (0i64, 0usize);
        while let Some(raw) = lines.next_line(&never) {
            read += 1;
            if !add(parse_line(&raw, &mut last)) {
                break;
            }
        }
        Ok(read)
    }

    fn since_of(cur: LogCursor) -> i64 {
        cur.nanos.div_euclid(1_000_000_000)
    }
}

/// Il flusso delle righe nuove.
struct EngineStream {
    lines: Lines<LogBody<Body>>,
    stop: Arc<AtomicBool>,
    last: i64,
}

impl LogStream for EngineStream {
    fn next_line(&mut self) -> Option<LogLine> {
        let raw = self.lines.next_line(&self.stop)?;
        Some(parse_line(&raw, &mut self.last))
    }
}

impl LogSource for EngineLogs {
    fn follow(&mut self, tail: usize, stop: Arc<AtomicBool>) -> Result<Box<dyn LogStream>, String> {
        Ok(Box::new(EngineStream { lines: self.open(true, Some(tail), None)?, stop, last: 0 }))
    }

    /// Docker applica `tail` prima del filtro sul tempo: se le righe caricate arrivano alla fine del log
    /// (`skip` noto) si leggono le ultime `skip` + pagina righe; altrimenti, o se sono tutte più nuove, il log
    /// dall'inizio fino al cursore. In entrambi i casi si tiene al più una pagina.
    fn older(&mut self, before: Option<LogCursor>, skip: Option<usize>) -> Result<LogPage, String> {
        let Some(cur) = before else {
            let mut t = TailLines::new(PAGE_LINES);
            let read = self.read(Some(PAGE_LINES + 1), None, |l| t.add(l))?;
            let mut page = t.result();
            page.more = read > PAGE_LINES;
            return Ok(page);
        };
        if let Some(skip) = skip {
            let tail = skip + cur.same + PAGE_LINES;
            let mut p = PageBefore::new(cur, PAGE_LINES);
            let read = self.read(Some(tail), None, |l| {
                p.add(l);
                true
            })?;
            let page = p.result();
            if read < tail {
                return Ok(page);
            }
            if !page.lines.is_empty() {
                return Ok(LogPage { lines: page.lines, more: true });
            }
        }
        let mut p = PageBefore::new(cur, PAGE_LINES);
        self.read(None, None, |l| p.add(l))?;
        Ok(p.result())
    }

    fn newer(&mut self, after: Option<LogCursor>) -> Result<LogPage, String> {
        let mut p = PageAfter::new(after, PAGE_LINES);
        self.read(None, after.map(Self::since_of), |l| p.add(l))?;
        Ok(p.result())
    }

    fn find_older(&mut self, before: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        let m = |s: &str| matcher.is_match(s);
        let mut f = FindBefore::new(before, &m, PAGE_LINES / 2);
        self.read(None, None, |l| f.add(l))?;
        Ok(f.result())
    }

    fn find_newer(&mut self, after: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        let m = |s: &str| matcher.is_match(s);
        let mut f = FindAfter::new(after, &m, PAGE_LINES / 2);
        self.read(None, Some(Self::since_of(after)), |l| f.add(l))?;
        Ok(f.result())
    }
}
