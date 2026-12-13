//! L'applicazione come macchina a stati pura: riceve [`Input`] (tasti, secondi, eventi del motore, esiti) e
//! restituisce [`Effect`] che l'eseguibile esegue (avviare un tentativo di connessione, salvare, uscire).
//! Il disegno ([`App::render`]) scrive su un `Buffer` di ratatui e non tocca il terminale.

mod keys;

pub use keys::Key;

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::clock::WallTime;
use crate::config::{SaveError, Settings, save_status};
use crate::connect::{self, ConnectState};
use crate::engine::{ActionRequest, EngineEvent, LogRequest, ShellCommand, ShellError, ShellExit};
use crate::i18n::Lang;
use crate::model::Container;
use crate::screens::list::ListState;
use crate::screens::log::LogView;
use crate::screens::menu::{BrowserEnv, MenuState};
use crate::screens::single::SingleView;
use crate::screens::{self, Screen, log, menu, shell, single};
use crate::ui::Theme;

/// Quanto resta visibile un messaggio della riga di stato (REQ-43).
pub const STATUS_DURATION: Duration = Duration::from_secs(10);

/// Dati di partenza dell'applicazione.
#[derive(Clone, Debug)]
pub struct AppInit {
    /// Nome del programma (`<comando>`).
    pub prog: String,
    /// Versione senza la `v` (`0.1.0`).
    pub version: String,
    pub lang: Lang,
    pub settings: Settings,
    /// `-i` (REQ-49).
    pub invert: bool,
    /// Nome del connettore in uso.
    pub connector: String,
    /// Dove gira il programma, per aprire il browser (REQ-76, REQ-77).
    pub browser: BrowserEnv,
}

/// Un ingresso per l'applicazione.
#[derive(Clone, Debug)]
pub enum Input {
    /// Un tasto.
    Key(Key),
    /// Il secondo dell'interfaccia: tempo dall'avvio e ora locale.
    Tick { now: Duration, wall: WallTime },
    /// Un evento del motore, con il tempo dall'avvio.
    Engine { now: Duration, event: EngineEvent },
    /// Esito del salvataggio della configurazione chiesto con [`Effect::SaveConfig`].
    ConfigSaved(Result<String, SaveError>),
    /// Il browser chiesto con [`Effect::OpenBrowser`] non si è potuto avviare (REQ-78).
    BrowserFailed { url: String },
    /// La shell chiesta con [`Effect::Shell`] è terminata o non si è aperta (REQ-149, REQ-155).
    ShellDone { id: String, command: ShellCommand, result: Result<ShellExit, ShellError> },
}

/// Una cosa che l'eseguibile deve fare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Avviare un tentativo di connessione: `resolve` e `ping` del connettore, risultato come [`EngineEvent`].
    Connect,
    /// Salvare queste impostazioni nel file di configurazione (REQ-167).
    SaveConfig(Box<Settings>),
    /// Chiudere il programma rimettendo il terminale com'era (REQ-15).
    Quit,
    /// Eseguire un'azione o un commit sul container (REQ-70 - REQ-72); l'esito torna come
    /// `EngineEvent::ActionDone` e, se riuscita, l'elenco si rilegge subito.
    Action { id: String, request: ActionRequest },
    /// Aprire l'indirizzo nel browser predefinito, in background e senza che quello che scrive arrivi allo
    /// schermo (REQ-75); se non parte, `Input::BrowserFailed` (REQ-78).
    OpenBrowser { url: String },
    /// Aprire il flusso dei log del container per la vista `view`: le ultime `tail` righe e poi quelle nuove,
    /// come `EngineEvent::Log` con `LogEvent::Lines` (REQ-81).
    LogOpen { view: u64, id: String, tail: usize },
    /// Una richiesta della vista log `view` al motore; l'esito torna come `LogEvent::Page` o `LogEvent::Found`
    /// con lo stesso `job`.
    LogLoad { view: u64, id: String, job: u64, request: LogRequest },
    /// Fermare il flusso dei log della vista `view` (vista chiusa).
    LogClose { view: u64 },
    /// Leggere i dettagli del container per la vista singola (REQ-138 - REQ-142); l'esito torna come
    /// `EngineEvent::Details`.
    Inspect { id: String },
    /// Aprire la shell nel container lasciandole lo schermo (REQ-149, REQ-153, REQ-154); quando termina,
    /// `Input::ShellDone` con il codice di uscita e la durata.
    Shell { id: String, command: ShellCommand },
}

/// Un messaggio della riga di stato (REQ-43).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusMsg {
    pub text: String,
    pub error: bool,
    /// Fino a quando resta visibile (tempo dall'avvio).
    pub until: Duration,
}

