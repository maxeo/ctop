//! Capitolo 9, `update` (REQ-168 - REQ-176, REQ-220, REQ-225, REQ-226): rete, disco e processi finti; le risposte di GitHub sono
//! quelle registrate in `tests/registrate/github` (API e rinvio di `releases/latest` del repository pubblico di
//! ctop 0.8.x, stessa forma di quelle di `<repo>`). Nessuna richiesta di rete vera.

use std::path::PathBuf;

use ctop_core::i18n::Lang;
use ctop_core::update::{
    HttpReply, REPO, UpdateHost, UpdateInput, compare_versions, installer_command, newest_version, parse_version,
    run_update, tag_from_url, tags_from_feed,
};

fn recorded(name: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("registrate").join("github").join(name);
    std::fs::read(p).unwrap()
}

/// Il rinvio registrato di `releases/latest` (302 con `Location`).
fn redirect() -> HttpReply {
    let text = String::from_utf8(recorded("latest-redirect.txt")).unwrap();
    let mut lines = text.lines();
    let status = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let headers =
        lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    HttpReply { status, headers, body: Vec::new() }
}

#[derive(Default)]
struct FakeHost {
    api: Option<Result<HttpReply, String>>,
    page: Option<Result<HttpReply, String>>,
    /// L'elenco delle release dell'API (`--beta`).
    list: Option<Result<HttpReply, String>>,
    /// Il feed `releases.atom` (`--beta` senza API).
    feed: Option<Result<HttpReply, String>>,
    /// La pagina `releases/tag/v<versione>` (`--install`).
    tag_page: Option<Result<HttpReply, String>>,
    exe: String,
    writable: bool,
    windows: bool,
    installer: Option<Result<HttpReply, String>>,
    run_result: Option<Result<(), String>>,
    requests: Vec<String>,
    ran: Vec<(String, Vec<String>, Vec<u8>)>,
}

impl FakeHost {
    /// L'ultima release è la 0.8.20 (risposta registrata dell'API).
    fn github() -> Self {
        FakeHost {
            api: Some(Ok(HttpReply { status: 200, headers: vec![], body: recorded("api-latest.json") })),
            page: Some(Ok(redirect())),
            exe: "/usr/local/bin/ctop-rs".into(),
            writable: true,
            installer: Some(Ok(HttpReply { status: 200, headers: vec![], body: b"#!/bin/sh\n".to_vec() })),
            run_result: Some(Ok(())),
            ..Default::default()
        }
    }
}

impl UpdateHost for FakeHost {
    fn get(&mut self, url: &str) -> Result<HttpReply, String> {
        self.requests.push(format!("GET {url}"));
        if url.contains("/releases?") {
            return self.list.clone().unwrap();
        }
        if url.ends_with("/releases.atom") {
            return self.feed.clone().unwrap();
        }
        if url.contains("api.github.com") {
            return self.api.clone().unwrap();
        }
        self.installer.clone().unwrap()
    }
    fn head(&mut self, url: &str) -> Result<HttpReply, String> {
        self.requests.push(format!("HEAD {url}"));
        if url.contains("/releases/tag/") {
            return self.tag_page.clone().unwrap();
        }
        self.page.clone().unwrap()
    }
    fn current_exe(&mut self) -> Result<String, String> {
        Ok(self.exe.clone())
    }
    fn dir_writable(&mut self, _dir: &str) -> bool {
        self.writable
    }
    fn is_windows(&self) -> bool {
        self.windows
    }
    fn run_installer(&mut self, script: &[u8], name: &str, args: &[String]) -> Result<(), String> {
        self.ran.push((name.to_string(), args.to_vec(), script.to_vec()));
        self.run_result.clone().unwrap()
    }
}

