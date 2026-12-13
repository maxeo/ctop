//! Impostazioni e file di configurazione (capitolo 8, REQ-161 - REQ-167).

mod columns;
mod file;
mod settings;
mod store;

pub use columns::{Column, ColumnState, columns_value, default_columns, parse_columns};
pub use file::{FileValues, apply_file, parse_file, serialize};
pub use settings::{DEFAULT_SHELL, SORT_FIELDS, Settings, is_sort_field};
pub use store::{ConfigFs, SaveError, config_path, load_settings, save_settings, save_status};
