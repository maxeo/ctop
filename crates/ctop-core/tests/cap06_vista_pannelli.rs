//! Capitolo 6, vista singola: apertura, disposizione, intestazione, grafici ed Env (REQ-117 - REQ-129,
//! REQ-144, REQ-193, REQ-207, REQ-224). Ogni test in tutte le lingue.

mod comune_singola;

use comune_singola::*;
use ctop_core::app::{Effect, Key};
use ctop_core::engine::EngineEvent;
use ctop_core::i18n::Lang;
use ctop_core::model::State;
use ctop_core::screens::Screen;
use ctop_core::screens::single::{KEYS_DETAIL, KEYS_FILTER, KEYS_SELECT, KEYS_VIEW, current_keys};
use ctop_core::testkit::{
    ContainerBuilder, OVERLAP_SIZES, SCREEN_SIZES, assert_not_shows, assert_shows, cells_text, fg_at, find_text,
    for_each_lang, row_text,
};
use ratatui::style::{Color, Modifier};

#[test]
fn req_117_o_right_and_menu_open_the_single_view_on_the_whole_terminal() {
    for_each_lang(|lang| {
        for keys in [vec![Key::Char('o')], vec![Key::Right], vec![Key::Enter, Key::Char('o')]] {
            let mut h = on_list(lang, "nextcloud-app");
            let id = id_of(&h, "nextcloud-app");
            h.keys(&keys);
            assert_eq!(h.app.screen, Screen::Single { id: id.clone() });
            assert!(h.effects.contains(&Effect::Inspect { id }), "chiede i dettagli al motore");
            let buf = h.render(W, H);
            assert_eq!(cells_text(&buf, 0, 0, 16), "┌ nextcloud-app ");
            assert!(row_text(&buf, H - 1).contains("Esc ← →"), "la barra in fondo");
        }
        // si aggiorna a ogni lettura (una al secondo)
        let mut h = open_on(lang, "nextcloud-app", 1, true);
        let before = line_with(&h.render(W, H), "CPU");
        h.readings(3, step);
        assert_ne!(line_with(&h.render(W, H), "CPU"), before);
    });
}

#[test]
fn req_118_too_small_terminal_shows_only_the_message_and_keys_still_work() {
    for_each_lang(|lang| {
        let mut h = open(lang);
        let msg = it_en(lang, "screen too small!", "schermo troppo piccolo!");
        for (w, hh) in [(39, 16), (40, 15), (20, 5)] {
            let buf = h.render(w, hh);
            let shown: String = msg.chars().take(usize::from(w)).collect();
            assert_eq!(row_text(&buf, 0).trim_end(), shown, "{w}x{hh}: in alto a sinistra");
            assert!((1..hh).all(|y| row_text(&buf, y).trim().is_empty()), "nient'altro");
        }
        // PgDn funziona lo stesso e allargando la vista ricompare sul container nuovo
        let _ = h.render(36, 12);
        h.key(Key::PageDown);
        let buf = h.render(W, H);
        assert_not_shows(&buf, msg);
        assert_not_shows(&buf, "┌ nextcloud-app");
        assert_eq!(cells_text(&buf, 0, 0, 2), "┌ ");
    });
}

#[test]
fn req_119_layout_side_by_side_from_110_columns_stacked_below() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(110, 40);
        let (cx, cy) = find_text(&buf, "┌CPU").unwrap();
        let (mx, my) = find_text(&buf, "┌MEM").unwrap();
        let (nx, ny) = find_text(&buf, "┌NET").unwrap();
        let (ix, iy) = find_text(&buf, "┌IO").unwrap();
        assert_eq!((cx, mx, my), (0, 55, cy), "CPU e MEM affiancati a metà larghezza");
        assert_eq!((nx, ix, iy), (0, 55, ny));
        assert!(ny > cy);
        let (ex, ey) = find_text(&buf, "┌Env").unwrap();
        assert_eq!(ex, 0);
        assert!(ey > ny);
        assert!(row_text(&buf, 38).contains("Enter"), "barra dei tasti nelle ultime 2 righe");
        let buf = h.render(109, 40);
        let ys: Vec<u16> = ["┌CPU", "┌MEM", "┌NET", "┌IO"].iter().map(|t| find_text(&buf, t).unwrap().1).collect();
        assert!(ys.windows(2).all(|p| p[0] < p[1]), "uno sopra l'altro sotto 110 colonne");
        assert!(["┌CPU", "┌MEM", "┌NET", "┌IO"].iter().all(|t| find_text(&buf, t).unwrap().0 == 0));
        // Env compare solo con almeno 3 righe
        assert_not_shows(&h.render(80, 24), "┌Env");
    });
}

