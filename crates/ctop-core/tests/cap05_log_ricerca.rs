//! Capitolo 5, ricerca nella vista log (REQ-99 - REQ-110), nelle due lingue (REQ-224). Il log in memoria ha
//! 1000 righe `line <i>`; le righe multiple di 100 contengono anche `ERROR disk <i>`.

mod comune_log;

use comune_log::*;
use ctop_core::app::Key;
use ctop_core::engine::LogRequest;
use ctop_core::i18n::Lang;
use ctop_core::screens::Screen;
use ctop_core::screens::log::{KEYS_PROMPT, KEYS_SEARCH, SearchMode};
use ctop_core::testkit::{Harness, MemLog, bg_at, cells_text, fg_at, find_text, for_each_lang, numbered_lines};
use ratatui::style::Color;

fn error_log() -> MemLog {
    MemLog::new(numbered_lines(1000, |i| {
        if i % 100 == 0 { format!("line {i} ERROR disk {i}") } else { format!("line {i} ok") }
    }))
}

fn mode_name(lang: Lang, m: SearchMode) -> &'static str {
    match (lang, m) {
        (_, SearchMode::Base) => "Base",
        (Lang::En, SearchMode::AllWords) => "All words",
        (Lang::It, SearchMode::AllWords) => "Tutte le parole",
        (_, SearchMode::Regex) => "Regex",
    }
}

/// La riga di schermo (da 1) che mostra la riga di log `line <i> `.
fn row_of(h: &Harness, i: usize) -> Option<usize> {
    text_rows(h).iter().position(|r| r.starts_with(&format!("line {i} "))).map(|p| p + 1)
}

#[test]
fn req_99_search_field_and_its_keys() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        let prompt =
            it_en(lang, "Search (Tab) [Base] All words Regex: _", "Cerca (Tab) [Base] Tutte le parole Regex: _");
        assert_eq!(status(&h), prompt);
        let buf = h.render(W, H);
        assert!(ctop_core::testkit::reversed_at(&buf, 0, H - 3), "riga di stato in video inverso");
        let labels: Vec<String> = if lang == Lang::En {
            [
                "Search",
                "Mode: Base",
                "after Enter",
                "Cancel",
                "Clear",
                "Scroll",
                "Page up",
                "Page down",
                "Start of log",
                "Newest lines",
                "Select text",
            ]
            .map(String::from)
            .to_vec()
        } else {
            [
                "Cerca",
                "Modo: Base",
                "dopo Enter",
                "Annulla",
                "Svuota",
                "Scorri",
                "Pagina su",
                "Pagina giù",
                "Inizio del log",
                "Righe recenti",
                "Seleziona testo",
            ]
            .map(String::from)
            .to_vec()
        };
        let buf = h.render(160, H);
        let cw = 160 / 6;
        for (i, ((key, _), label)) in KEYS_PROMPT.iter().zip(labels).enumerate() {
            let (x, y) = ((i / 2) as u16 * cw, H - 2 + (i % 2) as u16);
            assert_eq!(cells_text(&buf, x, y, cw - 1).trim_end(), format!("{key} {label}"));
        }
    });
}

