//! Capitolo 1 lato connettori: ricerca dell'indirizzo (REQ-1 - REQ-5), ping (REQ-6), connettore mock (REQ-16).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use ctop_core::clock::{Clock, FakeClock};
use ctop_core::engine::{ActionError, ActionRequest, ConnectFailure, Connector, ContainerAction};
use ctop_core::model::{Health, State};
use ctop_engine::endpoint::{EngineKind, HostProbe, Os, podman_sockets, resolve_endpoint};
use ctop_engine::mock::{ACTION_NOT_IMPLEMENTED, MOCK_LOG_LINE, MockConnector};
use ctop_engine::ping::{PING_REQUEST, ping};

/// Un sistema finto: sistema operativo, uid, variabili e file (socket o file normali).
struct FakeHost {
    os: Os,
    uid: i64,
    env: BTreeMap<String, String>,
    sockets: BTreeSet<String>,
}

impl FakeHost {
    fn linux(uid: i64) -> Self {
        FakeHost { os: Os::Linux, uid, env: BTreeMap::new(), sockets: BTreeSet::new() }
    }
    fn env(mut self, k: &str, v: &str) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }
    fn socket(mut self, p: &str) -> Self {
        self.sockets.insert(p.into());
        self
    }
}

impl HostProbe for FakeHost {
    fn os(&self) -> Os {
        self.os
    }
    fn uid(&self) -> i64 {
        self.uid
    }
    fn env(&self, key: &str) -> Option<String> {
        self.env.get(key).cloned().filter(|v| !v.is_empty())
    }
    fn is_socket(&self, path: &str) -> bool {
        self.sockets.contains(path)
    }
}

fn docker(h: &FakeHost) -> Result<String, ConnectFailure> {
    resolve_endpoint(EngineKind::Docker, h)
}

fn podman(h: &FakeHost) -> Result<String, ConnectFailure> {
    resolve_endpoint(EngineKind::Podman, h)
}

#[test]
fn req_1_without_options_docker_first_then_podman() {
    let both = FakeHost::linux(1000)
        .env("XDG_RUNTIME_DIR", "/run/user/1000")
        .socket("/var/run/docker.sock")
        .socket("/run/user/1000/podman/podman.sock");
    assert_eq!(docker(&both).unwrap(), "unix:///var/run/docker.sock");
    let only_podman =
        FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000").socket("/run/user/1000/podman/podman.sock");
    assert_eq!(docker(&only_podman).unwrap(), "unix:///run/user/1000/podman/podman.sock");
}

#[test]
fn req_2_docker_host_wins_and_platform_defaults() {
    let h = FakeHost::linux(1000).env("DOCKER_HOST", "tcp://192.168.1.20:2376").socket("/var/run/docker.sock");
    assert_eq!(docker(&h).unwrap(), "tcp://192.168.1.20:2376");
    let mut win = FakeHost::linux(-1);
    win.os = Os::Windows;
    assert_eq!(docker(&win).unwrap(), "npipe:////./pipe/docker_engine");
    let mut mac = FakeHost::linux(501);
    mac.os = Os::MacOs;
    assert_eq!(docker(&mac).unwrap(), "unix:///var/run/docker.sock");
}

#[test]
fn req_2_linux_order_rootless_docker_then_container_host_then_podman() {
    let rootless = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000").socket("/run/user/1000/docker.sock");
    assert_eq!(docker(&rootless).unwrap(), "unix:///run/user/1000/docker.sock");
    let ch = FakeHost::linux(1000)
        .env("XDG_RUNTIME_DIR", "/run/user/1000")
        .env("CONTAINER_HOST", "tcp://192.168.1.30:8080")
        .socket("/run/user/1000/podman/podman.sock");
    assert_eq!(docker(&ch).unwrap(), "tcp://192.168.1.30:8080");
}

