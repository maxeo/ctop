//! Le versioni delle release (REQ-169): `x.y.z` confrontati come numeri, ignorando una `v` iniziale e quello
//! che segue `-` o `+`. Una versione che non è un numero (build di sviluppo) non si confronta.

use std::cmp::Ordering;

/// I tre numeri di una versione; `None` se non è una versione di release.
pub fn parse_version(s: &str) -> Option<[u64; 3]> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let s = &s[..s.find(['-', '+']).unwrap_or(s.len())];
    let parts: Vec<&str> = s.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut v = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        v[i] = p.parse().ok()?;
    }
    Some(v)
}

/// Il confronto di due versioni; `None` se una delle due non è una versione di release (da aggiornare sempre).
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    Some(parse_version(a)?.cmp(&parse_version(b)?))
}

/// `0.8.15` da `.../releases/tag/v0.8.15`; vuoto se l'indirizzo non ha un tag.
pub fn tag_from_url(url: &str) -> String {
    match url.rfind("/tag/") {
        Some(i) => {
            let t = url[i + 5..].trim();
            t.strip_prefix('v').unwrap_or(t).to_string()
        }
        None => String::new(),
    }
}
