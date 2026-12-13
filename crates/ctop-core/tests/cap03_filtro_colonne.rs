//! Capitolo 3, filtro, ordinamento e colonne (REQ-50 - REQ-62), con il tasto `S` (REQ-167), `D` (REQ-198) e
//! le verifiche delle barre dei tasti a 80x24 e 40x16 (REQ-219, REQ-224), nelle due lingue.

use ctop_core::app::{Effect, Input, Key};
use ctop_core::config::{Column, Settings, parse_columns};
use ctop_core::i18n::Lang;
use ctop_core::model::State;
use ctop_core::screens::list::{KEYS_COLUMNS, KEYS_HELP, KEYS_MAIN, KEYS_SORT, Panel, column_items};
use ctop_core::testkit::{
    ContainerBuilder as B, Harness, OVERLAP_SIZES, SCREEN_SIZES, assert_not_shows, assert_shows, bg_at, cells_text,
    fg_at, find_text, for_each_lang, reversed_at, row_text, sample_containers,
};
use ratatui::style::Color;

fn en() -> Harness {
    Harness::connected(Lang::En, sample_containers())
}

fn text_at(buf: &ratatui::buffer::Buffer, x: u16, y: u16, n: u16) -> String {
    cells_text(buf, x, y, n).trim_end().to_string()
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn req_50_filter_box_at_the_bottom_with_current_filter() {
    for_each_lang(|lang| {
        let settings = Settings { filter: "gra".into(), ..Settings::default() };
        let mut h = Harness::connected_with(lang, settings, sample_containers());
        h.key(Key::Char('f'));
        let buf = h.render(120, 30);
        // 3 righe sopra la barra dei tasti (righe 28 e 29)
        assert_eq!(cells_text(&buf, 0, 25, 1), "┌");
        assert_eq!(fg_at(&buf, 0, 25), Color::Cyan, "bordo azzurro");
        let title = if lang == Lang::En { "Filter" } else { "Filtro" };
        assert_eq!(cells_text(&buf, 1, 25, 6), title);
        assert_eq!(fg_at(&buf, 1, 25), Color::Green, "titolo verde");
        assert_eq!(cells_text(&buf, 27, 25, 1), "┐", "20 caratteri più 4 celle di margine per lato");
        assert_eq!(cells_text(&buf, 4, 26, 3), "gra", "il filtro attuale già scritto");
        assert_eq!(cells_text(&buf, 0, 27, 1), "└");
        // con la riga di stato la casella sta sopra di essa
        h.app.update(Input::ConfigSaved(Ok("/x".into())));
        let buf = h.render(120, 30);
        assert_eq!(cells_text(&buf, 0, 24, 1), "┌");
        assert_eq!(bg_at(&buf, 0, 27), Color::White, "riga di stato");
    });
}

#[test]
fn req_51_filter_applies_while_typing() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.key(Key::Char('f'));
        h.key(Key::Char('g'));
        assert_eq!(h.shown_names(), names(&["grafana", "immich-machine-learning-worker-01", "frigate"]));
        h.type_text("ra");
        assert_eq!(h.shown_names(), names(&["grafana"]), "a ogni tasto");
        let filter = if lang == Lang::En { "filter: gra" } else { "filtro: gra" };
        assert_eq!(find_text(&h.render(120, 30), filter), Some((40, 0)));
        h.keys(&[Key::Backspace, Key::Backspace, Key::Backspace]);
        assert_eq!(h.shown_names().len(), 12);
        assert_not_shows(&h.render(120, 30), filter);
    });
}

