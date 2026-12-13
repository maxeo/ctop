//! Capitolo 2, elenco dei container: barra dei tasti, aiuto, tasti, scorrimento, riga di stato, uscita,
//! elenco vuoto, ridimensionamento, mouse e colori invertiti (REQ-39 - REQ-49), nelle due lingue (REQ-224).
//! Stessi container di prova di `cap02_elenco.rs`.

use ctop_core::app::{Effect, Input, Key};
use ctop_core::config::SaveError;
use ctop_core::i18n::Lang;
use ctop_core::model::{Container, State};
use ctop_core::screens::Screen;
use ctop_core::testkit::{
    ContainerBuilder as B, Harness, SCREEN_SIZES, assert_not_shows, assert_shows, bg_at, cells_text, fg_at, find_text,
    for_each_lang, reversed_at, sample_containers,
};
use ctop_core::ui::Theme;
use ratatui::style::Color;

fn en() -> Harness {
    Harness::connected(Lang::En, sample_containers())
}

fn many(n: usize) -> Vec<Container> {
    (0..n).map(|i| B::new(&format!("c{i:02}"), State::Running).build()).collect()
}

/// La riga `y` dalla colonna `x`, senza gli spazi in fondo.
fn text_at(buf: &ratatui::buffer::Buffer, x: u16, y: u16, n: u16) -> String {
    cells_text(buf, x, y, n).trim_end().to_string()
}

/// Le posizioni dei tasti di una barra: colonna `1 + (i / righe) * larghezza`, riga `i % righe`.
fn assert_keybar(buf: &ratatui::buffer::Buffer, keys: &[(&str, &str)], rows: u16, cw: u16, y0: u16) {
    for (i, (key, label)) in keys.iter().enumerate() {
        let i = i as u16;
        let (x, y) = (1 + (i / rows) * cw, y0 + i % rows);
        let n = key.chars().count() as u16;
        assert_eq!(cells_text(buf, x, y, n), *key, "tasto {key}");
        assert!(reversed_at(buf, x, y), "{key} in video inverso");
        assert_eq!(text_at(buf, x + n, y, cw - n - 1), format!(" {label}"), "etichetta di {key}");
    }
}

#[test]
fn req_39_key_bar_on_the_last_two_rows() {
    let buf = en().render(120, 30);
    let keys = [
        ("Enter", "Menu"),
        ("l ←", "Logs"),
        ("o →", "Details"),
        ("e", "Shell"),
        ("f", "Filter"),
        ("s", "Sort"),
        ("a", "All containers"),
        ("c", "Columns"),
        ("h", "Help"),
        ("q Esc", "Quit"),
    ];
    assert_keybar(&buf, &keys, 2, 23, 28);
    let buf = Harness::connected(Lang::It, sample_containers()).render(120, 30);
    let it = [
        ("Enter", "Menu"),
        ("l ←", "Log"),
        ("o →", "Dettagli"),
        ("e", "Shell"),
        ("f", "Filtro"),
        ("s", "Ordina"),
        ("a", "Tutti i container"),
        ("c", "Colonne"),
        ("h", "Aiuto"),
        ("q Esc", "Esci"),
    ];
    assert_keybar(&buf, &it, 2, 23, 28);
}

#[test]
fn req_40_help_shows_all_keys_in_columns_of_28() {
    let mut h = en();
    h.key(Key::Char('h'));
    let buf = h.render(120, 30);
    let keys = [
        ("Enter", "Container menu"),
        ("↑ ↓", "Select container"),
        ("PgUp PgDn", "Page up / down"),
        ("l ←", "Logs"),
        ("o →", "Single view"),
        ("e", "Shell"),
        ("w", "Open in browser"),
        ("f", "Filter"),
        ("s", "Sort field"),
        ("r", "Reverse sort"),
        ("a", "All containers"),
        ("c", "Columns"),
        ("H", "Header"),
        ("S", "Save config"),
        ("h Esc", "Hide help"),
        ("q Esc ^C", "Quit"),
    ];
    // 120 colonne: 4 colonne da 28, 4 righe, dalla riga 26
    assert_keybar(&buf, &keys, 4, 28, 26);
    // 80 colonne: 2 colonne, 8 righe
    assert_keybar(&h.render(80, 24), &keys, 8, 28, 16);
    h.key(Key::Char('h'));
    for close in [Key::Char('h'), Key::Esc, Key::Ctrl('c')] {
        h.key(Key::Char('?'));
        assert!(h.app.list.help, "? apre l'aiuto");
        assert!(h.key(close).is_empty(), "{close:?} chiude l'aiuto e non il programma");
        assert!(!h.app.list.help);
    }
    assert_eq!(text_at(&h.render(120, 30), 1, 28, 5), "Enter", "di nuovo la barra di 2 righe");
}

