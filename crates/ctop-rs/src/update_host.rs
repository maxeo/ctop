//! Il sistema vero per `update` (capitolo 9): richieste HTTPS a GitHub con il client di `ctop-engine` e le
//! autorità di `webpki-roots`, percorso dell'eseguibile, prova di scrittura nella cartella, esecuzione
//! dell'installatore con il terminale collegato. La logica sta in `ctop_core::update`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use ctop_core::update::{HttpReply, UpdateHost};
use ctop_engine::http::dial::EndpointDialer;
use ctop_engine::http::tls::{ClientConfig, web_config};
use ctop_engine::http::{Request, send};

/// Tempo massimo di ogni richiesta (REQ-168).
const TIMEOUT: Duration = Duration::from_secs(60);

pub struct RealUpdateHost {
    tls: Arc<ClientConfig>,
}

impl RealUpdateHost {
    pub fn new() -> Self {
        RealUpdateHost { tls: web_config() }
    }

    fn request(&self, method: &str, url: &str) -> Result<HttpReply, String> {
        let rest = url.strip_prefix("https://").ok_or_else(|| format!("unsupported URL {url}"))?;
        let (host, path) = match rest.split_once('/') {
            Some((h, p)) => (h, format!("/{p}")),
            None => (rest, "/".to_string()),
        };
        let dialer = EndpointDialer::https(host, self.tls.clone());
        let req = Request { method, path: &path, headers: vec![("Accept", "*/*".to_string())], json: None };
        let resp = send(&dialer, &req, TIMEOUT).map_err(|e| e.to_string())?;
        let (status, headers) = (resp.status, resp.headers.clone());
        let body = resp.read_all().map_err(|e| e.to_string())?;
        Ok(HttpReply { status, headers, body })
    }
}

impl UpdateHost for RealUpdateHost {
    fn get(&mut self, url: &str) -> Result<HttpReply, String> {
        self.request("GET", url)
    }

    fn head(&mut self, url: &str) -> Result<HttpReply, String> {
        self.request("HEAD", url)
    }

    fn current_exe(&mut self) -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let real = std::fs::canonicalize(&exe).unwrap_or(exe);
        let s = real.to_string_lossy().into_owned();
        // canonicalize su Windows dà \\?\C:\...
        Ok(s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s))
    }

    fn dir_writable(&mut self, dir: &str) -> bool {
        let probe = PathBuf::from(dir).join(format!(".ctop-rs-update-{}", std::process::id()));
        let ok = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    }

    fn is_windows(&self) -> bool {
        cfg!(windows)
    }

    fn run_installer(&mut self, script: &[u8], name: &str, args: &[String]) -> Result<(), String> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let tmp = std::env::temp_dir().join(format!("ctop-rs-update-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let path = tmp.join(name);
        let result = (|| {
            std::fs::write(&path, script).map_err(|e| e.to_string())?;
            let script_path = path.to_string_lossy().into_owned();
            let mut cmd = if cfg!(windows) {
                let mut c = Command::new("powershell.exe");
                c.args(args.iter().map(|a| if a == "{script}" { script_path.clone() } else { a.clone() }));
                c
            } else {
                let mut c = Command::new("sh");
                c.arg(&script_path).args(args);
                c
            };
            // l'installatore salta le note della prima installazione (REQ-175, REQ-186)
            let status = cmd.env("CTOP_UPDATE", "1").status().map_err(|e| e.to_string())?;
            if status.success() { Ok(()) } else { Err(status.to_string()) }
        })();
        let _ = std::fs::remove_dir_all(&tmp);
        result
    }
}