#[test]
fn req_52_only_allowed_characters_up_to_20() {
    let mut h = en();
    h.key(Key::Char('f'));
    h.type_text(" !#*(èaZ09-_./:@");
    h.keys(&[Key::Up, Key::Left, Key::Tab]);
    assert_eq!(h.app.settings.filter, "aZ09-_./:@");
    h.key(Key::Ctrl('u'));
    assert_eq!(h.app.settings.filter, "", "Ctrl+U cancella tutto");
    h.type_text("immich-machine-learning");
    assert_eq!(h.app.settings.filter, "immich-machine-learn", "al massimo 20 caratteri");
    h.key(Key::Backspace);
    h.key(Key::Ctrl('h'));
    h.key(Key::Char('\u{7f}'));
    h.key(Key::Char('\u{8}'));
    assert_eq!(h.app.settings.filter, "immich-machine-l", "Backspace come 0x7F e 0x08");
}

#[test]
fn req_53_regex_on_the_name_case_sensitive_combined_with_a() {
    let mut list = sample_containers();
    list.push(B::new("Syncthing", State::Exited).build());
    list.push(B::new("syncthing", State::Running).build());
    let mut h = Harness::connected(Lang::En, list);
    h.key(Key::Char('f'));
    h.type_text("Sync");
    assert_eq!(h.shown_names(), names(&["Syncthing"]), "maiuscole e minuscole contano");
    h.key(Key::Ctrl('u'));
    h.type_text("o.e");
    assert_eq!(h.shown_names(), names(&["homeassistant"]), "il punto vale qualunque carattere");
    h.key(Key::Ctrl('u'));
    let grafana_id = sample_containers()[0].id.clone();
    h.type_text(&grafana_id[..6]);
    assert!(h.shown_names().is_empty(), "l'ID non conta");
    h.key(Key::Ctrl('u'));
    assert_eq!(h.shown_names().len(), 14, "filtro vuoto: tutti");
    h.type_text("ync");
    h.key(Key::Enter);
    h.key(Key::Char('a'));
    assert_eq!(h.shown_names(), names(&["syncthing"]), "con a il filtro vale sui soli in esecuzione");
    // un filtro che non è un'espressione valida (solo da -f o dal file, domanda D3) non filtra
    let settings = Settings { filter: "[".into(), ..Settings::default() };
    assert_eq!(Harness::connected_with(Lang::En, settings, sample_containers()).shown_names().len(), 12);
}

#[test]
fn req_54_enter_keeps_esc_and_ctrl_c_clear() {
    let mut h = en();
    h.key(Key::Char('f'));
    h.type_text("gra");
    h.key(Key::Enter);
    assert_eq!((h.app.list.panel.clone(), h.app.settings.filter.as_str()), (None, "gra"));
    for k in [Key::Esc, Key::Ctrl('c')] {
        h.key(Key::Char('f'));
        h.type_text("x");
        assert!(h.key(k).is_empty(), "non chiude il programma");
        assert_eq!((h.app.list.panel.clone(), h.app.settings.filter.as_str()), (None, ""));
        assert_eq!(h.shown_names().len(), 12);
    }
}

#[test]
fn req_55_sort_field_panel() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.key(Key::Char('s'));
        let buf = h.render(120, 30);
        // 10 campi + bordo = 12 righe sopra la barra: dalla riga 16
        assert_eq!(cells_text(&buf, 0, 16, 1), "┌");
        assert_eq!(cells_text(&buf, 119, 16, 1), "┐", "largo quanto il terminale");
        let title = if lang == Lang::En { "Sort Field" } else { "Ordina per" };
        assert_eq!(cells_text(&buf, 1, 16, 10), title);
        let fields: Vec<String> = (17..27).map(|y| text_at(&buf, 2, y, 10)).collect();
        assert_eq!(fields, names(&["cpu", "id", "io", "mem", "mem %", "name", "net", "pids", "state", "uptime"]));
        assert_eq!((bg_at(&buf, 2, 25), fg_at(&buf, 2, 25)), (Color::White, Color::Black), "cursore su state");
        let keys: &[(&str, &str)] = if lang == Lang::En {
            &[("↑ ↓", "Sort field"), ("r", "Reverse"), ("Enter", "Keep"), ("Esc", "Cancel")]
        } else {
            &[("↑ ↓", "Ordina per"), ("r", "Inverti"), ("Enter", "Tieni"), ("Esc", "Annulla")]
        };
        for (i, (k, l)) in keys.iter().enumerate() {
            let (x, y) = (1 + (i as u16 / 2) * 59, 28 + i as u16 % 2);
            assert_eq!(text_at(&buf, x, y, 30), format!("{k} {l}"));
        }
    });
}

