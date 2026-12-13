//! Gli elenchi `<nome> = <valore>` che scorrono e si filtrano: il pannello Env (REQ-129) e l'elenco a sezioni
//! della vista di dettaglio (REQ-135), con il filtro (REQ-137). Il filtro cerca nel testo mostrato, già
//! tradotto e già oscurato: un segreto non si trova cercandolo (REQ-194).

use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

use super::draw::{panel_box, tx};
use super::layout::Bx;
use crate::i18n::{Lang, Text, tr};
use crate::t;
use crate::ui::{Theme, cells, put_at, wrap_cells};

/// Una sezione: titolo (vuoto per Env) e righe `(nome, valore)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

impl Section {
    pub fn new(title: String, rows: Vec<(String, String)>) -> Self {
        Section { title, rows }
    }
}

/// Una riga a schermo dell'elenco.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// Riga vuota tra due sezioni.
    Blank,
    /// Titolo di sezione, in giallo grassetto.
    Title(String),
    /// `<nome> = <valore>`.
    Row { key: String, value: String },
    /// Seguito di un valore andato a capo.
    Cont(String),
}

/// L'elenco pronto da disegnare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    pub lines: Vec<Line>,
    /// Righe `<nome> = <valore>` mostrate e totali (REQ-137).
    pub rows: usize,
    pub total: usize,
    /// Larghezza della colonna dei nomi.
    pub kw: usize,
}

/// Costruisce l'elenco per un riquadro largo `rect_w`: la colonna dei nomi è larga quanto il nome più lungo,
/// al massimo 32 celle e un terzo della larghezza (REQ-129); con `wrap` i valori lunghi vanno a capo (REQ-134).
pub fn build(sections: &[Section], rect_w: i32, wrap: bool, filter: &str) -> Built {
    let width = (rect_w - 4).max(0) as usize;
    let kmax = sections.iter().flat_map(|s| s.rows.iter()).map(|(k, _)| cells(k)).max().unwrap_or(0);
    let kw = kmax.min(32).min(width / 3);
    let vw = width.saturating_sub(kw + 3);
    let f = filter.to_lowercase();
    let mut lines = Vec::new();
    let (mut rows, mut total, mut titles) = (0, 0, 0);
    for sec in sections {
        total += sec.rows.len();
        let whole = f.is_empty() || sec.title.to_lowercase().contains(&f);
        let mut ls = Vec::new();
        for (k, v) in &sec.rows {
            if !whole && !format!("{k}={v}").to_lowercase().contains(&f) {
                continue;
            }
            rows += 1;
            let parts: Vec<String> = if wrap && vw > 0 {
                v.split('\n').flat_map(|l| wrap_cells(l, vw)).collect()
            } else {
                vec![v.replace('\n', " ")]
            };
            for (i, p) in parts.into_iter().enumerate() {
                ls.push(if i == 0 { Line::Row { key: k.clone(), value: p } } else { Line::Cont(p) });
            }
        }
        if ls.is_empty() {
            continue;
        }
        if !sec.title.is_empty() {
            if titles > 0 {
                lines.push(Line::Blank);
            }
            lines.push(Line::Title(sec.title.clone()));
            titles += 1;
        }
        lines.extend(ls);
    }
    Built { lines, rows, total, kw }
}

/// La prima riga visibile corretta perché l'elenco non vada oltre la fine.
pub fn clamp_offset(off: usize, lines: usize, vis: usize) -> usize {
    off.min(lines.saturating_sub(vis))
}

/// Come disegnare un elenco.
pub struct KvStyle<'a> {
    pub lang: Lang,
    pub theme: Theme,
    pub title: &'a str,
    /// Il testo senza righe (senza filtro).
    pub empty: &'a str,
    pub filter: &'a str,
    pub filtering: bool,
    pub selected: bool,
}

