//! Il contenuto degli elenchi della vista singola: le variabili d'ambiente (REQ-129) e le sezioni dei
//! dettagli (REQ-138 - REQ-143, REQ-146). Nomi delle righe e delle sezioni tradotti, dati del container no
//! (REQ-213, REQ-214); valori segreti oscurati (REQ-193, REQ-194).
//!
//! - `container.rs`: il dettaglio `Container`;
//! - `metrics.rs`: i dettagli `CPU`, `MEM`, `NET`, `IO` e le righe dei periodi.

mod container;
mod metrics;

pub use metrics::{period_rows, short_duration};

use std::cmp::Ordering;

use super::kvlist::Section;
use super::state::{PanelId, SingleView};
use crate::i18n::{Lang, Text, tr};
use crate::model::Container;
use crate::redact::redact;

/// Le righe con il nome tradotto, senza quelle con il valore vuoto (REQ-135).
pub(crate) fn rows(lang: Lang, pairs: &[(Text, String)]) -> Vec<(String, String)> {
    pairs.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (tr(lang, *k, &[]), v.trim().to_string())).collect()
}

/// Una sezione con il titolo tradotto; `None` senza righe (REQ-135).
pub(crate) fn section(lang: Lang, title: Text, rows: Vec<(String, String)>) -> Option<Section> {
    (!rows.is_empty()).then(|| Section::new(tr(lang, title, &[]), rows))
}

/// Argomenti separati da spazi, tra virgolette quelli con spazi o virgolette (REQ-138).
pub fn quote_args(args: &[String]) -> String {
    args.iter()
        .filter(|a| !a.is_empty())
        .map(|a| {
            if a.contains([' ', '\t', '"', '\'']) {
                format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Le cifre iniziali di `s` senza gli zeri davanti, e il resto.
fn lead_num(s: &str) -> (String, &str) {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let digits = s[..end].trim_start_matches('0');
    let n = if end > 0 && digits.is_empty() { "0" } else { digits };
    (n.to_string(), &s[end..])
}

/// Confronto dei nomi senza distinzione tra maiuscole e minuscole, con i numeri confrontati per valore
/// (`VAR_2` prima di `VAR_10`, REQ-129), come `natLess` del mockup.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (la, lb) = (a.to_lowercase(), b.to_lowercase());
    let (mut a, mut b) = (la.as_str(), lb.as_str());
    while !a.is_empty() && !b.is_empty() {
        let ((na, ra), (nb, rb)) = (lead_num(a), lead_num(b));
        if !na.is_empty() && !nb.is_empty() {
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if o != Ordering::Equal {
                return o;
            }
            a = ra;
            b = rb;
            continue;
        }
        let (ca, cb) = (a.chars().next().unwrap_or_default(), b.chars().next().unwrap_or_default());
        if ca != cb {
            return ca.cmp(&cb);
        }
        a = &a[ca.len_utf8()..];
        b = &b[cb.len_utf8()..];
    }
    a.len().cmp(&b.len())
}

/// Le variabili d'ambiente ordinate (REQ-129), con i valori segreti oscurati (REQ-193).
pub fn env_rows(c: &Container) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = c.env.iter().map(|(k, v)| (k.clone(), redact(k, v))).collect();
    out.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    out
}

/// Le sezioni dell'elenco del dettaglio del pannello selezionato.
pub fn detail_sections(lang: Lang, c: &Container, v: &SingleView) -> Vec<Section> {
    let (h, d) = (&v.history, v.details.as_ref());
    match v.sel.unwrap_or(PanelId::Container) {
        PanelId::Container => match d {
            Some(d) => container::sections(lang, c, d),
            None => container::without_details(lang, c),
        },
        PanelId::Cpu => metrics::cpu(lang, c, h, d),
        PanelId::Mem => metrics::mem(lang, c, h, d),
        PanelId::Net => metrics::net(lang, c, h, d),
        PanelId::Io => metrics::io(lang, h, d),
        PanelId::Env => vec![Section::new(String::new(), env_rows(c))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_129_natural_order_ignores_case_and_compares_numbers_by_value() {
        let mut v = vec!["NC_APP_10", "no_proxy", "NC_APP_2", "NEXTCLOUD_UPDATE", "OVERWRITE", "APACHE"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["APACHE", "NC_APP_2", "NC_APP_10", "NEXTCLOUD_UPDATE", "no_proxy", "OVERWRITE"]);
    }

    #[test]
    fn req_138_arguments_with_spaces_or_quotes_are_quoted() {
        let a = vec!["sh".to_string(), "-c".to_string(), "echo \"hi\" there".to_string(), String::new()];
        assert_eq!(quote_args(&a), "sh -c \"echo \\\"hi\\\" there\"");
    }
}
