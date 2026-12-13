//! Durate con singolare e plurale (REQ-216) e date della colonna CREATED (REQ-217).

use super::{Lang, Text, tr};

/// Unità di una durata espressa con una sola unità (REQ-35, REQ-216).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurationUnit {
    Year,
    Week,
    Day,
    Hour,
    Minute,
    Second,
}

/// `n` unità nella lingua scelta, con singolare per 1 e plurale altrimenti: `1 day`, `3 settimane`.
pub fn duration_unit(lang: Lang, unit: DurationUnit, n: u64) -> String {
    let one = n == 1;
    let text = match unit {
        DurationUnit::Year if one => Text::Year,
        DurationUnit::Year => Text::Years,
        DurationUnit::Week if one => Text::Week,
        DurationUnit::Week => Text::Weeks,
        DurationUnit::Day if one => Text::Day,
        DurationUnit::Day => Text::Days,
        DurationUnit::Hour if one => Text::Hour,
        DurationUnit::Hour => Text::Hours,
        DurationUnit::Minute if one => Text::Minute,
        DurationUnit::Minute => Text::Minutes,
        DurationUnit::Second if one => Text::Second,
        DurationUnit::Second => Text::Seconds,
    };
    tr(lang, text, &[("n", &n)])
}

const DAYS: [(&str, Text); 7] = [
    ("Sun", Text::DaySun),
    ("Mon", Text::DayMon),
    ("Tue", Text::DayTue),
    ("Wed", Text::DayWed),
    ("Thu", Text::DayThu),
    ("Fri", Text::DayFri),
    ("Sat", Text::DaySat),
];

const MONTHS: [(&str, Text); 12] = [
    ("Jan", Text::MonJan),
    ("Feb", Text::MonFeb),
    ("Mar", Text::MonMar),
    ("Apr", Text::MonApr),
    ("May", Text::MonMay),
    ("Jun", Text::MonJun),
    ("Jul", Text::MonJul),
    ("Aug", Text::MonAug),
    ("Sep", Text::MonSep),
    ("Oct", Text::MonOct),
    ("Nov", Text::MonNov),
    ("Dec", Text::MonDec),
];

/// La data della colonna CREATED (`Thu Nov 26 07:44:03`) con giorno e mese nella lingua scelta, sempre
/// in 19 caratteri: in italiano `gio 26 nov 07:44:03` (REQ-217, come nel mockup). Un testo in un'altra
/// forma resta com'è.
pub fn localize_created(lang: Lang, created: &str) -> String {
    if lang == Lang::En {
        return created.to_string();
    }
    let parts: Vec<&str> = created.split(' ').filter(|p| !p.is_empty()).collect();
    let [day, month, dom, time] = parts.as_slice() else {
        return created.to_string();
    };
    let day = DAYS.iter().find(|(k, _)| k == day);
    let month = MONTHS.iter().find(|(k, _)| k == month);
    match (day, month) {
        (Some((_, d)), Some((_, m))) => {
            format!("{} {:>2} {} {}", tr(lang, *d, &[]), dom, tr(lang, *m, &[]), time)
        }
        _ => created.to_string(),
    }
}
