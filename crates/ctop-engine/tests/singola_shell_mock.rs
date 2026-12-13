//! La vista singola e la shell sul connettore `mock` (capitoli 6 e 7): niente dettagli (REQ-146), storici
//! dalle letture del connettore (REQ-117, REQ-124), shell rifiutata con la causa nella riga di stato (REQ-155).

use std::sync::Arc;
use std::time::Duration;

use ctop_core::app::{Effect, Input, Key};
use ctop_core::clock::FakeClock;
use ctop_core::engine::{Connector, EngineEvent, ShellError, ShellTty};
use ctop_core::i18n::Lang;
use ctop_core::model::State;
use ctop_core::screens::Screen;
use ctop_core::testkit::{Harness, assert_shows, for_each_lang};
use ctop_engine::mock::{MOCK_HOST_CPUS, MockConnector, SHELL_NOT_IMPLEMENTED};

/// Un terminale finto: la shell rifiutata non deve mai prenderlo.
struct NoTty;

impl ShellTty for NoTty {
    fn begin(&mut self) -> std::io::Result<()> {
        panic!("lo schermo non va lasciato a una shell rifiutata")
    }
    fn size(&self) -> (u16, u16) {
        (80, 24)
    }
    fn term(&self) -> Option<String> {
        None
    }
    fn read_input(&mut self, _buf: &mut [u8], _wait: Duration) -> std::io::Result<usize> {
        Ok(0)
    }
    fn write_output(&mut self, _data: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
    fn take_resize(&mut self) -> Option<(u16, u16)> {
        None
    }
}

fn mock() -> (MockConnector, Arc<FakeClock>) {
    let clock = Arc::new(FakeClock::new(21, 14, 5, "CET"));
    (MockConnector::new(3, clock.clone()), clock)
}

#[test]
fn req_146_req_117_single_view_on_the_mock_connector() {
    for_each_lang(|lang| {
        let (mut m, clock) = mock();
        let list = m.containers().unwrap();
        let running = list.iter().find(|c| c.state == State::Running).unwrap().clone();
        assert!(m.details(&running.id).unwrap().is_none(), "il mock non fornisce i dettagli");
        assert_eq!(running.metrics.cpus, MOCK_HOST_CPUS);
        assert!(running.env.iter().any(|(k, _)| k == "PATH"));
        let mut h = Harness::connected(lang, list);
        h.app.list.selected = Some(running.id.clone());
        h.key(Key::Char('o'));
        h.engine(EngineEvent::Details {
            id: running.id.clone(),
            result: m.details(&running.id).map(|d| d.map(Box::new)),
        });
        for _ in 0..5 {
            clock.advance(Duration::from_secs(1));
            let list = m.containers().unwrap();
            h.engine(EngineEvent::Containers(list));
        }
        let still_running = h.app.containers.iter().any(|c| c.id == running.id && c.state == State::Running);
        let v = h.app.single.as_ref().unwrap();
        assert_eq!(v.history.has_data(), still_running);
        h.keys(&[Key::Enter, Key::Enter]);
        // immagine vuota nel mock: la riga non compare (REQ-135), restano 10 righe
        assert_shows(
            &h.render(120, 40),
            if lang == Lang::It { "Dettagli Container (10)" } else { "Container details (10)" },
        );
    });
}

#[test]
fn req_155_the_mock_refuses_the_shell_with_its_cause() {
    for_each_lang(|lang| {
        let (mut m, _) = mock();
        let list = m.containers().unwrap();
        let id = list[0].id.clone();
        let mut h = Harness::connected(lang, list);
        h.app.list.selected = Some(id.clone());
        let out = h.key(Key::Char('e'));
        let Some(Effect::Shell { command, .. }) = out.first().cloned() else { panic!("shell attesa: {out:?}") };
        let result = m.shell(&id).run(&command, &mut NoTty);
        assert_eq!(result, Err(ShellError::Refused(SHELL_NOT_IMPLEMENTED.to_string())));
        let out = h.app.update(Input::ShellDone {
            id: id.clone(),
            command,
            result: Err(ShellError::Refused(SHELL_NOT_IMPLEMENTED.into())),
        });
        assert!(out.is_empty());
        assert_eq!(h.app.screen, Screen::Menu { id });
        h.key(Key::Esc);
        let text = h.app.active_status().map(|s| s.text.clone()).unwrap();
        let expected = if lang == Lang::It {
            "impossibile aprire una shell: exec not implemented"
        } else {
            "cannot open a shell: exec not implemented"
        };
        assert_eq!(text, expected);
    });
}
