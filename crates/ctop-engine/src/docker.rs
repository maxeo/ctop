//! Connettori `docker` e `podman` (REQ-1 - REQ-6, REQ-20, REQ-21, REQ-70 - REQ-72, capitolo 5, REQ-138 -
//! REQ-142, REQ-153, REQ-154): ricerca dell'indirizzo (`endpoint.rs`), poi l'API del motore (`api/`) su una
//! connessione aperta da un [`Dialer`]. Il dialer vero viene da [`real_dialer`] (socket Unix, TCP, TLS di
//! `DOCKER_TLS_VERIFY`, named pipe); i test ne passano uno con le risposte registrate dei due motori (REQ-206).

use std::path::PathBuf;
use std::sync::Arc;

use ctop_core::engine::{
    ActionError, ActionRequest, ConnectFailure, Connector, ContainerAction, LogCursor, LogPage, LogSource, LogStream,
    RefusedShell, ShellExec,
};
use ctop_core::model::{Container, ContainerDetails, LogLine};
use ctop_core::screens::log::Matcher;

use crate::api::exec::ApiShell;
use crate::api::logs::EngineLogs;
use crate::api::table::{Now, Table};
use crate::api::{EngineApi, parse};
use crate::cli_shell::CliShell;
use crate::endpoint::{EngineKind, HostProbe, resolve_endpoint};
use crate::http::Dialer;
use crate::http::dial::{EndpointDialer, Target, parse_endpoint};
use crate::http::tls::{engine_config, tls_settings};
use crate::ping::failure;

/// Apre il dialer per un indirizzo, leggendo l'ambiente da `probe`.
pub type DialerFactory = Box<dyn Fn(&str, &dyn HostProbe) -> Result<Arc<dyn Dialer>, String> + Send>;

/// Il dialer vero: TLS solo verso un indirizzo TCP, con `https://` o con `DOCKER_TLS_VERIFY` (REQ-2).
pub fn real_dialer(endpoint: &str, probe: &dyn HostProbe) -> Result<Arc<dyn Dialer>, String> {
    let (target, scheme_tls) = parse_endpoint(endpoint)?;
    let tls = match target {
        Target::Tcp(_) => {
            let home = probe.env("HOME").or_else(|| probe.env("USERPROFILE")).map(PathBuf::from);
            let env = |k: &str| probe.env(k);
            match tls_settings(scheme_tls, &env, home.as_deref()) {
                Some(s) => Some(engine_config(&s)?),
                None => None,
            }
        }
        _ => None,
    };
    Ok(Arc::new(EndpointDialer::new(target, tls)))
}

fn system_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64)
}

/// Connettore verso Docker o Podman.
pub struct EngineConnector {
    kind: EngineKind,
    probe: Box<dyn HostProbe + Send>,
    factory: DialerFactory,
    now: Now,
    endpoint: String,
    api: Option<EngineApi>,
    table: Option<Table>,
}

impl EngineConnector {
    /// Un connettore del tipo dato, che legge il sistema con `probe` e si collega davvero.
    pub fn new(kind: EngineKind, probe: Box<dyn HostProbe + Send>) -> Self {
        Self::with_dialer(kind, probe, Box::new(real_dialer), Arc::new(system_now))
    }

    /// Un connettore con il dialer e l'orologio dati (test con risposte registrate).
    pub fn with_dialer(kind: EngineKind, probe: Box<dyn HostProbe + Send>, factory: DialerFactory, now: Now) -> Self {
        EngineConnector { kind, probe, factory, now, endpoint: String::new(), api: None, table: None }
    }

    fn api(&self) -> Result<&EngineApi, String> {
        self.api.as_ref().ok_or_else(|| "not connected".to_string())
    }

