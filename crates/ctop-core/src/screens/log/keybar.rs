//! La barra dei tasti della vista log (REQ-96, REQ-99, REQ-108, REQ-111): su 2 righe, su 3 quando i tasti del
//! modo attuale non entrano in 2 alla larghezza del terminale (REQ-80). Il tasto resta sempre intero, si taglia
//! solo l'etichetta con `…` (REQ-219).

use ratatui::buffer::Buffer;

use super::state::LogView;
use crate::i18n::{Lang, Text, tr};
use crate::t;
use crate::ui::{Theme, cells, cut_with_ellipsis, put_at};

type KeyLabel = (&'static str, Text);

/// Modo normale (REQ-96).
pub const KEYS_NORMAL: [KeyLabel; 10] = [
    ("^F", Text::LogSearch),
    ("t", Text::LogTimestamps),
    ("Home", Text::LogStartOfLog),
    ("End", Text::LogNewestLines),
    ("PgUp", Text::LogPageUp),
    ("PgDn", Text::LogPageDown),
    ("s ^S", Text::LogSelectText),
    ("Click", Text::LogSelectText),
    ("q", Text::KeyClose),
    ("← →", Text::KeyClose),
];

/// Campo di ricerca aperto (REQ-99); `Tab` ha l'etichetta `Mode: <modo>`.
pub const KEYS_PROMPT: [KeyLabel; 11] = [
    ("Enter", Text::LogSearch),
    ("Tab", Text::LogMode),
    ("n N", Text::LogAfterEnter),
    ("Esc", Text::KeyCancel),
    ("^U", Text::LogClear),
    ("↑ ↓", Text::LogScroll),
    ("PgUp", Text::LogPageUp),
    ("PgDn", Text::LogPageDown),
    ("Home", Text::LogStartOfLog),
    ("End", Text::LogNewestLines),
    ("^S Click", Text::LogSelectText),
];

/// Ricerca attiva (REQ-108).
pub const KEYS_SEARCH: [KeyLabel; 12] = [
    ("n", Text::LogOlderMatch),
    ("N", Text::LogNewerMatch),
    ("Enter", Text::LogNextSameWay),
    ("Tab", Text::LogMode),
    ("^F", Text::LogNewSearch),
    ("Esc", Text::LogEndSearch),
    ("Home", Text::LogStartOfLog),
    ("End", Text::LogNewestLines),
    ("PgUp", Text::LogPageUp),
    ("PgDn", Text::LogPageDown),
    ("q", Text::KeyClose),
    ("← →", Text::KeyClose),
];

/// Selezione del testo (REQ-111); con la ricerca attiva preceduti da [`KEYS_SELECT_SEARCH`].
pub const KEYS_SELECT: [KeyLabel; 9] = [
    ("Esc", Text::LogBack),
    ("s ^S", Text::LogBack),
    ("^F", Text::LogSearch),
    ("PgUp", Text::LogPageUp),
    ("PgDn", Text::LogPageDown),
    ("Home", Text::LogStartOfLog),
    ("End", Text::LogNewestLines),
    ("q", Text::KeyClose),
    ("← →", Text::KeyClose),
];

pub const KEYS_SELECT_SEARCH: [KeyLabel; 4] =
    [("n", Text::LogOlderMatch), ("N", Text::LogNewerMatch), ("Enter", Text::LogNextSameWay), ("Tab", Text::LogMode)];

/// I tasti del modo attuale con le etichette tradotte.
pub fn current_keys(v: &LogView) -> Vec<(&'static str, String)> {
    let keys: Vec<KeyLabel> = if v.prompt.is_some() {
        KEYS_PROMPT.to_vec()
    } else if v.selecting {
        let mut k = Vec::new();
        if v.search.is_some() {
            k.extend(KEYS_SELECT_SEARCH);
        }
        k.extend(KEYS_SELECT);
        k
    } else if v.search.is_some() {
        KEYS_SEARCH.to_vec()
    } else {
        KEYS_NORMAL.to_vec()
    };
    keys.into_iter().map(|(key, label)| (key, label_text(v.lang, label, v))).collect()
}

fn label_text(lang: Lang, label: Text, v: &LogView) -> String {
    if label == Text::LogMode {
        let mode = v.search.as_ref().filter(|_| v.prompt.is_none()).map_or(v.mode, |m| m.mode);
        return t!(lang, LogMode, mode = tr(lang, mode.text(), &[]));
    }
    tr(lang, label, &[])
}

/// Vero se i tasti entrano in `rows` righe alla larghezza `width`.
fn fits(keys: &[(&str, String)], width: u16, rows: usize) -> bool {
    let cols = keys.len().div_ceil(rows).max(1);
    let col_w = usize::from(width) / cols;
    keys.iter().all(|(k, l)| cells(k) + 1 + cells(l) < col_w)
}

/// Righe della barra: 2, o 3 se i tasti non entrano in 2.
pub fn rows(v: &LogView, width: u16) -> i64 {
    if fits(&current_keys(v), width, 2) { 2 } else { 3 }
}

/// Disegna la barra dalla riga `y` su `rows` righe, a tutta larghezza.
pub fn render(v: &LogView, theme: Theme, width: u16, y: i32, rows: i64, buf: &mut Buffer) {
    let keys = current_keys(v);
    let rows = rows.max(1) as usize;
    let cols = keys.len().div_ceil(rows).max(1) as i32;
    let w = i32::from(width);
    let cw = (w / cols).max(4);
    for (i, (key, label)) in keys.iter().enumerate() {
        let cx = (i / rows) as i32 * cw;
        let ry = y + (i % rows) as i32;
        let end = (cx + cw - 1).min(w);
        let after = put_at(buf, cx, ry, key, theme.key_style(), w);
        let room = end - after - 1;
        if room > 0 {
            let text = format!(" {}", cut_with_ellipsis(label, room));
            put_at(buf, after, ry, &text, theme.text_style(), end);
        }
    }
}
