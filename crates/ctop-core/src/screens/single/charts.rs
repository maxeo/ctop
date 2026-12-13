//! I pannelli dei grafici: CPU (REQ-124), MEM (REQ-125), NET e IO (REQ-126, REQ-127), con le quantità in
//! byte di REQ-144.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style};

use super::draw::{draw_right, panel_box, spark, tx};
use super::history::{History, Series};
use super::layout::Bx;
use crate::i18n::{Lang, Text, tr};
use crate::model::Container;
use crate::screens::list::format_bytes;
use crate::t;
use crate::ui::{Theme, put_at};

/// Una velocità in byte al secondo (REQ-144).
pub fn format_rate(n: u64) -> String {
    format!("{}/s", format_bytes(n))
}

/// La scala del grafico della CPU: il più piccolo tra 5, 10, 25, 50 e 100 non inferiore al picco, oltre 100 il
/// multiplo di 100 successivo (REQ-124).
pub fn cpu_scale(peak: u64) -> u64 {
    [5, 10, 25, 50, 100].into_iter().find(|t| peak <= *t).unwrap_or_else(|| peak.div_ceil(100) * 100)
}

/// Colore della percentuale di memoria: verde sotto 70%, giallo fino a 90%, rosso da 90% (REQ-125).
pub fn mem_color(pct: f64, theme: Theme) -> Color {
    if pct >= 90.0 {
        theme.danger()
    } else if pct >= 70.0 {
        theme.warning()
    } else {
        theme.ok()
    }
}

/// Lo storico della memoria misurato da un livello sotto il minimo, così che il valore più basso sia un
/// quarto del più alto; uno storico piatto è alto un quarto (REQ-125). Restituisce i valori e la scala.
pub fn mem_history(s: &Series, n: usize) -> (Vec<u64>, u64) {
    let data = s.tail(n);
    let (Some(&lo), Some(&hi)) = (data.iter().min(), data.iter().max()) else { return (data, 0) };
    if hi == lo {
        return (vec![1; data.len()], 4);
    }
    // il livello può stare sotto lo zero: si conta in i128
    let floor = i128::from(lo) - i128::from((hi - lo) / 3);
    let shift = |v: u64| (i128::from(v) - floor) as u64;
    (data.iter().map(|v| shift(*v)).collect(), shift(hi))
}

/// Il pannello CPU (REQ-124).
pub fn cpu(buf: &mut Buffer, r: Bx, h: &History, selected: bool, lang: Lang, theme: Theme) {
    let inn = r.inner();
    let (avg, peak) = h.cpu.stats(inn.w.max(0) as usize);
    let title = if h.cpu.is_empty() {
        tr(lang, Text::SvPanelCpu, &[])
    } else {
        t!(lang, SvCpuTitle, now = h.cpu.last(), avg = avg, peak = peak)
    };
    panel_box(buf, r, &title, selected, theme);
    if inn.h <= 0 {
        return;
    }
    let top = cpu_scale(peak);
    spark(buf, inn, &h.cpu.tail(inn.w.max(0) as usize), top, theme.ok());
    draw_right(buf, inn.y, inn.x, inn.x + inn.w, &format!("{top}%"), Style::default().fg(theme.ok()));
}

