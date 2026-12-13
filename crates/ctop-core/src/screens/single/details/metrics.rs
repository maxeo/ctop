//! I dettagli `CPU` (REQ-139), `MEM` (REQ-140), `NET` (REQ-141) e `IO` (REQ-142), con le righe dei periodi
//! (REQ-143). Senza i dettagli del motore (REQ-146) restano le sole sezioni dell'uso.

use super::{rows, section};
use crate::i18n::{Lang, Text, tr};
use crate::model::{Container, ContainerDetails, MountKind};
use crate::screens::list::format_bytes;
use crate::screens::single::charts::format_rate;
use crate::screens::single::history::{History, Series};
use crate::screens::single::kvlist::Section;
use crate::t;

/// I periodi delle righe dei dettagli, in secondi (REQ-143).
const PERIODS: [(Text, usize); 3] = [(Text::PeriodLastMinute, 60), (Text::PeriodLast5, 300), (Text::PeriodLast15, 900)];

/// Una durata come `42s`, `1m30s`, `1h0m0s` (REQ-143).
pub fn short_duration(secs: usize) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}h{m}m{s}s")
    } else if m > 0 {
        format!("{m}m{s}s")
    } else {
        format!("{s}s")
    }
}

/// Le righe dei periodi: `last minute`, `last 5 minutes`, `last 15 minutes` con media, minimo e massimo; con
/// meno dati la riga si chiama `last <durata>` e i periodi più lunghi non compaiono (REQ-143).
pub fn period_rows(lang: Lang, s: &Series, fmt: fn(u64) -> String) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (name, len) in PERIODS {
        let vals = s.tail(len);
        if vals.is_empty() {
            break;
        }
        let n = vals.len();
        let (avg, _) = s.stats(n);
        let lo = vals.iter().copied().min().unwrap_or(0);
        let hi = vals.iter().copied().max().unwrap_or(0);
        let label = if n < len { t!(lang, PeriodLast, d = short_duration(n)) } else { tr(lang, name, &[]) };
        out.push((label, t!(lang, PeriodStats, avg = fmt(avg), low = fmt(lo), peak = fmt(hi))));
        if n < len {
            break;
        }
    }
    out
}

fn pct(v: u64) -> String {
    format!("{v}%")
}

/// Il dettaglio CPU.
pub fn cpu(lang: Lang, c: &Container, h: &History, d: Option<&ContainerDetails>) -> Vec<Section> {
    let mut usage = vec![(tr(lang, Text::RowNow, &[]), pct(h.cpu.last()))];
    if h.has_data() && c.metrics.cpus > 0 {
        usage.push((tr(lang, Text::RowHostCpus, &[]), c.metrics.cpus.to_string()));
    }
    usage.extend(period_rows(lang, &h.cpu, pct));
    let mut out: Vec<Section> = section(lang, Text::SecUsage, usage).into_iter().collect();
    let Some(d) = d else { return out };
    let cpus = if d.nano_cpus > 0 {
        let v = format!("{:.9}", d.nano_cpus as f64 / 1e9);
        v.trim_end_matches('0').trim_end_matches('.').to_string()
    } else if d.cpu_quota > 0 && d.cpu_period > 0 {
        t!(lang, ValQuota, cpus = format!("{:.2}", d.cpu_quota as f64 / d.cpu_period as f64))
    } else {
        tr(lang, Text::ValNoLimit, &[])
    };
    let positive = |n: i64| if n > 0 { n.to_string() } else { String::new() };
    let limits = rows(
        lang,
        &[
            (Text::RowCpus, cpus),
            (Text::RowCpuSet, d.cpuset.clone()),
            (Text::RowCpuShares, positive(d.cpu_shares)),
            (Text::RowPidsLimit, positive(d.pids_limit)),
        ],
    );
    out.extend(section(lang, Text::SecLimits, limits));
    out
}

/// Il dettaglio MEM.
pub fn mem(lang: Lang, c: &Container, h: &History, d: Option<&ContainerDetails>) -> Vec<Section> {
    let val = h.mem.last();
    let lim = if h.has_data() { c.metrics.mem_limit } else { 0 };
    let mut usage = rows(lang, &[(Text::RowUsed, format_bytes(val)), (Text::RowLimit, format_bytes(lim))]);
    if lim > 0 {
        usage.push((tr(lang, Text::RowUsedOfLimit, &[]), format!("{:.1}%", val as f64 * 100.0 / lim as f64)));
    }
    usage.extend(period_rows(lang, &h.mem, format_bytes));
    let mut out: Vec<Section> = section(lang, Text::SecUsage, usage).into_iter().collect();
    let Some(d) = d else { return out };
    let bytes_or = |n: i64, none: Text| if n > 0 { format_bytes(n as u64) } else { tr(lang, none, &[]) };
    let swap = match d.memory_swap {
        0 => String::new(),
        n if n < 0 => tr(lang, Text::ValUnlimited, &[]),
        n => format_bytes(n as u64),
    };
    let limits = rows(
        lang,
        &[
            (Text::RowLimit, bytes_or(d.memory, Text::SvNoneLimit)),
            (Text::RowReservation, bytes_or(d.memory_reservation, Text::SvNoneReservation)),
            (Text::RowMemSwap, swap),
            (Text::RowSwappiness, d.swappiness.map_or_else(String::new, |s| s.to_string())),
        ],
    );
    out.extend(section(lang, Text::SecLimits, limits));
    out
}

