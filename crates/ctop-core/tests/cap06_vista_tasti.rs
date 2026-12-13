//! Capitolo 6, vista singola: modi, tasti, filtro e cambio di container (REQ-130 - REQ-137, REQ-145,
//! REQ-147, REQ-148, REQ-194, REQ-215, REQ-219). Ogni test in tutte le lingue.

mod comune_singola;

use comune_singola::*;
use ctop_core::app::{Effect, Key};
use ctop_core::screens::Screen;
use ctop_core::screens::single::PanelId;
use ctop_core::testkit::{assert_not_shows, assert_shows, cells_text, fg_at, find_text, for_each_lang, row_text};
use ratatui::style::{Color, Modifier};

fn bar(h: &Harness) -> String {
    let buf = h.render(W, H);
    format!("{}\n{}", row_text(&buf, H - 2).trim_end(), row_text(&buf, H - 1).trim_end())
}

use ctop_core::testkit::Harness;

#[test]
fn req_130_req_215_key_bar_of_each_mode() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let it = lang == ctop_core::i18n::Lang::It;
        let expect = |keys: &[(&str, &str, &str)], b: &str| {
            for (k, en, itl) in keys {
                let label = if it { itl } else { en };
                assert!(b.contains(&format!("{k} {label}")), "manca {k} {label} in\n{b}");
            }
        };
        expect(
            &[
                ("Enter", "Select panel", "Seleziona pannello"),
                ("PgUp/Dn", "Container", "Container"),
                ("↑ ↓", "Scroll env", "Scorri env"),
                ("/", "Filter env", "Filtra env"),
                ("l", "Logs", "Log"),
                ("m", "Menu", "Menu"),
                ("e", "Shell", "Shell"),
                ("Esc ← →", "List", "Elenco"),
            ],
            &bar(&h),
        );
        h.key(Key::Enter);
        expect(
            &[
                ("Enter", "Details", "Dettagli"),
                ("← → ↑ ↓", "Move", "Sposta"),
                ("PgUp/Dn", "Container", "Container"),
                ("Esc", "Unselect", "Deseleziona"),
                ("l", "Logs", "Log"),
                ("q", "List", "Elenco"),
            ],
            &bar(&h),
        );
        h.key(Key::Enter);
        expect(
            &[
                ("↑ ↓ PgUp/Dn", "Scroll", "Scorri"),
                ("← →", "Other panel", "Altro pannello"),
                ("/", "Filter", "Filtro"),
                ("Home End", "Top/end", "Inizio/fine"),
                ("Esc", "Back", "Indietro"),
                ("q", "List", "Elenco"),
            ],
            &bar(&h),
        );
        h.key(Key::Char('/'));
        expect(
            &[
                ("Enter", "Keep filter", "Tieni il filtro"),
                ("Esc", "Clear filter", "Togli il filtro"),
                ("^U", "Clear text", "Cancella il testo"),
                ("↑ ↓", "Scroll", "Scorri"),
            ],
            &bar(&h),
        );
    });
}

#[test]
fn req_131_req_148_l_m_e_q_in_every_mode_except_while_filtering() {
    for_each_lang(|lang| {
        let modes: [&[Key]; 3] = [&[], &[Key::Enter], &[Key::Enter, Key::Enter]];
        for mode in modes {
            let mut h = open(lang);
            let id = id_of(&h, "nextcloud-app");
            h.keys(mode);
            let out = h.key(Key::Char('l'));
            assert_eq!(h.app.screen, Screen::Log { id: id.clone() }, "l apre la vista log");
            assert!(out.iter().any(|e| matches!(e, Effect::LogOpen { .. })));
            h.key(Key::Char('q'));
            assert_eq!(h.app.screen, Screen::List, "la vista log chiusa torna all'elenco");

            let mut h = open(lang);
            h.keys(mode);
            h.key(Key::Char('m'));
            assert_eq!(h.app.screen, Screen::Menu { id: id.clone() }, "m apre il menu");

            let mut h = open(lang);
            h.keys(mode);
            let out = h.key(Key::Char('e'));
            assert_eq!(h.app.screen, Screen::Shell { id: id.clone() }, "e apre la shell");
            assert!(out.iter().any(|e| matches!(e, Effect::Shell { .. })));

            let mut h = open(lang);
            h.keys(mode);
            h.key(Key::Char('q'));
            assert_eq!(h.app.screen, Screen::List);
            assert_eq!(h.app.list.selected.as_deref(), Some(id.as_str()), "il cursore resta sul container");
        }
        // mentre si scrive il filtro sono lettere
        let mut h = open(lang);
        h.keys(&[Key::Char('/'), Key::Char('q'), Key::Char('l'), Key::Char('m'), Key::Char('e')]);
        assert!(matches!(h.app.screen, Screen::Single { .. }));
        assert_eq!(view(&h).filter, "qlme");
    });
}

