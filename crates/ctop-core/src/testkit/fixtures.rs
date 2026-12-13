//! Container di prova per i test dell'elenco, sul modello di quelli del mockup: stati, salute, porte, reti,
//! metriche e uptime diversi.

use crate::model::{Container, Health, Metrics, NetAddr, Port, State};

pub const KIB: u64 = 1024;
pub const MIB: u64 = 1024 * KIB;
pub const GIB: u64 = 1024 * MIB;

/// Costruisce un container di prova un campo alla volta.
pub struct ContainerBuilder(Container);

impl ContainerBuilder {
    /// Un container con nome, stato e un ID ricavato dal nome (64 cifre esadecimali).
    pub fn new(name: &str, state: State) -> Self {
        let mut hex = String::new();
        for (i, b) in name.bytes().cycle().take(32).enumerate() {
            hex.push_str(&format!("{:02x}", b.wrapping_add(i as u8)));
        }
        let mut c = Container::new(&hex, name, state);
        c.metrics = Metrics { mem_limit: 16 * GIB, cpus: 8, ..Metrics::default() };
        c.restarts = Some(0);
        ContainerBuilder(c)
    }

    pub fn id(mut self, id: &str) -> Self {
        self.0.id = id.to_string();
        self
    }

    pub fn image(mut self, image: &str) -> Self {
        self.0.image = image.to_string();
        self
    }

    pub fn health(mut self, h: Health) -> Self {
        self.0.health = Some(h);
        self
    }

    /// CPU in percentuale di un processore; quella sull'host è divisa per 8 processori.
    pub fn cpu(mut self, pct: f64) -> Self {
        self.0.metrics.cpu_pct = pct;
        self.0.metrics.cpu_host_pct = pct / 8.0;
        self
    }

    pub fn mem(mut self, used: u64, limit: u64) -> Self {
        self.0.metrics.mem_used = used;
        self.0.metrics.mem_limit = limit;
        self
    }

    pub fn net(mut self, rx: u64, tx: u64) -> Self {
        self.0.metrics.net_rx = rx;
        self.0.metrics.net_tx = tx;
        self
    }

    pub fn io(mut self, read: u64, write: u64) -> Self {
        self.0.metrics.io_read = read;
        self.0.metrics.io_write = write;
        self
    }

    pub fn pids(mut self, n: u32) -> Self {
        self.0.metrics.pids = n;
        self
    }

    pub fn uptime(mut self, secs: Option<u64>) -> Self {
        self.0.uptime_secs = secs;
        self
    }

    pub fn restarts(mut self, n: Option<u32>) -> Self {
        self.0.restarts = n;
        self
    }

    pub fn created(mut self, created: &str) -> Self {
        self.0.created = created.to_string();
        self
    }

    /// Una porta esposta e non pubblicata.
    pub fn exposed(mut self, port: u16, proto: &str) -> Self {
        self.0.ports.push(Port { port, proto: proto.to_string(), host_port: None, host_ip: String::new() });
        self
    }

    /// Una porta pubblicata sull'host.
    pub fn published(mut self, host_ip: &str, host_port: u16, port: u16, proto: &str) -> Self {
        self.0.ports.push(Port { port, proto: proto.to_string(), host_port: Some(host_port), host_ip: host_ip.into() });
        self
    }

    pub fn net_addr(mut self, network: &str, ip: &str) -> Self {
        self.0.ips.push(NetAddr { network: network.to_string(), ip: ip.to_string() });
        self
    }

    pub fn build(self) -> Container {
        self.0
    }
}

const DAY: u64 = 86_400;
const WEEK: u64 = 7 * DAY;

/// Dodici container con tutti gli stati e le salute, nell'ordine del motore (non ordinati).
pub fn sample_containers() -> Vec<Container> {
    use ContainerBuilder as B;
    vec![
        B::new("grafana", State::Running)
            .image("grafana/grafana:11.2.0")
            .cpu(2.0)
            .mem(90 * MIB, 16 * GIB)
            .net(300 * MIB, 2 * GIB)
            .io(40 * MIB, 3 * MIB)
            .pids(14)
            .uptime(Some(3 * WEEK + 100))
            .created("Thu Nov 26 07:44:03")
            .published("0.0.0.0", 3000, 3000, "tcp")
            .net_addr("monitoring", "172.23.0.4")
            .build(),
        B::new("Plex", State::Running)
            .health(Health::Healthy)
            .cpu(6.0)
            .mem(300 * MIB, GIB)
            .net(40 * GIB, 210 * GIB)
            .io(55 * GIB, 4 * GIB)
            .pids(22)
            .uptime(Some(25 * WEEK + 3000))
            .build(),
        B::new("immich-machine-learning-worker-01", State::Running)
            .cpu(760.0)
            .mem(3 * GIB, 4 * GIB)
            .pids(80)
            .uptime(Some(2 * DAY))
            .build(),
        B::new("jellyfin", State::Running)
            .health(Health::Unhealthy)
            .cpu(600.0)
            .mem(2 * GIB, 3 * GIB)
            .pids(40)
            .restarts(Some(2))
            .uptime(Some(5 * DAY))
            .build(),
        B::new("mosquitto", State::Running).cpu(0.0).mem(4 * MIB, 16 * GIB).pids(3).uptime(Some(3 * WEEK)).build(),
        B::new("redis-cache", State::Running)
            .health(Health::Starting)
            .cpu(1.0)
            .mem(20 * MIB, 512 * MIB)
            .pids(5)
            .uptime(Some(35))
            .build(),
        B::new("traefik", State::Running)
            .cpu(3.0)
            .pids(9)
            .uptime(Some(4 * 3600))
            .exposed(80, "tcp")
            .published("0.0.0.0", 443, 443, "tcp")
            .net_addr("proxy", "172.20.0.2")
            .net_addr("bridge", "172.17.0.3")
            .build(),
        B::new("homeassistant", State::Running).cpu(4.0).pids(30).uptime(Some(3 * WEEK)).net_addr("host", "").build(),
        B::new("uptime-kuma", State::Paused).cpu(1.0).pids(4).uptime(Some(2 * WEEK)).build(),
        B::new("nextcloud-cron", State::Exited).restarts(Some(14)).uptime(Some(6 * DAY)).pids(7).cpu(5.0).build(),
        B::new("backup-restic", State::Created).restarts(None).uptime(None).build(),
        B::new("frigate", State::Restarting).restarts(Some(37)).uptime(Some(12)).build(),
    ]
}
