//! Disposizione dell'elenco dall'alto in basso (REQ-17): intestazione, titoli con una riga vuota, righe dei
//! container, pannello, riga di stato, barra dei tasti.

use ratatui::layout::Rect;

use super::keybar::{self, KeySet};
use super::state::Panel;
use crate::app::App;
use crate::config::Column;
use crate::config::SORT_FIELDS;

/// Le altezze delle parti dell'elenco per un terminale dato.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Righe dell'intestazione (0 o 1, REQ-19).
    pub top: i32,
    /// Tasti mostrati e righe della barra (REQ-39, REQ-40, REQ-55, REQ-59).
    pub keys: KeySet,
    pub keybar_rows: i32,
    /// Riga di stato visibile (REQ-43).
    pub status: bool,
    /// Righe del pannello aperto, bordo compreso.
    pub panel: i32,
    /// Righe disponibili per i container (REQ-42), mai negative.
    pub max_rows: usize,
}

impl Layout {
    /// Righe in fondo riservate a pannello, riga di stato e barra dei tasti (REQ-42).
    pub fn bottom(&self) -> i32 {
        self.keybar_rows + i32::from(self.status) + self.panel
    }
}

/// Altezza di un pannello, bordo compreso.
fn panel_height(panel: Option<&Panel>) -> i32 {
    match panel {
        None => 0,
        Some(Panel::Filter) => 3,
        Some(Panel::Sort { .. }) => SORT_FIELDS.len() as i32 + 2,
        Some(Panel::Columns { .. }) => Column::ALL.len() as i32 + 2,
    }
}

/// La disposizione dell'elenco su `area`.
pub fn layout(app: &App, area: Rect) -> Layout {
    let keys = keybar::key_set(app);
    let keybar_rows = keybar::rows(keys, area.width);
    let status = app.active_status().is_some();
    let panel = panel_height(app.list.panel.as_ref());
    let top = i32::from(app.settings.enable_header);
    let mut lay = Layout { top, keys, keybar_rows, status, panel, max_rows: 0 };
    lay.max_rows = (i32::from(area.height) - top - 2 - lay.bottom()).max(0) as usize;
    lay
}
