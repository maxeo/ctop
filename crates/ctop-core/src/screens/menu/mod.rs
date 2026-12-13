//! Menu del container, conferme e commit (capitolo 4), disegnati sopra l'elenco.
//!
//! - `items.rs`: le voci del menu secondo lo stato del container (REQ-64);
//! - `keys.rs`: i tasti del menu, della conferma e della casella del commit (REQ-65 - REQ-69, REQ-72);
//! - `render.rs`: i riquadri `Menu`, `Confirm` e `Commit as Image`;
//! - `browser.rs`: apri nel browser (REQ-74 - REQ-79);
//! - `outcome.rs`: l'esito delle azioni nella riga di stato (REQ-70 - REQ-72, REQ-16).
//!
//! Il menu si apre con [`open`] (Enter sull'elenco, `m` nella vista singola, l'uscita dalla shell): ogni
//! apertura riparte dalla prima voce (REQ-63).

mod browser;
mod items;
mod keys;
mod outcome;
mod render;

pub use browser::{BrowserEnv, open_in_browser, web_url};
pub use items::{MenuItem, menu_items};
pub use keys::{COMMIT_MAX, on_key};
pub use outcome::on_action_done;
pub use render::render;

use super::Screen;
use crate::app::App;
use crate::engine::ActionRequest;

/// Quale riquadro del menu è aperto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuState {
    /// Il menu con il cursore sulla voce `cur` (REQ-63).
    Items { cur: usize },
    /// La conferma di un'azione con il cursore su `[c]ancel` (0) o `[y]es` (1) (REQ-68).
    Confirm { request: ActionRequest, cur: usize },
    /// La casella `Commit as Image` con il testo scritto (REQ-72).
    Commit { text: String },
}

impl Default for MenuState {
    fn default() -> Self {
        MenuState::Items { cur: 0 }
    }
}

/// Apre il menu del container `id` con il cursore sulla prima voce (REQ-63).
pub fn open(app: &mut App, id: &str) {
    app.menu = MenuState::default();
    app.screen = Screen::Menu { id: id.to_string() };
}
