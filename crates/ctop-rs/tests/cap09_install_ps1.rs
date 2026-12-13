//! Capitolo 9, `install.ps1` (REQ-188 - REQ-192): lo script vero eseguito con Windows PowerShell 5.1, con
//! `Invoke-WebRequest` sostituito da una funzione che legge un web finto da una cartella (in PowerShell una
//! funzione vince sul comando con lo stesso nome). L'eseguibile della release finta è `ctop-rs` compilato qui.
//! Solo su Windows; la ricerca dell'ultima release (richiesta HEAD diretta a github.com), il PATH dell'utente e
//! PowerShell 7 sono in `docs/spec/verifica-manuale.md`.

#![cfg(windows)]

mod comune_installatori;

use std::process::Command;

use comune_installatori::{Run, TempDir, publish, repo_root};

const REPO: &str = ctop_core::update::REPO;
const VERSION: &str = env!("CARGO_PKG_VERSION");

const MOCK: &str = r#"
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile, [int]$TimeoutSec)
    $rel = ($Uri -replace '^https://', '') -replace '/', '\'
    $f = Join-Path $env:FAKE_WEB $rel
    if (-not (Test-Path $f)) { throw "404 Not Found: $Uri" }
    if ($OutFile) { Copy-Item $f $OutFile } else { [pscustomobject]@{ Content = [IO.File]::ReadAllText($f) } }
}
"#;

struct Sandbox {
    tmp: TempDir,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let tmp = TempDir::new(name);
        std::fs::create_dir_all(tmp.path("web")).unwrap();
        let exe = std::fs::read(env!("CARGO_BIN_EXE_ctop-rs")).unwrap();
        publish(&tmp.path("web"), REPO, VERSION, &[(&format!("ctop-rs-{VERSION}-windows-amd64.exe"), exe)], None);
        Sandbox { tmp }
    }

    fn dest(&self) -> String {
        self.tmp.path("dest").to_string_lossy().into_owned()
    }

    /// Esegue `install.ps1` con gli argomenti dati (testo PowerShell) e le variabili d'ambiente.
    fn run(&self, args: &str, env: &[(&str, &str)]) -> Run {
        let wrapper = self.tmp.path("run.ps1");
        let script = repo_root().join("install.ps1");
        std::fs::write(&wrapper, format!("{MOCK}\n& '{}' {args}\n", script.display())).unwrap();
        // senza le cartelle di cargo: lì c'è già un ctop-rs.exe, che lo script troverebbe nel PATH
        let path = std::env::join_paths(
            std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .filter(|p| !p.to_string_lossy().contains("target")),
        )
        .unwrap();
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&wrapper)
            .env("PATH", path)
            .env("FAKE_WEB", self.tmp.path("web"))
            .env("LOCALAPPDATA", self.tmp.path("localappdata"));
        for k in ["CTOP_VERSION", "CTOP_DIR", "CTOP_REPO", "CTOP_NO_VERIFY", "CTOP_NO_PATH", "CTOP_UNINSTALL"] {
            c.env_remove(k);
        }
        for (k, v) in env {
            c.env(k, v);
        }
        Run::from(c.output().unwrap())
    }
}

fn base() -> String {
    format!("https://github.com/{REPO}/releases/download/v{VERSION}")
}

#[test]
fn req_188_req_190_req_191_install_with_options_and_variables() {
    let s = Sandbox::new("ps190");
    let dest = s.dest();
    let r = s.run(&format!("-Version {VERSION} -Dir '{dest}' -NoPath"), &[]);
    let target = format!("{dest}\\ctop-rs.exe");
    let file = format!("ctop-rs-{VERSION}-windows-amd64.exe");
    assert!(
        r.out.starts_with(&format!(
            "installing ctop-rs {VERSION} (windows/amd64) into {target}\ndownloading {}/{file}\n",
            base()
        )),
        "{r:?}"
    );
    assert!(r.out.contains(&format!("ctop-rs version {VERSION}, build ")), "{}", r.out);
    assert!(r.out.ends_with(&format!("note: {dest} is not in PATH\n")), "{}", r.out);
    assert!(std::path::Path::new(&target).is_file());
    // le stesse opzioni dalle variabili d'ambiente
    let again = s.run("", &[("CTOP_VERSION", VERSION), ("CTOP_DIR", &dest), ("CTOP_NO_PATH", "1")]);
    assert_eq!(again.out, format!("ctop-rs {VERSION} is already installed in {target}\n"), "{again:?}");
}