/// Disegna l'elenco nel riquadro `r` dalla riga `off` (REQ-129, REQ-135, REQ-137).
pub fn draw(buf: &mut Buffer, r: Bx, b: &Built, off: usize, st: &KvStyle) {
    let lang = st.lang;
    let vis = (r.h - 2).max(0) as usize;
    let n = b.lines.len();
    let off = clamp_offset(off, n, vis);
    let mut label = if !st.filter.is_empty() || st.filtering {
        t!(lang, SvTitleOf, title = st.title, rows = b.rows, total = b.total)
    } else {
        t!(lang, SvTitleTotal, title = st.title, total = b.total)
    };
    if n > vis && vis > 0 {
        label.push_str(" · ");
        label.push_str(&t!(lang, SvLines, a = off + 1, b = (off + vis).min(n), n = n));
    }
    if st.filtering || !st.filter.is_empty() {
        let cursor = if st.filtering { "█" } else { "" };
        label.push_str(&format!(" · {} {}{}", tr(lang, Text::SvFilter, &[]), st.filter, cursor));
    }
    panel_box(buf, r, &label, st.selected, st.theme);
    let inn = r.inner();
    let (x0, end) = (inn.x + 1, inn.x + inn.w - 1);
    let secondary = Style::default().fg(st.theme.title());
    let normal = st.theme.text_style();
    if n == 0 {
        if inn.h > 0 {
            let text = if st.filter.is_empty() { st.empty.to_string() } else { t!(lang, SvNothingMatches) };
            tx(buf, x0, inn.y, end, &text, secondary);
        }
        return;
    }
    let kw = b.kw as i32;
    for (i, line) in b.lines.iter().skip(off).take(vis).enumerate() {
        let y = inn.y + i as i32;
        match line {
            Line::Blank => {}
            Line::Title(t) => {
                let s = Style::default().fg(st.theme.warning()).add_modifier(Modifier::BOLD);
                tx(buf, x0, y, end, t, s);
            }
            Line::Cont(v) => {
                tx(buf, x0 + kw + 3, y, end, v, normal);
            }
            Line::Row { key, value } => {
                tx(buf, x0, y, x0 + kw, key, Style::default().fg(st.theme.border()));
                put_at(buf, x0 + kw + 1, y, "=", secondary, (x0 + kw + 3).min(end));
                tx(buf, x0 + kw + 3, y, end, value, normal);
            }
        }
    }
    if off > 0 {
        put_at(buf, inn.x + inn.w, inn.y, "▲", secondary, inn.x + inn.w + 1);
    }
    if off + vis < n {
        put_at(buf, inn.x + inn.w, inn.y + inn.h - 1, "▼", secondary, inn.x + inn.w + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn req_135_sections_with_blank_line_between_and_empty_sections_skipped() {
        let secs = vec![
            Section::new("A".into(), rows(&[("x", "1")])),
            Section::new("B".into(), vec![]),
            Section::new("C".into(), rows(&[("y", "2")])),
        ];
        let b = build(&secs, 80, true, "");
        assert_eq!(
            b.lines,
            vec![
                Line::Title("A".into()),
                Line::Row { key: "x".into(), value: "1".into() },
                Line::Blank,
                Line::Title("C".into()),
                Line::Row { key: "y".into(), value: "2".into() },
            ]
        );
    }

    #[test]
    fn req_137_filter_matches_rows_and_whole_sections_ignoring_case() {
        let secs = vec![
            Section::new("Network bridge".into(), rows(&[("IP", "1.2.3.4"), ("MAC", "aa")])),
            Section::new("Ports".into(), rows(&[("80/tcp", "exposed"), ("443/tcp", "published")])),
        ];
        let b = build(&secs, 80, false, "BRIDGE");
        assert_eq!((b.rows, b.total), (2, 4), "la sezione intera");
        let b = build(&secs, 80, false, "443");
        assert_eq!(b.rows, 1);
        let b = build(&secs, 80, false, "tcp=exp");
        assert_eq!(b.rows, 1, "il filtro cerca in <nome>=<valore>");
    }

    #[test]
    fn req_129_name_column_is_at_most_32_cells_and_a_third_of_the_width() {
        let long = "N".repeat(40);
        let secs = vec![Section::new(String::new(), rows(&[(&long, "v"), ("A", "w")]))];
        assert_eq!(build(&secs, 200, false, "").kw, 32);
        assert_eq!(build(&secs, 64, false, "").kw, 20);
    }
}
