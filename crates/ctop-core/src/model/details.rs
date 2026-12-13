//! I dettagli di un container che solo la vista singola mostra (REQ-138 - REQ-142): quello che il motore dà
//! leggendo il container (`inspect`). Il connettore li riempie; i campi vuoti non compaiono (REQ-135).

use super::format_stamp;

/// Un istante: nanosecondi dal 1970 in UTC e la forma `2026-11-17 08:49:09` in ora locale (REQ-138). Il
/// connettore la scrive in UTC; l'eseguibile la riscrive in ora locale, come per le righe di log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub nanos: i64,
    pub local: String,
}

impl Moment {
    /// L'istante scritto in UTC.
    pub fn utc(nanos: i64) -> Self {
        let mut m = Moment { nanos, local: String::new() };
        m.localize(0);
        m
    }

    /// Riscrive la forma locale con lo scarto del fuso `offset_secs`.
    pub fn localize(&mut self, offset_secs: i64) {
        let full = format_stamp(self.nanos, offset_secs);
        self.local = full[..19].to_string();
    }
}

/// Il controllo di salute configurato e il suo ultimo esito (REQ-138, sezione `Health`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HealthCheck {
    /// Il comando del controllo, senza `CMD` o `CMD-SHELL`.
    pub test: Vec<String>,
    /// Durate come le scrive il motore (`30s`).
    pub interval: String,
    pub timeout: String,
    pub retries: u32,
    pub failing_streak: u32,
    pub last_check: Option<Moment>,
    pub last_exit_code: Option<i64>,
    pub last_output: String,
}

/// Una rete del container (REQ-141); tutto vuoto per la rete host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkDetail {
    pub name: String,
    pub ip: String,
    /// Lunghezza del prefisso dell'IP (`16` per `/16`), 0 se non nota.
    pub prefix: u8,
    pub gateway: String,
    pub mac: String,
    pub ipv6: String,
    pub ipv6_gateway: String,
    pub aliases: Vec<String>,
    pub dns_names: Vec<String>,
}

/// Il tipo di un mount (REQ-142).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MountKind {
    Bind,
    Volume {
        name: String,
        driver: String,
    },
    /// Un altro tipo, con il nome del motore (`tmpfs`).
    Other(String),
}

/// Un mount del container (REQ-142).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MountDetail {
    /// Percorso nel container: il titolo della sezione.
    pub destination: String,
    pub source: String,
    pub kind: MountKind,
    pub read_only: bool,
    /// Propagazione come la scrive il motore (`rslave`), vuota se non c'è.
    pub propagation: String,
}

/// I dettagli di un container letti dal motore.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerDetails {
    // sezione Container
    pub image_id: String,
    pub platform: String,
    pub created: Option<Moment>,
    pub hostname: String,
    pub domainname: String,
    // sezione State
    pub started: Option<Moment>,
    pub finished: Option<Moment>,
    pub exit_code: Option<i64>,
    pub pid: Option<u32>,
    pub oom_killed: bool,
    pub error: String,
    /// Nome della politica di riavvio, vuoto se manca.
    pub restart_policy: String,
    /// Tentativi al massimo, 0 senza limite.
    pub restart_max: u32,
    // sezione Process
    /// Eseguibile e argomenti del processo principale.
    pub path: String,
    pub args: Vec<String>,
    pub entrypoint: Vec<String>,
    pub cmd: Vec<String>,
    pub working_dir: String,
    pub user: String,
    pub stop_signal: String,
    pub tty: bool,
    pub init: bool,
    // sezione Health
    pub health: Option<HealthCheck>,
    // sezione Security
    pub privileged: bool,
    pub readonly_rootfs: bool,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
    // sezione Logging
    pub log_driver: String,
    pub log_path: String,
    pub log_opts: Vec<(String, String)>,
    // limiti di CPU (REQ-139)
    /// `--cpus` in miliardesimi di CPU, 0 se non impostato.
    pub nano_cpus: i64,
    pub cpu_quota: i64,
    pub cpu_period: i64,
    pub cpuset: String,
    pub cpu_shares: i64,
    pub pids_limit: i64,
    // limiti di memoria (REQ-140)
    pub memory: i64,
    pub memory_reservation: i64,
    /// -1 senza limite, 0 se non impostato.
    pub memory_swap: i64,
    pub swappiness: Option<i64>,
    // rete (REQ-141)
    pub network_mode: String,
    pub networks: Vec<NetworkDetail>,
    pub dns: Vec<String>,
    pub extra_hosts: Vec<String>,
    // mount (REQ-142)
    pub mounts: Vec<MountDetail>,
}

impl ContainerDetails {
    /// Riscrive tutti gli istanti in ora locale; `offset(nanos)` dà lo scarto del fuso in quell'istante.
    pub fn localize(&mut self, offset: impl Fn(i64) -> i64) {
        let last = self.health.as_mut().and_then(|h| h.last_check.as_mut());
        for m in [self.created.as_mut(), self.started.as_mut(), self.finished.as_mut(), last].into_iter().flatten() {
            let off = offset(m.nanos);
            m.localize(off);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::nanos_utc;

    #[test]
    fn req_138_moments_are_shown_without_millis_in_local_time() {
        let mut d = ContainerDetails {
            created: Some(Moment::utc(nanos_utc(2026, 11, 17, 7, 49, 9, 500))),
            ..Default::default()
        };
        assert_eq!(d.created.as_ref().unwrap().local, "2026-11-17 07:49:09");
        d.localize(|_| 3600);
        assert_eq!(d.created.unwrap().local, "2026-11-17 08:49:09");
    }
}