#[test]
fn req_132_keys_without_selection() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let first = |h: &Harness| list_rows(&h.render(W, H), "Env")[0].clone();
        assert!(first(&h).starts_with("APACHE_BODY_LIMIT"));
        h.key(Key::Down);
        assert!(first(&h).starts_with("DATABASE_URL"), "↓ scorre di una riga");
        h.key(Key::Char('j'));
        h.key(Key::Char('k'));
        assert!(first(&h).starts_with("DATABASE_URL"));
        h.key(Key::Up);
        assert!(first(&h).starts_with("APACHE"));
        h.key(Key::End);
        assert!(first(&h).starts_with("MYSQL_PASSWORD"), "fine di Env: 16 righe, 13 visibili");
        h.key(Key::Home);
        assert!(first(&h).starts_with("APACHE"));
        // tasti senza significato non chiudono
        h.keys(&[Key::Char('x'), Key::Char('z'), Key::Char('1')]);
        assert!(matches!(h.app.screen, Screen::Single { .. }));
        // Enter seleziona l'intestazione; / e Ctrl+F aprono il filtro
        h.key(Key::Enter);
        assert_eq!(view(&h).sel, Some(PanelId::Container));
        let mut h = open(lang);
        h.key(Key::Char('/'));
        assert!(view(&h).filtering);
        let mut h = open(lang);
        h.key(Key::Ctrl('f'));
        assert!(view(&h).filtering);
        // ← → Esc Ctrl+C tornano all'elenco
        for k in [Key::Left, Key::Right, Key::Esc, Key::Ctrl('c')] {
            let mut h = open(lang);
            let out = h.key(k);
            assert_eq!(h.app.screen, Screen::List, "{k:?}");
            assert!(!out.contains(&Effect::Quit));
        }
    });
}

#[test]
fn req_133_selected_panel_cyan_bold_arrows_move_esc_unselects() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.key(Key::Enter);
        let buf = h.render(W, H);
        let cell = buf.cell((0, 0)).unwrap();
        assert_eq!(cell.fg, Color::Cyan);
        assert!(cell.modifier.contains(Modifier::BOLD), "bordo in grassetto");
        assert_eq!(fg_at(&buf, 2, 0), Color::Cyan, "titolo azzurro");
        for (k, p) in [
            (Key::Down, PanelId::Cpu),
            (Key::Right, PanelId::Mem),
            (Key::Char('j'), PanelId::Io),
            (Key::Char('h'), PanelId::Net),
            (Key::Char('k'), PanelId::Cpu),
            (Key::Left, PanelId::Cpu),
            (Key::Down, PanelId::Net),
            (Key::Down, PanelId::Env),
            (Key::Down, PanelId::Env),
        ] {
            h.key(k);
            assert_eq!(view(&h).sel, Some(p), "{k:?}");
        }
        let buf = h.render(W, H);
        let (x, y) = find_text(&buf, "┌Env").unwrap();
        assert_eq!(fg_at(&buf, x, y), Color::Cyan);
        h.key(Key::Esc);
        assert_eq!(view(&h).sel, None);
        let buf = h.render(W, H);
        assert_eq!(fg_at(&buf, 0, 0), Color::Reset, "senza selezione il bordo è nel colore normale");
        // Ctrl+C toglie la selezione
        h.keys(&[Key::Enter, Key::Ctrl('c')]);
        assert_eq!(view(&h).sel, None);
        assert!(matches!(h.app.screen, Screen::Single { .. }));
    });
}

