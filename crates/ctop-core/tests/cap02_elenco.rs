//! Capitolo 2, elenco dei container: disposizione, colonne e celle (REQ-17 - REQ-38), nelle due lingue
//! (REQ-224) e alle dimensioni di REQ-207. Container di prova da `testkit::sample_containers` (ordine di
//! partenza `state`: Plex, grafana, homeassistant, immich..., jellyfin, mosquitto, redis-cache, traefik,
//! uptime-kuma, nextcloud-cron, backup-restic, frigate), sulle righe 3 - 14 di un terminale 120x30. Tasti,
//! barra, aiuto e riga di stato sono in `cap02_elenco_tasti.rs`.

use ctop_core::app::Key;
use ctop_core::config::{Settings, parse_columns};
use ctop_core::i18n::Lang;
use ctop_core::model::{Container, Health, State};
use ctop_core::screens::list::{format_bytes, uptime_text, widths};
use ctop_core::testkit::{
    ContainerBuilder as B, GIB, Harness, MIB, assert_not_shows, assert_shows, bg_at, cells_text, fg_at, find_text,
    for_each_lang, row_text, sample_containers,
};
use ratatui::style::Color;

fn en() -> Harness {
    Harness::connected(Lang::En, sample_containers())
}

fn with_columns(lang: Lang, columns: &str) -> Harness {
    let settings = Settings { columns: parse_columns(columns), ..Settings::default() };
    Harness::connected_with(lang, settings, sample_containers())
}

/// La riga `y` dalla colonna `x`, senza gli spazi in fondo.
fn text_at(buf: &ratatui::buffer::Buffer, x: u16, y: u16, n: u16) -> String {
    cells_text(buf, x, y, n).trim_end().to_string()
}

#[test]
fn req_17_layout_from_top_to_bottom() {
    for_each_lang(|lang| {
        let h = Harness::connected(lang, sample_containers());
        let buf = h.render(120, 30);
        assert!(row_text(&buf, 0).contains("ctop-rs - 21:14:05 CET"), "intestazione");
        assert_eq!(text_at(&buf, 5, 1, 4), if lang == Lang::En { "NAME" } else { "NOME" }, "titoli");
        assert!(row_text(&buf, 2).trim().is_empty(), "riga vuota sotto i titoli");
        assert_eq!(text_at(&buf, 5, 3, 30), "Plex", "prima riga di container");
        assert_eq!(text_at(&buf, 5, 14, 30), "frigate");
        assert!(row_text(&buf, 27).trim().is_empty(), "nessun pannello e nessuna riga di stato");
        assert_eq!(text_at(&buf, 1, 28, 5), "Enter", "barra dei tasti nelle ultime 2 righe");
        assert_eq!(text_at(&buf, 1, 29, 3), "l ←");
    });
}

#[test]
fn req_18_header_counts_containers_shown_after_the_filter() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        let buf = h.render(120, 30);
        let count = if lang == Lang::En { "12 containers" } else { "12 container" };
        assert_eq!(find_text(&buf, count), Some((25, 0)));
        assert_eq!(bg_at(&buf, 60, 0), Color::White);
        assert_eq!(fg_at(&buf, 25, 0), Color::Black);
        h.key(Key::Char('f'));
        h.type_text("gra");
        h.key(Key::Enter);
        let buf = h.render(120, 30);
        let count = if lang == Lang::En { "1 containers" } else { "1 container" };
        assert_eq!(find_text(&buf, count), Some((25, 0)));
        let filter = if lang == Lang::En { "filter: gra" } else { "filtro: gra" };
        assert_eq!(find_text(&buf, filter), Some((40, 0)));
        assert_eq!(find_text(&buf, "v0.1.0"), Some((110, 0)), "la versione finisce 4 colonne prima del bordo");
        h.tick(1);
        assert_shows(&h.render(120, 30), "ctop-rs - 21:14:06 CET");
    });
}