/// Esegue `update` con gli argomenti e la versione dati: codice, uscita standard, errore standard.
fn update(host: &mut FakeHost, args: &[&str], version: &str, lang: Lang) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let input = UpdateInput { args: &args, lang, prog: "ctop-rs", version };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_update(&input, host, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn req_168_api_first_then_the_redirect_of_releases_latest() {
    let mut h = FakeHost::github();
    let (code, out, _) = update(&mut h, &["--check"], "0.8.20", Lang::En);
    assert_eq!((code, out.as_str()), (0, "ctop-rs 0.8.20 is up to date (latest release: 0.8.20)\n"));
    assert_eq!(h.requests, vec![format!("GET https://api.github.com/repos/{REPO}/releases/latest")]);
    // limite di 60 richieste all'ora: l'API risponde 403, vale il rinvio
    let mut h = FakeHost::github();
    let limit = br#"{"message":"API rate limit exceeded","documentation_url":"https://docs.github.com/rest"}"#;
    h.api = Some(Ok(HttpReply { status: 403, headers: vec![], body: limit.to_vec() }));
    let (code, out, _) = update(&mut h, &["--check"], "0.8.19", Lang::En);
    assert_eq!(code, 0);
    assert_eq!(out, "a new version of ctop-rs is available: 0.8.19 -> 0.8.20 (run \"ctop-rs update\")\n");
    assert_eq!(h.requests[1], format!("HEAD https://github.com/{REPO}/releases/latest"));
}

#[test]
fn req_169_versions_compared_as_numbers() {
    use std::cmp::Ordering::*;
    assert_eq!(compare_versions("0.8.9", "0.8.10"), Some(Less));
    assert_eq!(compare_versions("v0.9.0", "0.8.99"), Some(Greater));
    assert_eq!(compare_versions("1.0", "1.0.0"), Some(Equal));
    // REQ-225: una pre-release viene prima della sua release, i numeri delle beta si confrontano come numeri
    assert_eq!(compare_versions("0.9.0-rc1", "0.9.0"), Some(Less));
    assert_eq!(compare_versions("0.9.0", "0.9.0-beta1"), Some(Greater));
    assert_eq!(compare_versions("0.9.0-beta1", "0.8.20"), Some(Greater));
    assert_eq!(compare_versions("0.9.0-beta1", "0.9.0-beta2"), Some(Less));
    assert_eq!(compare_versions("0.9.0-beta10", "0.9.0-beta2"), Some(Greater));
    assert_eq!(compare_versions("0.9.0-beta2", "0.9.0-rc1"), Some(Less));
    assert_eq!(compare_versions("0.9.0-beta1", "v0.9.0-beta1"), Some(Equal));
    assert_eq!(compare_versions("0.9.0-beta", "0.9.0-beta1"), Some(Less));
    assert_eq!(compare_versions("0.9.0+abc", "0.9.0"), Some(Equal));
    assert_eq!(compare_versions("dev", "0.8.15"), None);
    assert_eq!(compare_versions("1.2.3.4", "1.2.3"), None);
    assert_eq!(parse_version(""), None);
    assert_eq!(tag_from_url("https://github.com/o/n/releases/tag/v0.8.15"), "0.8.15");
    assert_eq!(tag_from_url("https://github.com/o/n/releases"), "");
}

#[test]
fn req_170_up_to_date_or_newer() {
    let mut h = FakeHost::github();
    let (code, out, err) = update(&mut h, &[], "0.9.0", Lang::En);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "ctop-rs 0.9.0 is up to date (latest release: 0.8.20)\n", ""));
    assert!(h.ran.is_empty());
}

#[test]
fn req_171_check_changes_nothing() {
    let mut h = FakeHost::github();
    let (code, out, _) = update(&mut h, &["--check"], "0.1.0", Lang::En);
    assert_eq!(
        (code, out.as_str()),
        (0, "a new version of ctop-rs is available: 0.1.0 -> 0.8.20 (run \"ctop-rs update\")\n")
    );
    let (code, out, _) = update(&mut h, &["--check"], "dev", Lang::En);
    assert_eq!((code, out.as_str()), (0, "this ctop-rs is a development build (dev); the latest release is 0.8.20\n"));
    assert!(h.ran.is_empty());
}

#[test]
fn req_172_latest_release_not_found() {
    let mut h = FakeHost::github();
    h.api = Some(Err("connection refused".into()));
    h.page = Some(Err("connection refused".into()));
    let (code, out, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, "ctop-rs update: cannot find the latest release: connection refused\n");
}

