//! REQ-206: i connettori `docker` e `podman` provati sulle risposte registrate di Docker 29 e di Podman 4.9
//! (rootful e rootless): ping, elenco, inspect, eventi (anche con i nomi di Podman), statistiche (anche al ritmo
//! di 5 secondi di Podman), dettagli e azioni. Log e shell sono in `motori_log_shell.rs`.

mod comune_motore;

use std::sync::Arc;
use std::time::{Duration, Instant};

use comune_motore::{ENGINES, FakeHost, Replay, chunked, ids, recorded, reply};
use ctop_core::engine::{ActionError, ActionRequest, Connector, ContainerAction};
use ctop_core::model::{Container, Health, MountKind, NetAddr, State, nanos_utc};
use ctop_engine::docker::EngineConnector;
use ctop_engine::endpoint::EngineKind;
use ctop_engine::http::Dialer;

fn now() -> i64 {
    nanos_utc(2026, 12, 13, 12, 0, 0, 0)
}

fn connector(kind: EngineKind, replay: &Replay) -> EngineConnector {
    let r = replay.clone();
    let host = FakeHost::linux().env("CONTAINER_HOST", "tcp://motore:2375");
    EngineConnector::with_dialer(
        kind,
        Box::new(host),
        Box::new(move |_, _| Ok(Arc::new(r.clone()) as Arc<dyn Dialer>)),
        Arc::new(now),
    )
}

fn kind(engine: &str) -> EngineKind {
    if engine == "docker" { EngineKind::Docker } else { EngineKind::Podman }
}

fn connected(engine: &str, replay: &Replay) -> EngineConnector {
    let mut c = connector(kind(engine), replay);
    let ep = c.resolve().unwrap();
    c.ping(&ep).unwrap();
    c
}

fn by_name<'a>(list: &'a [Container], name: &str) -> &'a Container {
    list.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("{name} missing in {list:?}"))
}