#[test]
fn req_19_capital_h_hides_and_shows_the_header() {
    for_each_lang(|lang| {
        let mut h = Harness::connected(lang, sample_containers());
        h.key(Key::Char('H'));
        let buf = h.render(120, 30);
        assert_not_shows(&buf, "ctop-rs - ");
        assert_eq!(text_at(&buf, 5, 0, 4), if lang == Lang::En { "NAME" } else { "NOME" }, "tutto sale di una riga");
        assert_eq!(text_at(&buf, 5, 2, 30), "Plex");
        h.key(Key::Char('H'));
        let buf = h.render(120, 30);
        assert_eq!(text_at(&buf, 5, 3, 30), "Plex");
        assert_shows(&buf, "ctop-rs - 21:14:05 CET");
    });
}

#[test]
fn req_20_list_follows_new_removed_and_changed_containers() {
    let mut h = en();
    let mut list = sample_containers();
    list.push(B::new("speedtest-tracker", State::Running).cpu(25.0).build());
    list.retain(|c| c.name != "traefik");
    list.iter_mut().find(|c| c.name == "nextcloud-cron").unwrap().state = State::Running;
    list.iter_mut().find(|c| c.name == "redis-cache").unwrap().health = Some(Health::Healthy);
    h.containers(list);
    let buf = h.render(120, 30);
    assert_shows(&buf, "speedtest-tracker");
    assert_not_shows(&buf, "traefik");
    let (_, y) = assert_shows(&buf, "nextcloud-cron");
    assert_eq!(cells_text(&buf, 3, y, 1), "▶", "avviato da fuori");
    let (_, y) = assert_shows(&buf, "redis-cache");
    assert_eq!(cells_text(&buf, 1, y, 1), "☼", "salute cambiata da fuori");
}

#[test]
fn req_22_starting_columns_in_configured_order() {
    for_each_lang(|lang| {
        let h = Harness::connected(lang, sample_containers());
        let buf = h.render(120, 30);
        let at = [(5u16, 30u16), (36, 12), (49, 12), (62, 12), (75, 12), (88, 12), (101, 4), (106, 12)];
        let titles: Vec<String> = at.iter().map(|(x, w)| text_at(&buf, *x, 1, *w)).collect();
        let expected: &[&str] = if lang == Lang::En {
            &["NAME", "CID", "CPU", "MEM", "NET RX/TX", "IO R/W", "PIDS", "UPTIME"]
        } else {
            &["NOME", "CID", "CPU", "MEM", "RETE RX/TX", "IO L/S", "PIDS", "ATTIVO DA"]
        };
        assert_eq!(titles, expected);
        assert_eq!(text_at(&buf, 1, 1, 3), "", "l'indicatore di stato non ha titolo");
    });
    let h = with_columns(Lang::En, "uptime,name");
    let buf = h.render(120, 30);
    assert_eq!(text_at(&buf, 1, 1, 6), "UPTIME", "ordine configurato");
}

#[test]
fn req_23_fixed_widths_and_variable_columns_share_the_rest() {
    use ctop_core::config::Column::*;
    assert_eq!(
        widths(&[Status, Name, Id, Cpu, Mem, Net, Io, Pids, Uptime], 120),
        vec![3, 30, 12, 12, 12, 12, 12, 4, 12]
    );
    assert_eq!(widths(&[Status, Name, Id, Cpu, Mem, Net, Io, Pids, Uptime], 80), vec![3, 30, 12, 4, 4, 4, 4, 4, 4]);
    assert_eq!(widths(&[Name, Image], 40), vec![30, 8]);
    let buf = en().render(120, 30);
    // NAME tagliato a 30 celle, poi una colonna vuota, poi il CID dalla colonna 36
    assert_eq!(cells_text(&buf, 5, 6, 31), "immich-machine-learning-worker ");
    assert_eq!(cells_text(&buf, 0, 3, 5), " ☼ ▶ ", "la riga comincia dalla colonna 2");
}

