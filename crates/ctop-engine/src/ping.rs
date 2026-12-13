//! La richiesta di ping del motore (REQ-6): `GET /_ping` e nient'altro, mai `/info` o `/version`, che Podman
//! serve eseguendo `podman info` (decine di secondi su un Raspberry Pi Zero).

use std::sync::Arc;

use ctop_core::engine::ConnectFailure;

use crate::api::EngineApi;
use crate::http::dial::{EndpointDialer, parse_endpoint};

/// La richiesta mandata al motore.
pub const PING_REQUEST: &str =
    "GET /_ping HTTP/1.1\r\nHost: docker\r\nUser-Agent: ctop-rs\r\nConnection: close\r\n\r\n";

/// L'errore di un tentativo, con l'indirizzo.
pub fn failure(endpoint: &str, e: impl std::fmt::Display) -> ConnectFailure {
    ConnectFailure::Other(format!("cannot reach {endpoint}: {e}"))
}

/// Manda il ping all'indirizzo (senza TLS) e aspetta la risposta.
pub fn ping(endpoint: &str) -> Result<(), ConnectFailure> {
    let (target, _) = parse_endpoint(endpoint).map_err(|e| failure(endpoint, e))?;
    EngineApi::new(Arc::new(EndpointDialer::new(target, None))).ping().map_err(|e| failure(endpoint, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Request;

    #[test]
    fn req_6_ping_request_is_the_one_sent() {
        assert_eq!(String::from_utf8(Request::get("/_ping").encode("docker")).unwrap(), PING_REQUEST);
    }
}
