//! Le schermate sotto la schermata di connessione. Ogni schermata è un modulo con `render` e `on_key`; qui si
//! sceglie quale chiamare.
//!
//! - `list`: elenco dei container con i pannelli Filter, Sort Field, Columns (capitoli 2 e 3, fatto nella fase 2);
//! - `menu`: menu del container, conferme, commit, browser (capitolo 4, fatto nella fase 3);
//! - `log`: vista log (capitolo 5, fatto nella fase 3);
//! - `single`: vista singola (capitolo 6, fatto nella fase 4);
//! - `shell`: shell nel container (capitolo 7, fatto nella fase 4).

pub mod list;
pub mod log;
pub mod menu;
pub mod shell;
pub mod single;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::{App, Effect, Key};

/// La schermata attiva.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Elenco dei container.
    List,
    /// Menu del container con questo ID, disegnato sopra l'elenco; il riquadro aperto è in `App::menu` (si apre
    /// con `menu::open`).
    Menu { id: String },
    /// Vista log del container con questo ID; lo stato è in `App::log` (si apre con `log::open`).
    Log { id: String },
    /// Vista singola del container con questo ID; lo stato è in `App::single` (si apre con `single::open`).
    Single { id: String },
    /// Shell aperta nel container con questo ID: lo schermo è della shell (si apre con `shell::open`).
    Shell { id: String },
}

/// Disegna la schermata attiva.
pub fn render(app: &App, area: Rect, buf: &mut Buffer) {
    match &app.screen {
        Screen::List => list::render(app, area, buf),
        Screen::Menu { id } => menu::render(app, id, area, buf),
        Screen::Log { id } => log::render(app, id, area, buf),
        Screen::Single { id } => single::render(app, id, area, buf),
        Screen::Shell { .. } => shell::render(app, area, buf),
    }
}

/// Passa un tasto alla schermata attiva.
pub fn on_key(app: &mut App, key: Key) -> Vec<Effect> {
    match app.screen.clone() {
        Screen::List => list::on_key(app, key),
        Screen::Menu { id } => menu::on_key(app, &id, key),
        Screen::Log { id } => log::on_key(app, &id, key),
        Screen::Single { id } => single::on_key(app, &id, key),
        Screen::Shell { .. } => shell::on_key(app, key),
    }
}