#[test]
fn req_56_moving_the_sort_cursor_reorders_now_and_esc_restores() {
    let mut h = en();
    h.key(Key::Char('s'));
    h.key(Key::Up);
    assert_eq!(h.app.settings.sort_field, "pids");
    assert_eq!(h.shown_names()[0], "immich-machine-learning-worker-01", "riordinato subito");
    h.keys(&[Key::Char('k'), Key::WheelUp]);
    assert_eq!(h.app.settings.sort_field, "name");
    h.keys(&[Key::Char('j'), Key::WheelDown, Key::Down]);
    assert_eq!(h.app.settings.sort_field, "state");
    h.key(Key::Char('r'));
    assert!(h.app.settings.sort_reversed, "r inverte subito");
    for k in [Key::Esc, Key::Char('q'), Key::Ctrl('c')] {
        h.app.list.panel = None;
        h.key(Key::Char('s'));
        h.keys(&[Key::Up, Key::Char('r')]);
        assert!(h.key(k).is_empty(), "{k:?} non chiude il programma");
        assert_eq!((h.app.settings.sort_field.as_str(), h.app.settings.sort_reversed), ("state", true));
        assert_eq!(h.app.list.panel, None);
    }
    for k in [Key::Enter, Key::Char('s')] {
        h.key(Key::Char('s'));
        h.key(Key::Up);
        h.key(k);
        assert_eq!(h.app.list.panel, None);
        h.key(Key::Char('s'));
        h.key(Key::Down);
        h.key(Key::Enter);
    }
    h.key(Key::Char('s'));
    h.key(Key::Up);
    h.key(Key::Enter);
    assert_eq!(h.app.settings.sort_field, "pids", "Enter tiene");
}

fn sorted_by(field: &str, reversed: bool) -> Vec<String> {
    let settings = Settings { sort_field: field.into(), sort_reversed: reversed, ..Settings::default() };
    Harness::connected_with(Lang::En, settings, sample_containers()).shown_names()
}

#[test]
fn req_57_sort_rules() {
    let tail = ["backup-restic", "frigate"];
    assert_eq!(
        sorted_by("cpu", false),
        names(&[
            "immich-machine-learning-worker-01",
            "jellyfin",
            "Plex",
            "homeassistant",
            "traefik",
            "grafana",
            "redis-cache",
            "backup-restic",
            "frigate",
            "mosquitto",
            "nextcloud-cron",
            "uptime-kuma",
        ]),
        "dal valore più alto, a parità il nome; i fermi valgono 0"
    );
    assert_eq!(
        sorted_by("uptime", false),
        names(&[
            "Plex",
            "grafana",
            "homeassistant",
            "mosquitto",
            "uptime-kuma",
            "nextcloud-cron",
            "jellyfin",
            "immich-machine-learning-worker-01",
            "traefik",
            "redis-cache",
            "frigate",
            "backup-restic",
        ]),
        "25 weeks prima di 3 weeks; i 3 weeks pari merito per nome; mai avviato in fondo"
    );
    let by_name = sorted_by("name", false);
    assert_eq!(by_name[0], "Plex", "maiuscole prima delle minuscole");
    assert_eq!(&by_name[1..3], &tail);
    assert_eq!(
        sorted_by("pids", false)[..8],
        names(&[
            "immich-machine-learning-worker-01",
            "jellyfin",
            "homeassistant",
            "Plex",
            "grafana",
            "traefik",
            "redis-cache",
            "mosquitto"
        ])[..]
    );
    assert_eq!(
        sorted_by("mem", false)[..6],
        names(&["immich-machine-learning-worker-01", "jellyfin", "Plex", "grafana", "redis-cache", "mosquitto"])[..]
    );
    assert_eq!(
        sorted_by("mem %", false)[..4],
        names(&["immich-machine-learning-worker-01", "jellyfin", "Plex", "redis-cache"])[..]
    );
    assert_eq!(sorted_by("net", false)[..3], names(&["Plex", "grafana", "backup-restic"])[..], "ricevuti + inviati");
    assert_eq!(sorted_by("io", false)[..2], names(&["Plex", "grafana"])[..], "letti + scritti");
    let mut ids: Vec<(String, String)> = sample_containers().into_iter().map(|c| (c.id, c.name)).collect();
    ids.sort();
    assert_eq!(sorted_by("id", false), ids.into_iter().map(|(_, n)| n).collect::<Vec<_>>(), "id crescente");
    let mut rev = sorted_by("cpu", false);
    rev.reverse();
    assert_eq!(sorted_by("cpu", true), rev, "l'ordine inverso rovescia tutto l'elenco");
}