#[test]
fn req_2_regular_file_is_skipped_and_no_socket_still_tries_docker_sock() {
    // /var/run/docker.sock esiste ma è un file normale: non è un socket, si salta.
    let h = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000").socket("/run/user/1000/podman/podman.sock");
    assert_eq!(docker(&h).unwrap(), "unix:///run/user/1000/podman/podman.sock");
    let none = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000");
    assert_eq!(docker(&none).unwrap(), "unix:///var/run/docker.sock");
}

#[test]
fn req_3_podman_connector_container_host_docker_host_sockets_or_error() {
    let h = FakeHost::linux(1000).env("CONTAINER_HOST", "unix:///x.sock").env("DOCKER_HOST", "tcp://a:1");
    assert_eq!(podman(&h).unwrap(), "unix:///x.sock");
    let h = FakeHost::linux(1000).env("DOCKER_HOST", "tcp://a:1");
    assert_eq!(podman(&h).unwrap(), "tcp://a:1");
    let h = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000");
    let err = podman(&h).unwrap_err();
    assert_eq!(
        err.message(ctop_core::i18n::Lang::En),
        "no Podman API socket found (tried /run/user/1000/podman/podman.sock, /run/podman/podman.sock); enable it with \"systemctl --user enable --now podman.socket\" (rootless) or \"systemctl enable --now podman.socket\" (root), or set CONTAINER_HOST"
    );
    let mut win = FakeHost::linux(-1);
    win.os = Os::Windows;
    assert!(matches!(podman(&win), Err(ConnectFailure::NoPodmanSocket { .. })), "socket cercati solo su Linux");
}

#[test]
fn req_4_podman_socket_order_for_user_and_root_without_duplicates() {
    let user = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/run/user/1000");
    assert_eq!(podman_sockets(&user), vec!["/run/user/1000/podman/podman.sock", "/run/podman/podman.sock"]);
    let user_other_xdg = FakeHost::linux(1000).env("XDG_RUNTIME_DIR", "/tmp/rt");
    assert_eq!(
        podman_sockets(&user_other_xdg),
        vec!["/tmp/rt/podman/podman.sock", "/run/user/1000/podman/podman.sock", "/run/podman/podman.sock"]
    );
    let root = FakeHost::linux(0).env("XDG_RUNTIME_DIR", "/run/user/0");
    assert_eq!(podman_sockets(&root), vec!["/run/podman/podman.sock", "/run/user/0/podman/podman.sock"]);
}

#[test]
fn req_5_container_host_schemes() {
    for ok in ["unix:///a", "tcp://h:1", "http://h:1", "https://h:1"] {
        let h = FakeHost::linux(1000).env("CONTAINER_HOST", ok);
        assert_eq!(podman(&h).unwrap(), ok);
    }
    let ssh = "ssh://core@192.168.1.30/run/podman/podman.sock";
    let h = FakeHost::linux(1000).env("CONTAINER_HOST", ssh).socket("/var/run/docker.sock");
    for r in [docker(&h), podman(&h)] {
        assert_eq!(r.unwrap_err(), ConnectFailure::UnsupportedContainerHost { value: ssh.to_string() });
    }
}

#[test]
fn req_6_ping_uses_only_the_ping_request() {
    assert!(PING_REQUEST.starts_with("GET /_ping HTTP/1.1\r\n"));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = [0u8; 1024];
        let n = s.read(&mut buf).unwrap();
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK").unwrap();
        String::from_utf8_lossy(&buf[..n]).to_string()
    });
    ping(&format!("tcp://{addr}")).unwrap();
    let request = server.join().unwrap();
    assert!(request.starts_with("GET /_ping "), "{request}");
    assert!(!request.contains("/info") && !request.contains("/version"));
}

#[test]
fn req_6_req_10_ping_failure_is_reported() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    assert!(ping(&format!("tcp://{addr}")).is_err());
}