#[test]
fn req_173_homebrew_and_other_names_are_refused() {
    let mut h = FakeHost::github();
    h.exe = "/opt/homebrew/Cellar/ctop-rs/0.1.0/bin/ctop-rs".into();
    let (code, _, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!(code, 1);
    assert_eq!(err, "ctop-rs update: this ctop-rs was installed by Homebrew: update it with \"brew upgrade\"\n");
    let mut h = FakeHost::github();
    h.exe = "/home/u/bin/ctop-dev".into();
    let (code, _, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "ctop-rs update: the running binary is /home/u/bin/ctop-dev, not ctop-rs: the installer writes /home/u/bin/ctop-rs; rename it or install with --dir\n"
    );
    // su Windows vale anche ctop-rs.exe, con qualunque maiuscola
    let mut h = FakeHost::github();
    h.windows = true;
    h.exe = r"C:\Tools\CTOP-RS.EXE".into();
    assert_eq!(update(&mut h, &[], "0.1.0", Lang::En).0, 0);
}

#[test]
fn req_174_directory_not_writable() {
    let mut h = FakeHost::github();
    h.writable = false;
    let (code, _, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "ctop-rs update: /usr/local/bin is not writable by this user.\nRun it again with the needed permissions:\n  sudo /usr/local/bin/ctop-rs update\n"
    );
    h.windows = true;
    h.exe = r"C:\Program Files\ctop-rs\ctop-rs.exe".into();
    let (_, _, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!(err, "ctop-rs update: C:\\Program Files\\ctop-rs is not writable by this user.\n");
}

#[test]
fn req_175_official_installer_with_the_update_flag() {
    let mut h = FakeHost::github();
    let (code, out, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "updating ctop-rs 0.1.0 -> 0.8.20 in /usr/local/bin\n");
    assert_eq!(h.requests.last().unwrap(), &format!("GET https://raw.githubusercontent.com/{REPO}/master/install.sh"));
    let (name, args, script) = &h.ran[0];
    assert_eq!(name, "install.sh");
    assert_eq!(args, &["--version", "0.8.20", "--dir", "/usr/local/bin"]);
    assert_eq!(script, b"#!/bin/sh\n");
    let (name, args) = installer_command(true, "0.8.20", r"C:\Tools");
    assert_eq!(name, "install.ps1");
    assert_eq!(
        args,
        [
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "{script}",
            "-Version",
            "0.8.20",
            "-Dir",
            r"C:\Tools",
            "-NoPath"
        ]
    );
    // installatore fallito
    let mut h = FakeHost::github();
    h.run_result = Some(Err("exit status: 1".into()));
    let (code, _, err) = update(&mut h, &[], "0.1.0", Lang::En);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        format!("ctop-rs update: install.sh failed: exit status: 1\nReleases: https://github.com/{REPO}/releases\n")
    );
}

#[test]
fn req_176_usage_and_extra_arguments() {
    let usage = format!(
        "usage: ctop-rs update [--check] [--beta] [--install VERSION]\n\nUpdates ctop-rs to the latest GitHub release of {REPO} with the official\ninstaller (install.sh, or install.ps1 on Windows), in place of the\nrunning binary.\n\noptions:\n  --beta\n    \tinclude beta releases (pre-releases)\n  --check\n    \tonly tell whether a newer release exists\n  --install version\n    \tinstall this exact version, also an older one (downgrade)\n"
    );
    let mut h = FakeHost::github();
    assert_eq!(update(&mut h, &["-h"], "0.1.0", Lang::En), (0, String::new(), usage.clone()));
    assert_eq!(update(&mut h, &["now"], "0.1.0", Lang::En), (2, String::new(), usage.clone()));
    let (code, _, err) = update(&mut h, &["--force"], "0.1.0", Lang::En);
    assert_eq!(code, 2);
    assert_eq!(err, format!("flag provided but not defined: -force\n{usage}"));
    assert!(h.requests.is_empty(), "no request before the arguments are valid");
}

#[test]
fn req_220_update_messages_are_translated() {
    let mut h = FakeHost::github();
    let (_, out, _) = update(&mut h, &["--check"], "0.8.20", Lang::It);
    assert_eq!(out, "ctop-rs 0.8.20 è aggiornato (ultima release: 0.8.20)\n");
    let (_, out, _) = update(&mut h, &["--check"], "0.1.0", Lang::It);
    assert_eq!(out, "è disponibile una nuova versione di ctop-rs: 0.1.0 -> 0.8.20 (esegui \"ctop-rs update\")\n");
    let (_, _, err) = update(&mut h, &["-h"], "0.1.0", Lang::It);
    assert!(err.starts_with("uso: ctop-rs update [--check] [--beta] [--install VERSIONE]\n"), "{err}");
}

/// Un elenco dell'API delle release con questi tag, nella forma di GitHub (solo i campi letti).
fn release_list(tags: &[&str]) -> HttpReply {
    let items: Vec<String> = tags
        .iter()
        .map(|t| format!("{{\"url\":\"x\",\"tag_name\": \"v{t}\",\"draft\":false,\"prerelease\":{}}}", t.contains('-')))
        .collect();
    HttpReply { status: 200, headers: vec![], body: format!("[{}]", items.join(",")).into_bytes() }
}

/// Un feed `releases.atom` con questi tag.
fn release_feed(tags: &[&str]) -> HttpReply {
    let entries: String = tags
        .iter()
        .map(|t| format!("<entry><link rel=\"alternate\" type=\"text/html\" href=\"https://github.com/{REPO}/releases/tag/v{t}\"/></entry>"))
        .collect();
    HttpReply { status: 200, headers: vec![], body: format!("<feed>{entries}</feed>").into_bytes() }
}

fn status(code: u16) -> Option<Result<HttpReply, String>> {
    Some(Ok(HttpReply { status: code, headers: vec![], body: Vec::new() }))
}

#[test]
fn req_225_newest_version_and_feed_tags() {
    assert_eq!(newest_version(["0.8.20", "0.9.0-beta1", "0.8.19"]), Some("0.9.0-beta1"));
    assert_eq!(newest_version(["0.9.0-beta2", "0.9.0-beta10", "0.9.0-beta9"]), Some("0.9.0-beta10"));
    assert_eq!(newest_version(["0.9.0-beta3", "0.9.0"]), Some("0.9.0"));
    assert_eq!(newest_version(["nightly", "0.8.20"]), Some("0.8.20"));
    assert_eq!(newest_version(["nightly"]), None);
    let feed = String::from_utf8(release_feed(&["0.9.0-beta1", "0.8.20"]).body).unwrap();
    assert_eq!(tags_from_feed(&feed), ["0.9.0-beta1", "0.8.20"]);
    assert!(tags_from_feed("<feed></feed>").is_empty());
}

#[test]
fn req_225_beta_includes_pre_releases() {
    // con --beta vale la release più alta dell'elenco, pre-release comprese
    let mut h = FakeHost::github();
    h.list = Some(Ok(release_list(&["0.9.0-beta2", "0.9.0-beta10", "0.8.20"])));
    let (code, out, _) = update(&mut h, &["--check", "--beta"], "0.8.20", Lang::En);
    assert_eq!(code, 0);
    assert_eq!(out, "a new version of ctop-rs is available: 0.8.20 -> 0.9.0-beta10 (run \"ctop-rs update --beta\")\n");
    assert_eq!(h.requests, vec![format!("GET https://api.github.com/repos/{REPO}/releases?per_page=100")]);
    // già sulla beta più alta
    let (_, out, _) = update(&mut h, &["--beta"], "0.9.0-beta10", Lang::En);
    assert_eq!(out, "ctop-rs 0.9.0-beta10 is up to date (latest release, betas included: 0.9.0-beta10)\n");
    // la release stabile viene dopo le sue beta
    h.list = Some(Ok(release_list(&["0.9.0", "0.9.0-beta3"])));
    let (_, out, _) = update(&mut h, &["--beta", "--check"], "0.9.0-beta3", Lang::En);
    assert!(out.contains("0.9.0-beta3 -> 0.9.0 "), "{out}");
    // l'installazione usa l'installatore ufficiale con la beta
    let mut h = FakeHost::github();
    h.list = Some(Ok(release_list(&["0.9.0-beta1", "0.8.20"])));
    let (code, out, err) = update(&mut h, &["--beta"], "0.8.20", Lang::En);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "updating ctop-rs 0.8.20 -> 0.9.0-beta1 in /usr/local/bin\n");
    assert_eq!(h.ran[0].1, ["--version", "0.9.0-beta1", "--dir", "/usr/local/bin"]);
}