#[test]
fn req_24_status_indicator_shows_health_and_state() {
    let buf = en().render(120, 30);
    let cell = |y| (cells_text(&buf, 1, y, 1), fg_at(&buf, 1, y), cells_text(&buf, 3, y, 1), fg_at(&buf, 3, y));
    assert_eq!(cell(3), ("☼".into(), Color::Green, "▶".into(), Color::Green), "Plex healthy, running");
    assert_eq!(cell(7), ("⚠".into(), Color::Red, "▶".into(), Color::Green), "jellyfin unhealthy");
    assert_eq!(cell(9), ("◌".into(), Color::Yellow, "▶".into(), Color::Green), "redis-cache starting");
    assert_eq!(cell(11).2, "‖", "paused");
    assert_eq!(cell(11).3, Color::Reset);
    assert_eq!(cell(12).2, "■", "exited");
    assert_eq!(cell(12).3, Color::Red);
    assert_eq!(cell(13).2, "◉", "created");
    assert_eq!(cell(14).2, " ", "restarting: cella vuota");
    assert_eq!(cell(4).0, " ", "senza controllo di salute: cella vuota");
    assert_eq!(bg_at(&buf, 1, 3), Color::Reset, "l'indicatore non prende lo sfondo del cursore");
}

#[test]
fn req_25_name_id_and_image() {
    // il nome arriva senza la "/" iniziale
    assert_eq!(Container::new("abc", "/web", State::Running).name, "web");
    let h = with_columns(Lang::En, "name,id,image");
    let buf = h.render(120, 30);
    let (x, y) = assert_shows(&buf, "grafana");
    assert_eq!(text_at(&buf, x + 31, y, 12), &sample_containers()[0].id[..12]);
    assert_eq!(text_at(&buf, x + 44, y, 30), "grafana/grafana:11.2.0");
}

#[test]
fn req_26_ports_and_ips_show_the_first_entry() {
    let h = with_columns(Lang::En, "name,ports,IPs");
    let buf = h.render(120, 30);
    let (_, y) = assert_shows(&buf, "traefik");
    // larghezze: NAME 30, PORTS e IPs (120 - 30 - 3) / 2 = 43
    assert_eq!(text_at(&buf, 32, y, 43), "80/tcp", "prima le porte esposte e non pubblicate");
    assert_eq!(text_at(&buf, 76, y, 43), "bridge:172.17.0.3", "reti in ordine alfabetico");
    let (_, y) = assert_shows(&buf, "grafana");
    assert_eq!(text_at(&buf, 32, y, 43), "0.0.0.0:3000 -> 3000/tcp");
    let (_, y) = assert_shows(&buf, "homeassistant");
    assert_eq!(text_at(&buf, 76, y, 43), "host", "rete host: solo il nome");
    let traefik = sample_containers().into_iter().find(|c| c.name == "traefik").unwrap();
    assert_eq!(ctop_core::screens::list::port_entries(&traefik), vec!["80/tcp", "0.0.0.0:443 -> 443/tcp"]);
}

#[test]
fn req_27_created_without_the_year() {
    for_each_lang(|lang| {
        let h = with_columns(lang, "name,created");
        let buf = h.render(120, 30);
        let (_, y) = assert_shows(&buf, "grafana");
        let expected = if lang == Lang::En { "Thu Nov 26 07:44:03" } else { "gio 26 nov 07:44:03" };
        assert_eq!(cells_text(&buf, 32, y, 19), expected, "19 caratteri in ogni lingua (REQ-217)");
    });
}

#[test]
fn req_28_cpu_bar_percent_of_one_cpu_colored_on_host_total() {
    let buf = en().render(120, 30);
    // CPU: colonna 49, larga 12
    assert_eq!(text_at(&buf, 49, 6, 12).trim(), "760%", "immich: 760% di un processore");
    assert_eq!(bg_at(&buf, 49, 6), Color::Red, "95% dell'host: rosso");
    assert_eq!(bg_at(&buf, 60, 6), Color::Red, "piena al più al 100%");
    assert_eq!(bg_at(&buf, 49, 7), Color::Yellow, "jellyfin 75% dell'host: giallo");
    assert_eq!(bg_at(&buf, 49, 3), Color::Green, "Plex: verde");
    assert_ne!(bg_at(&buf, 50, 3), Color::Green, "6% di 12 celle: una sola cella");
}

