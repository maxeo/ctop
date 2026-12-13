//! Il terminale vero prestato alla shell (REQ-149, REQ-153): il connettore chiama `begin` quando il motore ha
//! accettato la sessione, poi legge la tastiera, scrive sullo schermo e segue i ridimensionamenti.

use std::io::{self, Write};
use std::time::Duration;

use ctop_core::engine::ShellTty;

use super::terminal;

/// Il terminale del programma visto dalla shell.
pub struct RealTty {
    /// Vero dopo `begin`: lo schermo è della shell e va ripreso alla fine.
    pub begun: bool,
    term: Option<String>,
    last_size: (u16, u16),
}

impl RealTty {
    /// Il terminale con il `TERM` dell'ambiente del programma.
    pub fn new(term: Option<String>) -> Self {
        RealTty { begun: false, term, last_size: current_size() }
    }
}

fn current_size() -> (u16, u16) {
    crossterm::terminal::size().unwrap_or((80, 24))
}

impl ShellTty for RealTty {
    fn begin(&mut self) -> io::Result<()> {
        self.begun = true;
        terminal::suspend()
    }

    fn size(&self) -> (u16, u16) {
        current_size()
    }

    fn term(&self) -> Option<String> {
        self.term.clone()
    }

    #[cfg(unix)]
    fn read_input(&mut self, buf: &mut [u8], wait: Duration) -> io::Result<usize> {
        let mut fds = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        let ms = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);
        // SAFETY: un solo descrittore valido, la struttura vive per tutta la chiamata.
        let ready = unsafe { libc::poll(&mut fds, 1, ms) };
        if ready < 0 {
            return Err(io::Error::last_os_error());
        }
        if ready == 0 {
            return Ok(0);
        }
        // SAFETY: il buffer è valido e lungo `buf.len()` byte.
        let n = unsafe { libc::read(libc::STDIN_FILENO, buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n as usize) }
    }

    /// Su Windows la shell usa direttamente la console (comando `docker exec -it`, REQ-154).
    #[cfg(not(unix))]
    fn read_input(&mut self, _buf: &mut [u8], wait: Duration) -> io::Result<usize> {
        std::thread::sleep(wait);
        Ok(0)
    }

    fn write_output(&mut self, data: &[u8]) -> io::Result<()> {
        let mut out = io::stdout();
        out.write_all(data)?;
        out.flush()
    }

    fn take_resize(&mut self) -> Option<(u16, u16)> {
        let now = current_size();
        (now != self.last_size).then(|| {
            self.last_size = now;
            now
        })
    }
}
