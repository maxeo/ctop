//! Le metriche dalle statistiche del motore (`/containers/<id>/stats?stream=1`), porta del collector Docker di
//! ctop 0.8.19. Docker manda un campione al secondo, Podman uno ogni 5 secondi (REQ-21): la CPU si calcola sul
//! tempo tra due campioni, così il ritmo non cambia la percentuale.

use ctop_core::model::Metrics;
use serde_json::Value;

use super::parse::rfc3339;

fn u(v: &Value, path: &[&str]) -> u64 {
    let mut cur = v;
    for k in path {
        match cur.get(k) {
            Some(n) => cur = n,
            None => return 0,
        }
    }
    cur.as_u64().unwrap_or(0)
}

/// La memoria usata senza la cache di file inattiva, come `docker stats` (REQ-30): `usage` meno
/// `total_inactive_file` (cgroup v1) o `inactive_file` (cgroup v2); `cache` come ultima scelta; senza
/// dettaglio (Podman) `usage` è già la memoria usata.
pub fn mem_used(v: &Value) -> u64 {
    let usage = u(v, &["memory_stats", "usage"]);
    for key in ["total_inactive_file", "inactive_file", "cache"] {
        let x = u(v, &["memory_stats", "stats", key]);
        if x > 0 {
            return if x < usage { usage - x } else { usage };
        }
    }
    usage
}

/// Byte letti e scritti dai dischi (REQ-32): `Read`/`Write` con cgroup v1, `read`/`write` con cgroup v2.
pub fn io_bytes(v: &Value) -> (u64, u64) {
    let (mut r, mut w) = (0, 0);
    if let Some(list) = v.pointer("/blkio_stats/io_service_bytes_recursive").and_then(Value::as_array) {
        for e in list {
            let op = e.get("op").and_then(Value::as_str).unwrap_or("");
            let n = e.get("value").and_then(Value::as_u64).unwrap_or(0);
            if op.eq_ignore_ascii_case("read") {
                r += n;
            } else if op.eq_ignore_ascii_case("write") {
                w += n;
            }
        }
    }
    (r, w)
}

/// Byte ricevuti e inviati, sommati su tutte le reti (REQ-32).
pub fn net_bytes(v: &Value) -> (u64, u64) {
    let (mut rx, mut tx) = (0, 0);
    if let Some(Value::Object(m)) = v.get("networks") {
        for n in m.values() {
            rx += u(n, &["rx_bytes"]);
            tx += u(n, &["tx_bytes"]);
        }
    }
    (rx, tx)
}

/// Legge i campioni di un container uno dopo l'altro.
#[derive(Debug, Default)]
pub struct StatsReader {
    last_cpu: u64,
    last_sys: u64,
    last_read: Option<i64>,
}

impl StatsReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Le metriche di un campione.
    pub fn read(&mut self, v: &Value) -> Metrics {
        let mut ncpus = u(v, &["cpu_stats", "online_cpus"]);
        if ncpus == 0 {
            ncpus =
                v.pointer("/cpu_stats/cpu_usage/percpu_usage").and_then(Value::as_array).map_or(0, |a| a.len() as u64);
        }
        let total = u(v, &["cpu_stats", "cpu_usage", "total_usage"]);
        let system = u(v, &["cpu_stats", "system_cpu_usage"]);
        let read = v.get("read").and_then(Value::as_str).and_then(rfc3339);
        let cpu_diff = total.saturating_sub(self.last_cpu) as f64;
        // La parte della capacità dell'host viene dal tempo tra due campioni per il numero di CPU: Podman scrive
        // in system_cpu_usage il tempo in cui tutto l'host era occupato, non la capacità come Docker.
        let host_pct = match (read, self.last_read) {
            (None, _) => percent(cpu_diff, system.saturating_sub(self.last_sys) as f64),
            (Some(_), _) if ncpus == 0 => percent(cpu_diff, system.saturating_sub(self.last_sys) as f64),
            (Some(now), Some(prev)) if now > prev => percent(cpu_diff, (now - prev) as f64 * ncpus as f64),
            _ => 0.0,
        };
        self.last_cpu = total;
        self.last_sys = system;
        self.last_read = read;
        let (net_rx, net_tx) = net_bytes(v);
        let (io_read, io_write) = io_bytes(v);
        Metrics {
            cpu_pct: host_pct * ncpus.max(1) as f64,
            cpu_host_pct: host_pct,
            mem_used: mem_used(v),
            mem_limit: u(v, &["memory_stats", "limit"]),
            net_rx,
            net_tx,
            io_read,
            io_write,
            pids: u(v, &["pids_stats", "current"]) as u32,
            cpus: ncpus as u32,
        }
    }
}

fn percent(part: f64, total: f64) -> f64 {
    if total > 0.0 && part > 0.0 { part / total * 100.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn req_30_req_32_docker_cgroup_v2_and_v1() {
        let v2 = json(
            r#"{"blkio_stats":{"io_service_bytes_recursive":[{"op":"read","value":100},{"op":"write","value":200}]},
            "cpu_stats":{"cpu_usage":{"total_usage":5},"system_cpu_usage":10,"online_cpus":4},
            "memory_stats":{"usage":100000000,"limit":1000000000,"stats":{"inactive_file":30000000,"file":40000000}}}"#,
        );
        let m = StatsReader::new().read(&v2);
        assert_eq!(m.mem_used, 70_000_000);
        assert_eq!((m.io_read, m.io_write), (100, 200));
        assert_eq!(m.cpus, 4);
        // senza orario del campione: system_cpu_usage, come ctop
        assert!((m.cpu_host_pct - 50.0).abs() < 1e-9);
        assert!((m.cpu_pct - 200.0).abs() < 1e-9);
        let v1 = json(
            r#"{"blkio_stats":{"io_service_bytes_recursive":[{"op":"Read","value":10},{"op":"Write","value":20},{"op":"Total","value":30}]},
            "memory_stats":{"usage":100000000,"limit":1000000000,"stats":{"cache":40000000,"total_inactive_file":25000000}}}"#,
        );
        let m = StatsReader::new().read(&v1);
        assert_eq!(m.mem_used, 75_000_000);
        assert_eq!((m.io_read, m.io_write), (10, 20));
    }

    #[test]
    fn req_30_cache_larger_than_usage_does_not_underflow() {
        let v = json(r#"{"memory_stats":{"usage":100,"stats":{"cache":500}}}"#);
        assert_eq!(mem_used(&v), 100);
    }

    #[test]
    fn req_21_podman_samples_5_seconds_apart() {
        let mut r = StatsReader::new();
        let first = json(
            r#"{"read":"2026-12-06T10:00:01Z","cpu_stats":{"cpu_usage":{"total_usage":1000000000},"system_cpu_usage":100000000000,"online_cpus":1},
            "memory_stats":{"usage":20971520,"limit":448790528},"networks":{"eth0":{"rx_bytes":1500,"tx_bytes":500}}}"#,
        );
        assert_eq!(r.read(&first).cpu_host_pct, 0.0, "first sample: nothing to compare with");
        let second = json(
            r#"{"read":"2026-12-06T10:00:06Z","cpu_stats":{"cpu_usage":{"total_usage":2250000000},"system_cpu_usage":101300000000,"online_cpus":1}}"#,
        );
        assert!((r.read(&second).cpu_host_pct - 25.0).abs() < 1e-9);
    }
}
