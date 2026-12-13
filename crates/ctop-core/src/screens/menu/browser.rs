//! Apri nel browser (REQ-74 - REQ-79): l'indirizzo della porta TCP pubblicata più bassa e la scelta tra aprire
//! il browser e scrivere l'indirizzo nella riga di stato.

use crate::app::{App, Effect};
use crate::env::EnvVars;
use crate::model::Container;
use crate::t;

/// Dove gira il programma, per decidere se il browser si può aprire (REQ-76, REQ-77).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserEnv {
    /// Sessione SSH (`SSH_CONNECTION` o `SSH_TTY` impostata).
    pub ssh: bool,
    /// L'indirizzo del server SSH (terzo campo di `SSH_CONNECTION`), se c'è.
    pub ssh_server: Option<String>,
    /// Linux senza sessione grafica (né `DISPLAY` né `WAYLAND_DISPLAY`).
    pub no_gui: bool,
}

impl BrowserEnv {
    /// Dall'ambiente; `linux` dice se il programma gira su Linux.
    pub fn from_env(env: &EnvVars, linux: bool) -> Self {
        let conn = env.non_empty("SSH_CONNECTION");
        let ssh = conn.is_some() || env.non_empty("SSH_TTY").is_some();
        let ssh_server = conn.and_then(|c| c.split_whitespace().nth(2)).map(str::to_string);
        let no_gui = linux && env.non_empty("DISPLAY").is_none() && env.non_empty("WAYLAND_DISPLAY").is_none();
        BrowserEnv { ssh, ssh_server, no_gui }
    }
}

/// La porta da aprire: la TCP pubblicata sull'host più bassa, con l'indirizzo IPv4 a parità di porta; le UDP non
/// contano (REQ-74). Restituisce indirizzo dell'host (`localhost` se vuoto, `0.0.0.0` o `::`) e porta.
pub fn web_port(c: &Container) -> Option<(String, u16)> {
    let mut best: Option<(String, u16, bool)> = None;
    for p in &c.ports {
        let Some(port) = p.host_port else { continue };
        if p.proto.eq_ignore_ascii_case("udp") {
            continue;
        }
        let v6 = p.host_ip.contains(':');
        if let Some((_, bp, best_v6)) = &best
            && (port > *bp || (port == *bp && (v6 || !best_v6)))
        {
            continue;
        }
        let host = match p.host_ip.as_str() {
            "" | "0.0.0.0" | "::" => "localhost".to_string(),
            h => h.to_string(),
        };
        best = Some((host, port, v6));
    }
    best.map(|(h, p, _)| (h, p))
}

/// L'indirizzo da aprire per il container, con `localhost` sostituito dal server SSH se c'è (REQ-74, REQ-76).
pub fn web_url(c: &Container, env: &BrowserEnv) -> Option<String> {
    let (mut host, port) = web_port(c)?;
    if host == "localhost"
        && let Some(server) = env.ssh_server.as_ref().filter(|_| env.ssh)
    {
        host = server.clone();
    }
    let host = if host.contains(':') { format!("[{host}]") } else { host };
    Some(format!("http://{host}:{port}/"))
}

/// Apri nel browser il container `id` (tasto `w` dell'elenco e voce `[w]` del menu).
pub fn open_in_browser(app: &mut App, id: &str) -> Vec<Effect> {
    let Some(c) = app.containers.iter().find(|c| c.id == id) else { return Vec::new() };
    let name = c.name.clone();
    let Some(url) = web_url(c, &app.browser) else {
        // REQ-79
        app.set_status(t!(app.lang, NoTcpPort, name = name), false);
        return Vec::new();
    };
    if app.browser.ssh || app.browser.no_gui {
        // REQ-76, REQ-77
        app.set_status(t!(app.lang, OpenInYourBrowser, url = url), false);
        return Vec::new();
    }
    // REQ-75: il browser si apre in background; se non parte arriva `Input::BrowserFailed` (REQ-78).
    vec![Effect::OpenBrowser { url }]
}
