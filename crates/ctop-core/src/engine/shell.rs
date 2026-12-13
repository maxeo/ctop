//! La shell nel container (capitolo 7) dal lato del motore: il comando da eseguire, il terminale che
//! l'eseguibile presta alla shell e quello che il connettore restituisce.
//!
//! Il nucleo sceglie il comando ([`ShellCommand`], REQ-150, REQ-151) e chiede `Effect::Shell`; l'eseguibile
//! prende dal connettore una [`ShellExec`] (fuori dal lucchetto del connettore, come i log), la esegue sul
//! terminale vero ([`ShellTty`]) e riporta al nucleo il codice di uscita e la durata (`Input::ShellDone`).

use std::io;
use std::time::Duration;

/// Il comando che apre la shell nel container.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShellCommand {
    /// Eseguibile e argomenti, da eseguire nel container con un TTY.
    pub argv: Vec<String>,
    /// Il nome della shell nei messaggi di REQ-155: `sh` con la shell predefinita, altrimenti quella configurata.
    pub name: String,
}

/// Perché la shell non si è aperta.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ShellError {
    /// Il motore ha rifiutato (per esempio container non in esecuzione): la causa, non tradotta (REQ-155).
    Refused(String),
    /// Su Windows non c'è né il comando `docker` né `podman` nel PATH (REQ-154).
    NoCli,
}

/// Come è finita una shell aperta.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShellExit {
    /// Codice di uscita della shell.
    pub code: i32,
    /// Quanto è durata la sessione (REQ-155: entro 1 secondo 126 e 127 sono errori).
    pub elapsed: Duration,
}

/// Il terminale vero, prestato alla shell dall'eseguibile (REQ-153). Il connettore chiama [`ShellTty::begin`]
/// quando il motore ha accettato la sessione: da lì lo schermo è della shell; se il motore rifiuta, lo schermo
/// del programma non cambia.
pub trait ShellTty {
    /// Lascia lo schermo alla shell: il programma esce dal suo schermo, il terminale resta in modalità grezza.
    fn begin(&mut self) -> io::Result<()>;
    /// Colonne e righe del terminale.
    fn size(&self) -> (u16, u16);
    /// Il valore di `TERM` da passare alla shell, se c'è.
    fn term(&self) -> Option<String>;
    /// Byte scritti sulla tastiera, aspettando al più `wait`; 0 se non ne arrivano.
    fn read_input(&mut self, buf: &mut [u8], wait: Duration) -> io::Result<usize>;
    /// Scrive sul terminale quello che la shell manda.
    fn write_output(&mut self, data: &[u8]) -> io::Result<()>;
    /// La nuova dimensione, se il terminale è stato ridimensionato dall'ultima chiamata.
    fn take_resize(&mut self) -> Option<(u16, u16)>;
}

/// Una shell da aprire in un container, presa dal connettore.
pub trait ShellExec: Send {
    /// Apre la shell, la tiene aperta finché termina e restituisce il suo codice di uscita.
    fn run(&mut self, command: &ShellCommand, tty: &mut dyn ShellTty) -> Result<i32, ShellError>;
}

/// Shell che il motore rifiuta sempre con la causa data (connettori che non sanno aprire una shell).
pub struct RefusedShell(pub String);

impl ShellExec for RefusedShell {
    fn run(&mut self, _command: &ShellCommand, _tty: &mut dyn ShellTty) -> Result<i32, ShellError> {
        Err(ShellError::Refused(self.0.clone()))
    }
}
