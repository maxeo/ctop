//! L'applicazione di prova e la lettura del terminale simulato.

use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;

use crate::app::{App, AppInit, Effect, Input, Key};
use crate::clock::WallTime;
use crate::config::Settings;
use crate::engine::EngineEvent;
use crate::i18n::Lang;

/// Le dimensioni del terminale simulato da provare (REQ-207): almeno 0x0, 20x5, 40x16, 80x24, 109 e 110
/// colonne, 135 colonne.
pub const SCREEN_SIZES: [(u16, u16); 7] = [(0, 0), (20, 5), (40, 16), (80, 24), (109, 30), (110, 30), (135, 40)];

/// Le dimensioni a cui REQ-224 chiede di controllare che nessun testo si sovrapponga e che tutti i tasti siano visibili.
pub const OVERLAP_SIZES: [(u16, u16); 2] = [(80, 24), (40, 16)];

/// Ora di partenza dei test, come nel mockup: 21:14:05 CET.
pub fn start_wall() -> WallTime {
    WallTime { hour: 21, minute: 14, second: 5, millis: 0, tz: "CET".to_string() }
}

/// Un'applicazione di prova con il suo tempo simulato; raccoglie gli effetti restituiti.
pub struct Harness {
    pub app: App,
    pub now: Duration,
    pub start: WallTime,
    /// Tutti gli effetti restituiti finora, in ordine.
    pub effects: Vec<Effect>,
    /// Quanti effetti ha già servito [`Harness::serve_logs`].
    pub served: usize,
}

impl Harness {
    /// Un'applicazione nella lingua data, con le impostazioni predefinite e il connettore `docker`.
    pub fn new(lang: Lang) -> Self {
        Self::with_settings(lang, Settings::default(), "docker")
    }

    /// Un'applicazione con impostazioni e connettore dati.
    pub fn with_settings(lang: Lang, settings: Settings, connector: &str) -> Self {
        let init = AppInit {
            prog: "ctop-rs".to_string(),
            version: "0.1.0".to_string(),
            lang,
            settings,
            invert: false,
            connector: connector.to_string(),
            browser: Default::default(),
        };
        let start = start_wall();
        let (app, effects) = App::new(init, start.clone());
        Harness { app, now: Duration::ZERO, start, effects, served: 0 }
    }

    fn wall(&self) -> WallTime {
        self.start.plus_secs(self.now.as_secs())
    }

    /// Fa passare `secs` secondi, mandando un `Tick` a ogni secondo.
    pub fn tick(&mut self, secs: u64) {
        for _ in 0..secs {
            self.now += Duration::from_secs(1);
            let input = Input::Tick { now: self.now, wall: self.wall() };
            let out = self.app.update(input);
            self.effects.extend(out);
        }
    }

    /// Un evento del motore nell'istante attuale.
    pub fn engine(&mut self, event: EngineEvent) {
        let out = self.app.update(Input::Engine { now: self.now, event });
        self.effects.extend(out);
    }

    /// Un tasto; restituisce gli effetti di quel tasto.
    pub fn key(&mut self, key: Key) -> Vec<Effect> {
        let out = self.app.update(Input::Key(key));
        self.effects.extend(out.clone());
        out
    }

    /// Un'applicazione già collegata che mostra questi container (elenco dei capitoli 2 e 3).
    pub fn connected(lang: Lang, containers: Vec<crate::model::Container>) -> Self {
        Self::connected_with(lang, Settings::default(), containers)
    }

    /// Come [`Harness::connected`], con impostazioni date.
    pub fn connected_with(lang: Lang, settings: Settings, containers: Vec<crate::model::Container>) -> Self {
        let mut h = Self::with_settings(lang, settings, "mock");
        h.engine(EngineEvent::Attempting { endpoint: "mock".to_string() });
        h.engine(EngineEvent::Connected);
        h.engine(EngineEvent::Containers(containers));
        h
    }

    /// Un elenco aggiornato dal motore (REQ-20).
    pub fn containers(&mut self, list: Vec<crate::model::Container>) {
        self.engine(EngineEvent::Containers(list));
    }

    /// Più tasti di fila.
    pub fn keys(&mut self, keys: &[Key]) {
        for k in keys {
            self.key(*k);
        }
    }