#[test]
fn req_41_list_keys() {
    let mut h = Harness::connected(Lang::En, many(40));
    let _ = h.render(80, 24); // 19 righe visibili: la pagina
    h.keys(&[Key::Char('j'), Key::Down]);
    assert_eq!(h.selected_name().as_deref(), Some("c02"));
    h.keys(&[Key::Char('k'), Key::Up, Key::Up]);
    assert_eq!(h.selected_name().as_deref(), Some("c00"), "fermo in cima");
    h.key(Key::PageDown);
    assert_eq!(h.selected_name().as_deref(), Some("c19"));
    h.key(Key::CtrlDown);
    assert_eq!(h.selected_name().as_deref(), Some("c38"));
    h.keys(&[Key::PageDown, Key::Down]);
    assert_eq!(h.selected_name().as_deref(), Some("c39"), "fermo in fondo");
    h.keys(&[Key::PageUp, Key::CtrlUp]);
    assert_eq!(h.selected_name().as_deref(), Some("c01"));

    let mut h = en();
    h.key(Key::Char('a'));
    assert_eq!(h.shown_names().len(), 8, "a: solo in esecuzione");
    h.key(Key::Char('a'));
    assert_eq!(h.shown_names().len(), 12);
    h.key(Key::Char('r'));
    assert!(h.app.settings.sort_reversed);
    assert_eq!(h.shown_names()[0], "frigate");
    h.key(Key::Char('r'));
    let plex = h.app.list.selected.clone().unwrap();
    h.key(Key::Enter);
    assert_eq!(h.app.screen, Screen::Menu { id: plex.clone() }, "Enter: menu del container (capitolo 4)");
    h.app.screen = Screen::List;
    for (k, screen) in [
        (Key::Char('l'), Screen::Log { id: plex.clone() }),
        (Key::Left, Screen::Log { id: plex.clone() }),
        (Key::Char('o'), Screen::Single { id: plex.clone() }),
        (Key::Right, Screen::Single { id: plex.clone() }),
        (Key::Char('e'), Screen::Shell { id: plex.clone() }),
    ] {
        h.key(k);
        assert_eq!(h.app.screen, screen, "{k:?}");
        h.app.screen = Screen::List;
    }
    h.key(Key::Char('w'));
    assert_eq!(h.app.screen, Screen::List, "w: apri nel browser (capitolo 4, aggancio)");
    h.key(Key::Char('f'));
    assert!(h.app.list.panel.is_some(), "f: casella Filter");
    h.key(Key::Enter);
    h.key(Key::Char('s'));
    assert!(h.app.list.panel.is_some(), "s: Sort Field");
    h.key(Key::Enter);
    h.key(Key::Char('c'));
    assert!(h.app.list.panel.is_some(), "c: Columns");
    h.key(Key::Esc);
    assert!(matches!(h.key(Key::Char('S')).as_slice(), [Effect::SaveConfig(_)]), "S: salva");
}

#[test]
fn req_42_scrolling_keeps_the_selected_row_visible_and_bottom_rows_free() {
    let mut h = Harness::connected(Lang::En, many(40));
    for _ in 0..25 {
        h.key(Key::Char('j'));
    }
    let buf = h.render(80, 24);
    assert_eq!(text_at(&buf, 5, 21, 5), "c25", "il selezionato è l'ultima riga visibile");
    assert_eq!(text_at(&buf, 5, 3, 5), "c07");
    assert_eq!(text_at(&buf, 1, 22, 5), "Enter", "le ultime righe restano alla barra dei tasti");
    h.app.set_status("wrote config to /x".into(), false);
    let buf = h.render(80, 24);
    assert_eq!(text_at(&buf, 5, 20, 5), "c25", "con la riga di stato l'elenco scorre di una riga");
    assert_shows(&buf, "wrote config to /x");
}

