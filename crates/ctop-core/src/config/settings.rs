//! Le impostazioni in uso e i loro valori predefiniti (REQ-164).

use super::columns::{ColumnState, default_columns};

/// I campi di ordinamento, in ordine alfabetico (REQ-55, REQ-159). Non si traducono (REQ-214).
pub const SORT_FIELDS: [&str; 10] = ["cpu", "id", "io", "mem", "mem %", "name", "net", "pids", "state", "uptime"];

/// Shell predefinita (REQ-152, REQ-164).
pub const DEFAULT_SHELL: &str = "/bin/sh";

/// Le impostazioni che il programma usa e che `S` salva (REQ-167).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `filterStr`: filtro dei container.
    pub filter: String,
    /// `sortField`: campo di ordinamento.
    pub sort_field: String,
    /// `columns`: colonne con ordine e visibilità.
    pub columns: Vec<ColumnState>,
    /// `shell`: shell per il container.
    pub shell: String,
    /// `lang`: valore da scrivere nella voce `lang` (REQ-221); vuoto = scelta automatica.
    pub lang: String,
    /// `sortReversed`.
    pub sort_reversed: bool,
    /// `allContainers`.
    pub all_containers: bool,
    /// `fullRowCursor` (REQ-38).
    pub full_row_cursor: bool,
    /// `enableHeader` (REQ-19).
    pub enable_header: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            filter: String::new(),
            sort_field: "state".to_string(),
            columns: default_columns(),
            shell: DEFAULT_SHELL.to_string(),
            lang: String::new(),
            sort_reversed: false,
            all_containers: true,
            full_row_cursor: true,
            enable_header: true,
        }
    }
}

/// Vero se `field` è un campo di ordinamento valido.
pub fn is_sort_field(field: &str) -> bool {
    SORT_FIELDS.contains(&field)
}
