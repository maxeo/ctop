//! Le barre dei tasti dei quattro modi della vista singola (REQ-130), su 2 righe in fondo: il tasto resta
//! intero, l'etichetta tradotta si taglia con `…` se non entra (REQ-219).

use super::state::SingleView;
use crate::i18n::Text;
use crate::screens::list::KeyLabel;

/// Nessun pannello selezionato.
pub const KEYS_VIEW: [KeyLabel; 8] = [
    ("Enter", Text::SvKeySelectPanel),
    ("PgUp/Dn", Text::SvKeyContainer),
    ("↑ ↓", Text::SvKeyScrollEnv),
    ("/", Text::SvKeyFilterEnv),
    ("l", Text::KeyLogs),
    ("m", Text::KeyMenu),
    ("e", Text::KeyShell),
    ("Esc ← →", Text::SvKeyList),
];

/// Un pannello selezionato.
pub const KEYS_SELECT: [KeyLabel; 6] = [
    ("Enter", Text::KeyDetails),
    ("← → ↑ ↓", Text::SvKeyMove),
    ("PgUp/Dn", Text::SvKeyContainer),
    ("Esc", Text::SvKeyUnselect),
    ("l", Text::KeyLogs),
    ("q", Text::SvKeyList),
];

/// Vista di dettaglio.
pub const KEYS_DETAIL: [KeyLabel; 6] = [
    ("↑ ↓ PgUp/Dn", Text::LogScroll),
    ("← →", Text::SvKeyOtherPanel),
    ("/", Text::KeyFilter),
    ("Home End", Text::SvKeyTopEnd),
    ("Esc", Text::LogBack),
    ("q", Text::SvKeyList),
];

/// Mentre si scrive un filtro.
pub const KEYS_FILTER: [KeyLabel; 4] = [
    ("Enter", Text::SvKeyKeepFilter),
    ("Esc", Text::SvKeyClearFilter),
    ("^U", Text::SvKeyClearText),
    ("↑ ↓", Text::LogScroll),
];

/// La barra del modo attuale.
pub fn current_keys(v: &SingleView) -> &'static [KeyLabel] {
    if v.filtering {
        &KEYS_FILTER
    } else if v.detail {
        &KEYS_DETAIL
    } else if v.sel.is_some() {
        &KEYS_SELECT
    } else {
        &KEYS_VIEW
    }
}