/// Le due sezioni delle velocità (`↓ RX` e `↑ TX`, `↓ read` e `↑ write`).
fn rate_sections(lang: Lang, h: &History, names: [Text; 2], series: [&Series; 2], totals: [usize; 2]) -> Vec<Section> {
    let mut out = Vec::new();
    for i in 0..2 {
        let mut r = vec![(tr(lang, Text::RowNow, &[]), format_rate(series[i].last()))];
        if let Some(t) = h.totals.filter(|_| h.has_data()) {
            r.push((tr(lang, Text::RowTotal, &[]), format_bytes(t[totals[i]])));
        }
        r.extend(period_rows(lang, series[i], format_rate));
        out.extend(section(lang, names[i], r));
    }
    out
}

/// Il dettaglio NET.
pub fn net(lang: Lang, c: &Container, h: &History, d: Option<&ContainerDetails>) -> Vec<Section> {
    let mut out = rate_sections(lang, h, [Text::SvRx, Text::SvTx], [&h.rx, &h.tx], [0, 1]);
    let Some(d) = d else { return out };
    out.extend(section(lang, Text::SecNetwork, rows(lang, &[(Text::RowMode, d.network_mode.clone())])));
    let mut nets: Vec<_> = d.networks.iter().collect();
    nets.sort_by(|a, b| a.name.cmp(&b.name));
    for n in nets {
        let ip = if n.ip.is_empty() || n.prefix == 0 { n.ip.clone() } else { format!("{}/{}", n.ip, n.prefix) };
        let mut r = rows(
            lang,
            &[
                (Text::RowIp, ip),
                (Text::RowGateway, n.gateway.clone()),
                (Text::RowMac, n.mac.clone()),
                (Text::RowIpv6, n.ipv6.clone()),
                (Text::RowIpv6Gateway, n.ipv6_gateway.clone()),
                (Text::RowAliases, n.aliases.join(", ")),
                (Text::RowDnsNames, n.dns_names.join(", ")),
            ],
        );
        if r.is_empty() {
            r = rows(lang, &[(Text::RowIp, tr(lang, Text::ValTheHosts, &[]))]);
        }
        out.push(Section::new(t!(lang, SecNetworkName, name = n.name), r));
    }
    let mut ports: Vec<(String, String)> = c
        .ports
        .iter()
        .map(|p| {
            let key = format!("{}/{}", p.port, p.proto);
            match p.host_port {
                Some(hp) => (key, t!(lang, ValPublished, addr = format!("{}:{}", p.host_ip, hp))),
                None => (key, tr(lang, Text::ValExposed, &[])),
            }
        })
        .collect();
    ports.sort();
    if ports.is_empty() {
        ports = rows(lang, &[(Text::SvFieldPorts, tr(lang, Text::SvNonePorts, &[]))]);
    }
    out.extend(section(lang, Text::SecPorts, ports));
    let dns = rows(lang, &[(Text::RowDnsServers, d.dns.join(", ")), (Text::RowExtraHosts, d.extra_hosts.join(", "))]);
    out.extend(section(lang, Text::SecDns, dns));
    out
}

/// Il dettaglio IO.
pub fn io(lang: Lang, h: &History, d: Option<&ContainerDetails>) -> Vec<Section> {
    let mut out = rate_sections(lang, h, [Text::SvRead, Text::SvWrite], [&h.read, &h.write], [2, 3]);
    let Some(d) = d else { return out };
    if d.mounts.is_empty() {
        let r = rows(lang, &[(Text::RowMounts, tr(lang, Text::SvNoneMounts, &[]))]);
        out.extend(section(lang, Text::SecMounts, r));
        return out;
    }
    for m in &d.mounts {
        let kind = match &m.kind {
            MountKind::Bind => tr(lang, Text::ValBind, &[]),
            MountKind::Volume { name, driver } if driver.is_empty() || driver == "local" => {
                t!(lang, ValVolume, name = name)
            }
            MountKind::Volume { name, driver } => t!(lang, ValVolume, name = format!("{name} ({driver})")),
            MountKind::Other(k) => k.clone(),
        };
        let mut mode = tr(lang, if m.read_only { Text::ValReadOnly } else { Text::ValReadWrite }, &[]);
        if !m.propagation.is_empty() && m.propagation != "rw" && m.propagation != "ro" {
            mode = format!("{mode}, {}", m.propagation);
        }
        let r = rows(lang, &[(Text::RowSource, m.source.clone()), (Text::RowType, kind), (Text::RowMode, mode)]);
        out.push(Section::new(m.destination.clone(), r));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_143_short_durations() {
        assert_eq!(short_duration(42), "42s");
        assert_eq!(short_duration(90), "1m30s");
        assert_eq!(short_duration(3600), "1h0m0s");
    }
}
