//! `<comando> update [--check]` (capitolo 9, REQ-168 - REQ-176), porta di `update.go` di ctop 0.8.19. Qui c'è
//! solo la logica: rete, disco e processi stanno dietro il trait [`UpdateHost`], che l'eseguibile realizza
//! davvero e i test con risposte registrate di GitHub, così nessun test fa richieste di rete.
//!
//! - `version.rs`: confronto delle versioni (REQ-169).

mod version;

use std::io::Write;

pub use version::{compare_versions, parse_version, tag_from_url};

use crate::i18n::{Lang, Text, tr};

/// Il repository delle release (`<repo>`, da confermare, domanda D1): l'unico punto dove è scritto. Gli
/// installatori hanno lo stesso valore predefinito, controllato da un test.
pub const REPO: &str = "maxeo/ctop-rs";
/// Il ramo da cui si scaricano gli installatori.
pub const BRANCH: &str = "main";

/// L'indirizzo dell'API di GitHub per l'ultima release.
pub fn latest_api_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

/// La pagina dell'ultima release, che rinvia a quella con il tag.
pub fn latest_page_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest")
}

/// L'indirizzo di un installatore (`install.sh`, `install.ps1`).
pub fn installer_url(repo: &str, name: &str) -> String {
    format!("https://raw.githubusercontent.com/{repo}/{BRANCH}/{name}")
}

/// Una risposta HTTP: stato, intestazioni e corpo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpReply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Quello che l'aggiornamento chiede al sistema.
pub trait UpdateHost {
    /// `GET` senza seguire i rinvii, con un tempo massimo di 60 secondi (REQ-168).
    fn get(&mut self, url: &str) -> Result<HttpReply, String>;
    /// `HEAD` senza seguire i rinvii, con un tempo massimo di 60 secondi.
    fn head(&mut self, url: &str) -> Result<HttpReply, String>;
    /// Il percorso dell'eseguibile in uso, con i collegamenti simbolici risolti (REQ-173).
    fn current_exe(&mut self) -> Result<String, String>;
    /// Vero se l'utente può creare un file nella cartella (REQ-174).
    fn dir_writable(&mut self, dir: &str) -> bool;
    /// Vero su Windows.
    fn is_windows(&self) -> bool;
    /// Scrive l'installatore `name` in una cartella temporanea, lo esegue con il terminale collegato, gli
    /// argomenti `args` (`{script}` diventa il percorso del file) e `CTOP_UPDATE=1`, poi cancella la cartella
    /// (REQ-175). L'errore è la causa.
    fn run_installer(&mut self, script: &[u8], name: &str, args: &[String]) -> Result<(), String>;
}

/// Quello che serve per l'aggiornamento.
pub struct UpdateInput<'a> {
    pub args: &'a [String],
    pub lang: Lang,
    pub prog: &'a str,
    pub version: &'a str,
}

fn usage(lang: Lang, prog: &str) -> String {
    let p: [(&str, &dyn std::fmt::Display); 2] = [("prog", &prog), ("repo", &REPO)];
    format!(
        "{}\n\n{}\n{}\n{}\n\n{}\n  --check\n    \t{}\n",
        tr(lang, Text::UpdateUsage, &p),
        tr(lang, Text::UpdateUsageText1, &p),
        tr(lang, Text::UpdateUsageText2, &p),
        tr(lang, Text::UpdateUsageText3, &p),
        tr(lang, Text::HelpOptions, &[]),
        tr(lang, Text::UpdateFlagCheck, &[]),
    )
}

/// L'ultima release, senza la `v`: prima l'API di GitHub e, se non risponde (per esempio il limite di 60
/// richieste all'ora), il rinvio di `releases/latest` (REQ-168).
pub fn latest_version(host: &mut dyn UpdateHost, lang: Lang) -> Result<String, String> {
    let api = host.get(&latest_api_url(REPO));
    let api_err = match &api {
        Ok(r) if r.status == 200 => {
            let tag = serde_tag(&r.body);
            if let Some(t) = tag {
                return Ok(t);
            }
            tr(lang, Text::UpdateNoRelease, &[])
        }
        Ok(r) => format!("{}: {}", latest_api_url(REPO), r.status),
        Err(e) => e.clone(),
    };
    match host.head(&latest_page_url(REPO)) {
        Ok(r) => match r.header("Location").map(tag_from_url).filter(|t| !t.is_empty()) {
            Some(t) => Ok(t),
            None => Err(api_err),
        },
        Err(_) => Err(api_err),
    }
}

