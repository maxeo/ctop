//! I modi di ricerca della vista log (REQ-103, REQ-104): Base, All words, Regex, tutti senza distinzione tra
//! maiuscole e minuscole. La sintassi delle espressioni è quella del crate `regex`, della famiglia RE2 come
//! quella di ctop 0.8.19: niente riferimenti all'indietro né lookaround.

use regex::{Regex, RegexBuilder};

use crate::i18n::Text;

/// Il modo di ricerca.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchMode {
    #[default]
    Base,
    AllWords,
    Regex,
}

impl SearchMode {
    /// Tutti i modi, nell'ordine di `Tab` (REQ-102).
    pub const ALL: [SearchMode; 3] = [SearchMode::Base, SearchMode::AllWords, SearchMode::Regex];

    /// Il modo dopo questo, a giro (REQ-102).
    pub fn next(self) -> SearchMode {
        match self {
            SearchMode::Base => SearchMode::AllWords,
            SearchMode::AllWords => SearchMode::Regex,
            SearchMode::Regex => SearchMode::Base,
        }
    }

    /// Il nome del modo.
    pub fn text(self) -> Text {
        match self {
            SearchMode::Base => Text::ModeBase,
            SearchMode::AllWords => Text::ModeAllWords,
            SearchMode::Regex => Text::ModeRegex,
        }
    }
}

/// Una ricerca pronta: il testo, il modo e le espressioni che lo cercano.
#[derive(Clone, Debug)]
pub struct Matcher {
    pub mode: SearchMode,
    pub query: String,
    res: Vec<Regex>,
}

impl PartialEq for Matcher {
    fn eq(&self, other: &Self) -> bool {
        self.mode == other.mode && self.query == other.query
    }
}

impl Eq for Matcher {}

/// Il messaggio d'errore di un'espressione non valida, su una riga, nella forma di ctop
/// (`error parsing regexp: <causa>: `<espressione>``).
fn regex_error(query: &str, err: &regex::Error) -> String {
    let text = err.to_string();
    let cause = text.lines().rev().find_map(|l| l.trim().strip_prefix("error: ")).unwrap_or(text.trim()).to_string();
    format!("error parsing regexp: {cause}: `{query}`")
}

impl Matcher {
    /// La ricerca di `query` nel modo dato: `Ok(None)` per un testo vuoto o di soli spazi, `Err` con il messaggio
    /// per un'espressione non valida (REQ-103, REQ-104).
    pub fn new(mode: SearchMode, query: &str) -> Result<Option<Matcher>, String> {
        if query.trim().is_empty() {
            return Ok(None);
        }
        let patterns: Vec<String> = match mode {
            SearchMode::Base => vec![regex::escape(query)],
            SearchMode::AllWords => query.split_whitespace().map(regex::escape).collect(),
            SearchMode::Regex => vec![query.to_string()],
        };
        let mut res = Vec::with_capacity(patterns.len());
        for p in patterns {
            let re = RegexBuilder::new(&p).case_insensitive(true).build().map_err(|e| regex_error(query, &e))?;
            res.push(re);
        }
        Ok(Some(Matcher { mode, query: query.to_string(), res }))
    }

    /// Vero se la riga corrisponde: ogni espressione ha almeno una corrispondenza non vuota.
    pub fn is_match(&self, line: &str) -> bool {
        self.res.iter().all(|re| re.find_iter(line).any(|m| !m.is_empty()))
    }

    /// Le parti della riga da evidenziare, in byte, ordinate e unite; `None` se la riga non corrisponde.
    pub fn ranges(&self, line: &str) -> Option<Vec<(usize, usize)>> {
        let mut all = Vec::new();
        for re in &self.res {
            let found: Vec<(usize, usize)> =
                re.find_iter(line).filter(|m| !m.is_empty()).map(|m| (m.start(), m.end())).collect();
            if found.is_empty() {
                return None;
            }
            all.extend(found);
        }
        all.sort_unstable();
        let mut out: Vec<(usize, usize)> = Vec::with_capacity(all.len());
        for (s, e) in all {
            match out.last_mut() {
                Some(last) if s <= last.1 => last.1 = last.1.max(e),
                _ => out.push((s, e)),
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_103_modes() {
        let m = Matcher::new(SearchMode::AllWords, "warn power main").unwrap().unwrap();
        assert!(m.is_match("WARNING (MainThread) ... power state"));
        assert!(!m.is_match("WARNING (MainThread)"));
        let b = Matcher::new(SearchMode::Base, "a.b c").unwrap().unwrap();
        assert!(b.is_match("xx A.B C yy"));
        assert!(!b.is_match("aXb c"));
        assert!(Matcher::new(SearchMode::Regex, "   ").unwrap().is_none());
        assert!(Matcher::new(SearchMode::Regex, "a(").unwrap_err().starts_with("error parsing regexp: "));
        assert!(Matcher::new(SearchMode::Regex, "(?=x)").is_err(), "niente lookaround");
    }
}
