//! Il confine verso il motore dei container: il trait [`Connector`] che i connettori (`ctop-engine`)
//! realizzano, e gli eventi che l'eseguibile porta al nucleo.
//!
//! Il nucleo non chiama mai un connettore: chiede con un [`Effect`](crate::app::Effect) (per esempio
//! `Connect`, `Action`, `LogOpen`) e riceve il risultato come [`EngineEvent`]. Così si prova tutto senza motore
//! e senza thread.
//!
//! - `logs.rs`: la sorgente dei log di un container ([`LogSource`]) e gli eventi della vista log;
//! - `logwindow.rs`: le pagine e le ricerche lette dal log come flusso (REQ-87 - REQ-94), comuni ai connettori;
//! - `logtext.rs`: pulizia delle righe (sequenze ANSI, REQ-82);
//! - `shell.rs`: la shell nel container (capitolo 7): comando, terminale prestato, esito.

mod logs;
mod logtext;
mod logwindow;
mod shell;

pub use logs::{LogCursor, LogEvent, LogPage, LogRequest, LogSource, LogStream, PAGE_LINES};
pub use logtext::{clean_log_text, split_engine_timestamp};
pub use logwindow::{FindAfter, FindBefore, PageAfter, PageBefore, TailLines, cursor_of};
pub use shell::{RefusedShell, ShellCommand, ShellError, ShellExec, ShellExit, ShellTty};

use crate::i18n::{Lang, Text, tr};
use crate::model::{Container, ContainerDetails};

/// Perché un tentativo di connessione non è riuscito (REQ-3, REQ-5, REQ-10).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ConnectFailure {
    /// `CONTAINER_HOST` con uno schema non ammesso (REQ-5).
    UnsupportedContainerHost { value: String },
    /// Nessun socket di Podman (REQ-3): i socket provati.
    NoPodmanSocket { tried: Vec<String> },
    /// Errore del sistema o del motore, non tradotto (REQ-214).
    Other(String),
}

impl ConnectFailure {
    /// La causa nella lingua scelta.
    pub fn message(&self, lang: Lang) -> String {
        match self {
            ConnectFailure::UnsupportedContainerHost { value } => {
                tr(lang, Text::ContainerHostUnsupported, &[("value", value)])
            }
            ConnectFailure::NoPodmanSocket { tried } => tr(lang, Text::NoPodmanSocket, &[("socks", &tried.join(", "))]),
            ConnectFailure::Other(cause) => cause.clone(),
        }
    }
}

/// Un'azione sul container (capitolo 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerAction {
    Start,
    Stop,
    Remove,
    Pause,
    Unpause,
    Restart,
    StopAndRemove,
}

impl ContainerAction {
    /// Secondi concessi a stop e restart prima di forzare (REQ-70).
    pub const STOP_TIMEOUT_SECS: u32 = 3;
}

/// Quello che si chiede al motore dal menu: un'azione o il commit in un'immagine (REQ-70, REQ-72).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ActionRequest {
    Action(ContainerAction),
    Commit { repo: String, tag: String },
}

/// Perché un'azione non è riuscita (REQ-71, REQ-16).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ActionError {
    /// Il connettore non sa eseguire azioni (connettore `mock`, REQ-16).
    NotImplemented,
    /// Lo start non è riuscito a leggere il container: `cannot inspect container: <causa>`.
    Inspect(String),
    /// Il motore ha rifiutato l'azione: la causa, non tradotta (REQ-214). Per stop + remove `stop` dice se a
    /// fallire è stato lo stop.
    Engine { cause: String, stop: bool },
}

impl ActionError {
    /// Un errore del motore.
    pub fn engine(cause: impl Into<String>) -> Self {
        ActionError::Engine { cause: cause.into(), stop: false }
    }
}

/// Un connettore verso un motore dei container. Le chiamate possono bloccare: l'eseguibile le fa in un thread.
pub trait Connector: Send {
    /// Il nome del connettore (`docker`, `podman`, `mock`).
    fn name(&self) -> &'static str;

    /// L'indirizzo del motore da usare per il prossimo tentativo (REQ-2 - REQ-5), letto di nuovo a ogni tentativo.
    fn resolve(&mut self) -> Result<String, ConnectFailure>;

    /// Verifica che il motore risponda, con la sola richiesta di ping (REQ-6).
    fn ping(&mut self, endpoint: &str) -> Result<(), ConnectFailure>;

    /// I container con le ultime metriche (REQ-20). Un errore vuol dire connessione caduta (REQ-9).
    fn containers(&mut self) -> Result<Vec<Container>, String>;

    /// Esegue un'azione o un commit su un container (REQ-70 - REQ-72). Stop e restart concedono
    /// [`ContainerAction::STOP_TIMEOUT_SECS`] secondi; remove non forza; stop + remove ferma solo un container in
    /// esecuzione e poi rimuove; start legge prima il container (errore [`ActionError::Inspect`]).
    fn action(&mut self, id: &str, request: &ActionRequest) -> Result<(), ActionError>;

    /// La sorgente dei log del container `id` (capitolo 5). Si usa fuori dal lucchetto del connettore, in un
    /// thread suo: una ricerca lunga non ferma l'aggiornamento dell'elenco.
    fn logs(&mut self, id: &str) -> Box<dyn LogSource>;

    /// I dettagli del container `id` letti dal motore (REQ-138 - REQ-142); `Ok(None)` se il connettore non li
    /// fornisce (connettore `mock`, REQ-146). Gli istanti sono in UTC: l'eseguibile li porta in ora locale.
    fn details(&mut self, id: &str) -> Result<Option<ContainerDetails>, String>;

    /// La shell da aprire nel container `id` (capitolo 7). Si usa fuori dal lucchetto del connettore, come i
    /// log: su Linux e macOS passa per la connessione al motore (REQ-153), su Windows per il comando `docker` o
    /// `podman` (REQ-154).
    fn shell(&mut self, id: &str) -> Box<dyn ShellExec>;
}

/// Quello che succede dal lato del motore, portato al nucleo come input.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    /// Un tentativo è partito verso questo indirizzo.
    Attempting { endpoint: String },
    /// Il motore ha risposto al ping (REQ-11).
    Connected,
    /// Il tentativo è fallito (REQ-10).
    Failed(ConnectFailure),
    /// La connessione è caduta (REQ-9).
    Lost,
    /// Elenco aggiornato dei container (REQ-20).
    Containers(Vec<Container>),
    /// Esito di un'azione chiesta con `Effect::Action` (REQ-70 - REQ-72).
    ActionDone { id: String, request: ActionRequest, result: Result<(), ActionError> },
    /// Un evento della vista log `view` (capitolo 5).
    Log { view: u64, event: LogEvent },
    /// Esito della lettura dei dettagli chiesta con `Effect::Inspect` (capitolo 6).
    Details { id: String, result: Result<Option<Box<ContainerDetails>>, String> },
}