/// Il campo `tag_name` del JSON dell'API, senza la `v`.
fn serde_tag(body: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(body);
    let i = text.find("\"tag_name\"")?;
    let rest = text[i + 10..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let tag = &rest[..rest.find('"')?];
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    (!tag.is_empty()).then(|| tag.to_string())
}

/// La cartella e il nome del file di un percorso (con `/` o `\`).
fn split_path(path: &str) -> (&str, &str) {
    match path.rfind(['/', '\\']) {
        Some(i) => (if i == 0 { &path[..1] } else { &path[..i] }, &path[i + 1..]),
        None => (".", path),
    }
}

/// Esegue `update` e restituisce il codice di uscita; i messaggi vanno su `out` e `err` man mano.
pub fn run_update(input: &UpdateInput, host: &mut dyn UpdateHost, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (lang, prog) = (input.lang, input.prog);
    let mut check = false;
    for a in input.args {
        match a.as_str() {
            "--check" | "-check" => check = true,
            "-h" | "--h" | "-help" | "--help" => {
                let _ = write!(err, "{}", usage(lang, prog));
                return 0;
            }
            other => {
                if other.starts_with('-') {
                    let name = other.trim_start_matches('-').split('=').next().unwrap_or("");
                    let _ = writeln!(err, "{}", tr(lang, Text::FlagUndefined, &[("name", &name)]));
                }
                let _ = write!(err, "{}", usage(lang, prog));
                return 2;
            }
        }
    }

    let latest = match latest_version(host, lang) {
        Ok(v) => v,
        Err(cause) => {
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateNoLatest, &[("prog", &prog), ("cause", &cause)]));
            return 1;
        }
    };
    let current = input.version.strip_prefix('v').unwrap_or(input.version);
    let p: [(&str, &dyn std::fmt::Display); 3] = [("prog", &prog), ("current", &current), ("latest", &latest)];
    match compare_versions(current, &latest) {
        Some(c) if c >= std::cmp::Ordering::Equal => {
            let _ = writeln!(out, "{}", tr(lang, Text::UpdateUpToDate, &p));
            return 0;
        }
        Some(_) if check => {
            let _ = writeln!(out, "{}", tr(lang, Text::UpdateAvailable, &p));
            return 0;
        }
        None if check => {
            let _ = writeln!(out, "{}", tr(lang, Text::UpdateDevBuild, &p));
            return 0;
        }
        _ => {}
    }

    let exe = match host.current_exe() {
        Ok(e) => e,
        Err(cause) => {
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateNoExe, &[("prog", &prog), ("cause", &cause)]));
            return 1;
        }
    };
    let windows = host.is_windows();
    let (dir, base) = split_path(&exe);
    let dir = dir.to_string();
    let slash = exe.replace('\\', "/");
    if slash.contains("/Cellar/") || slash.contains("/linuxbrew/") {
        let _ = writeln!(err, "{}", tr(lang, Text::UpdateHomebrew, &[("prog", &prog)]));
        return 1;
    }
    let lower = base.to_lowercase();
    if lower.strip_suffix(".exe").unwrap_or(&lower) != prog {
        let name = if windows { format!("{prog}.exe") } else { prog.to_string() };
        let target = format!("{dir}{}{name}", if windows { '\\' } else { '/' });
        let msg = tr(lang, Text::UpdateWrongName, &[("prog", &prog), ("path", &exe), ("target", &target)]);
        let _ = writeln!(err, "{msg}");
        return 1;
    }
    if !host.dir_writable(&dir) {
        let _ = writeln!(err, "{}", tr(lang, Text::UpdateNotWritable, &[("prog", &prog), ("dir", &dir)]));
        if !windows {
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateRunAgain, &[]));
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateSudo, &[("path", &exe)]));
        }
        return 1;
    }

    let _ = writeln!(
        out,
        "{}",
        tr(lang, Text::UpdateUpdating, &[("prog", &prog), ("current", &current), ("latest", &latest), ("dir", &dir)])
    );
    let _ = out.flush();
    let (name, args) = installer_command(windows, &latest, &dir);
    let url = installer_url(REPO, name);
    let fail = |err: &mut dyn Write, line: String| {
        let _ = writeln!(err, "{line}");
        let _ = writeln!(err, "{}", tr(lang, Text::UpdateReleases, &[("repo", &REPO)]));
        1
    };
    let script = match host.get(&url) {
        Ok(r) if r.status == 200 => r.body,
        Ok(r) => {
            let cause = format!("HTTP {}", r.status);
            return fail(
                err,
                tr(lang, Text::UpdateDownloadFailed, &[("prog", &prog), ("url", &url), ("cause", &cause)]),
            );
        }
        Err(cause) => {
            return fail(
                err,
                tr(lang, Text::UpdateDownloadFailed, &[("prog", &prog), ("url", &url), ("cause", &cause)]),
            );
        }
    };
    match host.run_installer(&script, name, &args) {
        Ok(()) => 0,
        Err(cause) => fail(
            err,
            tr(lang, Text::UpdateInstallerFailed, &[("prog", &prog), ("installer", &name), ("cause", &cause)]),
        ),
    }
}

/// L'installatore e i suoi argomenti (REQ-175): `install.sh --version X --dir DIR`, su Windows
/// `powershell.exe -NoProfile -ExecutionPolicy Bypass -File <script> -Version X -Dir DIR -NoPath`.
pub fn installer_command(windows: bool, version: &str, dir: &str) -> (&'static str, Vec<String>) {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    if windows {
        let args = s(&[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "{script}",
            "-Version",
            version,
            "-Dir",
            dir,
            "-NoPath",
        ]);
        ("install.ps1", args)
    } else {
        ("install.sh", s(&["--version", version, "--dir", dir]))
    }
}
