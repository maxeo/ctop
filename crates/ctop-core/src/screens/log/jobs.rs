//! I caricamenti della vista log (porta di `loghistory.go` di ctop 0.8.19): pagina precedente salendo
//! (REQ-87), pagina successiva scendendo con la vista staccata (REQ-90), inizio e fine del log (REQ-90, REQ-91),
//! corrispondenze fuori dalle righe caricate (REQ-105, REQ-109). Uno alla volta; l'esito arriva come evento.

use super::search::Matcher;
use super::state::{FAR, Job, JobKind, LogMsg, LogView};
use crate::app::Effect;
use crate::debuglog::{self, Level};
use crate::engine::{LogPage, LogRequest};
use crate::model::LogLine;

impl LogView {
    fn start_job(&mut self, kind: JobKind, request: LogRequest) -> Effect {
        let id = self.next_job;
        self.next_job += 1;
        self.job = Some(Job { id, kind });
        Effect::LogLoad { view: self.view, id: self.id.clone(), job: id, request }
    }

    /// La pagina prima della riga più vecchia caricata (REQ-87); niente se l'inizio è già caricato.
    pub fn load_page(&mut self) -> Option<Effect> {
        if self.start_loaded || self.job.is_some() {
            return None;
        }
        let before = self.cursor(false)?;
        let skip = (!self.detached).then_some(self.lines.len());
        Some(self.start_job(JobKind::Prepend, LogRequest::Older { before: Some(before), skip }))
    }

    /// La pagina dopo la riga più nuova, con la vista staccata (REQ-90).
    pub fn load_next(&mut self) -> Option<Effect> {
        if !self.detached || self.job.is_some() {
            return None;
        }
        let after = self.cursor(true);
        Some(self.start_job(JobKind::Append, LogRequest::Newer { after }))
    }

    /// `Home`: l'inizio del log; se è già caricato porta solo in cima (REQ-90).
    pub fn home(&mut self) -> Option<Effect> {
        if self.start_loaded && !self.detached {
            self.scroll = FAR;
            return None;
        }
        // da ora le righe nuove restano da parte, così nessuna si perde durante il caricamento
        self.detached = true;
        Some(self.start_job(JobKind::Head, LogRequest::Newer { after: None }))
    }

    /// `End`: le righe più recenti; se la vista mostrava una parte vecchia ricarica le ultime 200 (REQ-91).
    pub fn end(&mut self) -> Option<Effect> {
        if !self.detached {
            self.scroll = -FAR;
            return None;
        }
        Some(self.start_job(JobKind::Tail, LogRequest::Older { before: None, skip: Some(0) }))
    }

    /// Esito di un caricamento di pagine.
    pub fn on_page(&mut self, job: u64, result: Result<LogPage, String>) -> Option<Effect> {
        let kind = self.take_job(job)?;
        let page = match result {
            Ok(p) => p,
            Err(e) => {
                debuglog::log(Level::Error, &format!("loading logs: {e}"));
                return self.run_queued();
            }
        };
        match kind {
            JobKind::Prepend => {
                self.prepend(page.lines);
                if !page.more {
                    self.start_loaded = true;
                }
            }
            JobKind::Append => {
                if page.more {
                    self.append(page.lines);
                } else {
                    self.attach(page.lines);
                }
            }
            JobKind::Head => {
                if page.more {
                    self.replace(page.lines);
                } else {
                    // il log sta in una pagina: tutto, e si seguono le righe nuove
                    self.replace(Vec::new());
                    self.attach(page.lines);
                }
                self.start_loaded = true;
                self.scroll = FAR;
            }
            JobKind::Tail => {
                self.replace(Vec::new());
                self.attach(page.lines);
                self.start_loaded = !page.more;
                self.scroll = -FAR;
            }
            JobKind::Find { .. } => {}
        }
        self.run_queued()
    }

    fn take_job(&mut self, job: u64) -> Option<JobKind> {
        match self.job {
            Some(j) if j.id == job => {
                self.job = None;
                Some(j.kind)
            }
            _ => None,
        }
    }

    /// Una ricerca nell'intero log chiesta durante il caricamento parte adesso, se la ricerca non è cambiata.
    fn run_queued(&mut self) -> Option<Effect> {
        let wanted = self.queued.take()?;
        if wanted == self.search_gen && self.search.is_some() { self.find_anywhere() } else { None }
    }

    /// Le righe intorno a una corrispondenza trovata nel log sostituiscono quelle caricate.
    fn replace_around(&mut self, lines: Vec<LogLine>) {
        self.replace(lines);
        self.detached = true;
        self.start_loaded = false;
        self.scroll = 0;
    }

