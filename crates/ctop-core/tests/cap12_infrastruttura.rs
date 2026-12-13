//! Capitolo 12, infrastruttura delle verifiche (REQ-205, REQ-207, REQ-224): il terminale simulato regge
//! tutte le dimensioni in tutte le lingue, e gli aiuti leggono testi e colori delle celle.

use ctop_core::engine::EngineEvent;
use ctop_core::i18n::Lang;
use ctop_core::testkit::{Harness, SCREEN_SIZES, assert_shows, bg_at, fg_at, find_text, for_each_lang, row_text};
use ratatui::style::Color;

#[test]
fn req_207_req_224_every_size_in_every_language_renders_without_errors() {
    for_each_lang(|lang| {
        let mut h = Harness::new(lang);
        for (w, hgt) in SCREEN_SIZES {
            let buf = h.render(w, hgt);
            assert_eq!((buf.area.width, buf.area.height), (w, hgt));
        }
        h.engine(EngineEvent::Connected);
        h.tick(1);
        for (w, hgt) in SCREEN_SIZES {
            let _ = h.render(w, hgt);
        }
    });
}

#[test]
fn req_207_testkit_reads_text_and_colors_of_cells() {
    let mut h = Harness::new(Lang::En);
    h.engine(EngineEvent::Connected);
    let buf = h.render(80, 24);
    let (x, y) = assert_shows(&buf, "ctop-rs - 21:14:05 CET");
    assert_eq!((x, y), (2, 0));
    assert_eq!(fg_at(&buf, x, y), Color::Black);
    assert_eq!(bg_at(&buf, 0, 0), Color::White, "intestazione su sfondo bianco");
    assert_eq!(find_text(&buf, "v0.1.0"), Some((70, 0)), "la versione finisce 4 colonne prima del bordo");
    assert_eq!(row_text(&buf, 0).chars().count(), 80);
}

#[test]
fn req_205_program_runs_without_an_engine_through_the_core() {
    // Il nucleo si prova senza motore: gli eventi arrivano dal test, come li manderebbe il connettore mock.
    let mut h = Harness::with_settings(Lang::It, Default::default(), "mock");
    h.engine(EngineEvent::Attempting { endpoint: "mock".into() });
    h.engine(EngineEvent::Connected);
    assert!(h.app.connect.is_connected());
}