#[test]
fn req_120_panel_heights_preferred_then_max_when_env_does_not_need_rows() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(120, 40);
        let cpu = find_text(&buf, "┌CPU").unwrap().1;
        let net = find_text(&buf, "┌NET").unwrap().1;
        let env = find_text(&buf, "┌Env").unwrap().1;
        assert_eq!((net - cpu, env - net), (10, 6), "altezze preferite: 10 e 6");
        // container con 2 variabili e terminale alto: i pannelli salgono fino alla massima (14 e 10)
        let h = open_on(lang, "grafana", 5, false);
        let buf = h.render(120, 60);
        let cpu = find_text(&buf, "┌CPU").unwrap().1;
        let net = find_text(&buf, "┌NET").unwrap().1;
        assert_eq!(net - cpu, 14);
    });
}

#[test]
fn req_121_header_title_image_state_and_fields_in_1_2_3_columns() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(W, H);
        let (x, y) = find_text(&buf, "nextcloud:30-apache").unwrap();
        assert_eq!((x, y), (2, 1));
        assert!(buf.cell((x, y)).unwrap().modifier.contains(Modifier::BOLD), "immagine in grassetto");
        let (sx, _) = find_text(&buf, "● running").unwrap();
        assert_eq!(fg_at(&buf, sx, 1), Color::Green);
        assert!(buf.cell((sx, 1)).unwrap().modifier.contains(Modifier::BOLD));
        assert_eq!(sx as usize + "● running".chars().count(), W as usize - 2, "a destra");
        let uptime = it_en(lang, "uptime", "attivo da");
        let (ux, uy) = find_text(&buf, uptime).unwrap();
        assert_eq!(fg_at(&buf, ux, uy), Color::Green, "nome del campo nel colore secondario");
        let id_y = find_text(&buf, "id ").unwrap().1;
        assert_eq!(uy, id_y, "2 colonne da 64 a 134");
        // 1 colonna sotto 64, 3 da 135
        let buf = h.render(63, H);
        assert_eq!(find_text(&buf, uptime).unwrap().1, find_text(&buf, "id ").unwrap().1 + 1);
        let buf = h.render(135, H);
        let created = it_en(lang, "created", "creato");
        assert_eq!(find_text(&buf, created).unwrap().1, find_text(&buf, "id ").unwrap().1);
        // stato non noto
        let mut c = ContainerBuilder::new("strano", State::Other(String::new())).build();
        c.id = "f00".repeat(20);
        let mut h = on_list(lang, "grafana");
        let mut list = h.app.containers.clone();
        list.push(c.clone());
        h.engine(EngineEvent::Containers(list));
        h.app.list.selected = Some(c.id.clone());
        h.key(Key::Char('o'));
        let buf = h.render(W, H);
        let (ux, uy) = find_text(&buf, "● unknown").unwrap();
        assert_eq!(fg_at(&buf, ux, uy), Color::Reset);
    });
}

#[test]
fn req_122_header_values() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(W, H);
        let id = id_of(&h, "nextcloud-app");
        assert!(line_with(&buf, &id[..12]).contains(&id[..12]));
        assert_not_shows(&buf, &id[..13]);
        assert_shows(&buf, it_en(lang, "3 weeks", "3 settimane"));
        assert_shows(&buf, it_en(lang, "Thu Nov 26 07:44:03", "gio 26 nov 07:44:03"));
        assert_shows(&buf, "backend:172.20.0.5, proxy:172.21.0.3");
        assert_shows(&buf, "0.0.0.0:8080 -> 80/tcp");
        // valore tagliato con …
        let ips = line_with(&h.render(80, 24), "backend:172.20.0.5");
        assert!(ips.contains("…") && !ips.contains("172.21.0.3"), "{ips}");
        // senza salute N/A, rete host, nessuna porta, fermo senza pids
        let buf = open_on(lang, "homeassistant", 3, false).render(W, H);
        assert!(line_with(&buf, "IP").contains("host"));
        assert!(line_with(&buf, it_en(lang, "health", "salute")).contains(it_en(lang, "N/A", "N/D")));
        assert!(line_with(&buf, it_en(lang, "ports", "porte")).contains(it_en(lang, "none", "nessuna")));
        let buf = open_on(lang, "nextcloud-cron", 3, false).render(W, H);
        let pids = line_with(&buf, it_en(lang, "pids", "pid "));
        assert!(pids.contains("-"), "{pids}");
        let buf = open_on(lang, "backup-restic", 0, false).render(W, H);
        assert!(line_with(&buf, it_en(lang, "uptime", "attivo da")).contains(" -"));
    });
}