#[test]
fn req_100_search_while_typing_highlights_and_centres() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::PageUp);
        press_all(&mut h, &mut log, &[Key::PageUp, Key::PageUp, Key::PageUp, Key::PageUp]);
        press(&mut h, &mut log, Key::Char('/'));
        type_in(&mut h, &mut log, "error");
        // la riga corrispondente più vicina sopra la partenza, al centro
        let m = view(&h).current.and_then(|s| view(&h).line(s)).map(|l| l.text.clone()).unwrap();
        assert!(m.contains("ERROR"), "{m}");
        let i: usize = m.split(' ').nth(1).unwrap().parse().unwrap();
        let row = row_of(&h, i).unwrap();
        assert_eq!(row, 26 - 26 / 2, "al centro dello schermo");
        let buf = h.render(W, H);
        let (x, y) = find_text(&buf, "ERROR").unwrap();
        assert_eq!((fg_at(&buf, x, y), bg_at(&buf, x, y)), (Color::Black, Color::Green), "corrispondenza attuale");
        assert_eq!(bg_at(&buf, x - 1, y), Color::Reset);
        // nessuna riga caricata corrisponde: la vista torna dov'era e il campo lo dice
        type_in(&mut h, &mut log, "zz");
        let note = it_en(
            lang,
            "   (no match in the loaded lines, Enter searches the whole log)",
            "   (nessuna corrispondenza nelle righe caricate, Enter cerca in tutto il log)",
        );
        let full = ctop_core::screens::log::status_text(view(&h), 300);
        assert!(full.ends_with(note), "{full}");
        assert!(!view(&h).prompt.as_ref().unwrap().matched);
    });
    // le altre corrispondenze in giallo
    let mut log = MemLog::new(numbered_lines(30, |i| format!("line {i} ok")));
    let mut h = open(Lang::En, &mut log);
    press(&mut h, &mut log, Key::Char('/'));
    type_in(&mut h, &mut log, "ok");
    let buf = h.render(W, H);
    let cur = view(&h).current.unwrap();
    let yellow =
        (1..=26).filter(|y| bg_at(&buf, 8, *y) == Color::Yellow || bg_at(&buf, 7, *y) == Color::Yellow).count();
    assert!(yellow >= 18, "le altre righe in giallo ({yellow})");
    assert!(cur >= 0);
}

#[test]
fn req_101_any_character_is_text_in_the_field() {
    for_each_lang(|lang| {
        let mut log = MemLog::new(numbered_lines(5, |i| format!("città 日本 {i}")));
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "tkjnqs à日 ");
        assert!(matches!(h.app.screen, Screen::Log { .. }));
        assert_eq!(view(&h).prompt.as_ref().unwrap().query, "tkjnqs à日 ");
        press_all(&mut h, &mut log, &[Key::Backspace, Key::Char('\u{7f}'), Key::Ctrl('h')]);
        assert_eq!(view(&h).prompt.as_ref().unwrap().query, "tkjnqs ", "cancella caratteri interi");
        press(&mut h, &mut log, Key::Ctrl('u'));
        assert_eq!(view(&h).prompt.as_ref().unwrap().query, "");
    });
}

#[test]
fn req_102_tab_cycles_the_modes() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "ok line");
        assert!(view(&h).current.is_none(), "Base: «ok line» non c'è");
        press(&mut h, &mut log, Key::Tab);
        assert_eq!(view(&h).mode, SearchMode::AllWords);
        assert!(view(&h).current.is_some(), "All words: la ricerca si ripete e trova");
        let st = status(&h);
        assert!(st.contains(&format!("[{}]", mode_name(lang, SearchMode::AllWords))), "{st}");
        press_all(&mut h, &mut log, &[Key::Tab, Key::Tab]);
        assert_eq!(view(&h).mode, SearchMode::Base);
    });
}

#[test]
fn req_103_modes_are_case_insensitive() {
    let mut log = MemLog::new(numbered_lines(10, |i| {
        if i == 4 { "WARNING (MainThread) ... power state".into() } else { format!("line {i}") }
    }));
    let mut h = open(Lang::En, &mut log);
    press_all(&mut h, &mut log, &[Key::Ctrl('f'), Key::Tab]);
    type_in(&mut h, &mut log, "warn power main");
    assert_eq!(view(&h).current, Some(view(&h).lo + 4));
    press_all(&mut h, &mut log, &[Key::Ctrl('u'), Key::Tab]);
    type_in(&mut h, &mut log, "pow.r s");
    assert_eq!(view(&h).mode, SearchMode::Regex);
    assert_eq!(view(&h).current, Some(view(&h).lo + 4));
    press(&mut h, &mut log, Key::Ctrl('u'));
    type_in(&mut h, &mut log, "   ");
    assert!(view(&h).search.is_none(), "solo spazi: non si cerca");
}

