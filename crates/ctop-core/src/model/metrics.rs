//! Metriche di un container in un istante (REQ-28 - REQ-34).

/// Ultime metriche lette dal motore.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    /// CPU in percentuale di un singolo processore (250 = due processori e mezzo, REQ-28).
    pub cpu_pct: f64,
    /// CPU in percentuale sul totale dei processori dell'host (REQ-29).
    pub cpu_host_pct: f64,
    /// Memoria usata in byte, già senza la cache inattiva (REQ-30).
    pub mem_used: u64,
    /// Limite di memoria in byte (senza limite: la memoria dell'host).
    pub mem_limit: u64,
    /// Byte ricevuti e inviati dall'avvio, su tutte le reti (REQ-32).
    pub net_rx: u64,
    pub net_tx: u64,
    /// Byte letti e scritti dai dischi dall'avvio (REQ-32).
    pub io_read: u64,
    pub io_write: u64,
    /// Numero di processi (REQ-34).
    pub pids: u32,
    /// Processori dell'host visti dal container, 0 se non noti (`host CPUs`, REQ-139).
    pub cpus: u32,
}

impl Metrics {
    /// Memoria usata in percentuale del limite (0 con limite 0).
    pub fn mem_pct(&self) -> f64 {
        if self.mem_limit == 0 { 0.0 } else { self.mem_used as f64 * 100.0 / self.mem_limit as f64 }
    }
}
