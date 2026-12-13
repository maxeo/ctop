//! Disegno della schermata di connessione (REQ-8 - REQ-10, REQ-13).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Clear, Widget};

use super::state::{ConnLine, ConnectState, LineKind};
use crate::i18n::{Lang, Text, tr};
use crate::ui::{Theme, draw_min_size, put, wrap_cells};

/// Margini del riquadro: 2 colonne ai lati, 1 riga sopra e sotto; dimensione minima 20x5 (REQ-13).
pub const MIN_BOX_W: u16 = 20;
pub const MIN_BOX_H: u16 = 5;

/// Il testo di una riga: `[HH:MM:SS <fuso>] <messaggio>`.
pub fn line_text(lang: Lang, line: &ConnLine) -> String {
    let msg = match &line.kind {
        LineKind::Attempt { endpoint, secs, reconnect } => {
            let text = if *reconnect { Text::ReconnectingTo } else { Text::ConnectingTo };
            let mut s = tr(lang, text, &[("addr", endpoint)]);
            if *secs >= 2 {
                s.push(' ');
                s.push_str(&tr(lang, Text::WaitSeconds, &[("n", secs)]));
                if endpoint.contains("podman") {
                    s.push_str(" - ");
                    s.push_str(&tr(lang, Text::PodmanSocketNote, &[]));
                }
            }
            s
        }
        LineKind::Failed(f) => format!("{} {}", f.message(lang), tr(lang, Text::RetryingIn3s, &[])),
    };
    format!("[{}] {}", line.time, msg)
}

/// Disegna la schermata di connessione su tutta l'area.
pub fn render(state: &ConnectState, lang: Lang, prog: &str, theme: Theme, area: Rect, buf: &mut Buffer) {
    let need_w = MIN_BOX_W + 4;
    let need_h = MIN_BOX_H + 2;
    draw_min_size(buf, area, need_w, need_h, |b, virt| {
        let bw = virt.width.saturating_sub(4).max(MIN_BOX_W);
        let bh = virt.height.saturating_sub(2).max(MIN_BOX_H);
        let rect = Rect::new(virt.x + 2, virt.y + 1, bw, bh);
        let color = if state.is_error() { theme.warning() } else { theme.text() };
        let style = Style::default().fg(color);
        let title = if state.is_error() { Text::ErrorTitle } else { Text::ConnectingTitle };
        let title = format!(" {} ", tr(lang, title, &[("prog", &prog)]));
        Clear.render(rect, b);
        Block::default().borders(Borders::ALL).border_style(style).title(title).title_style(style).render(rect, b);

        // Righe dei messaggi dalla colonna x+3 e dalla riga y+2, i più recenti che entrano, il più nuovo in basso.
        let iw = usize::from(bw.saturating_sub(6)).max(1);
        let ih = usize::from(bh.saturating_sub(4));
        let mut rows: Vec<String> = Vec::new();
        for (i, line) in state.lines().enumerate() {
            if i > 0 {
                rows.push(String::new());
            }
            rows.extend(wrap_cells(&line_text(lang, line), iw));
        }
        let start = rows.len().saturating_sub(ih);
        let x = rect.x + 3;
        for (r, row) in rows[start..].iter().enumerate() {
            put(b, x, rect.y + 2 + r as u16, row, style, x + iw as u16);
        }
    });
}
