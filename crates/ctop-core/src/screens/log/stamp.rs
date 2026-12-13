//! Gli orari all'inizio delle righe, disegnati in azzurro (REQ-84): data e ora ISO 8601 con spazio o `T`,
//! frazione di secondo facoltativa (con `.` o `,`), fuso facoltativo (`Z`, `±hh:mm`, `±hhmm`), anche tra
//! parentesi quadre; due orari consecutivi (quello del motore con `t` e quello dell'applicazione) sono in azzurro
//! entrambi.

use std::sync::OnceLock;

use regex::Regex;

fn stamp_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\[?\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?\]?")
            .expect("espressione dell'orario")
    })
}

/// Quanti caratteri all'inizio della riga sono orari (al massimo due, separati da uno spazio).
pub fn stamp_chars(line: &str) -> usize {
    let re = stamp_re();
    let mut n = 0;
    let mut rest = line;
    for k in 0..2 {
        let Some(m) = re.find(rest) else { break };
        n += m.as_str().chars().count();
        rest = &rest[m.end()..];
        if k == 1 || !rest.starts_with(' ') || !re.is_match(&rest[1..]) {
            break;
        }
        n += 1;
        rest = &rest[1..];
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_84_timestamps_at_line_start() {
        assert_eq!(stamp_chars("2026-11-17 08:49:09.250 x"), 23);
        assert_eq!(stamp_chars("[2026-11-17T08:49:09,250+01:00] x"), 31);
        assert_eq!(stamp_chars("2026-11-17T08:49:09Z x"), 20);
        assert_eq!(stamp_chars("2026-11-17 08:49:09.250 2026-11-17T08:49:09.248+0100 INFO"), 23 + 1 + 28);
        assert_eq!(stamp_chars("INFO 2026-11-17 08:49:09"), 0);
    }
}
