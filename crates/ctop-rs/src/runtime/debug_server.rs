//! Il registro di debug fuori dal programma (REQ-195 - REQ-197, REQ-199): socket locale (o `127.0.0.1:9000` con
//! `CTOP_DEBUG_TCP=1`) e file di `CTOP_DEBUG_FILE`. Senza `CTOP_DEBUG=1` non si apre nessun socket.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ctop_core::debuglog::{self, DebugLog, Level};
use ctop_core::env::EnvVars;

/// Indirizzo TCP del registro (REQ-196).
pub const TCP_ADDR: &str = "127.0.0.1:9000";

/// Il file di `CTOP_DEBUG_FILE`, se impostata (REQ-197). L'errore è la riga da scrivere sull'errore standard
/// prima di continuare senza file: `unable to create log file: <causa>`.
pub fn debug_file(env: &EnvVars) -> Result<Option<std::fs::File>, String> {
    match env.non_empty("CTOP_DEBUG_FILE") {
        Some(path) => open_log_file(path).map(Some).map_err(|e| format!("unable to create log file: {e}")),
        None => Ok(None),
    }
}

/// Apre il file del registro in aggiunta, leggibile e scrivibile solo dal proprietario (REQ-197).
pub fn open_log_file(path: &str) -> io::Result<std::fs::File> {
    let mut opts = OpenOptions::new();
    opts.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

/// Il percorso del socket (REQ-195): `$XDG_RUNTIME_DIR/<comando>.sock` oppure
/// `$TMPDIR/<comando>-<uid>/<comando>.sock`, in una cartella con permessi 0700.
pub fn socket_path(prog: &str, env: &EnvVars) -> io::Result<PathBuf> {
    if let Some(dir) = env.non_empty("XDG_RUNTIME_DIR") {
        return Ok(PathBuf::from(dir).join(format!("{prog}.sock")));
    }
    let dir = std::env::temp_dir().join(format!("{prog}-{}", uid()));
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir.join(format!("{prog}.sock")))
}

fn uid() -> i64 {
    #[cfg(unix)]
    {
        // SAFETY: getuid non ha precondizioni e non fallisce.
        i64::from(unsafe { libc::getuid() })
    }
    #[cfg(not(unix))]
    {
        -1
    }
}

/// Manda a chi si è collegato gli ultimi messaggi, poi quelli nuovi, e `bye` alla chiusura.
fn serve(mut conn: impl Write + Send + 'static, log: &'static DebugLog) -> JoinHandle<()> {
    let rx = log.subscribe();
    thread::spawn(move || {
        for line in rx {
            if writeln!(conn, "{line}").is_err() {
                return;
            }
        }
        let _ = conn.write_all(b"bye\n");
        let _ = conn.flush();
    })
}

/// Il server del registro: si ferma con [`DebugServer::shutdown`].
pub struct DebugServer {
    handles: std::sync::Arc<std::sync::Mutex<Vec<JoinHandle<()>>>>,
}

impl DebugServer {
    /// Avvia il server. Se non si può aprire (porta occupata, socket non creabile) il programma parte lo
    /// stesso senza server e lo scrive nel registro (scelta prudente, domanda D12 dell'SRS).
    pub fn start(prog: &str, env: &EnvVars, log: &'static DebugLog) -> Option<DebugServer> {
        let handles = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let started = if env.get("CTOP_DEBUG_TCP") == Some("1") {
            start_tcp(log, handles.clone())
        } else {
            start_unix(prog, env, log, handles.clone())
        };
        match started {
            Ok(addr) => {
                debuglog::log(Level::Info, &format!("logging server started on {addr}"));
                Some(DebugServer { handles })
            }
            Err(e) => {
                debuglog::log(Level::Error, &format!("logging server not started: {e}"));
                None
            }
        }
    }

