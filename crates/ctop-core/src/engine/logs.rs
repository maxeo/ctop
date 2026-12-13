//! La sorgente dei log di un container e le richieste della vista log (capitolo 5).
//!
//! Il modello è quello di ctop 0.8.19: la vista tiene una parte del log; le righe nuove arrivano da un flusso
//! ([`LogSource::follow`]) e le altre si caricano a pagine con un cursore ([`LogCursor`]) che conta anche le
//! righe con lo stesso orario, così nessuna riga viene saltata o ripetuta (REQ-93). Ogni chiamata tiene in
//! memoria al massimo una pagina, qualunque sia la lunghezza del log (REQ-94).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::model::LogLine;
use crate::screens::log::Matcher;

/// Righe di una pagina (REQ-87, REQ-90, REQ-91).
pub const PAGE_LINES: usize = 200;

/// Una posizione nel log: l'orario di una riga caricata e quante righe caricate hanno esattamente
/// quell'orario (contando dal bordo).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LogCursor {
    pub nanos: i64,
    pub same: usize,
}

/// Una pagina di righe, dalla più vecchia; `more` dice se oltre la pagina ci sono altre righe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogPage {
    pub lines: Vec<LogLine>,
    pub more: bool,
}

/// Le righe che arrivano dal motore, una alla volta.
pub trait LogStream: Send {
    /// La riga successiva; aspetta che arrivi. `None` quando il flusso è finito o è stato fermato.
    fn next_line(&mut self) -> Option<LogLine>;
}

/// Il log di un container. Le chiamate possono bloccare: l'eseguibile le fa in un thread.
pub trait LogSource: Send {
    /// Le ultime `tail` righe e poi quelle nuove man mano che arrivano (REQ-81). Il flusso controlla `stop` e
    /// finisce appena vale `true`.
    fn follow(&mut self, tail: usize, stop: Arc<AtomicBool>) -> Result<Box<dyn LogStream>, String>;

    /// Fino a una pagina di righe prima di `before` (`None`: dalla fine del log), dalla più vecchia. `skip` è il
    /// numero di righe caricate dal cursore alla fine del log, se si sa (aiuta Docker a leggere solo la coda).
    fn older(&mut self, before: Option<LogCursor>, skip: Option<usize>) -> Result<LogPage, String>;

    /// Fino a una pagina di righe dopo `after` (`None`: dall'inizio del log), dalla più vecchia.
    fn newer(&mut self, after: Option<LogCursor>) -> Result<LogPage, String>;

    /// La riga più nuova prima di `before` che corrisponde, con fino a 100 righe prima e 100 dopo (REQ-105).
    fn find_older(&mut self, before: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String>;

    /// La riga più vecchia dopo `after` che corrisponde, con fino a 100 righe prima e 100 dopo (REQ-105).
    fn find_newer(&mut self, after: LogCursor, matcher: &Matcher) -> Result<Option<Vec<LogLine>>, String>;
}

/// Una richiesta della vista log al motore (effetto `LogLoad`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogRequest {
    /// [`LogSource::older`].
    Older { before: Option<LogCursor>, skip: Option<usize> },
    /// [`LogSource::newer`].
    Newer { after: Option<LogCursor> },
    /// [`LogSource::find_older`].
    FindOlder { before: LogCursor, matcher: Matcher },
    /// [`LogSource::find_newer`].
    FindNewer { after: LogCursor, matcher: Matcher },
}

/// Un evento della vista log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogEvent {
    /// Righe arrivate dal flusso (le prime sono le ultime 20 del log).
    Lines(Vec<LogLine>),
    /// Il flusso è finito (container fermo, errore): non arrivano più righe.
    Ended,
    /// Esito della richiesta `job` di tipo `Older` o `Newer`.
    Page { job: u64, result: Result<LogPage, String> },
    /// Esito della richiesta `job` di tipo `FindOlder` o `FindNewer`: le righe intorno alla corrispondenza.
    Found { job: u64, result: Result<Option<Vec<LogLine>>, String> },
}