    /// Cerca dalla riga `seq` verso le più vecchie o le più nuove; porta al centro la prima che corrisponde.
    pub fn find_from(&mut self, mut seq: i64, older: bool) -> bool {
        let Some(m) = self.search.clone() else { return false };
        while seq >= self.lo && seq < self.hi() {
            if m.is_match(&self.line_text(seq)) {
                self.current = Some(seq);
                self.scroll_to_line(seq);
                return true;
            }
            seq += if older { -1 } else { 1 };
        }
        false
    }

    /// La corrispondenza successiva tra le righe caricate; la prima parte dalle righe sullo schermo (REQ-109).
    pub fn find_next(&mut self, older: bool) -> bool {
        if self.search.is_none() || self.lines.is_empty() {
            return false;
        }
        let from = match (self.current, self.shown) {
            (Some(m), _) => m + if older { -1 } else { 1 },
            (None, Some((first, last))) => {
                if older {
                    last
                } else {
                    first
                }
            }
            (None, None) => {
                if older {
                    self.hi() - 1
                } else {
                    self.lo
                }
            }
        };
        self.find_from(from, older)
    }

    fn matcher(&self) -> Option<Matcher> {
        self.search.clone()
    }

    /// `n`, `N`, `Enter` con una ricerca attiva (REQ-109): tra le righe caricate e poi nel resto del log.
    pub fn find(&mut self, older: bool) -> Option<Effect> {
        if self.job.is_some() {
            return None;
        }
        if self.find_next(older) {
            self.msg = None;
            return None;
        }
        let matcher = self.matcher()?;
        if older {
            match self.cursor(false).filter(|_| !self.start_loaded) {
                Some(before) => {
                    Some(self.start_job(JobKind::Find { older, any: false }, LogRequest::FindOlder { before, matcher }))
                }
                None => {
                    self.msg = Some(LogMsg::NoOlderMatch);
                    None
                }
            }
        } else {
            match self.cursor(true).filter(|_| self.detached) {
                Some(after) => {
                    Some(self.start_job(JobKind::Find { older, any: false }, LogRequest::FindNewer { after, matcher }))
                }
                None => {
                    self.msg = Some(LogMsg::NoNewerMatch);
                    None
                }
            }
        }
    }

    /// `Enter` nel campo senza righe caricate che corrispondono: si cerca nell'intero log, prima nelle righe
    /// più vecchie e poi in quelle più nuove (REQ-105).
    pub fn find_anywhere(&mut self) -> Option<Effect> {
        if self.job.is_some() {
            self.queued = Some(self.search_gen);
            return None;
        }
        if self.find_next(true) || self.find_next(false) {
            self.msg = None;
            return None;
        }
        let matcher = self.matcher()?;
        if let Some(before) = self.cursor(false).filter(|_| !self.start_loaded) {
            return Some(
                self.start_job(JobKind::Find { older: true, any: true }, LogRequest::FindOlder { before, matcher }),
            );
        }
        self.find_newer_any(matcher)
    }

    fn find_newer_any(&mut self, matcher: Matcher) -> Option<Effect> {
        match self.cursor(true).filter(|_| self.detached) {
            Some(after) => Some(
                self.start_job(JobKind::Find { older: false, any: true }, LogRequest::FindNewer { after, matcher }),
            ),
            None => {
                self.msg = Some(LogMsg::NoMatch);
                None
            }
        }
    }

    /// Esito di una ricerca nel log.
    pub fn on_found(&mut self, job: u64, result: Result<Option<Vec<LogLine>>, String>) -> Option<Effect> {
        let JobKind::Find { older, any } = self.take_job(job)? else { return None };
        let found = match result {
            Ok(f) => f,
            Err(e) => {
                debuglog::log(Level::Error, &format!("searching logs: {e}"));
                None
            }
        };
        match found {
            Some(lines) => {
                self.replace_around(lines);
                if older {
                    self.find_next(true);
                } else {
                    self.scroll = FAR;
                    self.find_next(false);
                }
                self.msg = None;
                self.run_queued()
            }
            None if any && older => match self.matcher() {
                Some(m) => self.find_newer_any(m),
                None => None,
            },
            None => {
                self.msg = Some(if any {
                    LogMsg::NoMatch
                } else if older {
                    LogMsg::NoOlderMatch
                } else {
                    LogMsg::NoNewerMatch
                });
                self.run_queued()
            }
        }
    }

    /// La ricerca cambia: i caricamenti della ricerca vecchia non spostano più la vista.
    pub fn set_search(&mut self, m: Option<Matcher>) {
        self.search_gen += 1;
        self.queued = None;
        if self.job.is_some_and(|j| j.is_search()) {
            self.job = None;
        }
        self.search = m;
        self.current = None;
    }
}
