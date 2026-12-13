//! Connettore finto `mock` (REQ-16, REQ-205): 20 container inventati con nomi casuali, 4 con controllo di
//! salute che passa da `starting` a `healthy` a `unhealthy` ogni 12 secondi, uno a caso che cambia stato ogni
//! 15 secondi, metriche che cambiano ogni secondo, una riga di log fissa ogni 250 ms, azioni che rispondono
//! `action not implemented`. Non fornisce i dettagli della vista singola (REQ-146) e rifiuta la shell
//! (`cannot open a shell: exec not implemented`, REQ-155); le variabili d'ambiente sono `PATH` e `HOSTNAME`.
//!
//! La simulazione dipende solo dal tempo dell'orologio e dal seme: con un orologio simulato e un seme fisso i
//! test ottengono sempre gli stessi dati.

use std::sync::Arc;
use std::time::Duration;

use ctop_core::clock::Clock;
use ctop_core::engine::{ActionError, ActionRequest, ConnectFailure, Connector, LogSource, RefusedShell, ShellExec};
use ctop_core::model::{Container, ContainerDetails, Health, Metrics, State, nanos_utc};

use crate::mock_logs::MockLogs;

/// Numero di container finti.
pub const MOCK_CONTAINERS: usize = 20;
/// Quanti hanno il controllo di salute.
pub const MOCK_WITH_HEALTH: usize = 4;
/// Ogni quanto cambia la salute.
pub const HEALTH_PERIOD: u64 = 12;
/// Ogni quanto un container cambia stato.
pub const STATE_PERIOD: u64 = 15;
/// Ogni quanto arriva una riga di log.
pub const LOG_PERIOD: Duration = Duration::from_millis(250);
/// La riga di log, sempre la stessa (come in ctop).
pub const MOCK_LOG_LINE: &str = "Cura ob pro qui tibi inveni dum qua fit donec amare illic mea, regem falli contexo pro peregrinorum heremo absconditi araneae meminerim deliciosas actionibus facere modico dura sonuerunt psalmi contra rerum, tempus mala anima volebant dura quae o modis.";
/// La risposta delle azioni del menu (REQ-16); l'interfaccia la mostra tradotta (testo `ActionNotImplemented`).
pub const ACTION_NOT_IMPLEMENTED: &str = "action not implemented";
/// La causa con cui il connettore finto rifiuta la shell: l'interfaccia mostra `cannot open a shell: <causa>`
/// (REQ-155), come per un motore che rifiuta.
pub const SHELL_NOT_IMPLEMENTED: &str = "exec not implemented";
/// La variabile d'ambiente `PATH` dei container finti (REQ-129).
pub const MOCK_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
/// Orario della prima riga di log nei test: 2026-12-12 21:14:05 CET, l'ora del mockup.
pub fn test_log_epoch() -> i64 {
    nanos_utc(2026, 12, 12, 20, 14, 5, 0)
}

/// Processori dell'host finto (la CPU sull'host è quella di un processore divisa per 8).
pub const MOCK_HOST_CPUS: u32 = 8;

const HEALTH_CYCLE: [Health; 3] = [Health::Starting, Health::Healthy, Health::Unhealthy];
const MIB: u64 = 1024 * 1024;

const ADJECTIVES: [&str; 32] = [
    "jolly", "brave", "quiet", "eager", "sleepy", "gentle", "lucid", "proud", "witty", "calm", "bold", "fuzzy",
    "nimble", "silent", "happy", "zen", "vivid", "mellow", "frosty", "sharp", "clever", "dreamy", "keen", "loyal",
    "merry", "noble", "plucky", "quirky", "sunny", "tender", "upbeat", "wise",
];
const NAMES: [&str; 32] = [
    "hopper", "lamarr", "kepler", "noether", "babbage", "ritchie", "hypatia", "galileo", "tesla", "meitner", "pascal",
    "euler", "darwin", "bohr", "fermi", "curie", "turing", "gauss", "wozniak", "lovelace", "hamilton", "knuth",
    "liskov", "dijkstra", "shannon", "franklin", "goodall", "nash", "volta", "ampere", "faraday", "raman",
];

/// Generatore pseudo-casuale piccolo e riproducibile (splitmix64).
#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

/// Uno stato a caso, con le proporzioni di ctop: 30% exited, 10% paused, 60% running.
fn random_state(rng: &mut Rng) -> State {
    match rng.below(10) {
        0..=2 => State::Exited,
        3 => State::Paused,
        _ => State::Running,
    }
}

/// Il connettore finto.
pub struct MockConnector {
    clock: Arc<dyn Clock>,
    rng: Rng,
    containers: Vec<Container>,
    /// Secondo fino al quale la simulazione è stata fatta avanzare.
    simulated: u64,
    /// Secondo di avvio della simulazione (quando il connettore è stato creato).
    origin: u64,
    /// Tempo dell'orologio e orario (nanosecondi dal 1970) all'avvio, per i log.
    log_origin: Duration,
    log_epoch: i64,
}

