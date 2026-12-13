//! Dal JSON del motore al modello: una voce dell'elenco (`/containers/json`) e l'inspect
//! (`/containers/<id>/json`), uguali in Docker e nella parte compatibile di Podman (REQ-20 - REQ-36,
//! REQ-138 - REQ-142).

use ctop_core::engine::split_engine_timestamp;
use ctop_core::model::{
    Container, ContainerDetails, Health, HealthCheck, Moment, MountDetail, MountKind, NetAddr, NetworkDetail, Port,
    State,
};
use serde_json::Value;

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn i(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn b(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    match v.get(key) {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        Some(Value::String(one)) if !one.is_empty() => vec![one.clone()],
        _ => Vec::new(),
    }
}

fn object<'a>(v: &'a Value, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    v.get(key).unwrap_or(&NULL)
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    match v {
        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect(),
        _ => Vec::new(),
    }
}

/// Un istante RFC 3339 del motore in nanosecondi UTC; `None` per l'istante zero (`0001-01-01T00:00:00Z`).
pub fn rfc3339(text: &str) -> Option<i64> {
    if text.get(0..4).and_then(|y| y.parse::<i64>().ok()).is_none_or(|y| y < 1971) {
        return None;
    }
    let (nanos, _) = split_engine_timestamp(&format!("{text} "))?;
    (nanos > 0).then_some(nanos)
}

fn moment(text: &str) -> Option<Moment> {
    rfc3339(text).map(Moment::utc)
}

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// La data di creazione nella forma `Thu Nov 26 07:44:03`, nel fuso in cui il motore la scrive (REQ-27).
pub fn created_text(text: &str) -> String {
    let t = text.as_bytes();
    if t.len() < 19 || t[4] != b'-' || t[10] != b'T' {
        return String::new();
    }
    let num = |a: usize, z: usize| text.get(a..z).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d)) = (num(0, 4), num(5, 7), num(8, 10)) else { return String::new() };
    if y < 1971 || !(1..=12).contains(&mo) {
        return String::new();
    }
    let days = ctop_core::model::nanos_utc(y, mo, d, 0, 0, 0, 0).div_euclid(86_400_000_000_000);
    let wd = DAYS[days.rem_euclid(7) as usize];
    format!("{wd} {} {d:02} {}", MONTHS[(mo - 1) as usize], &text[11..19])
}

/// Una durata in nanosecondi come la scrive Go (`30s`, `1m30s`, `500ms`), per i tempi del controllo di salute.
pub fn go_duration(nanos: i64) -> String {
    if nanos <= 0 {
        return String::new();
    }
    if nanos < 1_000_000_000 {
        return format!("{}ms", nanos / 1_000_000);
    }
    let secs = nanos / 1_000_000_000;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let mut out = String::new();
    if h > 0 {
        out.push_str(&format!("{h}h"));
    }
    if h > 0 || m > 0 {
        out.push_str(&format!("{m}m"));
    }
    out.push_str(&format!("{s}s"));
    out
}

/// Il container di una voce dell'elenco: ID, nome, immagine e stato; il resto arriva con l'inspect.
pub fn list_entry(v: &Value) -> Option<Container> {
    let id = s(v, "Id");
    if id.is_empty() {
        return None;
    }
    let name = strings(v, "Names").into_iter().next().unwrap_or_default();
    let mut c = Container::new(id, &name, State::parse(s(v, "State")));
    c.image = s(v, "Image").to_string();
    Some(c)
}

fn health_status(state: &Value) -> &str {
    // Docker e Podman recente: State.Health; Podman meno recente: State.Healthcheck
    let h = s(object(state, "Health"), "Status");
    if h.is_empty() { s(object(state, "Healthcheck"), "Status") } else { h }
}

fn ports(net: &Value) -> Vec<Port> {
    let mut out = Vec::new();
    if let Value::Object(map) = object(net, "Ports") {
        for (key, bindings) in map {
            let (port, proto) = key.split_once('/').unwrap_or((key, "tcp"));
            let Ok(port) = port.parse::<u16>() else { continue };
            let list = bindings.as_array().filter(|a| !a.is_empty());
            match list {
                None => out.push(Port { port, proto: proto.to_string(), host_port: None, host_ip: String::new() }),
                Some(a) => {
                    for bnd in a {
                        out.push(Port {
                            port,
                            proto: proto.to_string(),
                            host_port: s(bnd, "HostPort").parse::<u16>().ok(),
                            host_ip: s(bnd, "HostIp").to_string(),
                        });
                    }
                }
            }
        }
    }
    out
}

