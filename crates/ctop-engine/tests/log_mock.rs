//! I log e le azioni del connettore `mock` (REQ-16) con la vista log e il menu del nucleo (capitoli 4 e 5).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use ctop_core::app::{Effect, Key};
use ctop_core::clock::FakeClock;
use ctop_core::engine::{ActionError, Connector, EngineEvent, LogEvent, LogRequest, cursor_of};
use ctop_core::i18n::Lang;
use ctop_core::screens::log::{Matcher, SearchMode};
use ctop_core::testkit::{Harness, for_each_lang, row_text};
use ctop_engine::mock::{MOCK_LOG_LINE, MockConnector};

fn mock() -> (MockConnector, Arc<FakeClock>) {
    let clock = Arc::new(FakeClock::new(21, 14, 5, "CET"));
    (MockConnector::new(3, clock.clone()), clock)
}

#[test]
fn req_16_mock_log_gets_a_line_every_250_ms() {
    let (mut m, clock) = mock();
    let id = m.containers().unwrap()[0].id.clone();
    clock.advance(Duration::from_secs(60));
    let mut logs = m.logs(&id);
    let mut stream = logs.follow(20, Arc::new(AtomicBool::new(false))).unwrap();
    let first: Vec<_> = (0..20).map(|_| stream.next_line().unwrap()).collect();
    assert!(first.iter().all(|l| l.text == MOCK_LOG_LINE));
    assert_eq!(first[1].nanos - first[0].nanos, 250_000_000, "una riga ogni 250 ms");
    clock.advance(Duration::from_millis(250));
    let next = stream.next_line().unwrap();
    assert_eq!(next.nanos - first[19].nanos, 250_000_000, "la riga nuova arriva dopo 250 ms");
    // 240 righe in un minuto: pagine di 200 senza salti né ripetizioni
    let cur = cursor_of(first.iter(), false).unwrap();
    let page = logs.older(Some(cur), Some(20)).unwrap();
    assert_eq!(page.lines.len(), 200);
    assert!(page.more);
    assert_eq!(page.lines.last().unwrap().nanos + 250_000_000, first[0].nanos);
    let head = logs.newer(None).unwrap();
    assert_eq!(head.lines.len(), 200);
    let m2 = Matcher::new(SearchMode::Base, "cura ob").unwrap().unwrap();
    assert!(logs.find_older(cur, &m2).unwrap().is_some());
}

#[test]
fn req_16_mock_log_view_and_actions_on_screen() {
    for_each_lang(|lang| {
        let (mut m, clock) = mock();
        clock.advance(Duration::from_secs(30));
        let list = m.containers().unwrap();
        let mut h = Harness::connected(lang, list);
        h.key(Key::Char('l'));
        let (view, id) = match h.effects.last() {
            Some(Effect::LogOpen { view, id, tail }) => {
                assert_eq!(*tail, 20);
                (*view, id.clone())
            }
            other => panic!("{other:?}"),
        };
        let mut logs = m.logs(&id);
        let mut stream = logs.follow(20, Arc::new(AtomicBool::new(false))).unwrap();
        let lines: Vec<_> = (0..20).map(|_| stream.next_line().unwrap()).collect();
        h.engine(EngineEvent::Log { view, event: LogEvent::Lines(lines) });
        let buf = h.render(120, 30);
        ctop_core::testkit::assert_shows(&buf, "Cura ob pro qui tibi inveni");
        // salendo si carica la pagina precedente dal mock
        for _ in 0..100 {
            if matches!(h.effects.last(), Some(Effect::LogLoad { .. })) {
                break;
            }
            h.key(Key::Up);
        }
        let Some(Effect::LogLoad { job, request: LogRequest::Older { before, skip }, .. }) = h.effects.last().cloned()
        else {
            panic!("{:?}", h.effects.last())
        };
        let page = logs.older(before, skip).unwrap();
        assert_eq!(page.lines.len(), 100, "30 secondi: 120 righe, 20 già caricate");
        h.engine(EngineEvent::Log { view, event: LogEvent::Page { job, result: Ok(page) } });
        assert_eq!(h.app.log.as_ref().unwrap().lines.len(), 120);
        // le azioni rispondono action not implemented
        h.key(Key::Char('q'));
        let request = ctop_core::engine::ActionRequest::Action(ctop_core::engine::ContainerAction::Restart);
        let result = m.action(&id, &request);
        assert_eq!(result, Err(ActionError::NotImplemented));
        h.engine(EngineEvent::ActionDone { id, request, result });
        let buf = h.render(120, 30);
        let text = if lang == Lang::En { "action not implemented" } else { "azione non implementata" };
        assert!(row_text(&buf, 27).contains(text));
    });
}
