//! L'orologio di sistema: tempo monotono dall'avvio e ora locale con l'abbreviazione del fuso (REQ-8, REQ-18).

use std::time::{Duration, Instant};

use ctop_core::clock::{Clock, WallTime};

/// Orologio vero.
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        SystemClock { start: Instant::now() }
    }
}

impl Clock for SystemClock {
    fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    fn wall(&self) -> WallTime {
        let now = jiff::ZonedDateTime::now();
        WallTime {
            hour: now.hour() as u8,
            minute: now.minute() as u8,
            second: now.second() as u8,
            millis: now.millisecond() as u16,
            tz: now.strftime("%Z").to_string(),
        }
    }
}
