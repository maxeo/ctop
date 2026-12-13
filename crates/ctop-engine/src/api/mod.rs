//! L'API di Docker, che Podman serve uguale nella sua parte compatibile (REQ-2, REQ-3, REQ-153).
//!
//! - `mod.rs`: le chiamate ([`EngineApi`]) e gli errori del motore;
//! - `parse.rs`: dal JSON dell'elenco e dell'inspect al modello (`Container`, `ContainerDetails`);
//! - `events.rs`: gli eventi dei container, compresi i nomi diversi di Podman (REQ-20);
//! - `stats.rs`: CPU, memoria, rete e dischi dalle statistiche (REQ-28 - REQ-32, cgroup v1 e v2);
//! - `table.rs`: i container conosciuti, tenuti aggiornati da eventi e statistiche;
//! - `logs.rs`: i log come flusso, con e senza TTY (capitolo 5);
//! - `exec.rs`: la shell con l'API exec (REQ-153).

pub mod events;
pub mod exec;
pub mod logs;
pub mod parse;
pub mod stats;
pub mod table;

use std::io;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::http::{Dialer, Request, Response, send};

/// Attesa massima del ping: Podman con la socket activation su un dispositivo lento risponde anche dopo un
/// minuto (REQ-8).
pub const PING_TIMEOUT: Duration = Duration::from_secs(120);
/// Attesa massima di una risposta normale.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(60);
/// Attesa di una lettura nei flussi: scaduta, il flusso controlla se deve fermarsi.
pub const STREAM_POLL: Duration = Duration::from_millis(250);

/// Il filtro degli eventi: solo i container (`{"type":["container"]}`).
pub const EVENTS_PATH: &str = "/events?filters=%7B%22type%22%3A%5B%22container%22%5D%7D";

/// Le chiamate all'API del motore.
#[derive(Clone)]
pub struct EngineApi {
    dialer: Arc<dyn Dialer>,
}

/// La causa di un errore, come la scrive il motore (`message` del JSON) o come la dà il sistema.
fn engine_error(r: Response) -> String {
    let status = r.status;
    let reason = r.reason.clone();
    let text = r.text().unwrap_or_default();
    match serde_json::from_str::<Value>(&text) {
        Ok(v) if v.get("message").and_then(Value::as_str).is_some() => {
            v["message"].as_str().unwrap_or_default().to_string()
        }
        _ if !text.trim().is_empty() => text.trim().to_string(),
        _ => format!("{status} {reason}"),
    }
}

/// Codifica un valore per la query di un URL.
pub fn query_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn io_err(e: io::Error) -> String {
    e.to_string()
}

impl EngineApi {
    pub fn new(dialer: Arc<dyn Dialer>) -> Self {
        EngineApi { dialer }
    }

    /// Una richiesta qualunque.
    pub fn send(&self, req: &Request, timeout: Duration) -> Result<Response, String> {
        send(self.dialer.as_ref(), req, timeout).map_err(io_err)
    }

    fn json(&self, req: &Request) -> Result<Value, String> {
        let r = self.send(req, CALL_TIMEOUT)?;
        if !r.ok() {
            return Err(engine_error(r));
        }
        let body = r.read_all().map_err(io_err)?;
        serde_json::from_slice(&body).map_err(|e| format!("invalid JSON from the engine: {e}"))
    }

    fn post(&self, path: &str, timeout: Duration) -> Result<(), String> {
        let r = self.send(&Request::post(path), timeout)?;
        if r.ok() { Ok(()) } else { Err(engine_error(r)) }
    }

    /// `GET /_ping` e nient'altro, mai `/info` o `/version` (REQ-6).
    pub fn ping(&self) -> Result<(), String> {
        let r = self.send(&Request::get("/_ping"), PING_TIMEOUT)?;
        if r.status == 200 { Ok(()) } else { Err(format!("unexpected response to /_ping: {} {}", r.status, r.reason)) }
    }

    /// Tutti i container, anche quelli fermi.
    pub fn list(&self) -> Result<Vec<Value>, String> {
        match self.json(&Request::get("/containers/json?all=1"))? {
            Value::Array(a) => Ok(a),
            _ => Err("invalid container list from the engine".to_string()),
        }
    }