#[test]
fn req_136_detail_scroll_page_home_end_other_panel_and_back() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Enter]);
        assert!(view(&h).detail);
        let _ = h.render(W, H);
        h.key(Key::Down);
        assert_eq!(view(&h).list_off, 1);
        h.key(Key::Char('k'));
        assert_eq!(view(&h).list_off, 0);
        // 120x40 con la cartella dei dettagli di 46 righe: elenco alto 31, 29 visibili, pagina di 28
        h.key(Key::PageDown);
        assert_eq!(view(&h).list_off, 17, "una pagina, senza andare oltre la fine (46 - 29)");
        h.key(Key::PageUp);
        assert_eq!(view(&h).list_off, 0);
        h.key(Key::Char(' '));
        assert_eq!(view(&h).list_off, 17, "Spazio come PgDn");
        let mut short = open(lang);
        short.keys(&[Key::Enter, Key::Enter]);
        let _ = short.render(W, 24);
        short.key(Key::PageDown);
        assert_eq!(view(&short).list_off, 12, "a 24 righe: elenco alto 15, 13 visibili, pagina di 12");
        h.key(Key::Home);
        assert_eq!(view(&h).list_off, 0);
        h.key(Key::End);
        assert!(view(&h).list_off > 0);
        // ← → passano al pannello vicino, fermi al primo e all'ultimo, e tolgono il filtro
        h.key(Key::Left);
        assert_eq!(view(&h).sel, Some(PanelId::Container), "fermo al primo");
        h.keys(&[Key::Char('/'), Key::Char('x'), Key::Enter]);
        assert_eq!(view(&h).filter, "x");
        h.key(Key::Right);
        assert_eq!(view(&h).sel, Some(PanelId::Cpu));
        assert_eq!(view(&h).filter, "");
        h.keys(&[Key::Right, Key::Right, Key::Right, Key::Right, Key::Right]);
        assert_eq!(view(&h).sel, Some(PanelId::Env), "fermo all'ultimo");
        // Esc torna ai pannelli con lo stesso pannello selezionato
        h.key(Key::Esc);
        assert!(!view(&h).detail);
        assert_eq!(view(&h).sel, Some(PanelId::Env));
    });
}

#[test]
fn req_137_filter_while_typing_kept_and_cleared() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.key(Key::Down);
        h.keys(&[Key::Char('/'), Key::Char('s'), Key::Char('m'), Key::Char('T')]);
        assert_eq!(view(&h).env_off, 0, "l'elenco riparte dall'inizio a ogni modifica");
        let buf = h.render(W, H);
        let title = it_en(lang, "Env (3 of 16) · filter: smT█", "Env (3 di 16) · filtro: smT█");
        assert_shows(&buf, title);
        let rows = list_rows(&buf, "Env (");
        assert_eq!(rows.iter().filter(|r| !r.is_empty()).count(), 3, "SMTP_HOST, SMTP_PASSWORD, SMTP_PORT: {rows:?}");
        // Backspace, Ctrl+U, spazio
        h.key(Key::Backspace);
        assert_eq!(view(&h).filter, "sm");
        h.key(Key::Ctrl('u'));
        assert_eq!(view(&h).filter, "");
        h.keys(&[Key::Char('z'), Key::Char(' '), Key::Char('q')]);
        assert_shows(&h.render(W, H), it_en(lang, "nothing matches the filter", "nessuna riga corrisponde al filtro"));
        // Enter tiene il filtro, senza █, e i tasti tornano quelli del modo
        h.key(Key::Ctrl('u'));
        h.keys(&[Key::Char('p'), Key::Char('a'), Key::Char('t'), Key::Char('h'), Key::Enter]);
        let buf = h.render(W, H);
        assert_shows(&buf, it_en(lang, "Env (1 of 16) · filter: path─", "Env (1 di 16) · filtro: path─"));
        assert!(!view(&h).filtering);
        // Esc toglie il filtro tenuto
        h.key(Key::Esc);
        assert_eq!(view(&h).filter, "");
        assert!(matches!(h.app.screen, Screen::Single { .. }), "Esc toglie solo il filtro");
        // e mentre si scrive
        h.keys(&[Key::Char('/'), Key::Char('a'), Key::Ctrl('c')]);
        assert!(!view(&h).filtering && view(&h).filter.is_empty());
        // nel dettaglio il filtro trova le sezioni intere
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Enter, Key::Char('/')]);
        h.type_text(&it_en(lang, "process", "processo").to_lowercase());
        let buf = h.render(W, H);
        let rows = list_rows(&buf, it_en(lang, "Container details", "Dettagli Container"));
        assert!(rows.iter().any(|r| r.starts_with(it_en(lang, "working dir", "cartella di lavoro"))), "{rows:?}");
        // ↑ ↓ fanno scorrere anche mentre si scrive
        let mut h = open(lang);
        h.key(Key::Char('/'));
        h.key(Key::Down);
        assert_eq!(view(&h).env_off, 1);
    });
}

