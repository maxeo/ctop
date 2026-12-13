//! Barra dei tasti (REQ-39) e aiuto completo (REQ-40), con le barre dei pannelli (REQ-55, REQ-59): il tasto in
//! video inverso, poi l'etichetta tradotta; colonne di uguale larghezza riempite dall'alto in basso.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::state::Panel;
use crate::app::App;
use crate::i18n::{Lang, Text, tr};
use crate::ui::{Theme, cut_with_ellipsis, put_at};

/// Un tasto della barra: la parte del tasto (non si traduce, REQ-215) e l'etichetta.
pub type KeyLabel = (&'static str, Text);

/// Barra dell'elenco (REQ-39).
pub const KEYS_MAIN: [KeyLabel; 10] = [
    ("Enter", Text::KeyMenu),
    ("l ←", Text::KeyLogs),
    ("o →", Text::KeyDetails),
    ("e", Text::KeyShell),
    ("f", Text::KeyFilter),
    ("s", Text::KeySort),
    ("a", Text::KeyAll),
    ("c", Text::KeyColumns),
    ("h", Text::KeyHelp),
    ("q Esc", Text::KeyQuit),
];

/// Aiuto completo (REQ-40).
pub const KEYS_HELP: [KeyLabel; 16] = [
    ("Enter", Text::KeyContainerMenu),
    ("↑ ↓", Text::KeySelectContainer),
    ("PgUp PgDn", Text::KeyPage),
    ("l ←", Text::KeyLogs),
    ("o →", Text::KeySingleView),
    ("e", Text::KeyShell),
    ("w", Text::KeyBrowser),
    ("f", Text::KeyFilter),
    ("s", Text::KeySortField),
    ("r", Text::KeyReverseSort),
    ("a", Text::KeyAll),
    ("c", Text::KeyColumns),
    ("H", Text::KeyHeader),
    ("S", Text::KeySaveConfig),
    ("h Esc", Text::KeyHideHelp),
    ("q Esc ^C", Text::KeyQuit),
];

/// Barra del pannello Sort Field (REQ-55).
pub const KEYS_SORT: [KeyLabel; 4] =
    [("↑ ↓", Text::KeySortField), ("r", Text::KeyReverse), ("Enter", Text::KeyKeep), ("Esc", Text::KeyCancel)];

/// Barra del pannello Columns (REQ-59).
pub const KEYS_COLUMNS: [KeyLabel; 5] = [
    ("↑ ↓", Text::KeySelectColumn),
    ("Enter", Text::KeyShowHide),
    ("PgUp", Text::KeyMoveLeft),
    ("PgDn", Text::KeyMoveRight),
    ("Esc", Text::KeyClose),
];

/// Larghezza delle colonne dell'aiuto completo (REQ-40).
pub const HELP_COLUMN: i32 = 28;

/// Quale barra si vede.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySet {
    Main,
    Help,
    Sort,
    Columns,
}

impl KeySet {
    /// I tasti della barra.
    pub fn keys(self) -> &'static [KeyLabel] {
        match self {
            KeySet::Main => &KEYS_MAIN,
            KeySet::Help => &KEYS_HELP,
            KeySet::Sort => &KEYS_SORT,
            KeySet::Columns => &KEYS_COLUMNS,
        }
    }
}

/// La barra da mostrare: quella del pannello aperto, altrimenti l'aiuto completo se aperto, altrimenti quella
/// dell'elenco (la casella Filter tiene la barra dell'elenco, come nel mockup).
pub fn key_set(app: &App) -> KeySet {
    match app.list.panel {
        Some(Panel::Sort { .. }) => KeySet::Sort,
        Some(Panel::Columns { .. }) => KeySet::Columns,
        _ if app.list.help => KeySet::Help,
        _ => KeySet::Main,
    }
}

/// Righe della barra: 2, e per l'aiuto completo quante servono a colonne di 28 celle (almeno 2, REQ-40).
pub fn rows(set: KeySet, width: u16) -> i32 {
    if set != KeySet::Help {
        return 2;
    }
    let cols = ((i32::from(width) - 1) / HELP_COLUMN).max(1);
    let n = KEYS_HELP.len() as i32;
    ((n + cols - 1) / cols).max(2)
}

/// Disegna la barra dalla riga `y`, su `rows` righe.
pub fn render(set: KeySet, rows: i32, lang: Lang, theme: Theme, area: Rect, y: i32, buf: &mut Buffer) {
    let column = if set == KeySet::Help { Some(HELP_COLUMN) } else { None };
    render_keys(set.keys(), rows, column, lang, theme, area, y, buf);
}

/// Disegna una barra di tasti dalla riga `y`, su `rows` righe, dalla colonna 1: colonne larghe `column` celle o,
/// senza, la larghezza divisa in parti uguali. Usata anche dalla vista singola (REQ-130).
#[allow(clippy::too_many_arguments)]
pub fn render_keys(
    keys: &[KeyLabel],
    rows: i32,
    column: Option<i32>,
    lang: Lang,
    theme: Theme,
    area: Rect,
    y: i32,
    buf: &mut Buffer,
) {
    let (x0, width) = (i32::from(area.x) + 1, i32::from(area.width) - 1);
    let rows = rows.max(1);
    let ncol = (keys.len() as i32 + rows - 1) / rows;
    let cw = column.unwrap_or_else(|| (width / ncol.max(1)).max(4));
    for (i, (key, label)) in keys.iter().enumerate() {
        let i = i as i32;
        let cx = x0 + (i / rows) * cw;
        let ry = y + i % rows;
        let end = (cx + cw - 1).min(x0 + width);
        let after = put_at(buf, cx, ry, key, theme.key_style(), end);
        let text = format!(" {}", tr(lang, *label, &[]));
        put_at(buf, after, ry, &cut_with_ellipsis(&text, end - after), theme.text_style(), end);
    }
}