fn ips(net: &Value) -> Vec<NetAddr> {
    let mut out: Vec<NetAddr> = match object(net, "Networks") {
        Value::Object(m) => {
            m.iter().map(|(k, n)| NetAddr { network: k.clone(), ip: s(n, "IPAddress").to_string() }).collect()
        }
        _ => Vec::new(),
    };
    out.sort_by(|a, b| a.network.cmp(&b.network));
    out
}

/// Il container dall'inspect; `now` (nanosecondi UTC) serve per l'uptime di un container in esecuzione (REQ-35).
pub fn container(v: &Value, now: i64) -> Container {
    let state = object(v, "State");
    let config = object(v, "Config");
    let net = object(v, "NetworkSettings");
    let mut c = Container::new(s(v, "Id"), s(v, "Name"), State::parse(s(state, "Status")));
    c.image = s(config, "Image").to_string();
    c.health = Health::parse(health_status(state));
    c.created = created_text(s(v, "Created"));
    let started = rfc3339(s(state, "StartedAt"));
    let finished = rfc3339(s(state, "FinishedAt"));
    let running = b(state, "Running") || c.state.is_running();
    c.uptime_secs = started.map(|st| {
        let end = if running { now } else { finished.unwrap_or(now) };
        u64::try_from((end - st).max(0) / 1_000_000_000).unwrap_or(0)
    });
    c.restarts = v.get("RestartCount").and_then(Value::as_u64).map(|n| n as u32);
    c.ports = ports(net);
    c.ips = ips(net);
    c.env = strings(config, "Env")
        .into_iter()
        .map(|kv| match kv.split_once('=') {
            Some((k, val)) => (k.to_string(), val.to_string()),
            None => (kv, String::new()),
        })
        .collect();
    c.labels = pairs(object(config, "Labels"));
    c
}

fn health_check(state: &Value, config: &Value) -> Option<HealthCheck> {
    let hc = object(config, "Healthcheck");
    let mut test = strings(hc, "Test");
    if test.first().is_some_and(|t| t == "NONE") || test.is_empty() {
        return None;
    }
    if test.first().is_some_and(|t| t == "CMD" || t == "CMD-SHELL") {
        test.remove(0);
    }
    let h = match object(state, "Health") {
        Value::Null => object(state, "Healthcheck"),
        other => other,
    };
    let last = h.get("Log").and_then(Value::as_array).and_then(|l| l.last());
    Some(HealthCheck {
        test,
        interval: go_duration(i(hc, "Interval")),
        timeout: go_duration(i(hc, "Timeout")),
        retries: i(hc, "Retries") as u32,
        failing_streak: i(h, "FailingStreak") as u32,
        last_check: last.and_then(|l| moment(s(l, "End")).or_else(|| moment(s(l, "Start")))),
        last_exit_code: last.and_then(|l| l.get("ExitCode")).and_then(Value::as_i64),
        last_output: last.map(|l| s(l, "Output").trim_end().to_string()).unwrap_or_default(),
    })
}