/// Fotografie ripetute finché `ready` è vera (eventi applicati, inspect fatti, campioni letti dai thread delle
/// statistiche), al massimo per 10 secondi: poi l'ultima, e le asserzioni del test dicono cosa manca.
fn settled(c: &mut EngineConnector, ready: impl Fn(&[Container]) -> bool) -> Vec<Container> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let list = c.containers().unwrap();
        if ready(&list) || Instant::now() > end {
            return list;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn req_206_req_6_connecting_uses_only_the_ping_request() {
    for engine in ENGINES {
        let r = Replay::engine(engine);
        let mut c = connector(kind(engine), &r);
        assert_eq!(c.resolve().unwrap(), "tcp://motore:2375");
        c.ping("tcp://motore:2375").unwrap();
        assert_eq!(r.seen(), vec!["GET /_ping".to_string()], "{engine}");
        assert!(!r.seen().iter().any(|q| q.contains("/info") || q.contains("/version")));
    }
}

#[test]
fn req_206_req_10_a_failing_ping_is_an_error_with_the_address() {
    let r = Replay::new();
    r.on("GET", "/_ping", reply("500 Internal Server Error", "{}"));
    let mut c = connector(EngineKind::Podman, &r);
    let err = c.ping("tcp://motore:2375").unwrap_err();
    assert!(format!("{err:?}").contains("cannot reach tcp://motore:2375"), "{err:?}");
}

#[test]
fn req_206_req_20_list_and_inspect_of_both_engines() {
    for engine in ENGINES {
        let r = Replay::engine(engine);
        let mut c = connected(engine, &r);
        // gli eventi registrati mettono in pausa e riprendono `ctop-rs-prova`: si aspetta la fine del flusso
        let done = |l: &[Container]| {
            l.len() == 2
                && l.iter().all(|x| !x.env.is_empty())
                && l.iter().all(|x| x.state == State::Running)
                && l.iter().any(|x| x.name == "ctop-rs-prova")
                && l.iter().any(|x| x.name == "ctop-rs-prova-tty")
        };
        let list = settled(&mut c, done);
        assert_eq!(list.len(), 2, "{engine}");
        let p = by_name(&list, "ctop-rs-prova");
        let (id, _) = ids(engine);
        assert_eq!(p.id, id);
        assert_eq!(p.state, State::Running, "{engine}");
        assert!(p.image.ends_with("alpine:3"), "{engine}: {}", p.image);
        // Docker: healthy; Podman fa partire il controllo a mano (nessun systemd nel container di prova)
        assert!(p.health.is_some(), "{engine}");
        if engine == "docker" {
            assert_eq!(p.health, Some(Health::Healthy));
        }
        assert_eq!(p.restarts, Some(0));
        assert!(p.created.starts_with("Sun Dec 13 11:"), "{engine}: {}", p.created);
        assert!(p.uptime_secs.unwrap() > 60, "{engine}");
        assert!(p.env.iter().any(|(k, v)| k == "APP_MODE" && v == "prova"), "{engine}");
        assert!(p.labels.iter().any(|(k, v)| k == "ctop-rs" && v == "prova"), "{engine}");
        if engine == "docker" {
            let web = p.ports.iter().find(|x| x.port == 80 && x.host_ip == "0.0.0.0").unwrap();
            assert_eq!((web.proto.as_str(), web.host_port), ("tcp", Some(18080)));
            assert!(p.ports.iter().any(|x| x.host_ip == "::"), "IPv6 binding too");
            assert_eq!(p.ips[0].network, "bridge");
            assert!(!p.ips[0].ip.is_empty());
        } else {
            // il Podman registrato usa la rete dell'host (configurazione dell'immagine quay.io/podman/stable)
            assert_eq!(p.ips, vec![NetAddr { network: "host".into(), ip: String::new() }], "{engine}");
        }
        let t = by_name(&list, "ctop-rs-prova-tty");
        assert_eq!(t.health, None, "{engine}");
        // solo l'elenco, gli inspect, gli eventi e le statistiche: nessun /info
        assert!(r.seen().iter().all(|q| !q.contains("/info")));
    }
}

#[test]
fn req_206_req_30_req_32_docker_stats_cgroup_v1() {
    let r = Replay::engine("docker");
    let mut c = connected("docker", &r);
    // l'ultimo campione registrato: usage meno total_inactive_file (cgroup v1)
    let raw = String::from_utf8(recorded("docker", "stats")).unwrap();
    let last = raw.lines().rfind(|l| l.starts_with('{')).unwrap();
    let v: serde_json::Value = serde_json::from_str(last).unwrap();
    let usage = v["memory_stats"]["usage"].as_u64().unwrap();
    let inactive = v["memory_stats"]["stats"]["total_inactive_file"].as_u64().unwrap();
    let list =
        settled(&mut c, |l| l.iter().any(|x| x.name == "ctop-rs-prova" && x.metrics.mem_used == usage - inactive));
    let m = by_name(&list, "ctop-rs-prova").metrics;
    assert_eq!(m.mem_used, usage - inactive);
    assert_eq!(m.mem_limit, 256 * 1024 * 1024);
    assert_eq!(m.cpus, v["cpu_stats"]["online_cpus"].as_u64().unwrap() as u32);
    assert_eq!(m.net_rx, v["networks"]["eth0"]["rx_bytes"].as_u64().unwrap());
    assert!(m.pids >= 1);
    assert!((m.cpu_pct - m.cpu_host_pct * m.cpus as f64).abs() < 1e-6);
}

#[test]
fn req_206_req_21_podman_stats_every_5_seconds_without_errors() {
    // Podman (cgroup v2, rootless): un campione ogni 5 secondi, operazioni dei dischi in minuscolo, nessun
    // dettaglio della memoria. Il formato è quello del collector di ctop 0.8.19: Podman dentro Docker Desktop
    // (cgroup v1) non dà statistiche, la sua risposta d'errore registrata è provata sotto.
    let (id, tty) = ids("podman-rootless");
    let first = r#"{"read":"2026-12-06T10:00:01Z","pids_stats":{"current":3},"blkio_stats":{"io_service_bytes_recursive":[{"op":"read","value":4096},{"op":"write","value":8192}]},"cpu_stats":{"cpu_usage":{"total_usage":1000000000},"system_cpu_usage":100000000000,"online_cpus":1},"memory_stats":{"usage":20971520,"limit":448790528},"networks":{"eth0":{"rx_bytes":1500,"tx_bytes":500}}}"#;
    let second = r#"{"read":"2026-12-06T10:00:06Z","pids_stats":{"current":3},"cpu_stats":{"cpu_usage":{"total_usage":2250000000},"system_cpu_usage":101300000000,"online_cpus":1},"memory_stats":{"usage":20971520,"limit":448790528}}"#;
    let r = Replay::engine("podman-rootless");
    r.stream("GET", &format!("/containers/{id}/stats"), chunked(&[first.to_string(), second.to_string()]));
    let mut c = connected("podman-rootless", &r);
    let list = settled(&mut c, |l| l.iter().any(|x| x.name == "ctop-rs-prova" && x.metrics.cpu_host_pct > 0.0));
    let m = by_name(&list, "ctop-rs-prova").metrics;
    // 1,25 s di CPU in 5 s su 1 CPU
    assert!((m.cpu_host_pct - 25.0).abs() < 1e-9, "{}", m.cpu_host_pct);
    assert_eq!(m.mem_used, 20_971_520);
    // la risposta d'errore registrata di Podman (container senza cgroup) lascia le metriche vuote
    let t = by_name(&list, "ctop-rs-prova-tty");
    assert_eq!(t.metrics, Default::default());
    assert!(r.seen().iter().any(|q| q.starts_with(&format!("GET /containers/{tty}/stats"))));
}

#[test]
fn req_206_req_20_events_of_docker_and_podman_names() {
    for engine in ENGINES {
        let (id, tty) = ids(engine);
        let r = Replay::engine(engine);
        // Podman: "remove" al posto di "destroy", "died" al posto di "die", esito della salute negli attributi
        let ev = |action: &str, id: &str, attrs: &str| {
            format!(
                r#"{{"status":"{action}","id":"{id}","Type":"container","Action":"{action}","Actor":{{"ID":"{id}","Attributes":{{{attrs}}}}}}}"#
            )
        };
        let lines = vec![
            ev("health_status", &id, r#""health_status":"unhealthy""#),
            ev("died", &tty, ""),
            ev(if engine == "docker" { "destroy" } else { "remove" }, &tty, ""),
        ];
        r.stream("GET", "/events", chunked(&lines));
        r.on("GET", &format!("/containers/{tty}/json"), recorded(engine, "inspect-assente"));
        let mut c = connected(engine, &r);
        let list = settled(&mut c, |l| l.len() == 1 && l[0].health == Some(Health::Unhealthy));
        assert_eq!(list.len(), 1, "{engine}: {list:?}");
        assert_eq!(list[0].health, Some(Health::Unhealthy), "{engine}");
    }
}

#[test]
fn req_206_req_9_closed_event_stream_is_a_lost_connection() {
    let r = Replay::engine("docker");
    r.on("GET", "/events", chunked(&[]));
    let mut c = connected("docker", &r);
    // la caduta si vede alla prima fotografia dopo che il thread degli eventi ha letto la fine del flusso
    let end = Instant::now() + Duration::from_secs(10);
    while c.containers().is_ok() {
        assert!(Instant::now() < end, "the closed event stream was never reported");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn req_206_recorded_events_are_classified() {
    use ctop_engine::api::events::{EventOp, classify};
    for engine in ENGINES {
        let raw = String::from_utf8(recorded(engine, "eventi")).unwrap();
        let ops: Vec<EventOp> = raw
            .lines()
            .filter(|l| l.starts_with('{'))
            .map(|l| classify(&serde_json::from_str(l).unwrap()).op)
            .collect();
        assert!(ops.contains(&EventOp::Status("paused".into())), "{engine}: {ops:?}");
        assert!(ops.contains(&EventOp::Status("running".into())), "{engine}");
        assert!(ops.contains(&EventOp::Refresh), "{engine}: rename");
        // Docker scrive l'esito nel nome (`health_status: healthy`); Podman 4.9 non lo scrive e il container si
        // rilegge
        let raw_health = raw.contains("\"Action\":\"health_status: ");
        assert_eq!(ops.contains(&EventOp::Health("healthy".into())), raw_health, "{engine}: {ops:?}");
        assert_eq!(raw_health, engine == "docker");
    }
}

#[test]
fn req_206_req_138_req_142_details_from_the_inspect() {
    for engine in ENGINES {
        let (id, _) = ids(engine);
        let r = Replay::engine(engine);
        let mut c = connected(engine, &r);
        let d = c.details(&id).unwrap().unwrap();
        let h = d.health.as_ref().unwrap();
        assert_eq!(h.test, vec!["true".to_string()], "{engine}");
        assert_eq!(h.interval, "5s", "{engine}");
        // Podman rootless su cgroup v1 non applica i limiti di CPU e memoria
        let limited = engine != "podman-rootless";
        assert_eq!(d.nano_cpus, if limited { 1_500_000_000 } else { 0 }, "{engine}");
        assert_eq!(d.memory, if limited { 256 * 1024 * 1024 } else { 0 }, "{engine}");
        assert!(d.started.is_some() && d.finished.is_none(), "{engine}");
        assert!(d.pid.is_some(), "{engine}");
        assert_eq!(d.cmd.first().map(String::as_str), Some("sh"), "{engine}");
        assert!(!d.networks.is_empty(), "{engine}");
        assert!(d.mounts.iter().all(|m| !matches!(m.kind, MountKind::Other(ref k) if k.is_empty())));
        assert!(c.details("ctop-rs-non-esiste").is_err());
    }
}

#[test]
fn req_206_req_70_req_71_actions_and_engine_errors() {
    for engine in ENGINES {
        let (id, _) = ids(engine);
        let r = Replay::engine(engine);
        r.on("POST", &format!("/containers/{id}/pause"), recorded(engine, "pausa"));
        r.on("POST", &format!("/containers/{id}/unpause"), recorded(engine, "riprendi"));
        r.on("DELETE", &format!("/containers/{id}"), recorded(engine, "rimuovi-in-esecuzione"));
        r.on("POST", "/commit", recorded(engine, "commit"));
        r.on("POST", &format!("/containers/{id}/stop"), reply("204 No Content", ""));
        r.on("POST", &format!("/containers/{id}/restart"), reply("204 No Content", ""));
        r.on("POST", &format!("/containers/{id}/start"), reply("204 No Content", ""));
        let mut c = connected(engine, &r);
        let act = |c: &mut EngineConnector, a| c.action(&id, &ActionRequest::Action(a));
        // pausa: riuscita con Docker e Podman rootful; Podman rootless su cgroup v1 la rifiuta
        let paused = act(&mut c, ContainerAction::Pause);
        if engine == "podman-rootless" {
            let Err(ActionError::Engine { cause, stop: false }) = paused else { panic!("{paused:?}") };
            assert!(cause.contains("can not pause containers on rootless containers"), "{cause}");
        } else {
            assert_eq!(paused, Ok(()), "{engine}");
        }
        // remove non forza: il motore rifiuta un container in esecuzione (REQ-71)
        let Err(ActionError::Engine { cause, .. }) = act(&mut c, ContainerAction::Remove) else { panic!() };
        assert!(cause.to_lowercase().contains("running") || cause.contains("stop"), "{engine}: {cause}");
        // stop + remove: ferma (3 secondi) e poi rimuove, qui rifiutato dal motore come sopra
        let err = act(&mut c, ContainerAction::StopAndRemove).unwrap_err();
        assert!(matches!(err, ActionError::Engine { stop: false, .. }), "{err:?}");
        assert_eq!(act(&mut c, ContainerAction::Stop), Ok(()));
        assert_eq!(act(&mut c, ContainerAction::Restart), Ok(()));
        assert_eq!(act(&mut c, ContainerAction::Start), Ok(()));
        let commit = ActionRequest::Commit { repo: "ctop-rs-prova-img".into(), tag: "t".into() };
        assert_eq!(c.action(&id, &commit), Ok(()), "{engine}");
        let seen = r.seen();
        assert!(seen.contains(&format!("POST /containers/{id}/stop?t=3")), "{seen:?}");
        assert!(seen.contains(&format!("POST /containers/{id}/restart?t=3")));
        assert!(seen.contains(&format!("DELETE /containers/{id}")), "remove without force");
        assert!(
            seen.iter()
                .any(|q| q.starts_with("POST /commit?container=") && q.ends_with("&repo=ctop-rs-prova-img&tag=t"))
        );
        // start legge prima il container
        let start = seen.iter().position(|q| q == &format!("POST /containers/{id}/start")).unwrap();
        assert_eq!(seen[start - 1], format!("GET /containers/{id}/json"));
    }
}

#[test]
fn req_206_req_71_start_of_a_missing_container_is_an_inspect_error() {
    let r = Replay::engine("docker");
    let mut c = connected("docker", &r);
    let err = c.action("ctop-rs-non-esiste", &ActionRequest::Action(ContainerAction::Start)).unwrap_err();
    assert!(matches!(err, ActionError::Inspect(_)), "{err:?}");
}
