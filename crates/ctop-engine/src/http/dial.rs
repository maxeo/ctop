//! Le connessioni vere: socket Unix (`unix://`), TCP (`tcp://`, `http://`), TLS (`https://`, o `tcp://` con
//! `DOCKER_TLS_VERIFY`, REQ-2) e named pipe di Windows (`npipe://`).

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};

use super::{Conn, Dialer};

/// Attesa massima per aprire una connessione TCP.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Dove si collega il client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Unix(String),
    /// `host:porta`.
    Tcp(String),
    /// `\\.\pipe\nome`.
    Pipe(String),
}

/// L'indirizzo letto da un URL del motore (`unix:///var/run/docker.sock`, `tcp://h:2376`, `https://h:2376`,
/// `npipe:////./pipe/docker_engine`); il secondo valore dice se lo schema chiede TLS (`https://`).
pub fn parse_endpoint(endpoint: &str) -> Result<(Target, bool), String> {
    if let Some(p) = endpoint.strip_prefix("unix://") {
        return Ok((Target::Unix(p.to_string()), false));
    }
    if let Some(p) = endpoint.strip_prefix("npipe://") {
        return Ok((Target::Pipe(p.replace('/', "\\")), false));
    }
    let (rest, tls) = if let Some(r) = endpoint.strip_prefix("https://") {
        (r, true)
    } else if let Some(r) = endpoint.strip_prefix("tcp://").or_else(|| endpoint.strip_prefix("http://")) {
        (r, false)
    } else {
        return Err(format!("unsupported address {endpoint}"));
    };
    let hostport = rest.split('/').next().unwrap_or("");
    if hostport.is_empty() {
        return Err(format!("unsupported address {endpoint}"));
    }
    let with_port =
        if hostport.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) && !hostport.ends_with(']') {
            hostport.to_string()
        } else {
            format!("{hostport}:{}", if tls { 2376 } else { 2375 })
        };
    Ok((Target::Tcp(with_port), tls))
}

/// Apre connessioni verso un indirizzo del motore o verso un server HTTPS.
pub struct EndpointDialer {
    target: Target,
    tls: Option<Arc<ClientConfig>>,
    host: String,
}

impl EndpointDialer {
    /// Un dialer per `target`, con TLS se `tls` c'è.
    pub fn new(target: Target, tls: Option<Arc<ClientConfig>>) -> Self {
        let host = match &target {
            Target::Tcp(hp) if tls.is_some() => hp.rsplit_once(':').map_or(hp.as_str(), |(h, _)| h).to_string(),
            _ => "docker".to_string(),
        };
        EndpointDialer { target, tls, host }
    }

    /// Un dialer verso `host:443` in HTTPS (GitHub, capitolo 9).
    pub fn https(host: &str, tls: Arc<ClientConfig>) -> Self {
        EndpointDialer { target: Target::Tcp(format!("{host}:443")), tls: Some(tls), host: host.to_string() }
    }

    fn server_name(&self) -> io::Result<ServerName<'static>> {
        let h = self.host.trim_start_matches('[').trim_end_matches(']').to_string();
        ServerName::try_from(h).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))
    }
}

impl Dialer for EndpointDialer {
    fn dial(&self) -> io::Result<Box<dyn Conn>> {
        match &self.target {
            Target::Unix(path) => dial_unix(path),
            Target::Pipe(path) => dial_pipe(path),
            Target::Tcp(hp) => {
                let addr = hp
                    .to_socket_addrs()?
                    .next()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no address for {hp}")))?;
                let sock = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)?;
                sock.set_nodelay(true)?;
                match &self.tls {
                    None => Ok(Box::new(TcpConn(sock))),
                    Some(cfg) => {
                        let conn = ClientConnection::new(cfg.clone(), self.server_name()?)
                            .map_err(|e| io::Error::other(e.to_string()))?;
                        Ok(Box::new(TlsConn(StreamOwned::new(conn, sock))))
                    }
                }
            }
        }
    }

    fn host(&self) -> String {
        self.host.clone()
    }
}

struct TcpConn(TcpStream);

impl Read for TcpConn {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}
impl Write for TcpConn {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl Conn for TcpConn {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        self.0.set_read_timeout(t)
    }
}

struct TlsConn(StreamOwned<ClientConnection, TcpStream>);

impl Read for TlsConn {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self.0.read(b) {
            // un server che chiude senza close_notify (frequente) è la fine del corpo, non un errore
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
            r => r,
        }
    }
}
impl Write for TlsConn {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl Conn for TlsConn {
    fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
        self.0.sock.set_read_timeout(t)
    }
}

#[cfg(unix)]
fn dial_unix(path: &str) -> io::Result<Box<dyn Conn>> {
    struct UnixConn(std::os::unix::net::UnixStream);
    impl Read for UnixConn {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for UnixConn {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }
    impl Conn for UnixConn {
        fn set_read_timeout(&mut self, t: Option<Duration>) -> io::Result<()> {
            self.0.set_read_timeout(t)
        }
    }
    Ok(Box::new(UnixConn(std::os::unix::net::UnixStream::connect(path)?)))
}

#[cfg(not(unix))]
fn dial_unix(_path: &str) -> io::Result<Box<dyn Conn>> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "unix sockets are not supported here"))
}

/// La named pipe di Docker Desktop. Le letture non hanno un tempo massimo (un handle di file non lo
/// permette): un flusso fermo resta in attesa finché il motore scrive qualcosa o chiude.
#[cfg(windows)]
fn dial_pipe(path: &str) -> io::Result<Box<dyn Conn>> {
    struct PipeConn(std::fs::File);
    impl Read for PipeConn {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            match self.0.read(b) {
                // ERROR_BROKEN_PIPE: il motore ha chiuso
                Err(e) if e.raw_os_error() == Some(109) => Ok(0),
                r => r,
            }
        }
    }
    impl Write for PipeConn {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }
    impl Conn for PipeConn {
        fn set_read_timeout(&mut self, _t: Option<Duration>) -> io::Result<()> {
            Ok(())
        }
    }
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => return Ok(Box::new(PipeConn(f))),
            // ERROR_PIPE_BUSY: tutte le istanze sono occupate, si riprova tra poco
            Err(e) if e.raw_os_error() == Some(231) && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(not(windows))]
fn dial_pipe(_path: &str) -> io::Result<Box<dyn Conn>> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "named pipes exist only on Windows"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_2_engine_addresses_are_parsed() {
        assert_eq!(
            parse_endpoint("unix:///var/run/docker.sock").unwrap(),
            (Target::Unix("/var/run/docker.sock".into()), false)
        );
        assert_eq!(parse_endpoint("tcp://10.0.0.2:2376").unwrap(), (Target::Tcp("10.0.0.2:2376".into()), false));
        assert_eq!(parse_endpoint("https://nas:2376/").unwrap(), (Target::Tcp("nas:2376".into()), true));
        assert_eq!(parse_endpoint("tcp://nas").unwrap(), (Target::Tcp("nas:2375".into()), false));
        assert_eq!(
            parse_endpoint("npipe:////./pipe/docker_engine").unwrap(),
            (Target::Pipe(r"\\.\pipe\docker_engine".into()), false)
        );
        assert!(parse_endpoint("ssh://host").is_err());
    }
}