#[test]
fn req_123_state_and_health_colors() {
    for_each_lang(|lang| {
        for (name, text, color) in [
            ("uptime-kuma", "● paused", Color::Yellow),
            ("nextcloud-cron", "● exited", Color::Red),
            ("frigate", "● restarting", Color::Yellow),
            ("backup-restic", "● created", Color::Yellow),
            ("grafana", "● running", Color::Green),
        ] {
            let buf = open_on(lang, name, 0, false).render(W, H);
            let (x, y) = find_text(&buf, text).unwrap();
            assert_eq!(fg_at(&buf, x, y), color, "{name}");
        }
        for (name, health, color) in [
            ("jellyfin", "unhealthy", Color::Red),
            ("redis-cache", "starting", Color::Yellow),
            ("Plex", "healthy", Color::Green),
        ] {
            let buf = open_on(lang, name, 0, false).render(W, H);
            let (x, y) = find_text(&buf, health).unwrap();
            assert_eq!(fg_at(&buf, x, y), color, "{name}");
        }
    });
}

#[test]
fn req_124_cpu_title_bars_and_scale() {
    for_each_lang(|lang| {
        let h = open_on(lang, "nextcloud-app", 0, true);
        let buf = h.render(W, H);
        assert_eq!(cells_text(&buf, 0, 7, 5), "┌CPU─", "senza dati solo CPU");
        let h = open(lang);
        let buf = h.render(W, H);
        // 90 letture: valori 0,2,..,12 ripetuti, l'ultimo (i=89) è 89%7*2 = 10
        let title = it_en(lang, "CPU 10% · avg 6% · peak 12%", "CPU 10% · media 6% · picco 12%");
        assert_shows(&buf, title);
        let (sx, sy) = find_text(&buf, "25%").unwrap();
        assert_eq!(sx + 3, 59, "scala in alto a destra");
        assert_eq!(fg_at(&buf, sx, sy), Color::Green);
        // il valore più recente sul bordo destro: 10% su scala 25 in 9 righe
        let bottom = 7 + 10 - 2;
        assert_eq!(fg_at(&buf, 58, bottom), Color::Green);
        assert_ne!(buf.cell((58, bottom)).unwrap().symbol(), " ");
    });
}

#[test]
fn req_125_mem_usage_percentage_bar_and_history() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(W, H);
        // ultima lettura: 600M + 89M di 2G
        assert_shows(&buf, it_en(lang, "MEM · peak 689M", "MEM · picco 689M"));
        assert_shows(&buf, "689M / 2G");
        let (px, py) = find_text(&buf, "33.6%").unwrap();
        assert_eq!(fg_at(&buf, px, py), Color::Green);
        assert!(buf.cell((px, py)).unwrap().modifier.contains(Modifier::BOLD));
        let bar = row_text(&buf, py + 1);
        assert!(bar.contains('█') && bar.contains('░'));
        let hist_row = row_text(&buf, py + 6);
        let x = hist_row.chars().position(|c| "▁▂▃▄▅▆▇█".contains(c)).map(|i| i as u16).unwrap();
        assert_eq!(fg_at(&buf, x + 60, py + 6), Color::Blue, "storico in blu");
        // giallo da 70%, rosso da 90%
        let mut h = open(lang);
        h.readings(1, |_, c| c.metrics.mem_used = 1900 * 1024 * 1024);
        let buf = h.render(W, H);
        let (px, py) = find_text(&buf, "92.8%").unwrap();
        assert_eq!(fg_at(&buf, px, py), Color::Red);
        h.readings(1, |_, c| c.metrics.mem_used = 1500 * 1024 * 1024);
        let buf = h.render(W, H);
        let (px, py) = find_text(&buf, "73.2%").unwrap();
        assert_eq!(fg_at(&buf, px, py), Color::Yellow);
        // limite 0
        h.readings(1, |_, c| c.metrics.mem_limit = 0);
        assert_shows(&h.render(W, H), "0.0%");
    });
}

#[test]
fn req_126_req_144_net_and_io_halves_with_rates_peaks_and_charts() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(W, H);
        // ultima velocità di RX: 1000 * (89 % 5 + 1) = 5000 B/s = 5K/s, picco 5K/s
        let rx = line_with(&buf, "↓ RX");
        assert!(rx.contains(&format!("↓ RX 5K/s   {}", it_en(lang, "peak 5K/s", "picco 5K/s"))), "{rx}");
        let (x, y) = find_text(&buf, "↓ RX").unwrap();
        assert_eq!(fg_at(&buf, x + 2, y), Color::Green);
        let (x, y) = find_text(&buf, "↑ TX").unwrap();
        assert_eq!(fg_at(&buf, x + 2, y), Color::Yellow);
        assert!(line_with(&buf, it_en(lang, "↓ read", "↓ lettura")).contains("2K/s"));
        assert!(line_with(&buf, it_en(lang, "↑ write", "↑ scrittura")).contains("1K/s"));
        // grafico sotto il titolo, il più recente a destra
        assert_eq!(fg_at(&buf, 58, y - 1), Color::Green);
    });
}