#[test]
fn req_58_starting_sort_is_state_not_reversed() {
    let s = Settings::default();
    assert_eq!((s.sort_field.as_str(), s.sort_reversed), ("state", false));
    assert_eq!(
        en().shown_names(),
        names(&[
            "Plex",
            "grafana",
            "homeassistant",
            "immich-machine-learning-worker-01",
            "jellyfin",
            "mosquitto",
            "redis-cache",
            "traefik",
            "uptime-kuma",
            "nextcloud-cron",
            "backup-restic",
            "frigate",
        ]),
        "running, paused, exited, poi created e gli altri"
    );
}

#[test]
fn req_59_columns_panel() {
    let items = column_items(Lang::En, &Settings::default().columns);
    assert_eq!(items.len(), 16);
    assert_eq!(items[0], format!("Status Indicator{}[X]", " ".repeat(15)));
    assert_eq!(items[3], format!("Image name{}[ ]", " ".repeat(21)));
    assert_eq!(items[8], "CPU Usage (% of system total)  [ ]");
    let it = column_items(Lang::It, &Settings::default().columns);
    assert_eq!(it[8], "Uso della CPU (% del totale di sistema)  [ ]", "allineate sulla voce tradotta più lunga");
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.key(Key::Char('c'));
        let buf = h.render(120, 30);
        // 16 voci + bordo = 18 righe, dalla riga 10
        let title = if lang == Lang::En { "Columns" } else { "Colonne" };
        assert_eq!(cells_text(&buf, 1, 10, 7), title);
        let expected = column_items(lang, &h.app.settings.columns);
        for (i, item) in expected.iter().enumerate() {
            assert_eq!(text_at(&buf, 2, 11 + i as u16, 60), *item);
        }
        let keys: &[&str] = if lang == Lang::En {
            &["↑ ↓ Select column", "Enter Show / hide", "PgUp Move left", "PgDn Move right", "Esc Close"]
        } else {
            &[
                "↑ ↓ Scegli la colonna",
                "Enter Mostra / nascondi",
                "PgUp Sposta a sinistra",
                "PgDn Sposta a destra",
                "Esc Chiudi",
            ]
        };
        for (i, k) in keys.iter().enumerate() {
            let (x, y) = (1 + (i as u16 / 2) * 39, 28 + i as u16 % 2);
            assert_eq!(text_at(&buf, x, y, 38), *k);
        }
    });
}