#[test]
fn req_194_the_filter_searches_the_redacted_text() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.key(Key::Char('/'));
        h.type_text("Nc-db-Rossi");
        assert_shows(&h.render(W, H), it_en(lang, "nothing matches the filter", "nessuna riga corrisponde al filtro"));
        h.key(Key::Ctrl('u'));
        h.type_text("redacted");
        let rows = list_rows(&h.render(W, H), "Env (");
        assert!(rows.iter().any(|r| r.starts_with("MYSQL_PASSWORD")), "{rows:?}");
        // anche le etichette del dettaglio Container
        let mut h = open(lang);
        h.keys(&[Key::Enter, Key::Enter, Key::Char('/')]);
        h.type_text("apr1");
        assert_not_shows(&h.render(W, H), "traefik.http.middlewares");
    });
}

#[test]
fn req_145_pgup_pgdn_reopen_on_the_neighbour_without_selection_and_move_the_list_cursor() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let order = h.shown_names();
        let i = order.iter().position(|n| n == "nextcloud-app").unwrap();
        h.key(Key::Enter);
        h.key(Key::PageDown);
        let next = &order[i + 1];
        assert_eq!(h.selected_name().as_deref(), Some(next.as_str()), "il cursore dell'elenco lo segue");
        assert_eq!(view(&h).sel, None, "senza pannelli selezionati");
        assert!(!view(&h).history.has_data(), "grafici vuoti");
        assert!(h.effects.iter().filter(|e| matches!(e, Effect::Inspect { .. })).count() >= 2);
        assert_shows(&h.render(W, H), &format!("┌ {next} "));
        h.key(Key::PageUp);
        assert_eq!(h.selected_name().as_deref(), Some("nextcloud-app"));
        // fermi al primo e all'ultimo
        let mut h = open_on(lang, &order[0], 0, false);
        h.key(Key::PageUp);
        assert_eq!(h.selected_name().as_deref(), Some(order[0].as_str()));
        let last = order.last().unwrap();
        let mut h = open_on(lang, last, 0, false);
        h.key(Key::PageDown);
        assert_eq!(h.selected_name().as_deref(), Some(last.as_str()));
    });
}

#[test]
fn req_147_home_end_and_wheel_in_the_current_mode() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        h.key(Key::WheelDown);
        assert_eq!(view(&h).env_off, 1, "la rotella vale come ↓");
        h.key(Key::WheelUp);
        assert_eq!(view(&h).env_off, 0);
        h.key(Key::End);
        assert_eq!(view(&h).env_off, 3);
        h.keys(&[Key::Enter, Key::WheelDown]);
        assert_eq!(view(&h).sel, Some(PanelId::Cpu), "nel modo selezione la rotella sposta la selezione");
        assert_eq!(cells_text(&h.render(W, H), 0, 0, 1), "┌");
    });
}
