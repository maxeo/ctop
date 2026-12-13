//! Il testo delle celle dell'elenco (REQ-25 - REQ-37) e le quantità in byte e in tempo.

use crate::config::Column;
use crate::i18n::{DurationUnit, Lang, duration_unit, localize_created};
use crate::model::Container;

const UNITS: [(DurationUnit, u64); 6] = [
    (DurationUnit::Year, 365 * 86_400),
    (DurationUnit::Week, 7 * 86_400),
    (DurationUnit::Day, 86_400),
    (DurationUnit::Hour, 3_600),
    (DurationUnit::Minute, 60),
    (DurationUnit::Second, 1),
];

/// Byte come numero intero arrotondato con l'unità `B`, `K`, `M`, `G`, `T` o `P`, multipli di 1024 (REQ-33).
pub fn format_bytes(n: u64) -> String {
    const UNIT: [&str; 6] = ["B", "K", "M", "G", "T", "P"];
    let mut i = 5;
    while i > 0 {
        let scale = 1024f64.powi(i as i32);
        if n as f64 >= scale {
            return format!("{}{}", (n as f64 / scale).round() as u64, UNIT[i]);
        }
        i -= 1;
    }
    format!("{n}B")
}

/// L'unità più grande che entra nella durata e quante ne entrano.
fn one_unit(secs: u64) -> (DurationUnit, u64, u64) {
    for (unit, size) in UNITS {
        if secs >= size || size == 1 {
            return (unit, secs / size, size);
        }
    }
    (DurationUnit::Second, secs, 1)
}

/// Uptime con una sola unità nella lingua scelta (REQ-35, REQ-216): `45 seconds`, `3 settimane`; `-` se non noto.
pub fn uptime_text(lang: Lang, secs: Option<u64>) -> String {
    match secs {
        None => "-".to_string(),
        Some(s) => {
            let (unit, n, _) = one_unit(s);
            duration_unit(lang, unit, n)
        }
    }
}

/// La durata che l'uptime mostra, in secondi, per l'ordinamento (REQ-57); -1 se non nota (in fondo).
pub fn shown_uptime(secs: Option<u64>) -> i64 {
    match secs {
        None => -1,
        Some(s) => {
            let (_, n, size) = one_unit(s);
            (n * size) as i64
        }
    }
}

/// Le voci di PORTS (REQ-26): prima le porte esposte e non pubblicate, poi quelle pubblicate.
pub fn port_entries(c: &Container) -> Vec<String> {
    let exposed = c.ports.iter().filter(|p| p.host_port.is_none()).map(|p| format!("{}/{}", p.port, p.proto));
    let published =
        c.ports.iter().filter_map(|p| p.host_port.map(|hp| format!("{}:{} -> {}/{}", p.host_ip, hp, p.port, p.proto)));
    exposed.chain(published).collect()
}

/// Le voci di IPs (REQ-26): `<rete>:<IP>` in ordine alfabetico, il solo nome della rete senza indirizzo.
pub fn ip_entries(c: &Container) -> Vec<String> {
    let mut nets: Vec<_> = c.ips.iter().collect();
    nets.sort_by(|a, b| a.network.cmp(&b.network));
    nets.iter().map(|n| if n.ip.is_empty() { n.network.clone() } else { format!("{}:{}", n.network, n.ip) }).collect()
}

/// Il testo di una cella che non è una barra né l'indicatore di stato. Nella riga si vede la prima voce di
/// PORTS e IPs (REQ-26, domanda D8). Le metriche di un container non in esecuzione sono `-` (REQ-37).
pub fn cell_text(lang: Lang, column: Column, c: &Container) -> String {
    let running = c.state.is_running();
    let m = &c.metrics;
    match column {
        Column::Name => c.name.clone(),
        Column::Id => c.short_id().to_string(),
        Column::Image => c.image.clone(),
        Column::Ports => port_entries(c).into_iter().next().unwrap_or_default(),
        Column::Ips => ip_entries(c).into_iter().next().unwrap_or_default(),
        Column::Created => localize_created(lang, &c.created),
        Column::Net if running => format!("{} / {}", format_bytes(m.net_rx), format_bytes(m.net_tx)),
        Column::Io if running => format!("{} / {}", format_bytes(m.io_read), format_bytes(m.io_write)),
        Column::Pids if running => m.pids.to_string(),
        Column::Net | Column::Io | Column::Pids => "-".to_string(),
        Column::Uptime => uptime_text(lang, c.uptime_secs),
        Column::Health => c.health.map_or("-", |h| h.as_str()).to_string(),
        Column::Restarts => c.restarts.map_or_else(|| "-".to_string(), |r| r.to_string()),
        Column::Status | Column::Cpu | Column::Cpus | Column::Mem => String::new(),
    }
}