#[test]
fn req_60_columns_keys() {
    let mut h = en();
    h.key(Key::Char('c'));
    h.keys(&[Key::WheelDown, Key::Char('j'), Key::Char('j'), Key::Char('k'), Key::Down]);
    assert_eq!(h.app.list.panel, Some(Panel::Columns { cur: 3 }));
    h.key(Key::Enter);
    assert!(h.app.settings.columns[3].visible, "Image name visibile");
    assert_shows(&h.render(120, 30), "IMAGE");
    h.keys(&[Key::PageUp, Key::CtrlUp]);
    assert_eq!(h.app.settings.columns[1].column, Column::Image, "due posti a sinistra");
    assert_eq!(h.app.list.panel, Some(Panel::Columns { cur: 1 }), "il cursore la segue");
    h.keys(&[Key::PageDown, Key::CtrlDown]);
    assert_eq!(h.app.settings.columns[3].column, Column::Image);
    assert_eq!(h.app.list.panel, Some(Panel::Columns { cur: 3 }));
    h.key(Key::Char('x'));
    assert!(!h.app.settings.columns[3].visible);
    h.key(Key::Char(' '));
    assert!(h.app.settings.columns[3].visible);
    for k in [Key::Esc, Key::Char('q'), Key::Ctrl('c'), Key::Char('c')] {
        assert!(h.key(k).is_empty(), "{k:?} non chiude il programma");
        assert_eq!(h.app.list.panel, None);
        assert!(h.app.settings.columns[3].visible, "le modifiche restano");
        h.key(Key::Char('c'));
    }
}

#[test]
fn req_61_list_stays_visible_and_updated_above_a_panel() {
    for panel in [Key::Char('s'), Key::Char('c')] {
        let mut h = en();
        for _ in 0..12 {
            h.key(Key::Down);
        }
        assert_eq!(h.selected_name().as_deref(), Some("frigate"));
        h.key(panel);
        let buf = h.render(120, 30);
        assert_shows(&buf, "frigate");
        h.tick(2);
        let mut list = sample_containers();
        list.push(B::new("aaa-new", State::Running).cpu(99.0).build());
        h.containers(list);
        let buf = h.render(120, 30);
        assert_shows(&buf, "ctop-rs - 21:14:07 CET");
        assert_shows(&buf, "13 containers");
        assert_shows(&buf, "frigate");
    }
}

#[test]
fn req_62_any_column_combination_keeps_working() {
    for cols in ["name", "status,name,id,pids", ""] {
        // "" = nessuna colonna visibile
        let settings = Settings { columns: parse_columns(cols), ..Settings::default() };
        for_each_lang(|lang| {
            let mut h = Harness::connected_with(lang, settings.clone(), sample_containers());
            for (w, hgt) in SCREEN_SIZES {
                let _ = h.render(w, hgt);
            }
            h.keys(&[Key::Down, Key::Down]);
            assert_eq!(h.selected_name().as_deref(), Some("homeassistant"), "colonne {cols:?}");
            let buf = h.render(120, 30);
            assert_eq!(bg_at(&buf, 60, 5), Color::White, "la riga del cursore si vede");
        });
    }
}

#[test]
fn req_167_capital_s_saves_the_current_configuration() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.keys(&[Key::Char('a'), Key::Char('r'), Key::Char('H'), Key::Char('f'), Key::Char('x'), Key::Enter]);
        h.keys(&[Key::Char('c'), Key::Enter, Key::Esc]);
        let effects = h.key(Key::Char('S'));
        let [Effect::SaveConfig(saved)] = effects.as_slice() else { panic!("atteso SaveConfig: {effects:?}") };
        assert_eq!(**saved, h.app.settings);
        assert_eq!((saved.filter.as_str(), saved.all_containers, saved.sort_reversed), ("x", false, true));
        assert!(!saved.enable_header && !saved.columns[0].visible);
        h.app.update(Input::ConfigSaved(Ok("/home/u/.ctop".into())));
        let expected =
            if lang == Lang::En { "wrote config to /home/u/.ctop" } else { "configurazione scritta in /home/u/.ctop" };
        assert_shows(&h.render(120, 30), expected);
    });
}

#[test]
fn req_198_capital_d_shows_nothing_on_screen() {
    let mut h = en();
    let before = h.render(120, 30);
    assert!(h.key(Key::Char('D')).is_empty());
    assert_eq!(h.render(120, 30), before);
}