#[test]
fn req_104_invalid_expression_shows_the_error() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press_all(&mut h, &mut log, &[Key::Ctrl('f'), Key::Tab, Key::Tab]);
        type_in(&mut h, &mut log, "err(");
        let st = status(&h);
        assert!(st.contains("   (error parsing regexp: "), "{st}");
        assert!(view(&h).search.is_none(), "nulla evidenziato");
        press(&mut h, &mut log, Key::Enter);
        assert!(view(&h).prompt.is_some(), "Enter lascia il campo aperto");
    });
}

#[test]
fn req_105_enter_in_the_field() {
    for_each_lang(|lang| {
        // vuoto: chiude senza ricerca
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press_all(&mut h, &mut log, &[Key::Ctrl('f'), Key::Enter]);
        assert!(view(&h).prompt.is_none() && view(&h).search.is_none());
        // una riga caricata corrisponde: tiene la ricerca
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 99");
        press(&mut h, &mut log, Key::Enter);
        assert!(view(&h).prompt.is_none() && view(&h).search.is_some());
        // nessuna riga caricata: si cerca nell'intero log, prima nelle più vecchie
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "error disk");
        press(&mut h, &mut log, Key::Enter);
        assert!(matches!(log.requests.last(), Some(LogRequest::FindOlder { .. })));
        let cur = view(&h).current.and_then(|s| view(&h).line(s)).map(|l| l.text.clone());
        assert_eq!(cur.as_deref(), Some("line 900 ERROR disk 900"), "la più recente tra le più vecchie");
        // 100 righe prima e fino a 100 dopo (qui 79: fino alla prima riga che era caricata)
        assert_eq!(view(&h).lines.len(), 100 + 1 + 79);
        // non c'è: no match
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "nowhere");
        press(&mut h, &mut log, Key::Enter);
        let st = status(&h);
        assert_eq!(st.split("   ").next(), Some(it_en(lang, "no match", "nessuna corrispondenza")), "{st}");
    });
}

#[test]
fn req_106_esc_cancels_and_restores_the_position() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press_all(&mut h, &mut log, &[Key::PageUp; 4]);
        let before = shown(&h);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 9");
        press(&mut h, &mut log, Key::Esc);
        assert_eq!(shown(&h), before, "senza scorrere: torna dov'era");
        assert!(view(&h).search.is_none() && view(&h).prompt.is_none());
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 9");
        press_all(&mut h, &mut log, &[Key::PageUp, Key::PageUp]);
        let moved = shown(&h);
        press(&mut h, &mut log, Key::Ctrl('c'));
        assert_eq!(shown(&h).last(), moved.last(), "dopo aver fatto scorrere resta dove si trova");
        let buf = h.render(W, H);
        assert!((1..=26).all(|y| bg_at(&buf, 0, y) != Color::Yellow && bg_at(&buf, 0, y) != Color::Green));
    });
}

#[test]
fn req_107_scrolling_while_the_field_is_open() {
    let mut log = error_log();
    let mut h = open(Lang::En, &mut log);
    press(&mut h, &mut log, Key::Ctrl('f'));
    let before = shown(&h);
    for k in [Key::Up, Key::PageUp, Key::CtrlUp, Key::WheelUp] {
        press(&mut h, &mut log, k);
        assert!(view(&h).prompt.is_some(), "{k:?} non chiude il campo");
    }
    assert_ne!(shown(&h), before);
    press_all(&mut h, &mut log, &[Key::Down, Key::PageDown, Key::CtrlDown, Key::WheelDown, Key::Home, Key::End]);
    assert!(view(&h).prompt.is_some());
    // il carattere scritto dopo cerca dalla nuova posizione
    press(&mut h, &mut log, Key::Home);
    type_in(&mut h, &mut log, "line 1 ");
    let cur = view(&h).current.and_then(|s| view(&h).line(s)).map(|l| l.text.clone());
    assert_eq!(cur.as_deref(), Some("line 1 ok"));
}

