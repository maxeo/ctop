//! Segnali che chiudono il programma (REQ-15): su Linux e macOS `TERM`, `HUP` e `INT` arrivano al ciclo
//! principale come richiesta di uscita, così il terminale torna com'era. Su Windows `Ctrl+C` arriva come tasto
//! (modalità grezza) e la chiusura della finestra chiude anche il terminale.

use std::sync::mpsc::Sender;

use super::Msg;

#[cfg(unix)]
pub fn spawn(tx: Sender<Msg>) {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    use signal_hook::iterator::Signals;
    if let Ok(mut signals) = Signals::new([SIGTERM, SIGHUP, SIGINT]) {
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                let _ = tx.send(Msg::Quit);
            }
        });
    }
}

#[cfg(not(unix))]
pub fn spawn(_tx: Sender<Msg>) {}
