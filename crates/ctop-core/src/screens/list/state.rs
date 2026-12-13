//! Lo stato dell'elenco che non sta nelle impostazioni: cursore, aiuto completo, pannello aperto, scorrimento.

use std::cell::Cell;

/// Caratteri al massimo nella casella Filter (REQ-52).
pub const FILTER_MAX: usize = 20;

/// Il pannello aperto sotto l'elenco (capitolo 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Panel {
    /// Casella `Filter` (REQ-50 - REQ-54).
    Filter,
    /// Pannello `Sort Field` (REQ-55, REQ-56): cursore e campo e verso di quando si è aperto.
    Sort { cur: usize, old_field: String, old_reversed: bool },
    /// Pannello `Columns` (REQ-59, REQ-60).
    Columns { cur: usize },
}

/// Stato dell'elenco, tenuto da `App`.
#[derive(Clone, Debug, Default)]
pub struct ListState {
    /// ID del container selezionato (REQ-38): il cursore segue il container, non la posizione.
    pub selected: Option<String>,
    /// Aiuto completo aperto (REQ-40).
    pub help: bool,
    /// Pannello aperto (capitolo 3).
    pub panel: Option<Panel>,
    /// Prima riga visibile; la aggiorna il disegno, che conosce l'altezza del terminale (REQ-42, REQ-47).
    offset: Cell<usize>,
    /// Righe di container visibili all'ultimo disegno: la pagina di `PgUp` e `PgDn` (REQ-41).
    page: Cell<usize>,
}

impl ListState {
    /// La posizione del container selezionato in `ids`; la prima riga se non c'è (REQ-38).
    pub fn selected_index(&self, ids: &[&str]) -> usize {
        self.selected.as_deref().and_then(|s| ids.iter().position(|id| *id == s)).unwrap_or(0)
    }

    /// Se il container selezionato non è più nell'elenco il cursore passa alla prima riga (REQ-38).
    pub fn sync(&mut self, ids: &[&str]) {
        let present = self.selected.as_deref().is_some_and(|s| ids.contains(&s));
        if !present {
            self.selected = ids.first().map(|s| s.to_string());
        }
    }

    /// Prima riga visibile.
    pub fn offset(&self) -> usize {
        self.offset.get()
    }

    /// Imposta la prima riga visibile.
    pub fn set_offset(&self, offset: usize) {
        self.offset.set(offset);
    }

    /// Righe di una pagina (almeno 1).
    pub fn page(&self) -> usize {
        self.page.get().max(1)
    }

    /// Ricorda le righe visibili, per la pagina.
    pub fn set_page(&self, rows: usize) {
        self.page.set(rows);
    }

    /// Scorre perché la riga `idx` sia visibile in `max` righe (REQ-42), come fa ctop.
    pub fn scroll_to(&self, idx: usize, len: usize, max: usize) {
        let mut off = self.offset();
        if off >= len || len <= max {
            off = 0;
        }
        if max >= 1 {
            if idx >= off + max {
                off = idx + 1 - max;
            } else if idx < off {
                off = idx;
            }
        }
        self.set_offset(off);
    }
}
