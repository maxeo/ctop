//! Elenco dei container (capitolo 2) con i pannelli Filter, Sort Field e Columns (capitolo 3).
//!
//! - `state.rs`: stato dell'elenco (cursore, aiuto, pannello, scorrimento);
//! - `sort.rs`: container mostrati, filtro e ordinamento;
//! - `cells.rs`: testo delle celle, byte e durate;
//! - `layout.rs`: altezze delle parti;
//! - `header.rs`, `rows.rs`, `keybar.rs`, `panels.rs`: disegno;
//! - `keys.rs`: tasti dell'elenco e dei pannelli.

mod cells;
mod header;
mod keybar;
mod keys;
mod layout;
mod panels;
mod rows;
mod sort;
mod state;

pub use cells::{format_bytes, ip_entries, port_entries, shown_uptime, uptime_text};
pub use header::render_header;
pub use keybar::{HELP_COLUMN, KEYS_COLUMNS, KEYS_HELP, KEYS_MAIN, KEYS_SORT, KeyLabel, KeySet, render_keys};
pub use keys::{filter_char_allowed, on_key};
pub use layout::{Layout, layout};
pub use panels::{FILTER_BOX_WIDTH, column_items};
pub use rows::{gauge_values, widths};
pub use sort::{compare, compile_filter, visible};
pub use state::{FILTER_MAX, ListState, Panel};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::App;
use crate::config::Column;
use crate::ui::{fill_at, put_at};
use rows::RowStyle;

/// Riporta il cursore alla prima riga se il container selezionato non si vede più (REQ-38). Si chiama dopo
/// ogni ingresso.
pub fn sync(app: &mut App) {
    let ids: Vec<String> = visible(&app.containers, &app.settings).iter().map(|c| c.id.clone()).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    app.list.sync(&refs);
}

/// Disegna l'elenco su tutta l'area (REQ-17).
pub fn render(app: &App, area: Rect, buf: &mut Buffer) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let list = visible(&app.containers, &app.settings);
    let lay = layout(app, area);
    if app.settings.enable_header {
        render_header(app, list.len(), area, buf);
    }
    let top = i32::from(area.y) + lay.top;
    let columns: Vec<Column> = app.settings.columns.iter().filter(|c| c.visible).map(|c| c.column).collect();
    let ws = widths(&columns, area.width);
    rows::render_titles(&columns, &ws, app.lang, app.theme, top, buf);

    let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
    let idx = app.list.selected_index(&ids);
    app.list.set_page(lay.max_rows);
    app.list.scroll_to(idx, list.len(), lay.max_rows);
    let offset = app.list.offset();
    let shown = list.len().saturating_sub(offset).min(lay.max_rows);
    let right = i32::from(area.right());
    for (i, c) in list.iter().skip(offset).take(shown).enumerate() {
        let st = RowStyle {
            lang: app.lang,
            theme: app.theme,
            selected: offset + i == idx,
            full_row: app.settings.full_row_cursor,
            right,
        };
        rows::render_row(c, &columns, &ws, &st, top + 2 + i as i32, buf);
    }

    // REQ-42: le righe in fondo sono di pannello, riga di stato e barra dei tasti; su un terminale piccolo
    // coprono intestazione e titoli, che si cancellano per non mescolare i testi (REQ-224).
    let bottom = i32::from(area.bottom());
    for row in bottom - lay.bottom()..bottom {
        fill_at(buf, i32::from(area.x), row, i32::from(area.width), ratatui::style::Style::reset());
    }
    let mut y = bottom - lay.keybar_rows;
    keybar::render(lay.keys, lay.keybar_rows, app.lang, app.theme, area, y, buf);
    if let Some(msg) = app.active_status().filter(|_| lay.status) {
        // REQ-43: sopra la barra dei tasti, con lo sfondo dell'intestazione; gli errori in rosso.
        y -= 1;
        let header = app.theme.header_style();
        fill_at(buf, i32::from(area.x), y, i32::from(area.width), header);
        let style = if msg.error { header.fg(app.theme.danger()) } else { header };
        put_at(buf, i32::from(area.x) + 2, y, &msg.text, style, right);
    }
    if let Some(panel) = &app.list.panel {
        y -= lay.panel;
        panels::render(app, panel, area, y, buf);
    }
}