    /// Chiude il registro e aspetta (al massimo un secondo) che chi è collegato riceva `bye`.
    pub fn shutdown(self, log: &DebugLog) {
        log.close();
        let handles = std::mem::take(&mut *self.handles.lock().unwrap_or_else(|e| e.into_inner()));
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        for h in handles {
            while !h.is_finished() && std::time::Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

type Handles = std::sync::Arc<std::sync::Mutex<Vec<JoinHandle<()>>>>;

fn start_tcp(log: &'static DebugLog, handles: Handles) -> io::Result<String> {
    let listener = std::net::TcpListener::bind(TCP_ADDR)?;
    thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let h = serve(conn, log);
            handles.lock().unwrap_or_else(|e| e.into_inner()).push(h);
        }
    });
    Ok(TCP_ADDR.to_string())
}

#[cfg(unix)]
fn start_unix(prog: &str, env: &EnvVars, log: &'static DebugLog, handles: Handles) -> io::Result<String> {
    use std::os::unix::fs::PermissionsExt;
    let path = socket_path(prog, env)?;
    let _ = std::fs::remove_file(&path);
    let listener = std::os::unix::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let h = serve(conn, log);
            handles.lock().unwrap_or_else(|e| e.into_inner()).push(h);
        }
    });
    Ok(path.display().to_string())
}

#[cfg(windows)]
fn start_unix(prog: &str, env: &EnvVars, log: &'static DebugLog, handles: Handles) -> io::Result<String> {
    let path = socket_path(prog, env)?;
    let _ = std::fs::remove_file(&path);
    let listener = uds_windows::UnixListener::bind(&path)?;
    thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let h = serve(conn, log);
            handles.lock().unwrap_or_else(|e| e.into_inner()).push(h);
        }
    });
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ctop-rs-debug-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn req_197_log_file_is_appended_and_error_line_is_exact() {
        let dir = temp("file");
        let path = dir.join("ctop.log");
        std::fs::write(&path, "old\n").unwrap();
        let env = EnvVars::new().with("CTOP_DEBUG_FILE", path.to_str().unwrap());
        let mut f = debug_file(&env).unwrap().unwrap();
        writeln!(f, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\nnew\n", "il registro si aggiunge");
        let bad = EnvVars::new().with("CTOP_DEBUG_FILE", dir.join("missing").join("x.log").to_str().unwrap());
        let err = debug_file(&bad).unwrap_err();
        assert!(err.starts_with("unable to create log file: "), "{err}");
        assert!(debug_file(&EnvVars::new()).unwrap().is_none());
    }

    #[test]
    fn req_195_socket_path_in_xdg_runtime_dir_or_private_temp_dir() {
        let env = EnvVars::new().with("XDG_RUNTIME_DIR", "/run/user/1000");
        assert_eq!(socket_path("ctop-rs", &env).unwrap(), PathBuf::from("/run/user/1000").join("ctop-rs.sock"));
        let p = socket_path("ctop-rs", &EnvVars::new()).unwrap();
        assert_eq!(p.file_name().unwrap(), "ctop-rs.sock");
        assert_eq!(p.parent().unwrap().file_name().unwrap().to_string_lossy(), format!("ctop-rs-{}", uid()));
    }

    #[test]
    fn req_195_socket_gives_last_messages_then_new_ones_then_bye() {
        use std::io::{BufRead, BufReader};
        let dir = temp("sock");
        let env = EnvVars::new().with("XDG_RUNTIME_DIR", dir.to_str().unwrap());
        let log: &'static DebugLog = Box::leak(Box::new(DebugLog::new(true, Box::new(|| "10:00:00.000".into()), None)));
        log.log(Level::Debug, "before");
        // un socket rimasto da prima viene sostituito
        std::fs::write(dir.join("ctop-rs-test.sock"), "stale").unwrap();
        let addr = start_unix("ctop-rs-test", &env, log, std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
        let addr = addr.unwrap();
        #[cfg(unix)]
        let stream = std::os::unix::net::UnixStream::connect(&addr).unwrap();
        #[cfg(windows)]
        let stream = uds_windows::UnixStream::connect(&addr).unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.ends_with("DEBU before\n"), "{line}");
        // "before" è arrivato: l'ascoltatore è iscritto e riceve anche i messaggi nuovi
        log.log(Level::Info, "after");
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert!(line.ends_with("INFO after\n"), "{line}");
        log.close();
        line.clear();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "bye\n");
    }
}
