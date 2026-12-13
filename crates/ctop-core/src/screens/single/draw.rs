//! Aiuti di disegno della vista singola: riquadri dei pannelli (REQ-133), testi tagliati con `…`, grafici a
//! barre verticali (REQ-124 - REQ-126), colori di stato e salute (REQ-123), e l'intestazione (REQ-121, REQ-122).

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style};

use super::layout::{Bx, header_cols};
use crate::i18n::{Lang, Text, localize_created, tr};
use crate::model::{Container, State};
use crate::screens::list::{ip_entries, port_entries, uptime_text};
use crate::ui::{Theme, cells, cut_with_ellipsis, draw_box, put_at};

/// Le otto altezze delle barre verticali.
const SPARKS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// Lo stato mostrato quando il motore non lo dice (REQ-121); come gli stati, non si traduce (REQ-214).
pub const UNKNOWN_STATE: &str = "unknown";

/// I campi dell'intestazione, in ordine (REQ-121).
pub const HEADER_FIELDS: [Text; 8] = [
    Text::SvFieldId,
    Text::SvFieldUptime,
    Text::SvFieldCreated,
    Text::SvFieldHealth,
    Text::SvFieldRestarts,
    Text::SvFieldPids,
    Text::SvFieldIps,
    Text::SvFieldPorts,
];

/// Scrive `s` da `x` tagliandolo con `…` perché finisca prima di `end`; restituisce la colonna dopo il testo.
pub fn tx(buf: &mut Buffer, x: i32, y: i32, end: i32, s: &str, style: Style) -> i32 {
    if end <= x {
        return x;
    }
    put_at(buf, x, y, &cut_with_ellipsis(s, end - x), style, end)
}

/// Scrive `s` allineato a destra prima di `end`, senza andare prima di `start`.
pub fn draw_right(buf: &mut Buffer, y: i32, start: i32, end: i32, s: &str, style: Style) {
    let x = (end - cells(s) as i32).max(start);
    tx(buf, x, y, end, s, style);
}

/// Il riquadro di un pannello: bordo nel colore normale e titolo verde; selezionato, bordo e titolo azzurri in
/// grassetto (REQ-133). Il titolo si taglia con `…`.
pub fn panel_box(buf: &mut Buffer, r: Bx, title: &str, selected: bool, theme: Theme) {
    if r.w < 2 || r.h < 2 {
        return;
    }
    let (border, title_style) = if selected {
        let s = Style::default().fg(theme.border()).add_modifier(Modifier::BOLD);
        (s, s)
    } else {
        (theme.text_style(), Style::default().fg(theme.title()))
    };
    draw_box(buf, (r.x, r.y, r.w, r.h), border, &cut_with_ellipsis(title, r.w - 2), title_style);
}

/// Il grafico a barre verticali: un valore per colonna, il più recente sul bordo destro; con `top` 0 la barra
/// piena è il valore più alto (REQ-124, REQ-126).
pub fn spark(buf: &mut Buffer, r: Bx, data: &[u64], top: u64, color: Color) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let data = &data[data.len().saturating_sub(r.w as usize)..];
    let peak = if top > 0 { top } else { data.iter().copied().max().unwrap_or(0) };
    if peak == 0 {
        return;
    }
    let levels = r.h as u64 * 8;
    let x = r.x + r.w - data.len() as i32;
    for (i, &v) in data.iter().enumerate() {
        let v = v.min(peak);
        let mut h = (v * levels).div_ceil(peak);
        let mut row = 0;
        while h > 0 {
            let n = h.min(8);
            let cx = x + i as i32;
            put_at(buf, cx, r.y + r.h - 1 - row, SPARKS[n as usize - 1], Style::default().fg(color), cx + 1);
            h -= n;
            row += 1;
        }
    }
}

/// Colore di uno stato o di una salute (REQ-123).
pub fn state_color(s: &str, theme: Theme) -> Color {
    match s {
        "running" | "healthy" => theme.ok(),
        "paused" | "starting" | "created" | "restarting" => theme.warning(),
        "exited" | "dead" | "unhealthy" | "destroyed" => theme.danger(),
        _ => theme.text(),
    }
}

/// Lo stato da mostrare (`unknown` se non noto).
pub fn state_text(c: &Container) -> &str {
    match &c.state {
        State::Other(s) if s.is_empty() => UNKNOWN_STATE,
        s => s.as_str(),
    }
}

/// Il valore di un campo dell'intestazione (REQ-122).
pub fn header_value(lang: Lang, c: &Container, field: Text) -> String {
    let dash = || "-".to_string();
    let or_dash = |v: Vec<String>| if v.is_empty() { dash() } else { v.join(", ") };
    match field {
        Text::SvFieldId => c.short_id().to_string(),
        Text::SvFieldUptime => uptime_text(lang, c.uptime_secs),
        Text::SvFieldCreated if c.created.is_empty() => dash(),
        Text::SvFieldCreated => localize_created(lang, &c.created),
        Text::SvFieldHealth => c.health.map_or_else(|| tr(lang, Text::SvNA, &[]), |h| h.as_str().to_string()),
        Text::SvFieldRestarts => c.restarts.map_or_else(dash, |r| r.to_string()),
        Text::SvFieldPids if c.state.is_running() => c.metrics.pids.to_string(),
        Text::SvFieldIps => or_dash(ip_entries(c)),
        Text::SvFieldPorts => {
            let p = port_entries(c);
            if p.is_empty() { tr(lang, Text::SvNonePorts, &[]) } else { p.join(", ") }
        }
        _ => dash(),
    }
}

/// L'intestazione: titolo ` <nome> `, immagine e `● <stato>`, poi i campi in 1, 2 o 3 colonne (REQ-121).
pub fn header(buf: &mut Buffer, r: Bx, c: &Container, selected: bool, lang: Lang, theme: Theme, width: u16) {
    panel_box(buf, r, &format!(" {} ", c.name), selected, theme);
    let inn = r.inner();
    if inn.h <= 0 {
        return;
    }
    let (x0, end) = (inn.x + 1, inn.x + inn.w - 1);
    let state = state_text(c);
    let badge = format!("● {state}");
    let bold = Modifier::BOLD;
    draw_right(buf, inn.y, x0, end, &badge, Style::default().fg(state_color(state, theme)).add_modifier(bold));
    tx(buf, x0, inn.y, end - cells(&badge) as i32 - 2, &c.image, theme.text_style().add_modifier(bold));
    let names: Vec<String> = HEADER_FIELDS.iter().map(|f| tr(lang, *f, &[])).collect();
    let kw = names.iter().map(|n| cells(n)).max().unwrap_or(0) as i32;
    let cols = header_cols(width);
    let cw = (end - x0) / cols;
    for (i, field) in HEADER_FIELDS.iter().enumerate() {
        let i = i as i32;
        let (x, y) = (x0 + (i % cols) * cw, inn.y + 1 + i / cols);
        if y >= inn.y + inn.h {
            continue;
        }
        let ce = if i % cols == cols - 1 { end } else { x + cw - 2 };
        let v = header_value(lang, c, *field);
        tx(buf, x, y, ce, &names[i as usize], Style::default().fg(theme.title()));
        let color = if *field == Text::SvFieldHealth { state_color(&v, theme) } else { theme.text() };
        tx(buf, x + kw + 2, y, ce, &v, Style::default().fg(color));
    }
}
