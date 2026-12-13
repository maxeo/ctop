//! Lingue dell'interfaccia (capitolo 11).
//!
//! - `texts.rs`: il catalogo inglese, con l'enum [`Text`] di tutti i testi.
//! - `it.rs`: il catalogo italiano.
//! - `lang.rs`: riconoscimento della lingua e scelta all'avvio (REQ-209 - REQ-212).
//! - `format.rs`: durate con il plurale e date della colonna CREATED (REQ-216, REQ-217).
//!
//! Nel codice un testo si scrive con la macro [`t!`](crate::t): `t!(lang, ConnectingTo, addr = endpoint)`.

mod format;
mod it;
mod lang;
mod texts;

pub use format::{DurationUnit, duration_unit, localize_created};
pub use lang::{Lang, LangSource, parse_lang, resolve_lang, system_lang_from_env};
pub use texts::Text;

use std::collections::BTreeMap;
use std::fmt::Display;

/// Il testo nella lingua data, con i segnaposto `{nome}` sostituiti dai valori.
pub fn tr(lang: Lang, text: Text, args: &[(&str, &dyn Display)]) -> String {
    let template = catalog(lang)(text).unwrap_or_else(|| text.en());
    fill(template, args)
}

/// Il catalogo di una lingua: per ogni testo la traduzione, se c'è.
pub fn catalog(lang: Lang) -> fn(Text) -> Option<&'static str> {
    match lang {
        Lang::En => en,
        Lang::It => it::it,
    }
}

fn en(text: Text) -> Option<&'static str> {
    Some(text.en())
}

/// Sostituisce i segnaposto `{nome}`; un segnaposto senza valore resta com'è.
pub fn fill(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) if is_name(&after[..close]) => {
                let name = &after[..close];
                match args.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(&v.to_string()),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// I segnaposto di un testo, con quante volte compaiono.
pub fn placeholders(template: &str) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) if is_name(&after[..close]) => {
                *found.entry(after[..close].to_string()).or_insert(0) += 1;
                rest = &after[close + 1..];
            }
            _ => rest = after,
        }
    }
    found
}

/// Un problema del catalogo trovato dal controllo di REQ-223.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogProblem {
    /// Il testo non ha la traduzione.
    Missing { lang: Lang, text: &'static str },
    /// La traduzione è vuota.
    Empty { lang: Lang, text: &'static str },
    /// La traduzione non contiene gli stessi dati dell'inglese (REQ-218).
    DifferentData { lang: Lang, text: &'static str, en: BTreeMap<String, usize>, translated: BTreeMap<String, usize> },
}

/// Controlla che ogni testo abbia la traduzione e che contenga gli stessi dati dell'inglese (REQ-223).
pub fn check_catalog(
    lang: Lang,
    texts: &[Text],
    en: impl Fn(Text) -> &'static str,
    translated: impl Fn(Text) -> Option<&'static str>,
) -> Vec<CatalogProblem> {
    let mut problems = Vec::new();
    for &text in texts {
        let base = en(text);
        match translated(text) {
            None => problems.push(CatalogProblem::Missing { lang, text: text.id() }),
            Some(t) if t.trim().is_empty() && !base.trim().is_empty() => {
                problems.push(CatalogProblem::Empty { lang, text: text.id() })
            }
            Some(t) => {
                let (a, b) = (placeholders(base), placeholders(t));
                if a != b {
                    problems.push(CatalogProblem::DifferentData { lang, text: text.id(), en: a, translated: b });
                }
            }
        }
    }
    problems
}

/// Scrive un testo tradotto: `t!(lang, Testo)` oppure `t!(lang, Testo, nome = valore, ...)`.
#[macro_export]
macro_rules! t {
    ($lang:expr, $text:ident) => {
        $crate::i18n::tr($lang, $crate::i18n::Text::$text, &[])
    };
    ($lang:expr, $text:ident, $($k:ident = $v:expr),+ $(,)?) => {
        $crate::i18n::tr(
            $lang,
            $crate::i18n::Text::$text,
            &[$((stringify!($k), &$v as &dyn ::std::fmt::Display)),+],
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_replaces_known_placeholders_only() {
        let s = fill("{a} and {b} and {c", &[("a", &1), ("b", &"x")]);
        assert_eq!(s, "1 and x and {c");
        assert_eq!(fill("{missing}", &[]), "{missing}");
    }

    #[test]
    fn t_macro_translates_and_fills() {
        assert_eq!(t!(Lang::En, ConnectingTo, addr = "unix:///x"), "connecting to unix:///x");
        assert_eq!(t!(Lang::It, ConnectingTo, addr = "unix:///x"), "connessione a unix:///x");
    }
}
