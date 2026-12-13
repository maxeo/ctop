//! Apre un indirizzo nel browser predefinito del sistema, in background: entrata e uscite del processo vanno a
//! vuoto, così quello che il browser scrive non arriva mai allo schermo del programma (REQ-75).

use std::io;
use std::process::{Command, Stdio};

/// Il comando che apre l'indirizzo con il programma predefinito del sistema.
fn command(url: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    }
}

/// Avvia il browser; un errore vuol dire che non si è potuto avviare (REQ-78).
pub fn open(url: &str) -> io::Result<()> {
    let mut child = command(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // si aspetta in un thread, per non lasciare processi zombie su Linux e macOS
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