#[test]
fn req_29_cpus_is_percent_of_host_total() {
    let h = with_columns(Lang::En, "name,cpus");
    let buf = h.render(120, 30);
    let (_, y) = assert_shows(&buf, "immich-machine-learning-worker");
    assert!(row_text(&buf, y).contains("95%"));
    let (_, y) = assert_shows(&buf, "jellyfin");
    assert!(row_text(&buf, y).contains("75%"));
}

#[test]
fn req_30_mem_bar_green_with_used_and_limit() {
    let buf = en().render(120, 30);
    // MEM: colonna 62, larga 12; jellyfin 2G / 3G = 66%: 7 celle piene
    assert_eq!(text_at(&buf, 62, 7, 12).trim(), "2G / 3G");
    assert_eq!(bg_at(&buf, 62, 7), Color::Green);
    assert_eq!(bg_at(&buf, 68, 7), Color::Green);
    assert_eq!(bg_at(&buf, 69, 7), Color::Reset);
}

#[test]
fn req_31_bars_under_5_percent_are_drawn_at_5_percent_in_black() {
    let buf = en().render(120, 30);
    assert_eq!(bg_at(&buf, 49, 8), Color::Black, "mosquitto 0% CPU");
    assert_eq!(bg_at(&buf, 50, 8), Color::Reset);
    assert_eq!(bg_at(&buf, 62, 8), Color::Black, "mosquitto 4M su 16G");
}

#[test]
fn req_32_net_and_io_are_totals() {
    let buf = en().render(120, 30);
    assert_eq!(text_at(&buf, 75, 3, 12), "40G / 210G");
    assert_eq!(text_at(&buf, 88, 3, 12), "55G / 4G");
}

#[test]
fn req_33_bytes_are_rounded_integers_with_one_letter() {
    assert_eq!(format_bytes(0), "0B");
    assert_eq!(format_bytes(1023), "1023B");
    assert_eq!(format_bytes(1024), "1K");
    assert_eq!(format_bytes(512 * MIB), "512M");
    assert_eq!(format_bytes(2 * GIB), "2G");
    assert_eq!(format_bytes(1536 * MIB), "2G", "arrotondato");
    assert_eq!(format_bytes(3 * 1024 * GIB), "3T");
    assert_eq!(format_bytes(1024 * 1024 * GIB), "1P");
}

#[test]
fn req_34_pids() {
    let buf = en().render(120, 30);
    assert_eq!(text_at(&buf, 101, 6, 4), "80");
}

#[test]
fn req_35_uptime_uses_one_unit() {
    assert_eq!(uptime_text(Lang::En, Some(45)), "45 seconds");
    assert_eq!(uptime_text(Lang::En, Some(2 * 3600 + 59 * 60)), "2 hours");
    assert_eq!(uptime_text(Lang::En, Some(86_400)), "1 day");
    assert_eq!(uptime_text(Lang::En, Some(3 * 7 * 86_400 + 5)), "3 weeks");
    assert_eq!(uptime_text(Lang::En, Some(400 * 86_400)), "1 year");
    assert_eq!(uptime_text(Lang::En, None), "-");
    assert_eq!(uptime_text(Lang::It, Some(86_400)), "1 giorno");
    assert_eq!(uptime_text(Lang::It, Some(3 * 7 * 86_400)), "3 settimane");
    for_each_lang(|lang| {
        let buf = Harness::connected(lang, sample_containers()).render(120, 30);
        let expected = if lang == Lang::En { "6 days" } else { "6 giorni" };
        assert_eq!(text_at(&buf, 106, 12, 12), expected, "nextcloud-cron, fermo: quanto è rimasto acceso");
    });
}

