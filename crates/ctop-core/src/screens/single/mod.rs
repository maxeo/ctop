//! Vista singola (capitolo 6), porta del modulo «Vista singola» del mockup.
//!
//! - `state.rs`: stato della vista ([`SingleView`]); `history.rs`: storici dei grafici;
//! - `layout.rs`: disposizione dei pannelli e pannello vicino; `draw.rs`: riquadri, grafici, intestazione;
//! - `charts.rs`: pannelli CPU, MEM, NET, IO; `kvlist.rs`: elenchi che scorrono e si filtrano;
//! - `details/`: contenuto di Env e dei dettagli; `keys.rs`, `keybar.rs`: tasti e barre; `render.rs`: disegno.
//!
//! La vista si apre con [`open`] (`o`/`→` sull'elenco, `[o] single view` del menu) e chiede al motore i dettagli
//! del container (`Effect::Inspect`). Gli storici crescono a ogni lettura dei container (`on_containers`).

mod charts;
mod details;
mod draw;
mod history;
mod keybar;
mod keys;
mod kvlist;
mod layout;
mod render;
mod state;

pub use charts::{cpu_scale, format_rate, mem_color, mem_history};
pub use details::{detail_sections, env_rows, natural_cmp, period_rows, quote_args, short_duration};
pub use draw::{HEADER_FIELDS, UNKNOWN_STATE, header_value, state_color};
pub use history::{HISTORY_LEN, History, Series};
pub use keybar::{KEYS_DETAIL, KEYS_FILTER, KEYS_SELECT, KEYS_VIEW, current_keys};
pub use keys::on_key;
pub use kvlist::{Built, Line, Section, build, clamp_offset};
pub use layout::{Bx, MIN_HEIGHT, MIN_WIDTH, Panels, detail, header_rows, nearest, panels};
pub use render::render;
pub use state::{PanelId, SingleView};

use super::Screen;
use crate::app::{App, Effect};
use crate::i18n::{Text, tr};
use crate::model::{Container, ContainerDetails};

/// Apre la vista singola del container `id`: nessun pannello selezionato, grafici vuoti; chiede i dettagli al
/// motore (REQ-117, REQ-145).
pub fn open(app: &mut App, id: &str) -> Vec<Effect> {
    app.single = Some(SingleView::new(id));
    app.screen = Screen::Single { id: id.to_string() };
    app.list.selected = Some(id.to_string());
    vec![Effect::Inspect { id: id.to_string() }]
}

/// Una lettura dei container: lo storico del container mostrato cresce di un valore; un container non in
/// esecuzione non ha metriche e i grafici restano vuoti (REQ-117, REQ-124).
pub fn on_containers(app: &mut App) {
    let Some(v) = app.single.as_mut() else { return };
    if !matches!(&app.screen, Screen::Single { id } if *id == v.id) {
        return;
    }
    match app.containers.iter().find(|c| c.id == v.id) {
        Some(c) if c.state.is_running() => v.history.push(&c.metrics),
        _ => v.history = History::default(),
    }
}

/// I dettagli letti dal motore; un errore vale come dettagli mancanti (la sezione `Container` di REQ-146).
pub fn on_details(app: &mut App, id: &str, result: Result<Option<Box<ContainerDetails>>, String>) {
    let Some(v) = app.single.as_mut().filter(|v| v.id == id) else { return };
    v.details = match result {
        Ok(d) => d.map(|d| *d),
        Err(e) => {
            crate::debuglog::log(crate::debuglog::Level::Warn, &format!("inspect {id}: {e}"));
            None
        }
    };
}

/// L'elenco che si scorre e si filtra ora (Env o il dettaglio) per un terminale `w` x `h`: il riquadro, le
/// righe, il titolo e il testo senza righe. `None` se Env non si vede.
pub(crate) fn list_spec(
    app: &App,
    c: &Container,
    v: &SingleView,
    w: u16,
    h: u16,
) -> Option<(Bx, Built, String, String)> {
    let lang = app.lang;
    if v.on_detail_list() {
        let sel = v.sel.unwrap_or(PanelId::Container);
        let (_, rect) = layout::detail(w, h, sel);
        let sections = detail_sections(lang, c, v);
        let title = crate::t!(lang, SvDetailsTitle, panel = tr(lang, sel.name(), &[]));
        let b = build(&sections, rect.w, true, &v.filter);
        return Some((rect, b, title, tr(lang, Text::SvNothingToShow, &[])));
    }
    let env = env_rows(c);
    let rect = if v.detail { layout::detail(w, h, PanelId::Env).1 } else { panels(w, h, env.len()).env? };
    let b = build(&[Section::new(String::new(), env)], rect.w, v.detail, &v.filter);
    Some((rect, b, tr(lang, Text::SvPanelEnv, &[]), tr(lang, Text::SvNoEnv, &[])))
}