#[test]
fn req_225_beta_without_pre_releases_and_stable_update_ignores_betas() {
    // senza --beta la beta pubblicata non conta: vale releases/latest
    let mut h = FakeHost::github();
    h.list = Some(Ok(release_list(&["0.9.0-beta1", "0.8.20"])));
    let (_, out, _) = update(&mut h, &["--check"], "0.8.20", Lang::En);
    assert_eq!(out, "ctop-rs 0.8.20 is up to date (latest release: 0.8.20)\n");
    // chi è su una beta non torna indietro con un update normale
    let (code, out, _) = update(&mut h, &[], "0.9.0-beta1", Lang::En);
    assert_eq!((code, out.as_str()), (0, "ctop-rs 0.9.0-beta1 is up to date (latest release: 0.8.20)\n"));
    assert!(h.ran.is_empty());
}

#[test]
fn req_225_beta_falls_back_to_the_feed() {
    let mut h = FakeHost::github();
    h.list = status(403);
    h.feed = Some(Ok(release_feed(&["0.9.0-beta2", "0.9.0-beta1", "0.8.20"])));
    let (code, out, _) = update(&mut h, &["--check", "--beta"], "0.8.20", Lang::En);
    assert_eq!(code, 0);
    assert!(out.contains("0.8.20 -> 0.9.0-beta2"), "{out}");
    assert_eq!(h.requests[1], format!("GET https://github.com/{REPO}/releases.atom"));
    // né API né feed: errore con la causa dell'API
    let mut h = FakeHost::github();
    h.list = Some(Err("timeout".into()));
    h.feed = status(500);
    let (code, out, err) = update(&mut h, &["--beta"], "0.8.20", Lang::En);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, "ctop-rs update: cannot find the latest release, betas included: timeout\n");
}