#[test]
fn req_36_health_and_restarts_are_colored() {
    let h = with_columns(Lang::En, "name,health,restarts");
    let buf = h.render(120, 30);
    let at = |name: &str| assert_shows(&buf, name).1;
    // HEALTH dalla colonna 32 (10 celle), RESTARTS dalla 43 (8 celle)
    assert_eq!((text_at(&buf, 32, at("Plex"), 10), fg_at(&buf, 32, at("Plex"))), ("healthy".into(), Color::Black));
    assert_eq!(
        (text_at(&buf, 32, at("jellyfin"), 10), fg_at(&buf, 32, at("jellyfin"))),
        ("unhealthy".into(), Color::Red)
    );
    let y = at("redis-cache");
    assert_eq!((text_at(&buf, 32, y, 10), fg_at(&buf, 32, y)), ("starting".into(), Color::Yellow));
    assert_eq!(text_at(&buf, 32, at("grafana"), 10), "-");
    assert_eq!((text_at(&buf, 43, at("grafana"), 8), fg_at(&buf, 43, at("grafana"))), ("0".into(), Color::Reset));
    assert_eq!(fg_at(&buf, 43, at("jellyfin")), Color::Yellow, "2 riavvii");
    assert_eq!(fg_at(&buf, 43, at("nextcloud-cron")), Color::Red, "14 riavvii");
    assert_eq!(text_at(&buf, 43, at("backup-restic"), 8), "-", "non noto");
}

#[test]
fn req_37_stopped_containers_show_dash_metrics_and_empty_bar() {
    let buf = en().render(120, 30);
    let y = 12; // nextcloud-cron, exited
    assert_eq!(text_at(&buf, 49, y, 12).trim(), "-", "CPU");
    assert_eq!(bg_at(&buf, 49, y), Color::Black, "resta la traccia del 5%");
    assert_eq!(text_at(&buf, 62, y, 12).trim(), "-", "MEM");
    assert_eq!(text_at(&buf, 75, y, 12), "-", "NET");
    assert_eq!(text_at(&buf, 88, y, 12), "-", "IO");
    assert_eq!(text_at(&buf, 101, y, 4), "-", "PIDS");
    assert_eq!(text_at(&buf, 5, y, 30), "nextcloud-cron", "il nome resta");
}

#[test]
fn req_38_cursor_highlights_the_row_and_follows_the_container() {
    let mut h = en();
    let buf = h.render(120, 30);
    assert_eq!(h.selected_name().as_deref(), Some("Plex"), "all'avvio la prima riga");
    assert_eq!((bg_at(&buf, 5, 3), fg_at(&buf, 5, 3)), (Color::White, Color::Black));
    assert_eq!(bg_at(&buf, 105, 3), Color::White, "tutta la riga");
    h.key(Key::Char('j'));
    assert_eq!(h.selected_name().as_deref(), Some("grafana"));
    h.key(Key::Char('r'));
    assert_eq!(h.selected_name().as_deref(), Some("grafana"), "l'ordine cambia, il cursore resta sul container");
    let mut list = sample_containers();
    list.retain(|c| c.name != "grafana");
    h.containers(list);
    assert_eq!(h.selected_name().as_deref(), Some("frigate"), "container sparito: prima riga (ordine inverso)");
    // fullRowCursor = false: solo la seconda colonna
    let settings = Settings { full_row_cursor: false, ..Settings::default() };
    let h = Harness::connected_with(Lang::En, settings, sample_containers());
    let buf = h.render(120, 30);
    assert_eq!(bg_at(&buf, 5, 3), Color::White, "NAME evidenziato");
    assert_eq!(bg_at(&buf, 36, 3), Color::Reset, "CID no");
    assert_eq!(bg_at(&buf, 35, 3), Color::Reset, "nemmeno lo spazio tra le colonne");
}
