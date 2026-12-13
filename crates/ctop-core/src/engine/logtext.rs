//! Pulizia del testo delle righe di log (REQ-82): via le sequenze ANSI (colori, movimenti del cursore) e i
//! caratteri di controllo che sporcherebbero lo schermo; l'orario che il motore mette davanti alla riga con
//! `timestamps=1` si separa dal testo.

/// Il testo senza sequenze ANSI (`ESC [ ... lettera`, `ESC ] ... BEL`, `ESC` + un carattere) e senza `\r`; le
/// tabulazioni diventano spazi fino alla colonna multipla di 8.
pub fn clean_log_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    // CSI: parametri e intermedi, poi un carattere finale tra @ e ~
                    for n in chars.by_ref() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    // OSC: fino a BEL o ESC \
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' {
                            break;
                        }
                        if n == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\t' => {
                let col = out.chars().count();
                out.extend(std::iter::repeat_n(' ', 8 - col % 8));
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Separa l'orario RFC 3339 che il motore mette davanti alla riga (`2026-11-17T07:49:09.250123456Z testo`): i
/// nanosecondi UTC e il resto. `None` se la riga non comincia con un orario.
pub fn split_engine_timestamp(line: &str) -> Option<(i64, &str)> {
    let (ts, rest) = line.split_once(' ').unwrap_or((line, ""));
    let b = ts.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |s: &str| s.parse::<i64>().ok();
    let (y, mo, d) = (num(&ts[0..4])?, num(&ts[5..7])?, num(&ts[8..10])?);
    let (h, mi, s) = (num(&ts[11..13])?, num(&ts[14..16])?, num(&ts[17..19])?);
    let mut i = 19;
    let mut frac = 0i64;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let digits = &ts[start..i];
        let mut padded: String = digits.chars().take(9).collect();
        while padded.len() < 9 {
            padded.push('0');
        }
        frac = num(&padded)?;
    }
    let offset = match b.get(i) {
        Some(b'Z') => 0,
        Some(sign @ (b'+' | b'-')) if ts.len() >= i + 6 => {
            let o = num(&ts[i + 1..i + 3])? * 3600 + num(&ts[i + 4..i + 6])? * 60;
            if *sign == b'+' { o } else { -o }
        }
        _ => return None,
    };
    let base = crate::model::nanos_utc(y, mo, d, h, mi, s, 0);
    Some((base + frac - offset * 1_000_000_000, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_82_ansi_sequences_are_removed() {
        assert_eq!(clean_log_text("\u{1b}[32mINFO\u{1b}[0m ok\r"), "INFO ok");
        assert_eq!(clean_log_text("a\u{1b}[2K\u{1b}[1Gb"), "ab");
        assert_eq!(clean_log_text("\u{1b}]0;title\u{7}x"), "x");
        assert_eq!(clean_log_text("a\tb"), "a       b");
    }

    #[test]
    fn req_82_engine_timestamp_is_split() {
        let (n, rest) = split_engine_timestamp("2026-11-17T07:49:09.250123456Z hello world").unwrap();
        assert_eq!(rest, "hello world");
        assert_eq!(crate::model::format_stamp(n, 0), "2026-11-17 07:49:09.250");
        let (n2, _) = split_engine_timestamp("2026-11-17T08:49:09.25+01:00 x").unwrap();
        assert_eq!(n2, n - 123_456);
        assert!(split_engine_timestamp("hello").is_none());
    }
}