fn mock() -> (MockConnector, Arc<FakeClock>) {
    let clock = Arc::new(FakeClock::new(21, 14, 5, "CET"));
    let c: Arc<dyn Clock> = clock.clone();
    (MockConnector::new(42, c), clock)
}

#[test]
fn req_16_mock_has_20_random_named_containers_4_with_health() {
    let (mut m, _) = mock();
    let list = m.containers().unwrap();
    assert_eq!(list.len(), 20);
    let names: BTreeSet<&str> = list.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names.len(), 20, "nomi diversi");
    assert!(list.iter().all(|c| c.name.contains('_')));
    assert_eq!(list.iter().filter(|c| c.health.is_some()).count(), 4);
    let (mut other, _) = {
        let clock = Arc::new(FakeClock::new(0, 0, 0, "UTC"));
        let c: Arc<dyn Clock> = clock.clone();
        (MockConnector::new(7, c), clock)
    };
    assert_ne!(other.containers().unwrap()[0].name, list[0].name, "nomi casuali: un altro seme, altri nomi");
}

#[test]
fn req_16_mock_health_cycles_every_12_seconds() {
    let (mut m, clock) = mock();
    let health = |m: &mut MockConnector| m.containers().unwrap()[0].health;
    assert_eq!(health(&mut m), Some(Health::Starting));
    clock.advance(Duration::from_secs(12));
    assert_eq!(health(&mut m), Some(Health::Healthy));
    clock.advance(Duration::from_secs(12));
    assert_eq!(health(&mut m), Some(Health::Unhealthy));
    clock.advance(Duration::from_secs(12));
    assert_eq!(health(&mut m), Some(Health::Starting));
}

#[test]
fn req_16_mock_state_may_change_only_every_15_seconds_and_metrics_every_second() {
    let (mut m, clock) = mock();
    let states = |m: &mut MockConnector| m.containers().unwrap().iter().map(|c| c.state.clone()).collect::<Vec<_>>();
    let start = states(&mut m);
    let running = m.containers().unwrap().iter().position(|c| c.state == State::Running).unwrap();
    let before = m.containers().unwrap()[running].metrics;
    clock.advance(Duration::from_secs(1));
    let after = m.containers().unwrap()[running].metrics;
    assert_ne!(before, after, "le metriche cambiano ogni secondo");
    clock.advance(Duration::from_secs(13));
    assert_eq!(states(&mut m), start, "nessun cambio di stato prima dei 15 secondi");
    let mut changes = 0;
    let mut prev = states(&mut m);
    for _ in 0..40 {
        clock.advance(Duration::from_secs(15));
        let now = states(&mut m);
        let diff = prev.iter().zip(&now).filter(|(a, b)| a != b).count();
        assert!(diff <= 1, "al più un container cambia stato ogni 15 secondi");
        changes += diff;
        prev = now;
    }
    assert!(changes > 0, "ogni tanto uno cambia davvero");
}

#[test]
fn req_16_mock_log_line_every_250_ms_and_actions_not_implemented() {
    let (mut m, clock) = mock();
    clock.advance(Duration::from_millis(1000));
    assert_eq!(m.log_line_count(), 4);
    assert!(MOCK_LOG_LINE.starts_with("Cura ob pro qui tibi"));
    let id = m.containers().unwrap()[0].id.clone();
    assert_eq!(m.action(&id, &ActionRequest::Action(ContainerAction::Stop)), Err(ActionError::NotImplemented));
    assert_eq!(ACTION_NOT_IMPLEMENTED, "action not implemented");
    assert_eq!(m.resolve(), Ok("mock".to_string()));
    assert_eq!(m.ping("mock"), Ok(()));
}

#[test]
fn req_14_req_16_connectors_by_name() {
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(0, 0, 0, "UTC"));
    for name in ctop_engine::CONNECTORS {
        assert_eq!(ctop_engine::by_name(name, clock.clone(), 1).unwrap().name(), name);
    }
    assert!(ctop_engine::by_name("pippo", clock, 1).is_none());
}
