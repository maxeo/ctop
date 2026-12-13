//! Titoli delle colonne e righe dei container (REQ-22 - REQ-38).

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Style};

use super::cells::{cell_text, format_bytes};
use crate::config::Column;
use crate::i18n::{Lang, tr};
use crate::model::{Container, Health, State};
use crate::ui::{Theme, cells, fill_at, put_at};

/// Prima colonna del terminale usata dall'elenco: la riga comincia dalla colonna 2 (REQ-23).
pub const ROW_X: i32 = 1;

/// Larghezze delle colonne visibili (REQ-23): quelle fisse hanno la loro larghezza, le variabili si dividono
/// in parti uguali lo spazio che resta tolta una colonna vuota per colonna. Con nessuna colonna variabile, o
/// nessuna colonna, non si divide nulla (REQ-62).
pub fn widths(columns: &[Column], width: u16) -> Vec<i32> {
    let fixed: i32 = columns.iter().filter_map(|c| c.fixed_width()).map(i32::from).sum();
    let auto = columns.iter().filter(|c| c.fixed_width().is_none()).count() as i32;
    let rest = i32::from(width) - fixed - columns.len() as i32;
    let aw = if auto > 0 { rest.max(0) / auto } else { 0 };
    columns.iter().map(|c| c.fixed_width().map_or(aw, i32::from)).collect()
}

/// I titoli delle colonne nella riga `y`, tagliati alla larghezza della colonna.
pub fn render_titles(columns: &[Column], ws: &[i32], lang: Lang, theme: Theme, y: i32, buf: &mut Buffer) {
    let mut x = ROW_X;
    for (c, w) in columns.iter().zip(ws) {
        if let Some(title) = c.title() {
            put_at(buf, x, y, &tr(lang, title, &[]), theme.text_style(), x + w);
        }
        x += w + 1;
    }
}

/// Come disegnare una riga.
pub struct RowStyle {
    pub lang: Lang,
    pub theme: Theme,
    /// Riga del cursore (REQ-38).
    pub selected: bool,
    /// `fullRowCursor`: evidenzia tutta la riga, altrimenti solo la seconda colonna (REQ-38).
    pub full_row: bool,
    /// Ultima colonna del terminale (esclusa).
    pub right: i32,
}

/// Una riga di container alla riga `y` del terminale.
pub fn render_row(c: &Container, columns: &[Column], ws: &[i32], st: &RowStyle, y: i32, buf: &mut Buffer) {
    if st.selected && st.full_row {
        fill_at(buf, ROW_X, y, st.right - ROW_X, st.theme.cursor_style());
    }
    let mut x = ROW_X;
    for (i, (col, w)) in columns.iter().zip(ws).enumerate() {
        let hl = st.selected && (st.full_row || i == 1);
        render_cell(c, *col, st, hl, (x, y, *w), buf);
        x += w + 1;
    }
}

fn render_cell(c: &Container, col: Column, st: &RowStyle, hl: bool, at: (i32, i32, i32), buf: &mut Buffer) {
    let (x, y, w) = at;
    let theme = st.theme;
    let base = if hl { theme.cursor_style() } else { theme.text_style() };
    match col {
        Column::Status => render_status(c, theme, (x, y, w), buf),
        Column::Cpu | Column::Cpus | Column::Mem => render_gauge(c, col, theme, hl, (x, y, w), buf),
        _ => {
            fill_at(buf, x, y, w, Style::default().bg(base.bg.unwrap_or(Color::Reset)));
            let fg = if hl { base.fg.unwrap_or(Color::Reset) } else { cell_color(c, col, theme) };
            let style = Style::default().fg(fg).bg(base.bg.unwrap_or(Color::Reset));
            put_at(buf, x, y, &cell_text(st.lang, col, c), style, x + w);
        }
    }
}

/// Colore del testo di una cella fuori dal cursore: HEALTH e RESTARTS colorati (REQ-36), gli altri normali.
fn cell_color(c: &Container, col: Column, theme: Theme) -> Color {
    match col {
        Column::Health => match c.health {
            Some(Health::Healthy) => theme.ok(),
            Some(Health::Unhealthy) => theme.danger(),
            Some(Health::Starting) => theme.warning(),
            None => theme.text(),
        },
        Column::Restarts => match c.restarts {
            Some(r) if r > 5 => theme.danger(),
            Some(r) if r > 0 => theme.warning(),
            _ => theme.text(),
        },
        _ => theme.text(),
    }
}

