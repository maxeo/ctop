//! Le versioni delle release (REQ-169): `x.y.z` confrontati come numeri, ignorando una `v` iniziale e quello
//! che segue `+`. Quello che segue `-` è una pre-release (una beta, REQ-225): viene prima della sua release
//! (`0.9.0-beta1` < `0.9.0`) e le pre-release confrontano i numeri come numeri (`beta2` < `beta10`). Una
//! versione che non è un numero (build di sviluppo) non si confronta.

use std::cmp::Ordering;

/// La versione senza la `v` iniziale e senza `+build`, divisa in numeri e pre-release.
fn split(s: &str) -> (&str, &str) {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let s = &s[..s.find('+').unwrap_or(s.len())];
    match s.find('-') {
        Some(i) => (&s[..i], &s[i + 1..]),
        None => (s, ""),
    }
}

/// I tre numeri di una versione; `None` se non è una versione di release.
pub fn parse_version(s: &str) -> Option<[u64; 3]> {
    let parts: Vec<&str> = split(s).0.split('.').collect();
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
    let by_number = parse_version(a)?.cmp(&parse_version(b)?);
    let (pre_a, pre_b) = (split(a).1, split(b).1);
    Some(by_number.then_with(|| match (pre_a.is_empty(), pre_b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => compare_pre_release(pre_a, pre_b),
    }))
}

/// Confronta due pre-release a pezzi: le cifre come numeri, il resto come testo (`beta2` < `beta10`,
/// `beta` < `rc`).
fn compare_pre_release(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    while !a.is_empty() && !b.is_empty() {
        let (ra, rest_a) = next_run(a);
        let (rb, rest_b) = next_run(b);
        let ord = match (ra.parse::<u64>(), rb.parse::<u64>()) {
            (Ok(na), Ok(nb)) => na.cmp(&nb),
            _ => ra.cmp(rb),
        };
        if ord != Ordering::Equal {
            return ord;
        }
        (a, b) = (rest_a, rest_b);
    }
    a.len().cmp(&b.len())
}

/// Divide `s` dopo il primo gruppo di cifre o di non cifre.
fn next_run(s: &str) -> (&str, &str) {
    let digit = s.as_bytes()[0].is_ascii_digit();
    let end = s.bytes().position(|c| c.is_ascii_digit() != digit).unwrap_or(s.len());
    s.split_at(end)
}

/// La più alta delle versioni date, saltando quelle che non sono versioni di release; `None` se non ce n'è.
pub fn newest_version<'a>(versions: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mut newest: Option<&str> = None;
    for v in versions {
        if parse_version(v).is_none() {
            continue;
        }
        if newest.is_none_or(|n| compare_versions(v, n) == Some(Ordering::Greater)) {
            newest = Some(v);
        }
    }
    newest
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

/// I tag delle release, senza la `v`, dai collegamenti `.../releases/tag/<tag>` del feed delle release di
/// github.com.
pub fn tags_from_feed(feed: &str) -> Vec<String> {
    feed.split("/releases/tag/")
        .skip(1)
        .filter_map(|part| {
            let end = part.find(['"', '\'', '<', '>', ' ']).unwrap_or(part.len());
            let tag = &part[..end];
            let tag = tag.strip_prefix('v').unwrap_or(tag);
            (!tag.is_empty()).then(|| tag.to_string())
        })
        .collect()
}
