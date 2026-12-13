//! Una riga di log come la vede l'interfaccia (capitolo 5).

/// Una riga del log di un container: l'orario registrato dal motore e il testo già ripulito (REQ-82).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    /// Orario registrato dal motore, in nanosecondi dal 1970-01-01 UTC.
    pub nanos: i64,
    /// Lo stesso orario nella forma `2026-11-17 08:49:09.250` in ora locale (REQ-85). Il connettore lo scrive in
    /// UTC; l'eseguibile lo riscrive in ora locale prima di passare la riga al nucleo.
    pub stamp: String,
    /// Il testo, senza intestazioni binarie né sequenze ANSI (REQ-82).
    pub text: String,
}

impl LogLine {
    /// Una riga con l'orario scritto in UTC.
    pub fn utc(nanos: i64, text: &str) -> Self {
        LogLine { nanos, stamp: format_stamp(nanos, 0), text: text.to_string() }
    }
}

/// L'orario `nanos` nella forma `2026-11-17 08:49:09.250`, spostato di `offset_secs` secondi (lo scarto del fuso).
pub fn format_stamp(nanos: i64, offset_secs: i64) -> String {
    let secs = nanos.div_euclid(1_000_000_000) + offset_secs;
    let millis = nanos.rem_euclid(1_000_000_000) / 1_000_000;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{millis:03}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// Giorno civile (anno, mese, giorno) dai giorni dal 1970-01-01 (algoritmo di H. Hinnant).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Nanosecondi dal 1970 per una data e ora UTC (per i test e per il connettore finto).
pub fn nanos_utc(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, millis: i64) -> i64 {
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let mp = if mo > 2 { mo - 3 } else { mo + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    ((days * 86_400 + h * 3600 + mi * 60 + s) * 1000 + millis) * 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_round_trip() {
        let n = nanos_utc(2026, 11, 17, 8, 49, 9, 250);
        assert_eq!(format_stamp(n, 0), "2026-11-17 08:49:09.250");
        assert_eq!(format_stamp(n, 3600), "2026-11-17 09:49:09.250");
        assert_eq!(format_stamp(nanos_utc(2024, 2, 29, 23, 59, 59, 999), 1), "2024-03-01 00:00:00.999");
        assert_eq!(format_stamp(0, 0), "1970-01-01 00:00:00.000");
    }
}
