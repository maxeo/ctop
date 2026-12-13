//! Capitolo 10, segreti oscurati e registro di debug (REQ-193 - REQ-199). Socket, porta TCP e file del
//! registro sono provati in `crates/ctop-rs/src/runtime/debug_server.rs` e `crates/ctop-rs/tests/cli.rs`.

use std::io;
use std::sync::{Arc, Mutex};

use ctop_core::debuglog::{DebugLog, Level, RING_SIZE, dump_container, format_line};
use ctop_core::model::{Container, State};
use ctop_core::redact::{REDACTED, redact, redact_pairs};

#[test]
fn req_193_secret_names_are_redacted_case_insensitive() {
    for name in [
        "MYSQL_PASSWORD",
        "db_passwd",
        "Secret_Key",
        "GITHUB_TOKEN",
        "api_key",
        "APIKEY",
        "AWS_ACCESS_KEY_ID",
        "accesskey",
        "private_key",
        "PRIVATEKEY",
        "credentials",
        "basicauth",
        "SENTRY_DSN",
        "ssl_cert",
        "COOKIE_DOMAIN",
        "jwt_signing",
    ] {
        assert_eq!(redact(name, "value"), REDACTED, "{name}");
    }
    assert_eq!(redact("PATH", "/usr/bin"), "/usr/bin");
}

#[test]
fn req_193_credentials_in_url_are_redacted_whatever_the_name() {
    assert_eq!(redact("DATABASE_URL", "postgres://nc:s3cret@db:5432/nc"), REDACTED);
    assert_eq!(redact("UPSTREAM", "https://example.org/path"), "https://example.org/path");
    assert_eq!(redact("UPSTREAM", "https://user@example.org"), "https://user@example.org");
}

#[test]
fn req_193_empty_value_stays_empty() {
    assert_eq!(redact("PASSWORD", ""), "");
}

#[test]
fn req_194_req_198_debug_dump_of_container_has_redacted_env_and_labels() {
    let mut c = Container::new(&"a".repeat(64), "/web", State::Running);
    c.env = vec![("PASSWORD".into(), "hunter2".into()), ("TZ".into(), "Europe/Rome".into())];
    c.labels = vec![("traefik.http.middlewares.auth.basicauth.users".into(), "admin:$apr1$x".into())];
    let dump = dump_container(&c);
    assert!(!dump.contains("hunter2"));
    assert!(!dump.contains("$apr1$"));
    assert!(dump.contains("Europe/Rome"));
    assert!(dump.contains("name=web"));
    assert_eq!(redact_pairs(&c.env)[0].1, REDACTED);
}

#[test]
fn req_198_line_format_with_four_letter_levels() {
    assert_eq!(format_line("21:14:05.123", Level::Debug, "x"), "21:14:05.123 ▶ DEBU x");
    assert_eq!(format_line("21:14:05.123", Level::Info, "x"), "21:14:05.123 ▶ INFO x");
    assert_eq!(format_line("21:14:05.123", Level::Warn, "x"), "21:14:05.123 ▶ WARN x");
    assert_eq!(format_line("21:14:05.123", Level::Error, "x"), "21:14:05.123 ▶ ERRO x");
}

#[derive(Clone, Default)]
struct SharedFile(Arc<Mutex<Vec<u8>>>);

impl io::Write for SharedFile {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn time() -> Box<dyn Fn() -> String + Send + Sync> {
    Box::new(|| "10:00:00.000".to_string())
}

#[test]
fn req_195_listener_gets_last_1024_messages_then_new_ones_then_end() {
    let log = DebugLog::new(true, time(), None);
    for i in 0..1100 {
        log.log(Level::Debug, &format!("m{i}"));
    }
    let rx = log.subscribe();
    log.log(Level::Info, "new");
    log.close();
    let got: Vec<String> = rx.iter().collect();
    assert_eq!(got.len(), RING_SIZE + 1);
    assert_eq!(got[0], "10:00:00.000 ▶ DEBU m76");
    assert_eq!(got.last().unwrap(), "10:00:00.000 ▶ INFO new");
}

#[test]
fn req_197_without_debug_file_gets_info_not_debug() {
    let file = SharedFile::default();
    let log = DebugLog::new(false, time(), Some(Box::new(file.clone())));
    log.log(Level::Debug, "hidden");
    log.log(Level::Info, "shown");
    let text = String::from_utf8(file.0.lock().unwrap().clone()).unwrap();
    assert_eq!(text, "10:00:00.000 ▶ INFO shown\n");
    let file = SharedFile::default();
    let log = DebugLog::new(true, time(), Some(Box::new(file.clone())));
    log.log(Level::Debug, "detail");
    assert!(String::from_utf8(file.0.lock().unwrap().clone()).unwrap().contains("DEBU detail"));
}
