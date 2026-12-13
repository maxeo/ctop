//! Ricerca dell'indirizzo del motore (REQ-2 - REQ-5), con il sistema dietro il trait [`HostProbe`] così da
//! provare ogni situazione senza Docker né Podman.

use ctop_core::engine::ConnectFailure;

/// Socket di sistema di Docker.
pub const DOCKER_SOCKET: &str = "/var/run/docker.sock";
/// Socket di Podman per root.
pub const PODMAN_ROOT_SOCKET: &str = "/run/podman/podman.sock";
/// Indirizzo predefinito di Docker su Windows.
pub const WINDOWS_DEFAULT: &str = "npipe:////./pipe/docker_engine";

/// Sistema operativo, per le regole che cambiano con la piattaforma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
}

/// Quello che la ricerca legge dal sistema.
pub trait HostProbe {
    fn os(&self) -> Os;
    /// UID dell'utente (`-1` dove non esiste, come in Go su Windows).
    fn uid(&self) -> i64;
    /// Valore di una variabile d'ambiente non vuota.
    fn env(&self, key: &str) -> Option<String>;
    /// Vero se il percorso esiste ed è un socket (un file normale non conta, REQ-2).
    fn is_socket(&self, path: &str) -> bool;
}

/// Connettore che cerca l'indirizzo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    Docker,
    Podman,
}

fn dedupe(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    for s in list {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// I socket di Podman nell'ordine di REQ-4, senza ripetizioni.
pub fn podman_sockets(p: &dyn HostProbe) -> Vec<String> {
    let uid = p.uid();
    let mut socks = Vec::new();
    if uid == 0 {
        socks.push(PODMAN_ROOT_SOCKET.to_string());
    }
    if let Some(d) = p.env("XDG_RUNTIME_DIR") {
        socks.push(format!("{}/podman/podman.sock", d.trim_end_matches('/')));
    }
    if uid > 0 {
        socks.push(format!("/run/user/{uid}/podman/podman.sock"));
    }
    if uid != 0 {
        socks.push(PODMAN_ROOT_SOCKET.to_string());
    }
    dedupe(socks)
}

/// I socket di Docker su Linux (REQ-2): quello di sistema, poi quello rootless.
pub fn docker_sockets(p: &dyn HostProbe) -> Vec<String> {
    let mut socks = vec![DOCKER_SOCKET.to_string()];
    if let Some(d) = p.env("XDG_RUNTIME_DIR") {
        socks.push(format!("{}/docker.sock", d.trim_end_matches('/')));
    }
    dedupe(socks)
}

fn first_socket(p: &dyn HostProbe, socks: &[String]) -> Option<String> {
    socks.iter().find(|s| p.is_socket(s)).map(|s| format!("unix://{s}"))
}

/// Verifica lo schema di `CONTAINER_HOST` (REQ-5).
pub fn check_container_host(value: &str) -> Result<(), ConnectFailure> {
    let ok = ["unix://", "tcp://", "http://", "https://"].iter().any(|s| value.starts_with(s));
    if ok { Ok(()) } else { Err(ConnectFailure::UnsupportedContainerHost { value: value.to_string() }) }
}

/// L'indirizzo del motore per il connettore dato (REQ-2 - REQ-5).
pub fn resolve_endpoint(kind: EngineKind, p: &dyn HostProbe) -> Result<String, ConnectFailure> {
    let container_host = p.env("CONTAINER_HOST");
    if let Some(ch) = &container_host {
        check_container_host(ch)?;
    }
    let docker_host = p.env("DOCKER_HOST");
    match kind {
        EngineKind::Podman => {
            if let Some(ch) = container_host {
                return Ok(ch);
            }
            if let Some(dh) = docker_host {
                return Ok(dh);
            }
            let socks = podman_sockets(p);
            if p.os() == Os::Linux
                && let Some(s) = first_socket(p, &socks)
            {
                return Ok(s);
            }
            Err(ConnectFailure::NoPodmanSocket { tried: socks })
        }
        EngineKind::Docker => {
            if let Some(dh) = docker_host {
                return Ok(dh);
            }
            match p.os() {
                Os::Windows => return Ok(WINDOWS_DEFAULT.to_string()),
                Os::MacOs => return Ok(format!("unix://{DOCKER_SOCKET}")),
                Os::Linux => {}
            }
            if let Some(s) = first_socket(p, &docker_sockets(p)) {
                return Ok(s);
            }
            if let Some(ch) = container_host {
                return Ok(ch);
            }
            if let Some(s) = first_socket(p, &podman_sockets(p)) {
                return Ok(s);
            }
            // Nessun socket: si prova comunque quello di sistema e si riprova (REQ-2).
            Ok(format!("unix://{DOCKER_SOCKET}"))
        }
    }
}

/// Il sistema vero.
pub struct SystemProbe;

impl HostProbe for SystemProbe {
    fn os(&self) -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }

    fn uid(&self) -> i64 {
        #[cfg(unix)]
        {
            // SAFETY: getuid non ha precondizioni e non fallisce.
            i64::from(unsafe { libc::getuid() })
        }
        #[cfg(not(unix))]
        {
            -1
        }
    }

    fn env(&self, key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|v| !v.is_empty())
    }

    fn is_socket(&self, path: &str) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            std::fs::metadata(path).map(|m| m.file_type().is_socket()).unwrap_or(false)
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            false
        }
    }
}
