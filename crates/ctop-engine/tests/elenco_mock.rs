//! L'elenco (capitoli 2 e 3) alimentato dal connettore `mock` (REQ-16, REQ-205): 20 container, aggiornamenti
//! ogni secondo e cambi di stato ogni 15 secondi che compaiono senza intervento (REQ-20).

use std::sync::Arc;
use std::time::Duration;

use ctop_core::app::Key;
use ctop_core::clock::FakeClock;
use ctop_core::engine::Connector;
use ctop_core::i18n::Lang;
use ctop_core::testkit::{Harness, assert_shows, for_each_lang};
use ctop_engine::mock::MockConnector;

#[test]
fn req_16_req_20_req_205_list_on_the_mock_connector_updates_by_itself() {
    for_each_lang(|lang| {
        let clock = Arc::new(FakeClock::new(21, 14, 5, "CET"));
        let mut mock = MockConnector::new(7, clock.clone());
        let mut h = Harness::connected(lang, mock.containers().unwrap());
        let count = if lang == Lang::En { "20 containers" } else { "20 container" };
        assert_shows(&h.render(120, 30), count);
        let first = h.selected_name().unwrap();
        assert_eq!(h.shown_names()[0], first, "all'avvio è selezionata la prima riga");
        let before: Vec<_> = h.app.containers.iter().map(|c| (c.state.clone(), c.metrics)).collect();
        for _ in 0..30 {
            clock.advance(Duration::from_secs(1));
            h.tick(1);
            h.containers(mock.containers().unwrap());
        }
        let after: Vec<_> = h.app.containers.iter().map(|c| (c.state.clone(), c.metrics)).collect();
        assert_ne!(before, after, "metriche e stati cambiano senza toccare nulla");
        h.keys(&[Key::Char('s'), Key::Up, Key::Enter, Key::Char('c'), Key::Enter, Key::Esc]);
        let _ = h.render(80, 24);
        assert_eq!(h.app.settings.sort_field, "pids");
    });
}
