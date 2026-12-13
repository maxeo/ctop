//! REQ-206: log con e senza TTY e shell con l'API exec, sulle risposte registrate di Docker 29 e di Podman
//! 4.9 (rootful e rootless).

mod comune_motore;

use std::io;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use comune_motore::{ENGINES, Replay, ids, recorded};
use ctop_core::engine::{LogSource, ShellCommand, ShellError, ShellExec, ShellTty};
use ctop_engine::api::EngineApi;
use ctop_engine::api::exec::ApiShell;
use ctop_engine::api::logs::EngineLogs;

fn api(r: &Replay) -> EngineApi {
    EngineApi::new(Arc::new(r.clone()))
}

#[test]
fn req_206_req_82_logs_without_tty_have_no_headers_nor_ansi() {
    for engine in ENGINES {
        let (id, _) = ids(engine);
        let r = Replay::engine(engine);
        let page = EngineLogs::new(api(&r), &id).older(None, None).unwrap();
        assert!(page.lines.len() > 5, "{engine}");
        for l in &page.lines {
            assert!(l.text.starts_with("riga ") || l.text.starts_with("errore "), "{engine}: {:?}", &page.lines[..3]);
            assert!(!l.text.contains('\u{1b}') && !l.text.contains('\0'), "{engine}: {:?}", l.text);
            assert!(l.stamp.starts_with("2026-12-13 11:"), "{engine}: {}", l.stamp);
        }
        // standard output ed errore standard insieme
        assert!(page.lines.iter().any(|l| l.text.starts_with("errore ")));
        assert!(page.lines.iter().any(|l| l.text.starts_with("riga ")));
        assert!(
            r.seen().iter().any(|q| q.contains("timestamps=1") && q.contains("stdout=1") && q.contains("stderr=1"))
        );
    }
}

#[test]
fn req_206_req_81_logs_with_tty_and_follow() {
    for engine in ENGINES {
        let (id, tty) = ids(engine);
        let r = Replay::engine(engine);
        let page = EngineLogs::new(api(&r), &tty).older(None, None).unwrap();
        assert!(!page.lines.is_empty(), "{engine}");
        assert!(page.lines.iter().all(|l| l.text.starts_with("tty ")), "{engine}: {:?}", page.lines);
        // le ultime righe e poi le nuove: il flusso registrato resta aperto, `stop` lo chiude
        let stop = Arc::new(AtomicBool::new(false));
        let mut s = EngineLogs::new(api(&r), &id).follow(20, stop.clone()).unwrap();
        let first = s.next_line().unwrap();
        assert!(first.text.starts_with("riga ") || first.text.starts_with("errore "), "{engine}: {first:?}");
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        while s.next_line().is_some() {}
        assert!(r.seen().iter().any(|q| q.contains("follow=1") && q.contains("tail=20")), "{engine}");
    }
}

#[test]
fn req_206_req_87_req_90_pages_before_and_after_a_cursor() {
    let (id, _) = ids("docker");
    let r = Replay::engine("docker");
    let mut logs = EngineLogs::new(api(&r), &id);
    let all = logs.older(None, None).unwrap().lines;
    let mid = &all[all.len() / 2];
    let cur = ctop_core::engine::LogCursor { nanos: mid.nanos, same: 1 };
    let before = logs.older(Some(cur), None).unwrap();
    assert_eq!(before.lines.last().unwrap(), &all[all.len() / 2 - 1]);
    let after = logs.newer(Some(cur)).unwrap();
    assert_eq!(after.lines.first().unwrap(), &all[all.len() / 2 + 1]);
    assert!(r.seen().iter().any(|q| q.contains("&since=")), "newer reads from the second of the cursor");
}

/// Un terminale finto: la tastiera non scrive nulla, lo schermo raccoglie l'uscita.
#[derive(Default)]
struct FakeTty {
    began: bool,
    out: Vec<u8>,
}

impl ShellTty for FakeTty {
    fn begin(&mut self) -> io::Result<()> {
        self.began = true;
        Ok(())
    }
    fn size(&self) -> (u16, u16) {
        (80, 24)
    }
    fn term(&self) -> Option<String> {
        Some("xterm".into())
    }
    fn read_input(&mut self, _buf: &mut [u8], wait: Duration) -> io::Result<usize> {
        std::thread::sleep(wait.min(Duration::from_millis(1)));
        Ok(0)
    }
    fn write_output(&mut self, data: &[u8]) -> io::Result<()> {
        self.out.extend_from_slice(data);
        Ok(())
    }
    fn take_resize(&mut self) -> Option<(u16, u16)> {
        None
    }
}

#[test]
fn req_206_req_153_shell_through_the_exec_api() {
    for engine in ENGINES {
        let (id, _) = ids(engine);
        let r = Replay::engine(engine);
        r.on("POST", &format!("/containers/{id}/exec"), recorded(engine, "exec-crea"));
        r.on("POST", "/exec/", recorded(engine, "exec-avvia"));
        r.on("GET", "/exec/", recorded(engine, "exec-esito"));
        let mut shell = ApiShell { api: api(&r), id: id.clone() };
        let cmd = ShellCommand { argv: vec!["sh".into(), "-c".into(), "echo ciao; exit 3".into()], name: "sh".into() };
        let mut tty = FakeTty::default();
        let code = shell.run(&cmd, &mut tty).unwrap();
        assert!(tty.began, "{engine}");
        assert_eq!(String::from_utf8_lossy(&tty.out), "ciao\r\n", "{engine}");
        assert_eq!(code, 3, "{engine}");
        let seen = r.seen();
        assert!(seen.iter().any(|q| q.starts_with("POST /exec/") && q.contains("/resize?h=24&w=80")), "{seen:?}");
    }
}

#[test]
fn req_206_req_155_refused_exec_does_not_take_the_screen() {
    for engine in ENGINES {
        let r = Replay::engine(engine);
        r.on("POST", "/containers/ctop-rs-non-esiste/exec", recorded(engine, "exec-fermo"));
        let mut shell = ApiShell { api: api(&r), id: "ctop-rs-non-esiste".into() };
        let cmd = ShellCommand { argv: vec!["sh".into()], name: "sh".into() };
        let mut tty = FakeTty::default();
        let err = shell.run(&cmd, &mut tty).unwrap_err();
        let ShellError::Refused(cause) = err else { panic!() };
        assert!(cause.contains("ctop-rs-non-esiste"), "{engine}: {cause}");
        assert!(!tty.began);
    }
}