/// Il pannello MEM (REQ-125).
pub fn mem(buf: &mut Buffer, r: Bx, c: &Container, h: &History, selected: bool, lang: Lang, theme: Theme) {
    let inn = r.inner();
    let (_, peak) = h.mem.stats(inn.w.max(0) as usize);
    let title = if h.mem.is_empty() {
        tr(lang, Text::SvPanelMem, &[])
    } else {
        t!(lang, SvMemTitle, peak = format_bytes(peak))
    };
    panel_box(buf, r, &title, selected, theme);
    if inn.h <= 0 || h.mem.is_empty() {
        return;
    }
    let (x0, end) = (inn.x + 1, inn.x + inn.w - 1);
    let (val, lim) = (h.mem.last(), c.metrics.mem_limit);
    let pct = if lim > 0 { val as f64 * 100.0 / lim as f64 } else { 0.0 };
    let col = mem_color(pct, theme);
    tx(buf, x0, inn.y, end, &format!("{} / {}", format_bytes(val), format_bytes(lim)), theme.text_style());
    draw_right(buf, inn.y, x0, end, &format!("{pct:.1}%"), Style::default().fg(col).add_modifier(Modifier::BOLD));
    if inn.h >= 2 {
        let w = (end - x0).max(0);
        let mut f = ((pct * f64::from(w) / 100.0) + 0.5).floor() as i32;
        f = f.min(w);
        if f == 0 && val > 0 {
            f = 1;
        }
        for i in 0..w {
            let (s, color) = if i < f { ("█", col) } else { ("░", theme.title()) };
            put_at(buf, x0 + i, inn.y + 1, s, Style::default().fg(color), x0 + i + 1);
        }
    }
    if inn.h >= 4 {
        let rr = Bx::new(inn.x, inn.y + 3, inn.w, inn.h - 3);
        let (data, top) = mem_history(&h.mem, rr.w.max(0) as usize);
        spark(buf, rr, &data, top, Color::Blue);
    }
}

/// Quale pannello delle velocità.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rates {
    Net,
    Io,
}

/// Il pannello NET o IO, diviso in due metà (REQ-126); `host` per un container sulla rete host (REQ-127).
#[allow(clippy::too_many_arguments)]
pub fn rates(buf: &mut Buffer, r: Bx, kind: Rates, h: &History, host: bool, selected: bool, lang: Lang, theme: Theme) {
    let (label, names, series) = match kind {
        Rates::Net => (Text::SvPanelNet, [Text::SvRx, Text::SvTx], [&h.rx, &h.tx]),
        Rates::Io => (Text::SvPanelIo, [Text::SvRead, Text::SvWrite], [&h.read, &h.write]),
    };
    panel_box(buf, r, &tr(lang, label, &[]), selected, theme);
    let inn = r.inner();
    let (x0, end) = (inn.x + 1, inn.x + inn.w - 1);
    let part = inn.h / 2;
    let colors = [theme.ok(), theme.warning()];
    for i in 0..2 {
        let y = inn.y + i as i32 * part;
        if part <= 0 || y >= inn.y + inn.h {
            continue;
        }
        let s = series[i];
        let (_, peak) = s.stats(inn.w.max(0) as usize);
        let name = format!("{} ", tr(lang, names[i], &[]));
        let mut x = tx(buf, x0, y, end, &name, Style::default().fg(colors[i]).add_modifier(Modifier::BOLD));
        x = tx(buf, x, y, end, &format_rate(s.last()), theme.text_style().add_modifier(Modifier::BOLD));
        let peak_text = format!("   {}", t!(lang, SvPeak, v = format_rate(peak)));
        tx(buf, x, y, end, &peak_text, Style::default().fg(theme.title()));
        if part > 1 {
            spark(buf, Bx::new(inn.x, y + 1, inn.w, part - 1), &s.tail(inn.w.max(0) as usize), 0, colors[i]);
        }
    }
    if host && kind == Rates::Net && inn.h > 2 && h.rx.last() == 0 && h.tx.last() == 0 {
        tx(buf, x0, inn.y + 1, end, &t!(lang, SvHostNetwork), Style::default().fg(theme.title()));
    }
}

/// Vero per un container sulla rete host.
pub fn on_host_network(c: &Container) -> bool {
    c.ips.iter().any(|n| n.network == "host")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_124_cpu_scale_steps() {
        assert_eq!(cpu_scale(0), 5);
        assert_eq!(cpu_scale(7), 10);
        assert_eq!(cpu_scale(26), 50);
        assert_eq!(cpu_scale(100), 100);
        assert_eq!(cpu_scale(130), 200);
    }

    #[test]
    fn req_125_memory_colors_and_flat_history() {
        let t = Theme::new(false);
        assert_eq!(mem_color(69.9, t), Color::Green);
        assert_eq!(mem_color(70.0, t), Color::Yellow);
        assert_eq!(mem_color(90.0, t), Color::Red);
        let mut h = History::default();
        for _ in 0..3 {
            h.push(&crate::model::Metrics { mem_used: 100, ..Default::default() });
        }
        assert_eq!(mem_history(&h.mem, 10), (vec![1, 1, 1], 4));
    }
}