fn networks(net: &Value) -> Vec<NetworkDetail> {
    let mut out: Vec<NetworkDetail> = match object(net, "Networks") {
        Value::Object(m) => m
            .iter()
            .map(|(name, n)| NetworkDetail {
                name: name.clone(),
                ip: s(n, "IPAddress").to_string(),
                prefix: i(n, "IPPrefixLen") as u8,
                gateway: s(n, "Gateway").to_string(),
                mac: s(n, "MacAddress").to_string(),
                ipv6: s(n, "GlobalIPv6Address").to_string(),
                ipv6_gateway: s(n, "IPv6Gateway").to_string(),
                aliases: strings(n, "Aliases"),
                dns_names: strings(n, "DNSNames"),
            })
            .collect(),
        _ => Vec::new(),
    };
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn mounts(v: &Value) -> Vec<MountDetail> {
    let Some(list) = v.get("Mounts").and_then(Value::as_array) else { return Vec::new() };
    list.iter()
        .map(|m| MountDetail {
            destination: s(m, "Destination").to_string(),
            source: s(m, "Source").to_string(),
            kind: match s(m, "Type") {
                "bind" => MountKind::Bind,
                "volume" => MountKind::Volume { name: s(m, "Name").to_string(), driver: s(m, "Driver").to_string() },
                other => MountKind::Other(other.to_string()),
            },
            read_only: !m.get("RW").and_then(Value::as_bool).unwrap_or(true),
            propagation: s(m, "Propagation").to_string(),
        })
        .collect()
}

/// I dettagli della vista singola dall'inspect (REQ-138 - REQ-142).
pub fn details(v: &Value) -> ContainerDetails {
    let state = object(v, "State");
    let config = object(v, "Config");
    let host = object(v, "HostConfig");
    let net = object(v, "NetworkSettings");
    let restart = object(host, "RestartPolicy");
    let log = object(host, "LogConfig");
    let running = b(state, "Running");
    let mut log_opts = pairs(object(log, "Config"));
    log_opts.sort();
    ContainerDetails {
        image_id: s(v, "Image").to_string(),
        platform: s(v, "Platform").to_string(),
        created: moment(s(v, "Created")),
        hostname: s(config, "Hostname").to_string(),
        domainname: s(config, "Domainname").to_string(),
        started: moment(s(state, "StartedAt")),
        finished: if running { None } else { moment(s(state, "FinishedAt")) },
        exit_code: if running { None } else { state.get("ExitCode").and_then(Value::as_i64) },
        pid: u32::try_from(i(state, "Pid")).ok().filter(|p| *p > 0),
        oom_killed: b(state, "OOMKilled"),
        error: s(state, "Error").to_string(),
        restart_policy: s(restart, "Name").to_string(),
        restart_max: i(restart, "MaximumRetryCount") as u32,
        path: s(v, "Path").to_string(),
        args: strings(v, "Args"),
        entrypoint: strings(config, "Entrypoint"),
        cmd: strings(config, "Cmd"),
        working_dir: s(config, "WorkingDir").to_string(),
        user: s(config, "User").to_string(),
        stop_signal: s(config, "StopSignal").to_string(),
        tty: b(config, "Tty"),
        init: b(host, "Init"),
        health: health_check(state, config),
        privileged: b(host, "Privileged"),
        readonly_rootfs: b(host, "ReadonlyRootfs"),
        cap_add: strings(host, "CapAdd"),
        cap_drop: strings(host, "CapDrop"),
        log_driver: s(log, "Type").to_string(),
        log_path: s(v, "LogPath").to_string(),
        log_opts,
        nano_cpus: i(host, "NanoCpus"),
        cpu_quota: i(host, "CpuQuota"),
        cpu_period: i(host, "CpuPeriod"),
        cpuset: s(host, "CpusetCpus").to_string(),
        cpu_shares: i(host, "CpuShares"),
        pids_limit: i(host, "PidsLimit"),
        memory: i(host, "Memory"),
        memory_reservation: i(host, "MemoryReservation"),
        memory_swap: i(host, "MemorySwap"),
        swappiness: host.get("MemorySwappiness").and_then(Value::as_i64).filter(|n| *n >= 0),
        network_mode: s(host, "NetworkMode").to_string(),
        networks: networks(net),
        dns: strings(host, "Dns"),
        extra_hosts: strings(host, "ExtraHosts"),
        mounts: mounts(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_27_created_keeps_the_engine_time_zone() {
        assert_eq!(created_text("2026-11-26T07:44:03.123456789Z"), "Thu Nov 26 07:44:03");
        assert_eq!(created_text("2026-12-06T10:00:00+01:00"), "Sun Dec 06 10:00:00");
        assert_eq!(created_text("0001-01-01T00:00:00Z"), "");
    }

    #[test]
    fn req_138_health_durations_as_go_writes_them() {
        assert_eq!(go_duration(30_000_000_000), "30s");
        assert_eq!(go_duration(90_000_000_000), "1m30s");
        assert_eq!(go_duration(3_600_000_000_000), "1h0m0s");
        assert_eq!(go_duration(500_000_000), "500ms");
        assert_eq!(go_duration(0), "");
    }
}
