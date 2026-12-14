//! `<comando> update [--check] [--beta] [--install VERSIONE]` (capitolo 9, REQ-168 - REQ-176, REQ-225,
//! REQ-226), porta di `update.go` di ctop 0.8.21. Qui c'è
//! solo la logica: rete, disco e processi stanno dietro il trait [`UpdateHost`], che l'eseguibile realizza
//! davvero e i test con risposte registrate di GitHub, così nessun test fa richieste di rete.
//!
//! - `version.rs`: confronto delle versioni (REQ-169).

mod version;

use std::io::Write;

pub use version::{compare_versions, newest_version, parse_version, tag_from_url, tags_from_feed};

use crate::cli::did_you_mean;
use crate::i18n::{Lang, Text, tr};

/// Il repository delle release (`<repo>`, domanda D1): quello di ctop, di cui questo programma è la beta.
/// L'unico punto dove è scritto; gli installatori hanno lo stesso valore predefinito, controllato da un test.
pub const REPO: &str = "maxeo/ctop";
/// Il ramo da cui si scaricano gli installatori: quelli di ctop, che servono a ogni versione, anche per
/// tornare a una release in Go (REQ-226).
pub const BRANCH: &str = "master";

/// L'indirizzo dell'API di GitHub per l'ultima release.
pub fn latest_api_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

/// La pagina dell'ultima release, che rinvia a quella con il tag.
pub fn latest_page_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest")
}

/// L'elenco delle release, pre-release comprese (REQ-225).
pub fn releases_api_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases?per_page=100")
}

/// Il feed delle release di github.com, senza limite di richieste (REQ-225).
pub fn releases_feed_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases.atom")
}