impl MockConnector {
    /// Un connettore finto con il seme dato (il programma usa un seme casuale, i test uno fisso).
    pub fn new(seed: u64, clock: Arc<dyn Clock>) -> Self {
        let mut rng = Rng(seed);
        let mut containers = Vec::with_capacity(MOCK_CONTAINERS);
        let mut used: Vec<String> = Vec::new();
        for i in 0..MOCK_CONTAINERS {
            let name = loop {
                let n = format!(
                    "{}_{}",
                    ADJECTIVES[rng.below(ADJECTIVES.len() as u64) as usize],
                    NAMES[rng.below(NAMES.len() as u64) as usize]
                );
                if !used.contains(&n) {
                    break n;
                }
            };
            used.push(name.clone());
            let id = format!("{:016x}{:016x}{:016x}{:016x}", rng.next(), rng.next(), rng.next(), rng.next());
            let mut c = Container::new(&id, &name, random_state(&mut rng));
            if i < MOCK_WITH_HEALTH {
                c.health = Some(HEALTH_CYCLE[0]);
            }
            c.metrics = Metrics {
                cpu_pct: rng.below(30) as f64,
                cpu_host_pct: 0.0,
                mem_used: (32 + rng.below(256)) * MIB,
                mem_limit: 2048 * MIB,
                net_rx: rng.below(64) * MIB,
                net_tx: rng.below(32) * MIB,
                io_read: rng.below(8098) * 1024,
                io_write: rng.below(8098) * 1024,
                pids: 1 + rng.below(12) as u32,
                cpus: MOCK_HOST_CPUS,
            };
            c.metrics.cpu_host_pct = c.metrics.cpu_pct / f64::from(MOCK_HOST_CPUS);
            c.restarts = Some(0);
            c.env =
                vec![("PATH".to_string(), MOCK_PATH.to_string()), ("HOSTNAME".to_string(), c.short_id().to_string())];
            c.uptime_secs = Some(60 + rng.below(21 * 86_400));
            containers.push(c);
        }
        let log_origin = clock.elapsed();
        let origin = log_origin.as_secs();
        MockConnector { clock, rng, containers, simulated: origin, origin, log_origin, log_epoch: test_log_epoch() }
    }

    /// Lo stesso connettore con l'orario vero della prima riga di log (il programma usa l'ora di avvio).
    pub fn with_log_epoch(mut self, epoch_nanos: i64) -> Self {
        self.log_epoch = epoch_nanos;
        self
    }

    /// Fa avanzare la simulazione fino al secondo attuale dell'orologio.
    fn advance(&mut self) {
        let now = self.clock.elapsed().as_secs();
        while self.simulated < now {
            self.simulated += 1;
            let el = self.simulated - self.origin;
            self.step_metrics();
            if el.is_multiple_of(STATE_PERIOD) {
                let i = self.rng.below(MOCK_CONTAINERS as u64) as usize;
                self.containers[i].state = random_state(&mut self.rng);
            }
            let health = HEALTH_CYCLE[(el / HEALTH_PERIOD % 3) as usize];
            for c in self.containers.iter_mut().take(MOCK_WITH_HEALTH) {
                c.health = Some(health);
            }
        }
    }

    /// Le metriche cambiano ogni secondo per i container in esecuzione.
    fn step_metrics(&mut self) {
        for i in 0..self.containers.len() {
            if !self.containers[i].state.is_running() {
                continue;
            }
            let (d_cpu, d_mem, rx, tx, rd, wr) = (
                self.rng.below(7) as f64 - 3.0,
                self.rng.below(9 * MIB),
                self.rng.below(60 * 1024),
                self.rng.below(60 * 1024),
                self.rng.below(16 * 1024),
                self.rng.below(16 * 1024),
            );
            let m = &mut self.containers[i].metrics;
            m.cpu_pct = (m.cpu_pct + d_cpu).clamp(0.0, 100.0);
            m.cpu_host_pct = m.cpu_pct / f64::from(MOCK_HOST_CPUS);
            m.mem_used = (m.mem_used + d_mem) % m.mem_limit;
            m.net_rx += rx;
            m.net_tx += tx;
            m.io_read += rd;
            m.io_write += wr;
        }
        for c in &mut self.containers {
            if let Some(u) = c.uptime_secs.as_mut().filter(|_| c.state.is_running()) {
                *u += 1;
            }
        }
    }

    /// Quante righe di log ha ricevuto un container dall'avvio del connettore (una ogni 250 ms).
    pub fn log_line_count(&self) -> u64 {
        let elapsed = self.clock.elapsed().saturating_sub(Duration::from_secs(self.origin));
        (elapsed.as_millis() / LOG_PERIOD.as_millis()) as u64
    }
}

impl Connector for MockConnector {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn resolve(&mut self) -> Result<String, ConnectFailure> {
        Ok("mock".to_string())
    }

    fn ping(&mut self, _endpoint: &str) -> Result<(), ConnectFailure> {
        Ok(())
    }

    fn containers(&mut self) -> Result<Vec<Container>, String> {
        self.advance();
        Ok(self.containers.clone())
    }

    fn action(&mut self, _id: &str, _request: &ActionRequest) -> Result<(), ActionError> {
        Err(ActionError::NotImplemented)
    }

    fn logs(&mut self, _id: &str) -> Box<dyn LogSource> {
        Box::new(MockLogs::new(self.clock.clone(), self.log_origin, self.log_epoch))
    }

    /// Il connettore finto non fornisce i dettagli (REQ-146).
    fn details(&mut self, _id: &str) -> Result<Option<ContainerDetails>, String> {
        Ok(None)
    }

    fn shell(&mut self, _id: &str) -> Box<dyn ShellExec> {
        Box::new(RefusedShell(SHELL_NOT_IMPLEMENTED.to_string()))
    }
}
