//! La shell con l'API exec del motore (REQ-153), sulla stessa connessione usata dal programma: funziona con
//! Docker e con Podman, anche rootless, senza i comandi `docker` o `podman`. Porta di `exec_unix.go` di ctop
//! 0.8.19: si crea un exec con TTY, lo si avvia prendendo la connessione (hijack) e si copiano i byte tra il
//! terminale prestato ([`ShellTty`]) e la connessione; la dimensione segue i ridimensionamenti.

use std::io::{Read, Write};
use std::time::Duration;

use ctop_core::engine::{ShellCommand, ShellError, ShellExec, ShellTty};

use super::EngineApi;
use crate::http::is_timeout;

/// Attesa di ogni lettura del ciclo di copia (terminale e connessione).
const POLL: Duration = Duration::from_millis(10);

/// La shell di un container aperta con l'API exec.
pub struct ApiShell {
    pub api: EngineApi,
    pub id: String,
}

impl ShellExec for ApiShell {
    fn run(&mut self, command: &ShellCommand, tty: &mut dyn ShellTty) -> Result<i32, ShellError> {
        let env: Vec<String> = tty.term().map(|t| vec![format!("TERM={t}")]).unwrap_or_default();
        let exec_id = self.api.exec_create(&self.id, &command.argv, &env).map_err(ShellError::Refused)?;
        let resp = self.api.exec_start(&exec_id).map_err(ShellError::Refused)?;
        let (mut conn, early) = resp.body.into_conn();
        tty.begin().map_err(|e| ShellError::Refused(e.to_string()))?;
        let (cols, rows) = tty.size();
        if cols > 0 && rows > 0 {
            let _ = self.api.exec_resize(&exec_id, cols, rows);
        }
        if !early.is_empty() {
            let _ = tty.write_output(&early);
        }
        let _ = conn.set_read_timeout(Some(POLL));
        let mut buf = [0u8; 8192];
        let mut input = [0u8; 1024];
        loop {
            match conn.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tty.write_output(&buf[..n]).is_err() {
                        break;
                    }
                }
                Err(e) if is_timeout(&e) || e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
            match tty.read_input(&mut input, POLL) {
                Ok(0) => {}
                Ok(n) => {
                    if conn.write_all(&input[..n]).and_then(|()| conn.flush()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
            if let Some((c, r)) = tty.take_resize() {
                let _ = self.api.exec_resize(&exec_id, c, r);
            }
        }
        drop(conn);
        // il motore può segnare la fine dell'exec un attimo dopo la chiusura del flusso
        let mut code = None;
        for _ in 0..20 {
            code = self.api.exec_exit_code(&exec_id).unwrap_or(None);
            if code.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let code = code.unwrap_or(0);
        Ok(i32::try_from(code).unwrap_or(-1))
    }
}
