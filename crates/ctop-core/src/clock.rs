//! Il tempo dietro un trait: il programma usa l'orologio di sistema, i test un orologio simulato.

use std::sync::Mutex;
use std::time::Duration;

/// Ora locale già scomposta, per le righe `[HH:MM:SS <fuso>]` (REQ-8) e l'intestazione (REQ-18).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WallTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub millis: u16,
    /// Abbreviazione del fuso orario (`CET`), o lo scarto (`+01`) se il sistema non ha un nome.
    pub tz: String,
}

impl WallTime {
    /// `HH:MM:SS`.
    pub fn hms(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }

    /// `HH:MM:SS.mmm`, per il registro di debug (REQ-198).
    pub fn hms_millis(&self) -> String {
        format!("{}.{:03}", self.hms(), self.millis)
    }

    /// `HH:MM:SS <fuso>`.
    pub fn hms_tz(&self) -> String {
        format!("{} {}", self.hms(), self.tz)
    }

    /// L'ora `secs` secondi dopo questa (per l'orologio simulato).
    pub fn plus_secs(&self, secs: u64) -> WallTime {
        let total =
            (u64::from(self.hour) * 3600 + u64::from(self.minute) * 60 + u64::from(self.second) + secs) % 86_400;
        WallTime {
            hour: (total / 3600) as u8,
            minute: (total / 60 % 60) as u8,
            second: (total % 60) as u8,
            millis: self.millis,
            tz: self.tz.clone(),
        }
    }
}

/// L'orologio: tempo monotono dall'avvio e ora locale.
pub trait Clock: Send + Sync {
    /// Tempo trascorso dall'avvio del programma.
    fn elapsed(&self) -> Duration;
    /// Ora locale attuale.
    fn wall(&self) -> WallTime;
}

/// Orologio simulato per i test: il tempo avanza solo con [`FakeClock::advance`].
pub struct FakeClock {
    start: WallTime,
    elapsed: Mutex<Duration>,
}

impl FakeClock {
    /// Un orologio fermo alle `HH:MM:SS` date, nel fuso `tz`.
    pub fn new(hour: u8, minute: u8, second: u8, tz: &str) -> Self {
        FakeClock {
            start: WallTime { hour, minute, second, millis: 0, tz: tz.to_string() },
            elapsed: Mutex::new(Duration::ZERO),
        }
    }

    /// Fa avanzare il tempo.
    pub fn advance(&self, by: Duration) {
        *self.elapsed.lock().unwrap_or_else(|e| e.into_inner()) += by;
    }
}

impl Clock for FakeClock {
    fn elapsed(&self) -> Duration {
        *self.elapsed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wall(&self) -> WallTime {
        let e = self.elapsed();
        let mut w = self.start.plus_secs(e.as_secs());
        w.millis = e.subsec_millis() as u16;
        w
    }
}