/// La pagina della release `v<versione>` (REQ-226).
pub fn release_page_url(repo: &str, version: &str) -> String {
    format!("https://github.com/{repo}/releases/tag/v{version}")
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
        "{}\n\n{}\n{}\n{}\n\n{}\n  --beta\n    \t{}\n  --check\n    \t{}\n  --install {}\n    \t{}\n",
        tr(lang, Text::UpdateUsage, &p),
        tr(lang, Text::UpdateUsageText1, &p),
        tr(lang, Text::UpdateUsageText2, &p),
        tr(lang, Text::UpdateUsageText3, &p),
        tr(lang, Text::HelpOptions, &[]),
        tr(lang, Text::UpdateFlagBeta, &[]),
        tr(lang, Text::UpdateFlagCheck, &[]),
        tr(lang, Text::UpdateInstallArg, &[]),
        tr(lang, Text::UpdateFlagInstall, &[]),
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

/// La release più alta, pre-release comprese, senza la `v`: prima l'elenco dell'API di GitHub e, se non
/// risponde, il feed delle release di github.com (REQ-225).
pub fn latest_beta_version(host: &mut dyn UpdateHost, lang: Lang) -> Result<String, String> {
    let api = host.get(&releases_api_url(REPO));
    let api_err = match &api {
        Ok(r) if r.status == 200 => {
            let tags = serde_tags(&r.body);
            if let Some(t) = newest_version(tags.iter().map(String::as_str)) {
                return Ok(t.to_string());
            }
            tr(lang, Text::UpdateNoRelease, &[])
        }
        Ok(r) => format!("{}: {}", releases_api_url(REPO), r.status),
        Err(e) => e.clone(),
    };
    match host.get(&releases_feed_url(REPO)) {
        Ok(r) if r.status == 200 => {
            let tags = tags_from_feed(&String::from_utf8_lossy(&r.body));
            newest_version(tags.iter().map(String::as_str)).map(str::to_string).ok_or(api_err)
        }
        _ => Err(api_err),
    }
}

/// Controlla che la release `v<versione>` esista, dalla sua pagina su github.com (REQ-226). L'errore è la
/// causa.
pub fn release_exists(host: &mut dyn UpdateHost, lang: Lang, version: &str) -> Result<(), String> {
    if parse_version(version).is_none() {
        return Err(tr(lang, Text::UpdateNotAVersion, &[("version", &version)]));
    }
    let url = release_page_url(REPO, version);
    match host.head(&url) {
        Ok(r) if r.status == 200 => Ok(()),
        Ok(r) if r.status == 404 => Err(tr(lang, Text::UpdateNoSuchRelease, &[])),
        Ok(r) => Err(format!("{url}: {}", r.status)),
        Err(e) => Err(e),
    }
}

/// Il campo `tag_name` del JSON dell'API, senza la `v`.
fn serde_tag(body: &[u8]) -> Option<String> {
    serde_tags(body).into_iter().next()
}

/// Tutti i campi `tag_name` del JSON dell'API, senza la `v`, nell'ordine.
fn serde_tags(body: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(body);
    let mut tags = Vec::new();
    for part in text.split("\"tag_name\"").skip(1) {
        let Some(rest) = part.trim_start().strip_prefix(':').map(str::trim_start) else { continue };
        let Some(rest) = rest.strip_prefix('"') else { continue };
        let Some(end) = rest.find('"') else { continue };
        let tag = &rest[..end];
        let tag = tag.strip_prefix('v').unwrap_or(tag);
        if !tag.is_empty() {
            tags.push(tag.to_string());
        }
    }
    tags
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
    let (mut check, mut beta, mut install) = (false, false, None::<String>);
    let mut args = input.args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" | "-check" => check = true,
            "--beta" | "-beta" => beta = true,
            "--install" | "-install" => match args.next() {
                Some(v) => install = Some(v.clone()),
                None => {
                    let _ = writeln!(err, "{}", tr(lang, Text::FlagNeedsArgument, &[("name", &"install")]));
                    let _ = write!(err, "{}", usage(lang, prog));
                    return 2;
                }
            },
            other if other.starts_with("--install=") || other.starts_with("-install=") => {
                install = Some(other.split_once('=').map(|(_, v)| v.to_string()).unwrap_or_default());
            }
            "-h" | "--h" | "-help" | "--help" => {
                let _ = write!(err, "{}", usage(lang, prog));
                return 0;
            }
            other => {
                if other.starts_with('-') {
                    let name = other.trim_start_matches('-').split('=').next().unwrap_or("");
                    let _ = writeln!(err, "{}", tr(lang, Text::FlagUndefined, &[("name", &name)]));
                    // REQ-228: la parola più vicina tra le opzioni di `update`
                    let names = ["beta", "check", "help", "install"];
                    if let Some(hint) = did_you_mean(lang, name, &names, "--") {
                        let _ = writeln!(err, "{hint}");
                    }
                }
                let _ = write!(err, "{}", usage(lang, prog));
                return 2;
            }
        }
    }

    if install.is_some() && (check || beta) {
        let _ = writeln!(err, "{}", tr(lang, Text::UpdateInstallConflict, &[("prog", &prog)]));
        let _ = write!(err, "{}", usage(lang, prog));
        return 2;
    }

    let current = input.version.strip_prefix('v').unwrap_or(input.version);
    let latest = if let Some(wanted) = install {
        // REQ-226: una release precisa, anche più vecchia
        let wanted = wanted.trim();
        let wanted = wanted.strip_prefix('v').unwrap_or(wanted).to_string();
        if let Err(cause) = release_exists(host, lang, &wanted) {
            let p: [(&str, &dyn std::fmt::Display); 3] = [("prog", &prog), ("version", &wanted), ("cause", &cause)];
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateReleaseNotFound, &p));
            let _ = writeln!(err, "{}", tr(lang, Text::UpdateReleases, &[("repo", &REPO)]));
            return 1;
        }
        if wanted == current {
            let _ =
                writeln!(out, "{}", tr(lang, Text::UpdateAlreadyInstalled, &[("prog", &prog), ("current", &current)]));
            return 0;
        }
        wanted
    } else {
        // REQ-225: con --beta anche le pre-release
        let (found, no_latest, up_to_date, available, dev_build) = if beta {
            (
                latest_beta_version(host, lang),
                Text::UpdateNoLatestBeta,
                Text::UpdateUpToDateBeta,
                Text::UpdateAvailableBeta,
                Text::UpdateDevBuildBeta,
            )
        } else {
            (
                latest_version(host, lang),
                Text::UpdateNoLatest,
                Text::UpdateUpToDate,
                Text::UpdateAvailable,
                Text::UpdateDevBuild,
            )
        };
        let latest = match found {
            Ok(v) => v,
            Err(cause) => {
                let _ = writeln!(err, "{}", tr(lang, no_latest, &[("prog", &prog), ("cause", &cause)]));
                return 1;
            }
        };
        let p: [(&str, &dyn std::fmt::Display); 3] = [("prog", &prog), ("current", &current), ("latest", &latest)];
        match compare_versions(current, &latest) {
            Some(c) if c >= std::cmp::Ordering::Equal => {
                let _ = writeln!(out, "{}", tr(lang, up_to_date, &p));
                return 0;
            }
            Some(_) if check => {
                let _ = writeln!(out, "{}", tr(lang, available, &p));
                return 0;
            }
            None if check => {
                let _ = writeln!(out, "{}", tr(lang, dev_build, &p));
                return 0;
            }
            _ => {}
        }
        latest
    };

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
