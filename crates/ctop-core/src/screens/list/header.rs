//! L'intestazione dell'elenco (REQ-18, REQ-19).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::app::App;
use crate::i18n::{Text, tr};
use crate::ui::{cells, put};

/// L'intestazione (REQ-18): barra a tutta larghezza, testo nero su bianco; dalla colonna 2
/// `<comando> - HH:MM:SS <fuso>`, poi `<n> containers` (i container mostrati dopo il filtro), poi
/// `filter: <testo>` se c'è un filtro, e a destra `v<versione>` che finisce 4 colonne prima del bordo.
/// Posizioni come nel mockup (vedere avanzamento-codice.md, differenze tra SRS e mockup).
pub fn render_header(app: &App, shown: usize, area: Rect, buf: &mut Buffer) {
    let style = app.theme.header_style();
    let w = area.width;
    let y = area.y;
    for x in area.x..area.right() {
        if let Some(c) = buf.cell_mut((x, y)) {
            c.set_symbol(" ").set_style(style);
        }
    }
    let time = format!("{} - {}", app.prog, app.wall.hms_tz());
    let count = tr(app.lang, Text::ContainerCount, &[("n", &shown)]);
    let version = format!("v{}", app.version);
    let w_us = usize::from(w);
    let count_x = (3 + cells(&time)).min(w_us.saturating_sub(cells(&count)));
    let filter = if app.settings.filter.is_empty() {
        String::new()
    } else {
        tr(app.lang, Text::HeaderFilter, &[("f", &app.settings.filter)])
    };
    let filter_x = 40.max(count_x + cells(&count) + 1);
    let version_x = w_us.saturating_sub(4 + cells(&version));
    let at = |x: usize| area.x + x as u16;
    put(buf, at(2), y, &time, style, at(count_x.saturating_sub(1)));
    put(buf, at(count_x), y, &count, style, area.right());
    if !filter.is_empty() && filter_x < w_us {
        put(buf, at(filter_x), y, &filter, style, area.right());
    }
    let used = if filter.is_empty() { count_x + cells(&count) } else { filter_x + cells(&filter) };
    if used < version_x {
        put(buf, at(version_x), y, &version, style, area.right());
    }
}