#[test]
fn req_127_host_network_note_when_both_rates_are_zero() {
    for_each_lang(|lang| {
        let mut h = open_on(lang, "homeassistant", 0, false);
        h.readings(3, |_, _| {});
        let note = it_en(
            lang,
            "host network: the traffic is not counted per container",
            "rete host: il traffico non è contato per container",
        );
        let buf = h.render(W, H);
        let (x, y) = find_text(&buf, note).unwrap();
        assert_eq!(fg_at(&buf, x, y), Color::Green);
        assert_not_shows(&open(lang).render(W, H), note);
    });
}

#[test]
fn req_128_charts_fill_the_whole_width() {
    for_each_lang(|lang| {
        let mut h = open_on(lang, "nextcloud-app", 0, true);
        h.readings(400, |i, c| {
            step(i, c);
            c.metrics.cpu_host_pct = 5.0;
        });
        let buf = h.render(220, 40);
        let bottom = find_text(&buf, "┌NET").unwrap().1 - 2;
        assert_ne!(buf.cell((1, bottom)).unwrap().symbol(), " ", "anche la prima colonna a sinistra");
    });
}

#[test]
fn req_129_req_193_env_sorted_colored_redacted_and_cut() {
    for_each_lang(|lang| {
        let h = open(lang);
        let buf = h.render(W, H);
        let rows = list_rows(&buf, "Env (16)");
        let names: Vec<&str> = rows.iter().map(|r| r.split(' ').next().unwrap()).collect();
        assert_eq!(
            &names[..8],
            [
                "APACHE_BODY_LIMIT",
                "DATABASE_URL",
                "MYSQL_HOST",
                "MYSQL_PASSWORD",
                "NC_APP_2",
                "NC_APP_10",
                "NEXTCLOUD_TRUSTED_DOMAINS",
                "no_proxy"
            ]
        );
        assert!(rows[1].ends_with("= [REDACTED]"), "credenziali nell'indirizzo");
        assert!(rows[3].ends_with("= [REDACTED]"), "nome segreto");
        assert!(rows[6].ends_with('…'), "valore tagliato");
        let (x, y) = find_text(&buf, "APACHE_BODY_LIMIT").unwrap();
        assert_eq!(fg_at(&buf, x, y), Color::Cyan);
        assert_eq!(fg_at(&buf, x + 26, y), Color::Green, "= nel colore secondario");
        assert_eq!(
            row_text(&buf, y).chars().position(|c| c == '='),
            Some(28),
            "colonna larga quanto il nome più lungo"
        );
        // righe che non entrano: lines a-b of n e ▼
        let lines = it_en(lang, "Env (16) · lines 1-13 of 16", "Env (16) · righe 1-13 di 16");
        assert_shows(&buf, lines);
        assert_eq!(cells_text(&buf, W - 1, H - 4, 1), "▼");
        // senza variabili
        let buf = open_on(lang, "grafana", 0, false).render(W, H);
        assert_shows(&buf, it_en(lang, "no environment variables", "nessuna variabile d'ambiente"));
    });
}

#[test]
fn req_207_req_219_req_224_every_size_every_mode_and_keys_visible() {
    for_each_lang(|lang| {
        let modes: [&[Key]; 5] = [
            &[],
            &[Key::Enter],
            &[Key::Enter, Key::Enter],
            &[Key::Char('/'), Key::Char('a')],
            &[Key::Enter, Key::Right, Key::Enter],
        ];
        for keys in modes {
            let mut h = open(lang);
            h.keys(keys);
            for (w, hh) in SCREEN_SIZES {
                let _ = h.render(w, hh);
            }
            for (w, hh) in OVERLAP_SIZES {
                let buf = h.render(w, hh);
                let bar = format!("{}\n{}", row_text(&buf, hh - 2), row_text(&buf, hh - 1));
                for (key, _) in current_keys(view(&h)) {
                    assert!(bar.contains(key), "{w}x{hh}: tasto {key} non visibile in\n{bar}");
                }
                // nessun testo dei pannelli nelle righe della barra
                assert!(!bar.contains('│') && !bar.contains('─'), "{w}x{hh}:\n{bar}");
            }
        }
        assert!([&KEYS_VIEW[..], &KEYS_SELECT, &KEYS_DETAIL, &KEYS_FILTER].iter().all(|k| !k.is_empty()));
    });
}

#[test]
fn req_213_req_216_req_217_italian_texts_and_shared_formats() {
    let buf = open(Lang::It).render(W, H);
    for t in [
        "attivo da",
        "creato",
        "salute",
        "riavvii",
        "3 settimane",
        "gio 26 nov 07:44:03",
        "Seleziona pannello",
        "Scorri env",
    ] {
        assert_shows(&buf, t);
    }
    assert_shows(&buf, "33.6%");
    assert_shows(&buf, "5K/s");
}