/// Verifica che in ogni barra tutti i tasti siano interi e in video inverso, e che le etichette tagliate
/// finiscano con `…` senza coprire il tasto dopo.
fn assert_all_keys_visible(h: &Harness, keys: &[(&str, ctop_core::i18n::Text)], w: u16, hgt: u16) {
    let buf = h.render(w, hgt);
    let rows = ctop_core::screens::list::layout(&h.app, buf.area).keybar_rows as u16;
    let ncol = (keys.len() as u16).div_ceil(rows);
    let cw = if keys.len() == KEYS_HELP.len() { 28 } else { ((w - 1) / ncol).max(4) };
    let y0 = hgt - rows;
    for (i, (key, _)) in keys.iter().enumerate() {
        let i = i as u16;
        let (x, y) = (1 + (i / rows) * cw, y0 + i % rows);
        let n = key.chars().count() as u16;
        assert_eq!(cells_text(&buf, x, y, n), *key, "tasto {key} a {w}x{hgt}:\n{}", row_text(&buf, y));
        assert!(reversed_at(&buf, x, y));
        let label = text_at(&buf, x + n, y, cw - n);
        assert!(label.chars().count() < (cw - n) as usize, "l'etichetta lascia una colonna libera: {label:?}");
    }
}

#[test]
fn req_219_req_224_every_key_visible_and_no_overlap_at_80x24_and_40x16() {
    for_each_lang(|lang| {
        for (w, hgt) in OVERLAP_SIZES {
            let mut h = Harness::connected(lang, sample_containers());
            assert_all_keys_visible(&h, &KEYS_MAIN, w, hgt);
            h.key(Key::Char('s'));
            assert_all_keys_visible(&h, &KEYS_SORT, w, hgt);
            h.key(Key::Esc);
            h.key(Key::Char('c'));
            assert_all_keys_visible(&h, &KEYS_COLUMNS, w, hgt);
            h.key(Key::Esc);
            h.key(Key::Char('h'));
            assert_all_keys_visible(&h, &KEYS_HELP, w, hgt);
            h.key(Key::Esc);
            // intestazione: ora e conteggio non si toccano
            let buf = h.render(w, hgt);
            let (x, _) = find_text(&buf, "21:14:05 CET").unwrap();
            assert_eq!(cells_text(&buf, x + 12, 0, 1), " ");
        }
    });
    let buf = Harness::connected(Lang::It, sample_containers()).render(80, 24);
    assert_eq!(text_at(&buf, 46, 22, 14), "a Tutti i con…", "etichetta tagliata con …, tasto intero");
    let buf = Harness::connected(Lang::En, sample_containers()).render(80, 24);
    assert_eq!(text_at(&buf, 46, 22, 14), "a All contain…");
}

#[test]
fn req_207_req_224_list_and_panels_at_every_size_in_every_language() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.app.update(Input::ConfigSaved(Ok("/x".into())));
        for k in [None, Some(Key::Char('f')), Some(Key::Char('s')), Some(Key::Char('c')), Some(Key::Char('h'))] {
            if let Some(k) = k {
                h.key(k);
            }
            for (w, hgt) in SCREEN_SIZES {
                let buf = h.render(w, hgt);
                assert_eq!((buf.area.width, buf.area.height), (w, hgt));
            }
            h.key(Key::Esc);
            h.app.list.help = false;
        }
    });
}

#[test]
fn req_213_req_216_req_222_list_texts_are_translated() {
    let mut h = Harness::connected(Lang::It, sample_containers());
    let buf = h.render(120, 30);
    assert_shows(&buf, "12 container");
    for word in ["Log", "Dettagli", "Filtro", "Ordina", "Colonne", "Aiuto", "Esci", "ATTIVO DA", "25 settimane"] {
        assert_shows(&buf, word);
    }
    h.key(Key::Char('h'));
    let buf = h.render(120, 30);
    for word in ["Menu del container", "Scegli il container", "Pagina su / giù", "Vista singola", "Apri nel browser"] {
        assert_shows(&buf, word);
    }
    for word in ["Ordine inverso", "Intestazione", "Salva la configurazione", "Nascondi l'aiuto"] {
        assert_shows(&buf, word);
    }
}
