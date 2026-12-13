//! Gli storici dei grafici della vista singola (REQ-124 - REQ-128): un valore per ogni lettura del container
//! dalla (ri)apertura della vista, al più 1024.

use std::collections::VecDeque;

use crate::model::Metrics;

/// Valori tenuti da ogni storico (REQ-128).
pub const HISTORY_LEN: usize = 1024;

/// Uno storico di valori, il più recente in fondo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Series(VecDeque<u64>);

impl Series {
    fn push(&mut self, v: u64) {
        if self.0.len() == HISTORY_LEN {
            self.0.pop_front();
        }
        self.0.push_back(v);
    }

    /// Numero di valori.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Vero senza valori.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// L'ultimo valore, 0 senza valori.
    pub fn last(&self) -> u64 {
        self.0.back().copied().unwrap_or(0)
    }

    /// Gli ultimi `n` valori (o meno, se non ce ne sono abbastanza), dal più vecchio.
    pub fn tail(&self, n: usize) -> Vec<u64> {
        let skip = self.0.len().saturating_sub(n);
        self.0.iter().skip(skip).copied().collect()
    }

    /// Media arrotondata e massimo degli ultimi `n` valori (0 e 0 senza valori), come il mockup.
    pub fn stats(&self, n: usize) -> (u64, u64) {
        let vals = self.tail(n);
        if vals.is_empty() {
            return (0, 0);
        }
        let len = vals.len() as u64;
        let sum: u64 = vals.iter().sum();
        ((sum + len / 2) / len, vals.iter().copied().max().unwrap_or(0))
    }
}

/// Gli storici di un container: CPU sull'host in percentuale intera (REQ-124), memoria usata, velocità di
/// rete e disco in byte al secondo (REQ-126).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub cpu: Series,
    pub mem: Series,
    pub rx: Series,
    pub tx: Series,
    pub read: Series,
    pub write: Series,
    /// Ultimi totali letti: ricevuti, inviati, letti, scritti (REQ-141, REQ-142 `total`).
    pub totals: Option<[u64; 4]>,
}

impl History {
    /// Aggiunge una lettura. La velocità è la differenza tra due totali consecutivi: la prima lettura non dà
    /// velocità e un totale che diminuisce (contatore azzerato) si salta (REQ-126).
    pub fn push(&mut self, m: &Metrics) {
        self.cpu.push(m.cpu_host_pct.max(0.0).round() as u64);
        self.mem.push(m.mem_used);
        let now = [m.net_rx, m.net_tx, m.io_read, m.io_write];
        if let Some(prev) = self.totals {
            let series = [&mut self.rx, &mut self.tx, &mut self.read, &mut self.write];
            for ((s, n), p) in series.into_iter().zip(now).zip(prev) {
                if n >= p {
                    s.push(n - p);
                }
            }
        }
        self.totals = Some(now);
    }

    /// Vero dopo almeno una lettura.
    pub fn has_data(&self) -> bool {
        !self.cpu.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(rx: u64) -> Metrics {
        Metrics { net_rx: rx, cpu_host_pct: 2.6, ..Metrics::default() }
    }

    #[test]
    fn req_126_rate_is_the_difference_of_totals_and_a_reset_counter_is_skipped() {
        let mut h = History::default();
        h.push(&m(100));
        assert!(h.rx.is_empty(), "la prima lettura non dà velocità");
        h.push(&m(400));
        h.push(&m(50)); // contatore azzerato
        h.push(&m(150));
        assert_eq!(h.rx.tail(10), vec![300, 100]);
        assert_eq!(h.cpu.last(), 3);
    }

    #[test]
    fn req_128_histories_keep_1024_values() {
        let mut h = History::default();
        for i in 0..1500 {
            h.push(&m(i));
        }
        assert_eq!(h.cpu.len(), HISTORY_LEN);
        assert_eq!(h.rx.len(), HISTORY_LEN);
    }
}