/// Lo stato dell'applicazione.
#[derive(Clone, Debug)]
pub struct App {
    pub prog: String,
    pub version: String,
    pub lang: Lang,
    pub settings: Settings,
    pub theme: Theme,
    pub connector: String,
    pub connect: ConnectState,
    /// Ultimo elenco ricevuto dal motore, nell'ordine del motore.
    pub containers: Vec<Container>,
    /// Schermata attiva sotto l'eventuale schermata di connessione.
    pub screen: Screen,
    /// Stato dell'elenco: cursore, aiuto, pannello aperto (capitoli 2 e 3).
    pub list: ListState,
    /// Ultima riga di stato.
    pub status: Option<StatusMsg>,
    /// Ultimo secondo ricevuto.
    pub now: Duration,
    /// Ora locale dell'ultimo secondo.
    pub wall: WallTime,
    /// Riquadro aperto del menu del container (capitolo 4), valido con `Screen::Menu`.
    pub menu: MenuState,
    /// Vista log aperta (capitolo 5), con `Screen::Log`.
    pub log: Option<LogView>,
    /// Identificativo della prossima vista log.
    pub next_view: u64,
    /// Dove gira il programma, per aprire il browser.
    pub browser: BrowserEnv,
    /// Vista singola aperta (capitolo 6), con `Screen::Single`.
    pub single: Option<SingleView>,
    /// Messaggio da mostrare nella riga di stato quando il menu si chiude (REQ-151, REQ-155): testo ed errore.
    pub after_menu: Option<(String, bool)>,
}

impl App {
    /// Crea l'applicazione e restituisce gli effetti dell'avvio (il primo tentativo di connessione).
    pub fn new(init: AppInit, wall: WallTime) -> (App, Vec<Effect>) {
        let mut app = App {
            prog: init.prog,
            version: init.version,
            lang: init.lang,
            settings: init.settings,
            theme: Theme::new(init.invert),
            connector: init.connector,
            connect: ConnectState::default(),
            containers: Vec::new(),
            screen: Screen::List,
            list: ListState::default(),
            status: None,
            now: Duration::ZERO,
            wall,
            menu: MenuState::default(),
            log: None,
            next_view: 1,
            browser: init.browser,
            single: None,
            after_menu: None,
        };
        let effects = if app.connect.start() { vec![Effect::Connect] } else { Vec::new() };
        (app, effects)
    }

    /// Elabora un ingresso.
    pub fn update(&mut self, input: Input) -> Vec<Effect> {
        let was_menu = matches!(self.screen, Screen::Menu { .. });
        let effects = self.apply(input);
        if was_menu
            && !matches!(self.screen, Screen::Menu { .. })
            && let Some((text, error)) = self.after_menu.take()
        {
            self.set_status(text, error);
        }
        // REQ-38: il cursore segue il container; se sparisce (rimosso, filtrato) passa alla prima riga.
        screens::list::sync(self);
        effects
    }

    fn apply(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Key(key) => self.on_key(key),
            Input::Tick { now, wall } => {
                self.now = now;
                self.wall = wall;
                let wall = self.wall.clone();
                if self.connect.tick(now, &wall) { vec![Effect::Connect] } else { Vec::new() }
            }
            Input::Engine { now, event } => {
                self.now = now;
                let again = self.connect.on_event(now, &event);
                let mut effects = if again { vec![Effect::Connect] } else { Vec::new() };
                match event {
                    EngineEvent::Containers(list) => {
                        self.containers = list;
                        single::on_containers(self);
                    }
                    EngineEvent::Details { id, result } => single::on_details(self, &id, result),
                    EngineEvent::ActionDone { id, request, result } => {
                        menu::on_action_done(self, &id, &request, &result)
                    }
                    EngineEvent::Log { view, event } => effects.extend(log::on_event(self, view, event)),
                    _ => {}
                }
                effects
            }
            Input::ConfigSaved(result) => {
                let (text, error) = save_status(self.lang, &result);
                self.set_status(text, error);
                Vec::new()
            }
            Input::ShellDone { id, command, result } => {
                shell::on_done(self, &id, &command, &result);
                Vec::new()
            }
            Input::BrowserFailed { url } => {
                let text = crate::t!(self.lang, CannotOpenBrowser, url = url);
                self.set_status(text, false);
                Vec::new()
            }
        }
    }

    /// Se il programma deve catturare il mouse: nella vista log sempre, tranne nella selezione del testo
    /// (REQ-98, REQ-111); altrove solo su Windows, dove la rotella non arriva come frecce (REQ-48).
    pub fn wants_mouse(&self, windows: bool) -> bool {
        match (&self.screen, &self.log) {
            (Screen::Log { .. }, Some(v)) => v.wants_mouse(),
            _ => windows,
        }
    }

    /// Mostra un messaggio nella riga di stato per 10 secondi (REQ-43).
    pub fn set_status(&mut self, text: String, error: bool) {
        self.status = Some(StatusMsg { text, error, until: self.now + STATUS_DURATION });
    }

    /// Il messaggio della riga di stato ancora visibile.
    pub fn active_status(&self) -> Option<&StatusMsg> {
        self.status.as_ref().filter(|s| self.now < s.until)
    }

    fn on_key(&mut self, key: Key) -> Vec<Effect> {
        if self.connect.showing_screen() {
            // REQ-12: nella schermata di connessione solo q, Esc e Ctrl+C, che chiudono il programma.
            return if key.is_quit() { vec![Effect::Quit] } else { Vec::new() };
        }
        screens::on_key(self, key)
    }

    /// Disegna lo stato attuale su tutta l'area.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        if self.connect.showing_screen() {
            connect::render(&self.connect, self.lang, &self.prog, self.theme, area, buf);
        } else {
            screens::render(self, area, buf);
        }
    }
}