    /// L'inspect di un container; `Ok(None)` se il motore non lo conosce (404).
    pub fn inspect(&self, id: &str) -> Result<Option<Value>, String> {
        let path = format!("/containers/{id}/json");
        let r = self.send(&Request::get(&path), CALL_TIMEOUT)?;
        if r.status == 404 {
            return Ok(None);
        }
        if !r.ok() {
            return Err(engine_error(r));
        }
        let body = r.read_all().map_err(io_err)?;
        serde_json::from_slice(&body).map(Some).map_err(|e| format!("invalid JSON from the engine: {e}"))
    }

    /// Apre un flusso (`events`, `stats`, `logs`): la risposta con le letture che scadono dopo [`STREAM_POLL`].
    pub fn stream(&self, path: &str) -> Result<Response, String> {
        let mut r = self.send(&Request::get(path), CALL_TIMEOUT)?;
        if !r.ok() {
            return Err(engine_error(r));
        }
        r.body.set_read_timeout(Some(STREAM_POLL)).map_err(io_err)?;
        Ok(r)
    }

    pub fn start(&self, id: &str) -> Result<(), String> {
        self.post(&format!("/containers/{id}/start"), CALL_TIMEOUT)
    }

    /// Stop con `secs` secondi prima di forzare (REQ-70).
    pub fn stop(&self, id: &str, secs: u32) -> Result<(), String> {
        let r = self.send(&Request::post(&format!("/containers/{id}/stop?t={secs}")), CALL_TIMEOUT)?;
        // 304: già fermo
        if r.ok() || r.status == 304 { Ok(()) } else { Err(engine_error(r)) }
    }

    pub fn restart(&self, id: &str, secs: u32) -> Result<(), String> {
        self.post(&format!("/containers/{id}/restart?t={secs}"), CALL_TIMEOUT)
    }

    pub fn pause(&self, id: &str) -> Result<(), String> {
        self.post(&format!("/containers/{id}/pause"), CALL_TIMEOUT)
    }

    pub fn unpause(&self, id: &str) -> Result<(), String> {
        self.post(&format!("/containers/{id}/unpause"), CALL_TIMEOUT)
    }

    /// Rimuove senza forzare (REQ-70).
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let path = format!("/containers/{id}");
        let r = self.send(&Request { method: "DELETE", path: &path, ..Default::default() }, CALL_TIMEOUT)?;
        if r.ok() { Ok(()) } else { Err(engine_error(r)) }
    }

    /// Crea l'immagine `repo:tag` dal container (REQ-72).
    pub fn commit(&self, id: &str, repo: &str, tag: &str) -> Result<(), String> {
        let path =
            format!("/commit?container={}&repo={}&tag={}", query_escape(id), query_escape(repo), query_escape(tag));
        self.json(&Request::post(&path)).map(|_| ())
    }

    /// Crea un exec con TTY (REQ-153) e ne restituisce l'ID.
    pub fn exec_create(&self, id: &str, argv: &[String], env: &[String]) -> Result<String, String> {
        let body = serde_json::json!({
            "AttachStdin": true, "AttachStdout": true, "AttachStderr": true, "Tty": true,
            "Cmd": argv, "Env": env,
        });
        let v = self.json(&Request::post(&format!("/containers/{id}/exec")).with_json(body.to_string()))?;
        v.get("Id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| "exec without Id".to_string())
    }

    /// Avvia l'exec prendendo la connessione (hijack): la risposta 101 o 200 resta aperta come flusso grezzo.
    pub fn exec_start(&self, exec_id: &str) -> Result<Response, String> {
        let path = format!("/exec/{exec_id}/start");
        let req = Request::post(&path)
            .header("Connection", "Upgrade")
            .header("Upgrade", "tcp")
            .with_json(r#"{"Detach":false,"Tty":true}"#.to_string());
        let r = self.send(&req, CALL_TIMEOUT)?;
        if r.status == 101 || r.ok() { Ok(r) } else { Err(engine_error(r)) }
    }

    /// Dimensione del TTY dell'exec.
    pub fn exec_resize(&self, exec_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        self.post(&format!("/exec/{exec_id}/resize?h={rows}&w={cols}"), CALL_TIMEOUT)
    }

    /// Il codice di uscita dell'exec, se è finito.
    pub fn exec_exit_code(&self, exec_id: &str) -> Result<Option<i64>, String> {
        let v = self.json(&Request::get(&format!("/exec/{exec_id}/json")))?;
        Ok(v.get("ExitCode").and_then(Value::as_i64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_72_commit_query_is_escaped() {
        assert_eq!(query_escape("web/app-snapshot"), "web%2Fapp-snapshot");
        assert_eq!(query_escape("1.0_x"), "1.0_x");
    }
}
