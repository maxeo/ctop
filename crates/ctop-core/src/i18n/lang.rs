//! Riconoscimento e scelta della lingua (REQ-209 - REQ-212).

use crate::env::EnvVars;

/// Lingua dell'interfaccia.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    /// Inglese, la lingua di base.
    #[default]
    En,
    /// Italiano.
    It,
}

impl Lang {
    /// Tutte le lingue supportate, nell'ordine in cui le elenca il programma.
    pub const ALL: &'static [Lang] = &[Lang::En, Lang::It];

    /// Il codice della lingua (`en`, `it`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }
}

/// Da dove viene la lingua scelta (REQ-209), serve per REQ-221.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LangSource {
    /// Opzione `-lang`.
    Flag,
    /// Voce `lang` del file di configurazione.
    File,
    /// Variabile d'ambiente `CTOP_LANG`.
    Env,
    /// Lingua del sistema.
    System,
    /// Nessun valore: inglese.
    Default,
}

/// Riconosce un valore di lingua (REQ-210): conta la parte prima di `_`, `-`, `.` o `@`, senza distinzione
/// tra maiuscole e minuscole; `C` e `POSIX` sono l'inglese. `None` se la lingua non è disponibile.
pub fn parse_lang(value: &str) -> Option<Lang> {
    let head = value.split(['_', '-', '.', '@']).next().unwrap_or("").trim().to_ascii_lowercase();
    match head.as_str() {
        "en" | "c" | "posix" => Some(Lang::En),
        "it" => Some(Lang::It),
        _ => None,
    }
}

/// Lingua del sistema su Linux e macOS (REQ-209): la prima non vuota tra `LC_ALL`, `LC_MESSAGES` e `LANG`.
pub fn system_lang_from_env(env: &EnvVars) -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| env.get(k)).find(|v| !v.is_empty()).map(str::to_string)
}

/// Sceglie la lingua all'avvio (REQ-209): la prima fonte con un valore tra opzione, file, `CTOP_LANG` e
/// sistema. Un valore non riconosciuto dell'opzione è un errore (REQ-212, restituisce il valore); dalle
/// altre fonti fa usare l'inglese senza passare alla fonte successiva (REQ-211).
pub fn resolve_lang(
    flag: Option<&str>,
    file: &str,
    ctop_lang: Option<&str>,
    system: Option<&str>,
) -> Result<(Lang, LangSource), String> {
    if let Some(v) = flag.filter(|v| !v.is_empty()) {
        return parse_lang(v).map(|l| (l, LangSource::Flag)).ok_or_else(|| v.to_string());
    }
    let others = [(Some(file), LangSource::File), (ctop_lang, LangSource::Env), (system, LangSource::System)];
    for (value, source) in others {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            return Ok((parse_lang(v).unwrap_or(Lang::En), source));
        }
    }
    Ok((Lang::En, LangSource::Default))
}