#[test]
fn req_43_status_line_for_ten_seconds_errors_in_red_keys_still_work() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.app.update(Input::ConfigSaved(Ok("/home/user/.config/ctop/config".into())));
        let buf = h.render(120, 30);
        let text = if lang == Lang::En {
            "wrote config to /home/user/.config/ctop/config"
        } else {
            "configurazione scritta in /home/user/.config/ctop/config"
        };
        assert_eq!(find_text(&buf, text), Some((2, 27)), "sopra la barra dei tasti");
        assert_eq!((bg_at(&buf, 0, 27), fg_at(&buf, 2, 27)), (Color::White, Color::Black));
        h.key(Key::Char('j'));
        assert_eq!(h.selected_name().as_deref(), Some("grafana"), "il messaggio non prende il tasto");
        h.tick(9);
        assert_shows(&h.render(120, 30), text);
        h.tick(1);
        assert_not_shows(&h.render(120, 30), text);
        h.app.update(Input::ConfigSaved(Ok("/a".into())));
        h.app.update(Input::ConfigSaved(Err(SaveError::HomeNotSet)));
        let buf = h.render(120, 30);
        let err = if lang == Lang::En { "$HOME not set" } else { "$HOME non impostata" };
        assert_eq!(find_text(&buf, err), Some((2, 27)), "si vede l'ultimo messaggio");
        assert_eq!(fg_at(&buf, 2, 27), Color::Red);
    });
}

#[test]
fn req_44_q_quits_esc_and_ctrl_c_close_help_first() {
    let mut h = en();
    assert_eq!(h.key(Key::Char('q')), vec![Effect::Quit]);
    for k in [Key::Esc, Key::Ctrl('c')] {
        let mut h = en();
        h.key(Key::Char('h'));
        assert!(h.key(k).is_empty());
        assert_eq!(h.key(k), vec![Effect::Quit]);
    }
}

#[test]
fn req_45_home_and_end_do_nothing_on_the_list() {
    let mut h = en();
    h.key(Key::Char('j'));
    h.keys(&[Key::Home, Key::End, Key::Unknown]);
    assert_eq!(h.selected_name().as_deref(), Some("grafana"));
    assert!(h.app.settings.enable_header);
    assert_shows(&h.render(120, 30), "ctop-rs - ");
}

#[test]
fn req_46_empty_list_keeps_header_titles_and_keys() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, Vec::new());
        let buf = h.render(80, 24);
        assert_shows(&buf, if lang == Lang::En { "0 containers" } else { "0 container" });
        assert_eq!(text_at(&buf, 5, 1, 4), if lang == Lang::En { "NAME" } else { "NOME" });
        assert_eq!(text_at(&buf, 1, 22, 5), "Enter");
        for k in [Key::Enter, Key::Char('l'), Key::Left, Key::Char('o'), Key::Right, Key::Char('e'), Key::Char('w')] {
            assert!(h.key(k).is_empty());
            assert_eq!(h.app.screen, Screen::List, "{k:?} non fa nulla");
        }
        // nessuno passa il filtro
        let mut h = Harness::connected(lang, sample_containers());
        h.keys(&[Key::Char('f'), Key::Char('z'), Key::Char('z'), Key::Enter, Key::Enter]);
        assert_eq!(h.app.screen, Screen::List);
        assert_shows(&h.render(80, 24), if lang == Lang::En { "0 containers" } else { "0 container" });
    });
}

#[test]
fn req_47_every_size_relayouts_and_keeps_the_selected_row_visible() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, many(40));
        h.keys(&[Key::PageDown, Key::PageDown]);
        for (w, hgt) in SCREEN_SIZES {
            let buf = h.render(w, hgt);
            assert_eq!((buf.area.width, buf.area.height), (w, hgt));
        }
        let name = h.selected_name().unwrap();
        for (w, hgt) in [(80, 24), (40, 16), (109, 30), (110, 30), (135, 40)] {
            assert_shows(&h.render(w, hgt), &name);
        }
        for panel in [Key::Char('f'), Key::Char('s'), Key::Char('c'), Key::Char('h')] {
            h.key(panel);
            for (w, hgt) in SCREEN_SIZES {
                let _ = h.render(w, hgt);
            }
            h.key(Key::Esc);
        }
    });
}

#[test]
fn req_48_mouse_wheel_works_like_arrows_in_the_list() {
    let mut h = en();
    h.keys(&[Key::WheelDown, Key::WheelDown, Key::WheelUp]);
    assert_eq!(h.selected_name().as_deref(), Some("grafana"));
}

#[test]
fn req_49_inverted_colors_for_light_terminals() {
    let mut h = en();
    h.app.theme = Theme::new(true);
    let buf = h.render(120, 30);
    assert_eq!(fg_at(&buf, 5, 1), Color::Black, "titoli neri");
    assert_eq!(fg_at(&buf, 5, 4), Color::Black, "testo delle righe nero");
    assert_eq!((fg_at(&buf, 5, 3), bg_at(&buf, 5, 3)), (Color::White, Color::Black), "riga selezionata: testo bianco");
    assert_eq!(fg_at(&buf, 7, 28), Color::Black, "etichette della barra nere");
    h.key(Key::Char('s'));
    let buf = h.render(120, 30);
    assert_eq!(fg_at(&buf, 2, 17), Color::Black, "voci dei pannelli nere");
}
