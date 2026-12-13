//! Capitolo 5, selezione del testo e `Esc` un livello alla volta (REQ-111 - REQ-114), nelle due lingue
//! (REQ-224).

mod comune_log;

use comune_log::*;
use ctop_core::app::{Effect, Key};
use ctop_core::i18n::Lang;
use ctop_core::screens::Screen;
use ctop_core::screens::log::{KEYS_SELECT, KEYS_SELECT_SEARCH};
use ctop_core::testkit::{cells_text, for_each_lang};

#[test]
fn req_111_selection_mode_status_and_keys() {
    for_each_lang(|lang| {
        for k in [Key::Click, Key::Char('s'), Key::Ctrl('s')] {
            let mut log = log_of(100);
            let mut h = open(lang, &mut log);
            press(&mut h, &mut log, k);
            assert!(view(&h).selecting, "{k:?}");
            assert!(!h.app.wants_mouse(true), "il mouse va al terminale");
            let st = it_en(
                lang,
                "SELECTION: drag with the mouse to select, the terminal copies",
                "SELEZIONE: trascina con il mouse per selezionare, copia il terminale",
            );
            assert_eq!(status(&h), st);
        }
        let mut log = log_of(100);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Char('s'));
        let labels: Vec<&str> = if lang == Lang::En {
            vec!["Back", "Back", "Search", "Page up", "Page down", "Start of log", "Newest lines", "Close", "Close"]
        } else {
            vec![
                "Indietro",
                "Indietro",
                "Cerca",
                "Pagina su",
                "Pagina giù",
                "Inizio del log",
                "Righe recenti",
                "Chiudi",
                "Chiudi",
            ]
        };
        let buf = h.render(W, H);
        let cw = W / 5;
        for (i, ((key, _), label)) in KEYS_SELECT.iter().zip(labels).enumerate() {
            let (x, y) = ((i / 2) as u16 * cw, H - 2 + (i % 2) as u16);
            assert_eq!(cells_text(&buf, x, y, cw - 1).trim_end(), format!("{key} {label}"));
        }
        // con una ricerca attiva: la ricerca nella riga di stato e i suoi tasti prima
        press_all(&mut h, &mut log, &[Key::Char('s'), Key::Ctrl('f')]);
        type_in(&mut h, &mut log, "line 9");
        press_all(&mut h, &mut log, &[Key::Enter, Key::Char('s')]);
        let st = status(&h);
        let search = it_en(lang, "   Search [Base]: \"line 9\"", "   Ricerca [Base]: \"line 9\"");
        assert!(st.ends_with(search), "{st}");
        let keys = ctop_core::screens::log::current_keys(view(&h));
        let expected: Vec<&str> = KEYS_SELECT_SEARCH.iter().chain(KEYS_SELECT.iter()).map(|(k, _)| *k).collect();
        assert_eq!(keys.iter().map(|(k, _)| *k).collect::<Vec<_>>(), expected);
    });
}

#[test]
fn req_112_keys_in_selection_mode() {
    for_each_lang(|lang| {
        let mut log = log_of(1000);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Char('s'));
        // gli altri tasti non fanno nulla, anche le scorciatoie di copia
        for k in [Key::Insert, Key::Char('x'), Key::Enter, Key::Tab, Key::Char('z')] {
            press(&mut h, &mut log, k);
            assert!(matches!(h.app.screen, Screen::Log { .. }), "{k:?} non chiude la vista");
        }
        // scorrimento e t come nel modo normale
        let before = shown(&h);
        press_all(&mut h, &mut log, &[Key::PageUp, Key::Char('k')]);
        assert_ne!(shown(&h), before);
        press(&mut h, &mut log, Key::Char('t'));
        assert!(view(&h).stamps);
        // s, Ctrl+S, Esc, Ctrl+C tornano al modo normale
        press(&mut h, &mut log, Key::Char('s'));
        assert!(!view(&h).selecting);
        for k in [Key::Char('s'), Key::Ctrl('s'), Key::Esc, Key::Ctrl('c')] {
            press(&mut h, &mut log, Key::Char('s'));
            assert!(view(&h).selecting);
            press(&mut h, &mut log, k);
            assert!(!view(&h).selecting, "{k:?}");
            assert!(matches!(h.app.screen, Screen::Log { .. }));
        }
        // q, ←, → chiudono la vista
        for k in [Key::Char('q'), Key::Left, Key::Right] {
            let mut h = open(lang, &mut log);
            press_all(&mut h, &mut log, &[Key::Char('s'), k]);
            assert_eq!(h.app.screen, Screen::List, "{k:?}");
        }
        // i tasti della ricerca funzionano
        let mut h = open(lang, &mut log);
        press_all(&mut h, &mut log, &[Key::Char('s'), Key::Char('/')]);
        assert!(view(&h).prompt.is_some());
    });
}

#[test]
fn req_113_ctrl_s_and_click_with_the_field_open() {
    let mut log = log_of(100);
    let mut h = open(Lang::En, &mut log);
    press(&mut h, &mut log, Key::Ctrl('f'));
    type_in(&mut h, &mut log, "ab");
    press(&mut h, &mut log, Key::Ctrl('s'));
    assert!(view(&h).selecting && view(&h).prompt.is_some(), "selezione con il campo aperto");
    press(&mut h, &mut log, Key::Ctrl('s'));
    assert!(!view(&h).selecting && view(&h).prompt.is_some(), "Ctrl+S di nuovo: modo normale");
    press(&mut h, &mut log, Key::Click);
    assert!(view(&h).selecting && view(&h).prompt.is_some());
    assert_eq!(view(&h).prompt.as_ref().unwrap().query, "ab", "il testo resta");
}

#[test]
fn req_114_esc_goes_back_one_level_at_a_time() {
    for k in [Key::Esc, Key::Ctrl('c')] {
        let mut log = log_of(100);
        let mut h = open(Lang::En, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 9");
        press_all(&mut h, &mut log, &[Key::Enter, Key::Char('s'), Key::Ctrl('f')]);
        type_in(&mut h, &mut log, "x");
        assert!(view(&h).prompt.is_some() && view(&h).selecting, "campo aperto dalla selezione");
        press(&mut h, &mut log, k);
        assert!(view(&h).prompt.is_none() && view(&h).selecting, "{k:?}: prima il campo");
        press(&mut h, &mut log, k);
        assert!(!view(&h).selecting, "poi la selezione");
        // la ricerca del campo chiuso è stata annullata: se ne attiva una e si torna indietro
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 9");
        press(&mut h, &mut log, Key::Enter);
        assert!(view(&h).search.is_some());
        press(&mut h, &mut log, k);
        assert!(view(&h).search.is_none(), "poi la ricerca");
        let out = h.key(k);
        assert!(matches!(out[..], [Effect::LogClose { .. }]), "solo alla fine la vista");
        assert_eq!(h.app.screen, Screen::List);
    }
}