#[test]
fn req_189_default_directory_under_localappdata() {
    let s = Sandbox::new("ps189");
    let r = s.run(&format!("-Version {VERSION} -NoPath"), &[]);
    let dir = s.tmp.path("localappdata").join("Programs").join("ctop-rs");
    assert!(dir.join("ctop-rs.exe").is_file(), "{r:?}");
}

#[test]
fn req_190_checksum_mismatch_and_not_listed() {
    let s = Sandbox::new("ps190b");
    let file = format!("ctop-rs-{VERSION}-windows-amd64.exe");
    let exe = std::fs::read(env!("CARGO_BIN_EXE_ctop-rs")).unwrap();
    let zero = "0".repeat(64);
    publish(&s.tmp.path("web"), REPO, VERSION, &[(&file, exe.clone())], Some(&format!("{zero} *{file}\n")));
    let r = s.run(&format!("-Version {VERSION} -Dir '{}' -NoPath", s.dest()), &[]);
    let actual = comune_installatori::sha256_hex(&exe);
    // PowerShell va a capo alla larghezza della console: si confronta il testo senza a capo
    let flat = |t: &str| t.replace('\n', "");
    assert!(
        flat(&r.err).contains(&format!("install.ps1: checksum mismatch for {file} (expected {zero}, got {actual})")),
        "{r:?}"
    );
    assert!(!s.tmp.path("dest").join("ctop-rs.exe").exists());
    publish(&s.tmp.path("web"), REPO, VERSION, &[(&file, exe.clone())], Some("abc other\n"));
    let r = s.run(&format!("-Version {VERSION} -Dir '{}' -NoPath", s.dest()), &[]);
    let msg = format!(
        "install.ps1: {file} is not listed in {}/sha256sums.txt, so it cannot be verified (-NoVerify installs it anyway)",
        base()
    );
    assert!(flat(&r.err).contains(&msg), "{r:?}");
    let ok = s.run(&format!("-Version {VERSION} -Dir '{}' -NoPath -NoVerify", s.dest()), &[]);
    assert!(s.tmp.path("dest").join("ctop-rs.exe").is_file(), "{ok:?}");
}

#[test]
fn req_190_download_failed() {
    let s = Sandbox::new("ps190c");
    let r = s.run(&format!("-Version 9.9.9 -Dir '{}' -NoPath", s.dest()), &[]);
    let url = format!("https://github.com/{REPO}/releases/download/v9.9.9/ctop-rs-9.9.9-windows-amd64.exe");
    assert!(r.err.replace('\n', "").contains(&format!("install.ps1: download failed: {url}")), "{r:?}");
}

#[test]
fn req_192_uninstall() {
    let s = Sandbox::new("ps192");
    let dest = s.dest();
    let i = s.run(&format!("-Version {VERSION} -Dir '{dest}' -NoPath"), &[]);
    assert_eq!(i.code, 0, "{i:?}");
    std::fs::write(s.tmp.path("dest").join("ctop-rs.exe.old"), b"old").unwrap();
    let r = s.run(&format!("-Uninstall -Dir '{dest}'"), &[]);
    assert_eq!(r.out, format!("removed {dest}\\ctop-rs.exe\n"), "{r:?}");
    assert!(!s.tmp.path("dest").exists(), "empty directory removed");
    let r = s.run(&format!("-Uninstall -Dir '{dest}'"), &[]);
    assert!(r.err.replace('\n', "").contains(&format!("install.ps1: ctop-rs.exe not found in {dest}")), "{r:?}");
}

#[test]
fn req_188_help() {
    let s = Sandbox::new("ps188");
    let r = s.run("-Help", &[]);
    assert!(r.out.starts_with("Usage: install.ps1 [options]"), "{r:?}");
    for opt in ["-Version X", "-Dir DIR", "-Repo O/N", "-NoVerify", "-NoPath", "-Uninstall", "-Help"] {
        assert!(r.out.contains(opt), "{opt}");
    }
}
