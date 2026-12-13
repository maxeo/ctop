//! Avvio e connessione (capitolo 1): stato della connessione e schermata di connessione.

mod render;
mod state;

pub use render::{MIN_BOX_H, MIN_BOX_W, line_text, render};
pub use state::{ConnLine, ConnectState, GRACE, LineKind, MAX_LINES, RETRY};