    /// Scrive un testo come tasti carattere.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c));
        }
    }

    /// I nomi dei container mostrati, nell'ordine dell'elenco.
    pub fn shown_names(&self) -> Vec<String> {
        crate::screens::list::visible(&self.app.containers, &self.app.settings).iter().map(|c| c.name.clone()).collect()
    }

    /// Il nome del container selezionato.
    pub fn selected_name(&self) -> Option<String> {
        let id = self.app.list.selected.as_deref()?;
        self.app.containers.iter().find(|c| c.id == id).map(|c| c.name.clone())
    }

    /// Quanti effetti `Connect` sono stati chiesti finora.
    pub fn connects(&self) -> usize {
        self.effects.iter().filter(|e| **e == Effect::Connect).count()
    }

    /// Risponde con il log `log` agli effetti della vista log non ancora serviti (apertura, pagine, ricerche),
    /// finché non ne restano. Le risposte arrivano subito, come se il motore fosse istantaneo.
    pub fn serve_logs(&mut self, log: &mut crate::testkit::MemLog) {
        while self.served < self.effects.len() {
            let effect = self.effects[self.served].clone();
            self.served += 1;
            if let Some(event) = log.answer(&effect) {
                self.engine(event);
            }
        }
    }

    /// `n` letture dei container uguali a quelle attuali, una al secondo, con le metriche cambiate da `step`
    /// (secondo, container): fanno crescere gli storici della vista singola.
    pub fn readings(&mut self, n: u64, mut step: impl FnMut(u64, &mut crate::model::Container)) {
        for i in 0..n {
            self.now += Duration::from_secs(1);
            let mut list = self.app.containers.clone();
            for c in &mut list {
                step(i, c);
            }
            self.engine(EngineEvent::Containers(list));
        }
    }

    /// Risponde all'ultima richiesta dei dettagli (`Effect::Inspect`) con `details`.
    pub fn answer_inspect(&mut self, details: Option<crate::model::ContainerDetails>) {
        let id = self.effects.iter().rev().find_map(|e| match e {
            Effect::Inspect { id } => Some(id.clone()),
            _ => None,
        });
        if let Some(id) = id {
            self.engine(EngineEvent::Details { id, result: Ok(details.map(Box::new)) });
        }
    }

    /// Righe nuove dal flusso della vista log aperta.
    pub fn log_arrive(&mut self, lines: Vec<crate::model::LogLine>) {
        if let Some(view) = self.app.log.as_ref().map(|v| v.view) {
            self.engine(EngineEvent::Log { view, event: crate::engine::LogEvent::Lines(lines) });
        }
    }

    /// Le righe di schermo del testo del log (tra il titolo e la riga di stato) all'ultimo disegno `w` x `h`.
    pub fn log_rows(&self, w: u16, h: u16) -> Vec<String> {
        let buf = self.render(w, h);
        let text = self.app.log.as_ref().map_or(1, |v| v.text_rows()) as u16;
        (1..=text).map(|y| row_text(&buf, y).trim_end().to_string()).collect()
    }

    /// Disegna su un terminale simulato `w` x `h`.
    pub fn render(&self, w: u16, h: u16) -> Buffer {
        render_app(&self.app, w, h)
    }
}

/// Disegna l'applicazione su un terminale simulato `w` x `h` (ratatui `TestBackend`).
pub fn render_app(app: &App, w: u16, h: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).expect("terminale simulato");
    terminal
        .draw(|f| {
            let area = f.area();
            app.render(area, f.buffer_mut());
        })
        .expect("disegno sul terminale simulato");
    terminal.backend().buffer().clone()
}

/// Il testo della riga `y`, cella per cella (la seconda cella di un carattere largo non aggiunge nulla).
pub fn row_text(buf: &Buffer, y: u16) -> String {
    let area = buf.area;
    if y >= area.height {
        return String::new();
    }
    (0..area.width).filter_map(|x| buf.cell((x, y))).map(|c| c.symbol()).collect()
}

/// Tutte le righe, separate da `\n`, senza gli spazi in fondo: comodo per i messaggi dei test.
pub fn screen_text(buf: &Buffer) -> String {
    (0..buf.area.height).map(|y| row_text(buf, y).trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

/// La posizione `(x, y)` in celle della prima occorrenza di `needle`, se c'è.
pub fn find_text(buf: &Buffer, needle: &str) -> Option<(u16, u16)> {
    for y in 0..buf.area.height {
        let mut x = 0u16;
        let mut cols: Vec<(u16, &str)> = Vec::new();
        while x < buf.area.width {
            let sym = buf.cell((x, y)).map_or(" ", |c| c.symbol());
            cols.push((x, sym));
            x += 1;
        }
        let line: String = cols.iter().map(|(_, s)| *s).collect();
        if let Some(byte) = line.find(needle) {
            // da indice di byte a colonna: si sommano i simboli fino a quel punto
            let mut acc = 0usize;
            for (col, sym) in &cols {
                if acc == byte {
                    return Some((*col, y));
                }
                acc += sym.len();
            }
        }
    }
    None
}

/// La riga `y` dalla colonna `x` per `n` celle.
pub fn cells_text(buf: &Buffer, x: u16, y: u16, n: u16) -> String {
    (x..x.saturating_add(n)).filter_map(|cx| buf.cell((cx, y))).map(|c| c.symbol()).collect()
}

/// Vero se la cella ha il video inverso.
pub fn reversed_at(buf: &Buffer, x: u16, y: u16) -> bool {
    buf.cell((x, y)).is_some_and(|c| c.modifier.contains(ratatui::style::Modifier::REVERSED))
}

/// Colore del testo della cella.
pub fn fg_at(buf: &Buffer, x: u16, y: u16) -> Color {
    buf.cell((x, y)).map_or(Color::Reset, |c| c.fg)
}

/// Colore dello sfondo della cella.
pub fn bg_at(buf: &Buffer, x: u16, y: u16) -> Color {
    buf.cell((x, y)).map_or(Color::Reset, |c| c.bg)
}

/// Verifica che `needle` compaia, con un messaggio che mostra lo schermo se manca.
#[track_caller]
pub fn assert_shows(buf: &Buffer, needle: &str) -> (u16, u16) {
    match find_text(buf, needle) {
        Some(p) => p,
        None => panic!("manca {needle:?} sullo schermo:\n{}", screen_text(buf)),
    }
}

/// Verifica che `needle` non compaia.
#[track_caller]
pub fn assert_not_shows(buf: &Buffer, needle: &str) {
    if let Some(p) = find_text(buf, needle) {
        panic!("{needle:?} non doveva comparire (trovato in {p:?}):\n{}", screen_text(buf));
    }
}

/// Esegue `f` per ogni lingua supportata (REQ-224).
pub fn for_each_lang(mut f: impl FnMut(Lang)) {
    for &lang in Lang::ALL {
        f(lang);
    }
}
