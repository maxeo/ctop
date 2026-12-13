//! L'eseguibile vero: testi, flussi e codici di uscita prima dell'interfaccia (REQ-14, REQ-157 - REQ-160,
//! REQ-209, REQ-212, REQ-220) e file di configurazione letto all'avvio (REQ-165).

use std::path::PathBuf;
use std::process::{Command, Output};

fn temp_home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctop-rs-cli-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Esegue il programma con un ambiente pulito: HOME in una cartella temporanea, lingua inglese.
fn ctop(name: &str, args: &[&str], extra_env: &[(&str, &str)]) -> Output {
    let home = temp_home(name);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ctop-rs"));
    cmd.args(args).env_clear().env("HOME", &home).env("CTOP_LANG", "en");
    if let Ok(root) = std::env::var("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).replace("\r\n", "\n")
}

#[test]
fn req_14_invalid_connector_stderr_exit_1_terminal_untouched() {
    let out = ctop("c14", &["-connector", "pippo"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "error: invalid connector type \"pippo\"\n");
    assert!(out.stdout.is_empty(), "nessuna sequenza del terminale sull'uscita standard");
}

#[test]
fn req_157_version() {
    let out = ctop("c157", &["-v"], &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), format!("ctop-rs version {}, build dev\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn req_158_help() {
    let out = ctop("c158", &["--h"], &[]);
    assert_eq!(out.status.code(), Some(0));
    let s = text(&out.stdout);
    assert!(s.starts_with("ctop-rs - interactive container viewer\n\nusage: ctop-rs [options]\n"));
    assert!(s.ends_with("\navailable connectors: docker, mock, podman\n"));
}

#[test]
fn req_159_invalid_sort_field() {
    let out = ctop("c159", &["-s", "nope"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "invalid sort field: nope\n");
}

#[test]
fn req_160_unknown_option_exit_2() {
    let out = ctop("c160", &["--bogus"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("flag provided but not defined: -bogus\nUsage of ctop-rs:\n"));
}

#[test]
fn req_209_req_220_language_from_ctop_lang_translates_help() {
    let out = ctop("c209", &["-h"], &[("CTOP_LANG", "it_IT.UTF-8")]);
    assert!(text(&out.stdout).starts_with("ctop-rs - visualizzatore interattivo dei container\n"));
}

#[test]
fn req_209_req_165_language_from_config_file() {
    let home = temp_home("c165");
    std::fs::write(home.join(".ctop"), "[options]\n  lang = \"it\"\n").unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ctop-rs"));
    let out = cmd.args(["-s", "x"]).env_clear().env("HOME", &home).env("CTOP_LANG", "en").output().unwrap();
    assert_eq!(text(&out.stderr), "campo di ordinamento non valido: x\n", "il file viene prima di CTOP_LANG");
}

#[test]
fn req_212_invalid_language_option() {
    let out = ctop("c212", &["-lang", "xx"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stderr), "invalid language: xx (available: en, it)\n");
}