    fn run_action(&mut self, id: &str, request: &ActionRequest) -> Result<(), ActionError> {
        let api = self.api().map_err(ActionError::engine)?;
        let secs = ContainerAction::STOP_TIMEOUT_SECS;
        match request {
            ActionRequest::Commit { repo, tag } => api.commit(id, repo, tag).map_err(ActionError::engine),
            ActionRequest::Action(a) => match a {
                ContainerAction::Start => {
                    match api.inspect(id) {
                        Ok(Some(_)) => {}
                        Ok(None) => return Err(ActionError::Inspect(format!("No such container: {id}"))),
                        Err(e) => return Err(ActionError::Inspect(e)),
                    }
                    api.start(id).map_err(ActionError::engine)
                }
                ContainerAction::Stop => api.stop(id, secs).map_err(ActionError::engine),
                ContainerAction::Restart => api.restart(id, secs).map_err(ActionError::engine),
                ContainerAction::Pause => api.pause(id).map_err(ActionError::engine),
                ContainerAction::Unpause => api.unpause(id).map_err(ActionError::engine),
                ContainerAction::Remove => api.remove(id).map_err(ActionError::engine),
                ContainerAction::StopAndRemove => {
                    let running = api.inspect(id).ok().flatten().is_some_and(|v| {
                        v.pointer("/State/Running").and_then(serde_json::Value::as_bool) == Some(true)
                    });
                    if running {
                        api.stop(id, secs).map_err(|cause| ActionError::Engine { cause, stop: true })?;
                    }
                    api.remove(id).map_err(ActionError::engine)
                }
            },
        }
    }
}

impl Connector for EngineConnector {
    fn name(&self) -> &'static str {
        match self.kind {
            EngineKind::Docker => "docker",
            EngineKind::Podman => "podman",
        }
    }

    fn resolve(&mut self) -> Result<String, ConnectFailure> {
        let ep = resolve_endpoint(self.kind, self.probe.as_ref())?;
        self.endpoint = ep.clone();
        Ok(ep)
    }

    fn ping(&mut self, endpoint: &str) -> Result<(), ConnectFailure> {
        self.api = None;
        self.table = None;
        let dialer = (self.factory)(endpoint, self.probe.as_ref()).map_err(|e| failure(endpoint, e))?;
        let api = EngineApi::new(dialer);
        api.ping().map_err(|e| failure(endpoint, e))?;
        self.table = Some(Table::new(api.clone(), self.now.clone()));
        self.api = Some(api);
        Ok(())
    }

    fn containers(&mut self) -> Result<Vec<Container>, String> {
        self.table.as_mut().ok_or_else(|| "not connected".to_string())?.snapshot()
    }

    fn action(&mut self, id: &str, request: &ActionRequest) -> Result<(), ActionError> {
        let result = self.run_action(id, request);
        if result.is_ok()
            && let Some(t) = self.table.as_mut()
        {
            // REQ-70: lo stato nuovo si legge subito, senza aspettare l'evento
            t.touch(id);
        }
        result
    }

    fn logs(&mut self, id: &str) -> Box<dyn LogSource> {
        match &self.api {
            Some(api) => Box::new(EngineLogs::new(api.clone(), id)),
            None => Box::new(Disconnected),
        }
    }

    fn details(&mut self, id: &str) -> Result<Option<ContainerDetails>, String> {
        match self.api()?.inspect(id)? {
            Some(v) => Ok(Some(parse::details(&v))),
            None => Err(format!("No such container: {id}")),
        }
    }

    /// Su Windows il comando `docker` o `podman` (REQ-154); su Linux e macOS l'API exec sulla connessione del
    /// programma (REQ-153).
    fn shell(&mut self, id: &str) -> Box<dyn ShellExec> {
        if cfg!(windows) {
            return Box::new(CliShell { id: id.to_string(), endpoint: self.endpoint.clone() });
        }
        match &self.api {
            Some(api) => Box::new(ApiShell { api: api.clone(), id: id.to_string() }),
            None => Box::new(RefusedShell("not connected".to_string())),
        }
    }
}

/// I log quando il connettore non è collegato.
struct Disconnected;

impl LogSource for Disconnected {
    fn follow(
        &mut self,
        _tail: usize,
        _stop: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Box<dyn LogStream>, String> {
        Err("not connected".to_string())
    }
    fn older(&mut self, _before: Option<LogCursor>, _skip: Option<usize>) -> Result<LogPage, String> {
        Err("not connected".to_string())
    }
    fn newer(&mut self, _after: Option<LogCursor>) -> Result<LogPage, String> {
        Err("not connected".to_string())
    }
    fn find_older(&mut self, _before: LogCursor, _m: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        Err("not connected".to_string())
    }
    fn find_newer(&mut self, _after: LogCursor, _m: &Matcher) -> Result<Option<Vec<LogLine>>, String> {
        Err("not connected".to_string())
    }
}