#[test]
fn req_226_install_an_exact_version_also_older() {
    // downgrade da una beta all'ultima release in Go
    let mut h = FakeHost::github();
    h.tag_page = status(200);
    let (code, out, err) = update(&mut h, &["--install", "0.8.20"], "0.9.0-beta1", Lang::En);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "updating ctop-rs 0.9.0-beta1 -> 0.8.20 in /usr/local/bin\n");
    assert_eq!(h.requests[0], format!("HEAD https://github.com/{REPO}/releases/tag/v0.8.20"));
    assert_eq!(h.ran[0].1, ["--version", "0.8.20", "--dir", "/usr/local/bin"]);
    // anche nella forma --install=v0.8.19
    let mut h = FakeHost::github();
    h.tag_page = status(200);
    let (code, out, _) = update(&mut h, &["--install=v0.8.19"], "0.8.20", Lang::En);
    assert_eq!((code, out.as_str()), (0, "updating ctop-rs 0.8.20 -> 0.8.19 in /usr/local/bin\n"));
    // la stessa versione: niente da fare
    let mut h = FakeHost::github();
    h.tag_page = status(200);
    let (code, out, _) = update(&mut h, &["--install", "0.8.20"], "0.8.20", Lang::En);
    assert_eq!((code, out.as_str()), (0, "ctop-rs 0.8.20 is already installed\n"));
    assert!(h.ran.is_empty());
}

#[test]
fn req_226_install_errors() {
    let releases = format!("Releases: https://github.com/{REPO}/releases\n");
    // release che non esiste
    let mut h = FakeHost::github();
    h.tag_page = status(404);
    let (code, out, err) = update(&mut h, &["--install", "9.9.9"], "0.8.20", Lang::En);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, format!("ctop-rs update: cannot find release 9.9.9: no such release\n{releases}"));
    assert!(h.ran.is_empty());
    // non è un numero di versione: nessuna richiesta
    let mut h = FakeHost::github();
    let (code, _, err) = update(&mut h, &["--install", "pippo"], "0.8.20", Lang::En);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        format!(
            "ctop-rs update: cannot find release pippo: \"pippo\" is not a version number (e.g. 0.8.20 or 0.9.0-beta1)\n{releases}"
        )
    );
    assert!(h.requests.is_empty());
    // senza valore, o insieme a --check o --beta: uso e codice 2
    let (code, _, err) = update(&mut h, &["--install"], "0.8.20", Lang::En);
    assert_eq!(code, 2);
    assert!(err.starts_with("flag needs an argument: -install\nusage: "), "{err}");
    let (code, _, err) = update(&mut h, &["--install", "0.8.19", "--beta"], "0.8.20", Lang::En);
    assert_eq!(code, 2);
    assert!(err.starts_with("ctop-rs update: --install cannot be used with --check or --beta\nusage: "), "{err}");
    assert!(h.requests.is_empty());
    // in italiano
    let mut h = FakeHost::github();
    h.tag_page = status(404);
    let (_, _, err) = update(&mut h, &["--install", "9.9.9"], "0.8.20", Lang::It);
    assert!(err.starts_with("ctop-rs update: impossibile trovare la release 9.9.9: la release non esiste\n"), "{err}");
}