/// Indicatore di stato (REQ-24): salute nella prima cella, stato nella terza; non prende lo sfondo del cursore.
fn render_status(c: &Container, theme: Theme, at: (i32, i32, i32), buf: &mut Buffer) {
    let (x, y, w) = at;
    fill_at(buf, x, y, w.min(3), Style::reset());
    let health = match c.health {
        Some(Health::Healthy) => Some(("☼", theme.ok())),
        Some(Health::Unhealthy) => Some(("⚠", theme.danger())),
        Some(Health::Starting) => Some(("◌", theme.warning())),
        None => None,
    };
    let state = match c.state {
        State::Running => Some(("▶", theme.ok())),
        State::Exited => Some(("■", theme.danger())),
        State::Paused => Some(("‖", theme.text())),
        State::Created => Some(("◉", theme.text())),
        _ => None,
    };
    if let Some((s, color)) = health {
        put_at(buf, x, y, s, Style::default().fg(color), x + w);
    }
    if let Some((s, color)) = state {
        put_at(buf, x + 2, y, s, Style::default().fg(color), x + w);
    }
}

/// Colore della barra CPU sulla percentuale intera dell'host: verde fino a 70, giallo fino a 90, rosso oltre
/// (REQ-28).
fn cpu_color(host_pct: f64, theme: Theme) -> Color {
    let v = host_pct.round() as i64;
    if v <= 70 {
        theme.ok()
    } else if v <= 90 {
        theme.warning()
    } else {
        theme.danger()
    }
}

/// Percentuale, etichetta e colore di una barra (REQ-28 - REQ-31, REQ-37).
pub fn gauge_values(c: &Container, col: Column, theme: Theme) -> (u32, String, Color) {
    let (mut pct, label, mut bar) = if !c.state.is_running() {
        (0, "-".to_string(), theme.ok())
    } else {
        let m = &c.metrics;
        match col {
            Column::Mem => (
                m.mem_pct().floor() as u32,
                format!("{} / {}", format_bytes(m.mem_used), format_bytes(m.mem_limit)),
                theme.ok(),
            ),
            Column::Cpus => {
                let v = m.cpu_host_pct.round() as u32;
                (v.min(100), format!("{v}%"), cpu_color(m.cpu_host_pct, theme))
            }
            _ => {
                let v = m.cpu_pct.round() as u32;
                (v.min(100), format!("{v}%"), cpu_color(m.cpu_host_pct, theme))
            }
        }
    };
    if pct < 5 {
        pct = 5;
        bar = theme.gauge_floor();
    }
    (pct, label, bar)
}

/// Una barra larga `w` riempita in proporzione (almeno una cella se la percentuale è positiva), con
/// l'etichetta al centro (REQ-28, REQ-30, REQ-31).
fn render_gauge(c: &Container, col: Column, theme: Theme, hl: bool, at: (i32, i32, i32), buf: &mut Buffer) {
    let (x, y, w) = at;
    if w <= 0 {
        return;
    }
    let (pct, label, bar) = gauge_values(c, col, theme);
    let mut filled = w * pct as i32 / 100;
    if pct > 0 && filled < 1 {
        filled = 1;
    }
    let cursor = theme.cursor_style();
    let bg = if hl { cursor.bg.unwrap_or(Color::Reset) } else { Color::Reset };
    let label_fg = if hl { cursor.fg.unwrap_or(Color::Reset) } else { theme.text() };
    for i in 0..w {
        fill_at(buf, x + i, y, 1, Style::default().bg(if i < filled { bar } else { bg }));
    }
    let mut cx = ((w - cells(&label) as i32) / 2).max(0);
    for ch in label.chars() {
        let over = cx < filled;
        let style = if over { Style::default().fg(theme.text()).bg(bar) } else { Style::default().fg(label_fg).bg(bg) };
        let mut s = [0u8; 4];
        cx = put_at(buf, x + cx, y, ch.encode_utf8(&mut s), style, x + w) - x;
    }
}