#[test]
fn req_108_active_search_status_and_keys() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 99");
        press(&mut h, &mut log, Key::Enter);
        let st = it_en(lang, "Search [Base]: \"line 99\"", "Ricerca [Base]: \"line 99\"");
        assert_eq!(status(&h), st);
        let labels: Vec<&str> = if lang == Lang::En {
            vec![
                "Older match",
                "Newer match",
                "Next, same way",
                "Mode: Base",
                "New search",
                "End search",
                "Start of log",
                "Newest lines",
                "Page up",
                "Page down",
                "Close",
                "Close",
            ]
        } else {
            vec![
                "Più vecchia",
                "Più nuova",
                "Successiva",
                "Modo: Base",
                "Nuova ricerca",
                "Fine ricerca",
                "Inizio del log",
                "Righe recenti",
                "Pagina su",
                "Pagina giù",
                "Chiudi",
                "Chiudi",
            ]
        };
        let buf = h.render(180, H);
        for (i, ((key, _), label)) in KEYS_SEARCH.iter().zip(labels).enumerate() {
            let (x, y) = ((i / 2) as u16 * 30, H - 2 + (i % 2) as u16);
            assert_eq!(cells_text(&buf, x, y, 29).trim_end(), format!("{key} {label}"));
        }
    });
}

#[test]
fn req_109_n_older_newer_and_enter_same_way() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "ERROR");
        press(&mut h, &mut log, Key::Enter);
        let cur =
            |h: &Harness| view(h).current.and_then(|s| view(h).line(s)).map(|l| l.text.clone()).unwrap_or_default();
        assert_eq!(cur(&h), "line 900 ERROR disk 900");
        press(&mut h, &mut log, Key::Char('n'));
        assert_eq!(cur(&h), "line 800 ERROR disk 800", "n: la più vecchia, cercata nel log prima di quella caricata");
        press(&mut h, &mut log, Key::Enter);
        assert_eq!(cur(&h), "line 700 ERROR disk 700", "Enter nella stessa direzione");
        press(&mut h, &mut log, Key::Char('N'));
        assert_eq!(cur(&h), "line 800 ERROR disk 800", "N: la più nuova (vista su una parte vecchia)");
        press_all(&mut h, &mut log, &[Key::Char('N'), Key::Enter]);
        assert_eq!(cur(&h), "line 900 ERROR disk 900");
        press(&mut h, &mut log, Key::Char('N'));
        assert_eq!(
            status(&h).split("   ").next(),
            Some(it_en(lang, "no newer match", "nessuna corrispondenza più nuova"))
        );
        for _ in 0..10 {
            press(&mut h, &mut log, Key::Char('n'));
        }
        assert_eq!(cur(&h), "line 0 ERROR disk 0");
        assert_eq!(
            status(&h).split("   ").next(),
            Some(it_en(lang, "no older match", "nessuna corrispondenza più vecchia"))
        );
    });
}

#[test]
fn req_110_tab_new_search_and_end() {
    for_each_lang(|lang| {
        let mut log = error_log();
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "line 99");
        press(&mut h, &mut log, Key::Enter);
        press(&mut h, &mut log, Key::Tab);
        assert_eq!(view(&h).search.as_ref().unwrap().mode, SearchMode::AllWords, "Tab: stessa ricerca, modo dopo");
        // un testo non valido come espressione: messaggio e modo Base
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "(ok");
        press(&mut h, &mut log, Key::Enter);
        press_all(&mut h, &mut log, &[Key::Tab, Key::Tab]);
        assert_eq!(view(&h).mode, SearchMode::Base);
        let st = status(&h);
        assert!(
            st.starts_with(it_en(
                lang,
                "not a valid regex: error parsing regexp",
                "espressione regolare non valida: error parsing regexp"
            )),
            "{st}"
        );
        // Ctrl+F e / aprono una ricerca nuova con il campo vuoto; Esc termina
        press(&mut h, &mut log, Key::Char('/'));
        assert_eq!(view(&h).prompt.as_ref().map(|p| p.query.as_str()), Some(""));
        press(&mut h, &mut log, Key::Esc);
        press(&mut h, &mut log, Key::Ctrl('f'));
        type_in(&mut h, &mut log, "ok");
        press_all(&mut h, &mut log, &[Key::Enter, Key::Esc]);
        assert!(view(&h).search.is_none(), "Esc termina la ricerca");
        assert!(matches!(h.app.screen, Screen::Log { .. }));
    });
}
