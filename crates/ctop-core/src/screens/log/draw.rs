//! Il disegno della vista log (REQ-80): in alto la barra ` Logs [<nome>]` in video inverso, sotto le righe del
//! log a tutta larghezza senza bordo, in fondo la riga di stato della vista (in video inverso quando non è vuota)
//! e la barra dei tasti.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::keybar;
use super::layout::wrap_ranges;
use super::stamp::stamp_chars;
use super::state::{LogMsg, LogView};
use crate::i18n::{Lang, tr};
use crate::t;
use crate::ui::{Theme, cells, fill_at, put_at};

/// Come si colora un carattere di una riga di log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Plain,
    Stamp,
    Match,
    Current,
}

fn mark_style(theme: Theme, m: Mark) -> Style {
    match m {
        Mark::Plain => theme.text_style(),
        Mark::Stamp => theme.log_stamp_style(),
        Mark::Match => theme.search_match_style(),
        Mark::Current => theme.search_current_style(),
    }
}

/// I segni dei caratteri della riga `seq`, calcolati sulla riga intera prima dell'a capo (REQ-84, REQ-100).
fn line_marks(v: &LogView, seq: i64, text: &str) -> Vec<Mark> {
    let n = text.chars().count();
    let stamp = stamp_chars(text);
    let mut marks: Vec<Mark> = (0..n).map(|i| if i < stamp { Mark::Stamp } else { Mark::Plain }).collect();
    if let Some(ranges) = v.search.as_ref().and_then(|m| m.ranges(text)) {
        let mark = if v.current == Some(seq) { Mark::Current } else { Mark::Match };
        let byte_to_char: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
        for (s, e) in ranges {
            let from = byte_to_char.partition_point(|b| *b < s);
            let to = byte_to_char.partition_point(|b| *b < e);
            for m in marks.iter_mut().take(to).skip(from) {
                *m = mark;
            }
        }
    }
    marks
}

/// Il testo della riga di stato della vista (REQ-99 - REQ-111).
pub fn status_text(v: &LogView, width: u16) -> String {
    let lang = v.lang;
    let search_status = |lang: Lang| {
        v.search.as_ref().map(|m| t!(lang, LogSearchStatus, mode = tr(lang, m.mode.text(), &[]), q = m.query))
    };
    let st = if let Some(p) = &v.prompt {
        let width = i64::from(width) - 1;
        let mode = tr(lang, v.mode.text(), &[]);
        let search = t!(lang, LogSearch);
        let choice: String = super::search::SearchMode::ALL
            .iter()
            .map(|m| {
                let name = tr(lang, m.text(), &[]);
                if *m == v.mode { format!(" [{name}]") } else { format!(" {name}") }
            })
            .collect();
        let mut prefix = format!("{search} (Tab){choice}: ");
        if cells(&prefix) as i64 + 13 > width {
            prefix = format!("{search} (Tab) [{mode}]: ");
        }
        if cells(&prefix) as i64 + 13 > width {
            prefix = format!("Tab [{mode}]: ");
        }
        let mut room = width - cells(&prefix) as i64 - 1;
        let mut tail: Vec<char> = Vec::new();
        for ch in p.query.chars().rev() {
            room -= unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) as i64;
            if room < 0 {
                break;
            }
            tail.push(ch);
        }
        let tail: String = tail.into_iter().rev().collect();
        let mut st = format!("{prefix}{tail}_");
        if !p.bad.is_empty() {
            st.push_str(&format!("   ({})", p.bad));
        } else if !p.query.is_empty() && !p.matched {
            st.push_str("   ");
            st.push_str(&t!(lang, LogNoMatchLoaded));
        }
        st
    } else if v.selecting {
        let mut st = t!(lang, LogSelection);
        if let Some(s) = search_status(lang) {
            st.push_str("   ");
            st.push_str(&s);
        }
        st
    } else {
        search_status(lang).unwrap_or_default()
    };
    let Some(msg) = &v.msg else { return st };
    let m = match msg {
        LogMsg::NoOlderMatch => t!(lang, LogNoOlderMatch),
        LogMsg::NoNewerMatch => t!(lang, LogNoNewerMatch),
        LogMsg::NoMatch => t!(lang, LogNoMatch),
        LogMsg::NotValidRegex(err) => t!(lang, LogNotValidRegex, err = err),
    };
    if v.prompt.is_some() {
        format!("{st}   {m}")
    } else if st.is_empty() {
        m
    } else {
        format!("{m}   {st}")
    }
}

/// Disegna la vista su tutta l'area.
pub fn render(v: &LogView, theme: Theme, area: Rect, buf: &mut Buffer) {
    v.size.set((area.width, area.height));
    if area.width == 0 || area.height == 0 {
        return;
    }
    let (x0, y0) = (i32::from(area.x), i32::from(area.y));
    let w = i32::from(area.width);
    let h = i32::from(area.height);
    let right = x0 + w;
    let rev = theme.reversed_style();

    // titolo (REQ-80, REQ-92)
    fill_at(buf, x0, y0, w, rev);
    let mut title = format!(" {} [{}]", t!(v.lang, LogTitle), v.name);
    if v.job.is_some_and(|j| j.shows_loading()) {
        title.push(' ');
        title.push_str(&t!(v.lang, LogLoading));
    }
    put_at(buf, x0, y0, &title, rev, right);

    // righe del log
    let kr = keybar::rows(v, area.width);
    let text_rows = v.text_rows();
    let placed = v.place(v.scroll);
    for (j, row) in placed.rows.iter().enumerate().take(text_rows as usize) {
        let y = y0 + 1 + j as i32;
        let text = v.line_text(row.src);
        let ranges = wrap_ranges(&text, usize::from(area.width));
        let Some(&(s, e)) = ranges.get(row.part) else { continue };
        let marks = line_marks(v, row.src, &text);
        let chars: Vec<char> = text.chars().collect();
        let mut x = x0;
        let mut i = s;
        while i < e {
            let mark = marks[i];
            let mut j2 = i;
            while j2 < e && marks[j2] == mark {
                j2 += 1;
            }
            let run: String = chars[i..j2].iter().collect();
            x = put_at(buf, x, y, &run, mark_style(theme, mark), right);
            i = j2;
        }
    }

    // riga di stato e barra dei tasti
    let sy = y0 + h - 1 - kr as i32;
    let st = status_text(v, area.width);
    if !st.is_empty() {
        fill_at(buf, x0, sy, w, rev);
        put_at(buf, x0, sy, &format!(" {st}"), rev, right);
    }
    keybar::render(v, theme, area.width, y0 + h - kr as i32, kr, buf);
}
