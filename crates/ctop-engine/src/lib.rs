//! Connettori dei motori dei container dietro il trait [`Connector`] del nucleo.
//!
//! - `mock`: container finti per provare il programma senza motore (REQ-16).
//! - `endpoint`: ricerca dell'indirizzo di Docker e Podman (REQ-2 - REQ-5).
//! - `ping`: la richiesta di ping (REQ-6).
//! - `docker`: i connettori `docker` e `podman`, con `api` (le chiamate all'API del motore) e `http` (il client
//!   HTTP su socket Unix, TCP, TLS e named pipe, usato anche da `update`).
//! - `mock_logs`: i log del connettore `mock`; `demux`: le intestazioni dei log di Docker (REQ-82).
//! - `cli_shell`: la shell su Windows con il comando `docker` o `podman` (REQ-154).

pub mod api;
pub mod cli_shell;
pub mod demux;
pub mod docker;
pub mod endpoint;
pub mod http;
pub mod mock;
pub mod mock_logs;
pub mod ping;

use std::sync::Arc;

use ctop_core::clock::Clock;
use ctop_core::engine::Connector;

use docker::EngineConnector;
use endpoint::{EngineKind, SystemProbe};
use mock::MockConnector;

/// I nomi dei connettori disponibili, in ordine alfabetico (REQ-16, REQ-158).
pub const CONNECTORS: [&str; 3] = ["docker", "mock", "podman"];

/// Il connettore con questo nome, che legge il sistema vero; `None` se il nome non esiste (REQ-14). I log del
/// `mock` partono dall'ora attuale.
pub fn by_name(name: &str, clock: Arc<dyn Clock>, seed: u64) -> Option<Box<dyn Connector>> {
    match name {
        "docker" => Some(Box::new(EngineConnector::new(EngineKind::Docker, Box::new(SystemProbe)))),
        "podman" => Some(Box::new(EngineConnector::new(EngineKind::Podman, Box::new(SystemProbe)))),
        "mock" => {
            let now =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64);
            Some(Box::new(MockConnector::new(seed, clock).with_log_epoch(now)))
        }
        _ => None,
    }
}
