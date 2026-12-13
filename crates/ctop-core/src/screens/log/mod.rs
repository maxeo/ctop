//! Vista log (capitolo 5), porta della vista log di ctop 0.8.19.
//!
//! - `state.rs`: righe caricate, righe tenute da parte, scorrimento, ricerca ([`LogView`]);
//! - `layout.rs`: a capo per celle e righe a schermo;
//! - `jobs.rs`: caricamenti a pagine e ricerche nel log (effetto `LogLoad`, eventi `LogEvent::Page`/`Found`);
//! - `keys.rs`: i tasti dei quattro modi; `keybar.rs`: le barre dei tasti;
//! - `search.rs`: i modi di ricerca; `stamp.rs`: gli orari in azzurro; `draw.rs`: il disegno.
//!
//! La vista si apre con [`open`] (`l`/`←` sull'elenco, `[l] log view` del menu, `l` nella vista singola) e si
//! chiude sempre verso l'elenco (REQ-97).

mod draw;
mod jobs;
mod keybar;
mod keys;
mod layout;
mod search;
mod stamp;
mod state;

pub use draw::status_text;
pub use keybar::{KEYS_NORMAL, KEYS_PROMPT, KEYS_SEARCH, KEYS_SELECT, KEYS_SELECT_SEARCH, current_keys};
pub use layout::{Row, wrap_ranges};
pub use search::{Matcher, SearchMode};
pub use stamp::stamp_chars;
pub use state::{FIRST_LINES, LogMsg, LogView, MAX_LINES, MAX_PENDING, SLACK_LINES, WHEEL_ROWS};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::Screen;
use crate::app::{App, Effect, Key};
use crate::engine::LogEvent;

/// Apre la vista log del container `id`: il flusso parte dalle ultime 20 righe (REQ-80, REQ-81).
pub fn open(app: &mut App, id: &str) -> Vec<Effect> {
    let mut effects = close_stream(app);
    let name = app.containers.iter().find(|c| c.id == id).map_or_else(String::new, |c| c.name.clone());
    let view = app.next_view;
    app.next_view += 1;
    app.log = Some(LogView::new(view, id, &name, app.lang));
    app.screen = Screen::Log { id: id.to_string() };
    effects.push(Effect::LogOpen { view, id: id.to_string(), tail: FIRST_LINES });
    effects
}

fn close_stream(app: &mut App) -> Vec<Effect> {
    app.log.take().map(|v| vec![Effect::LogClose { view: v.view }]).unwrap_or_default()
}

/// Chiude la vista e torna all'elenco (REQ-97).
pub fn close(app: &mut App) -> Vec<Effect> {
    app.screen = Screen::List;
    close_stream(app)
}

/// Disegna la vista log.
pub fn render(app: &App, _id: &str, area: Rect, buf: &mut Buffer) {
    if let Some(v) = &app.log {
        draw::render(v, app.theme, area, buf);
    }
}

/// Un tasto nella vista log.
pub fn on_key(app: &mut App, _id: &str, key: Key) -> Vec<Effect> {
    let Some(v) = app.log.as_mut() else {
        app.screen = Screen::List;
        return Vec::new();
    };
    let out = v.key(key);
    if out.close {
        return close(app);
    }
    let mut effects: Vec<Effect> = out.effect.into_iter().collect();
    effects.extend(v.settle());
    effects
}

/// Un evento del motore per la vista `view`; gli eventi di una vista chiusa si ignorano.
pub fn on_event(app: &mut App, view: u64, event: LogEvent) -> Vec<Effect> {
    let Some(v) = app.log.as_mut().filter(|v| v.view == view) else { return Vec::new() };
    let mut effects = Vec::new();
    match event {
        LogEvent::Lines(lines) => v.arrive(lines),
        LogEvent::Ended => {}
        LogEvent::Page { job, result } => effects.extend(v.on_page(job, result)),
        LogEvent::Found { job, result } => effects.extend(v.on_found(job, result)),
    }
    effects.extend(v.settle());
    effects
}

impl LogView {
    /// Corregge lo scorrimento per lo schermo attuale, ricorda le righe a schermo e, arrivati sopra la riga più
    /// vecchia caricata, carica la pagina precedente (REQ-87).
    pub fn settle(&mut self) -> Option<Effect> {
        let placed = self.place(self.scroll);
        self.scroll = placed.scroll;
        self.shown = placed.rows.first().zip(placed.rows.last()).map(|(a, b)| (a.src, b.src));
        if placed.at_top && self.size.get() != (0, 0) { self.load_page() } else { None }
    }

    /// Il programma cattura il mouse nel modo normale e lo lascia al terminale nella selezione (REQ-98, REQ-111).
    pub fn wants_mouse(&self) -> bool {
        !self.selecting
    }
}
