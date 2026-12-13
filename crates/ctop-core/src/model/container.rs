//! Il container come lo vede l'interfaccia: metadati e ultime metriche.

use super::Metrics;

/// Stato del container come lo restituisce il motore (REQ-24, REQ-214: non si traduce).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Running,
    Exited,
    Paused,
    Created,
    Restarting,
    Dead,
    /// Un altro stato, con il nome dato dal motore (vuoto se non noto).
    Other(String),
}

impl State {
    /// Lo stato dal nome restituito dal motore.
    pub fn parse(s: &str) -> State {
        match s {
            "running" => State::Running,
            "exited" => State::Exited,
            "paused" => State::Paused,
            "created" => State::Created,
            "restarting" => State::Restarting,
            "dead" => State::Dead,
            other => State::Other(other.to_string()),
        }
    }

    /// Il nome dello stato, come lo scrive il motore.
    pub fn as_str(&self) -> &str {
        match self {
            State::Running => "running",
            State::Exited => "exited",
            State::Paused => "paused",
            State::Created => "created",
            State::Restarting => "restarting",
            State::Dead => "dead",
            State::Other(s) => s,
        }
    }

    /// Vero per un container in esecuzione.
    pub fn is_running(&self) -> bool {
        *self == State::Running
    }
}

/// Esito del controllo di salute (REQ-24, REQ-36).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Health {
    Starting,
    Healthy,
    Unhealthy,
}

impl Health {
    /// L'esito dal nome restituito dal motore; `None` per un nome vuoto o sconosciuto.
    pub fn parse(s: &str) -> Option<Health> {
        match s {
            "starting" => Some(Health::Starting),
            "healthy" => Some(Health::Healthy),
            "unhealthy" => Some(Health::Unhealthy),
            _ => None,
        }
    }

    /// Il nome dell'esito, come lo scrive il motore.
    pub fn as_str(self) -> &'static str {
        match self {
            Health::Starting => "starting",
            Health::Healthy => "healthy",
            Health::Unhealthy => "unhealthy",
        }
    }
}

/// Una porta del container (REQ-26, REQ-74).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Port {
    /// Porta nel container.
    pub port: u16,
    /// Protocollo (`tcp`, `udp`).
    pub proto: String,
    /// Porta pubblicata sull'host, se c'è.
    pub host_port: Option<u16>,
    /// Indirizzo dell'host della porta pubblicata (può essere vuoto).
    pub host_ip: String,
}

/// Indirizzo del container su una rete (REQ-26); `ip` vuoto per la rete host.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NetAddr {
    pub network: String,
    pub ip: String,
}

/// Un container con le sue ultime metriche.
#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    /// ID completo.
    pub id: String,
    /// Nome senza la `/` iniziale (REQ-25).
    pub name: String,
    /// Immagine come indicata alla creazione.
    pub image: String,
    pub state: State,
    pub health: Option<Health>,
    /// Data di creazione nella forma `Thu Nov 26 07:44:03` (REQ-27), vuota se non nota.
    pub created: String,
    /// Secondi di uptime (in esecuzione: dall'avvio; fermo: quanto è rimasto acceso), se noti (REQ-35).
    pub uptime_secs: Option<u64>,
    /// Numero di riavvii, se noto (REQ-36).
    pub restarts: Option<u32>,
    pub ports: Vec<Port>,
    pub ips: Vec<NetAddr>,
    /// Variabili d'ambiente `(nome, valore)`, non oscurate: l'oscuramento si applica al disegno (REQ-193).
    pub env: Vec<(String, String)>,
    /// Etichette `(nome, valore)`, non oscurate.
    pub labels: Vec<(String, String)>,
    pub metrics: Metrics,
}

impl Container {
    /// Un container con i soli dati essenziali, gli altri vuoti.
    pub fn new(id: &str, name: &str, state: State) -> Self {
        Container {
            id: id.to_string(),
            name: name.trim_start_matches('/').to_string(),
            image: String::new(),
            state,
            health: None,
            created: String::new(),
            uptime_secs: None,
            restarts: None,
            ports: Vec::new(),
            ips: Vec::new(),
            env: Vec::new(),
            labels: Vec::new(),
            metrics: Metrics::default(),
        }
    }

    /// I primi 12 caratteri dell'ID (REQ-25).
    pub fn short_id(&self) -> &str {
        let end = self.id.char_indices().nth(12).map_or(self.id.len(), |(i, _)| i);
        &self.id[..end]
    }
}
