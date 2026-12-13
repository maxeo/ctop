//! Capitolo 1, avvio e connessione: tolleranza, schermata di connessione, errori, riconnessione, tasti,
//! dimensioni (REQ-7 - REQ-13), nelle due lingue (REQ-224).

use ctop_core::app::{Effect, Key};
use ctop_core::engine::{ConnectFailure, EngineEvent};
use ctop_core::i18n::Lang;
use ctop_core::model::{Container, State};
use ctop_core::testkit::{
    Harness, OVERLAP_SIZES, SCREEN_SIZES, assert_not_shows, assert_shows, fg_at, for_each_lang, row_text, screen_text,
};
use ratatui::style::Color;

const DOCKER: &str = "unix:///var/run/docker.sock";
const PODMAN: &str = "unix:///run/user/1000/podman/podman.sock";

fn attempting(h: &mut Harness, ep: &str) {
    h.engine(EngineEvent::Attempting { endpoint: ep.to_string() });
}

fn refused() -> ConnectFailure {
    ConnectFailure::Other("dial unix /var/run/docker.sock: connect: no such file or directory".to_string())
}

fn some_containers(n: usize) -> Vec<Container> {
    (0..n).map(|i| Container::new(&format!("{i:064x}"), &format!("c{i}"), State::Running)).collect()
}

#[test]
fn req_7_list_stays_for_two_seconds_and_fills_as_soon_as_engine_answers() {
    let mut h = Harness::new(Lang::En);
    assert_eq!(h.connects(), 1, "il primo tentativo parte subito");
    attempting(&mut h, DOCKER);
    h.tick(1);
    let buf = h.render(80, 24);
    assert_shows(&buf, "0 containers");
    assert_not_shows(&buf, "connecting");
    // Il motore risponde a metà del secondo: l'elenco si riempie subito, senza aspettare il tick.
    h.engine(EngineEvent::Connected);
    h.engine(EngineEvent::Containers(some_containers(3)));
    assert_shows(&h.render(80, 24), "3 containers");
}

#[test]
fn req_7_header_in_italian_uses_invariant_plural() {
    let mut h = Harness::new(Lang::It);
    attempting(&mut h, DOCKER);
    h.tick(1);
    assert_shows(&h.render(80, 24), "0 container");
}

#[test]
fn req_8_connecting_screen_after_two_seconds_with_line_from_first_draw() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, DOCKER);
    h.tick(2);
    let buf = h.render(80, 24);
    let title: String = row_text(&buf, 1).chars().skip(2).take(26).collect();
    assert_eq!(title, "┌ ctop-rs - connecting ───");
    let line: String = row_text(&buf, 3).chars().skip(5).collect();
    assert_eq!(
        line.trim_end().trim_end_matches('│').trim_end(),
        "[21:14:07 CET] connecting to unix:///var/run/docker.sock (2s)"
    );
    // titolo e testo nei colori normali del testo
    assert_eq!(fg_at(&buf, 4, 1), Color::Reset);
    assert_eq!(fg_at(&buf, 5, 3), Color::Reset);
}

#[test]
fn req_8_line_updates_in_place_every_second() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, DOCKER);
    h.tick(5);
    let buf = h.render(100, 24);
    assert_shows(&buf, "[21:14:10 CET] connecting to unix:///var/run/docker.sock (5s)");
    assert_eq!(h.app.connect.lines().count(), 1, "una sola riga, aggiornata sul posto");
    assert!(row_text(&buf, 5).trim_matches(|c| c == ' ' || c == '│').is_empty());
}

#[test]
fn req_8_podman_address_adds_socket_activation_note() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, PODMAN);
    h.tick(3);
    let line = ctop_core::connect::line_text(Lang::En, h.app.connect.lines().next().unwrap());
    assert_eq!(
        line,
        "[21:14:08 CET] connecting to unix:///run/user/1000/podman/podman.sock (3s) - waiting for the Podman API service to start (socket activation); on slow devices this takes up to a minute"
    );
    let it = ctop_core::connect::line_text(Lang::It, h.app.connect.lines().next().unwrap());
    assert_eq!(
        it,
        "[21:14:08 CET] connessione a unix:///run/user/1000/podman/podman.sock (3 s) - in attesa che parta il servizio API di Podman (socket activation); sui dispositivi lenti serve fino a un minuto"
    );
}

#[test]
fn req_9_lost_connection_keeps_list_for_two_seconds_then_reconnecting_screen() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, DOCKER);
    h.engine(EngineEvent::Connected);
    h.tick(3);
    h.engine(EngineEvent::Lost);
    assert_eq!(h.connects(), 2, "dopo la caduta riparte un tentativo");
    attempting(&mut h, DOCKER);
    h.tick(1);
    assert!(!h.app.connect.showing_screen(), "per 2 secondi resta l'elenco");
    h.tick(1);
    let buf = h.render(100, 24);
    assert_shows(&buf, "connection lost, reconnecting to unix:///var/run/docker.sock (2s)");
}

#[test]
fn req_10_error_screen_is_yellow_and_retries_every_three_seconds() {
    let mut h = Harness::new(Lang::En);
    h.engine(EngineEvent::Failed(refused()));
    h.tick(1);
    let buf = h.render(120, 24);
    assert!(row_text(&buf, 1).contains(" ctop-rs - error "));
    assert_eq!(fg_at(&buf, 4, 1), Color::Yellow, "titolo giallo");
    assert_eq!(fg_at(&buf, 2, 1), Color::Yellow, "bordo giallo");
    let (x, y) = assert_shows(
        &buf,
        "[21:14:06 CET] dial unix /var/run/docker.sock: connect: no such file or directory (retrying in 3s)",
    );
    assert_eq!(fg_at(&buf, x, y), Color::Yellow, "testo giallo");
    assert_eq!(h.connects(), 1);
    h.tick(2);
    assert_eq!(h.connects(), 2, "nuovo tentativo 3 secondi dopo l'errore");
    // Lo stesso errore aggiorna la sua riga invece di aggiungerne una.
    attempting(&mut h, DOCKER);
    h.engine(EngineEvent::Failed(refused()));
    h.tick(1);
    assert_eq!(h.app.connect.lines().count(), 1);
    assert_shows(&h.render(120, 24), "[21:14:09 CET] dial unix");
}

#[test]
fn req_10_different_messages_stack_with_blank_line_newest_at_bottom_max_24() {
    let mut h = Harness::new(Lang::En);
    h.engine(EngineEvent::Failed(refused()));
    h.tick(1);
    h.tick(2);
    attempting(&mut h, PODMAN);
    h.tick(1);
    let buf = h.render(140, 24);
    let (_, y_err) = assert_shows(&buf, "dial unix");
    let (_, y_new) = assert_shows(&buf, "connecting to unix:///run/user/1000/podman/podman.sock");
    assert_eq!(y_new, y_err + 2, "separati da una riga vuota, il più nuovo sotto");
    for i in 0..30 {
        h.engine(EngineEvent::Failed(ConnectFailure::Other(format!("error number {i}"))));
        h.tick(1);
    }
    assert_eq!(h.app.connect.lines().count(), 24, "al massimo 24 messaggi");
    let buf = h.render(140, 24);
    assert_shows(&buf, "error number 29");
    assert_not_shows(&buf, "error number 0 ");
}

#[test]
fn req_3_req_5_req_10_translated_failure_messages() {
    let tried = vec!["/run/user/1000/podman/podman.sock".to_string(), "/run/podman/podman.sock".to_string()];
    let f = ConnectFailure::NoPodmanSocket { tried };
    assert_eq!(
        f.message(Lang::En),
        "no Podman API socket found (tried /run/user/1000/podman/podman.sock, /run/podman/podman.sock); enable it with \"systemctl --user enable --now podman.socket\" (rootless) or \"systemctl enable --now podman.socket\" (root), or set CONTAINER_HOST"
    );
    let ssh = ConnectFailure::UnsupportedContainerHost { value: "ssh://core@host".to_string() };
    assert_eq!(
        ssh.message(Lang::En),
        "CONTAINER_HOST=\"ssh://core@host\" is not supported: use a unix:// or tcp:// address (ssh:// is not)"
    );
    assert!(ssh.message(Lang::It).contains("CONTAINER_HOST=\"ssh://core@host\""));
}

#[test]
fn req_11_screen_closes_as_soon_as_engine_answers() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, PODMAN);
    h.tick(4);
    assert!(h.app.connect.showing_screen());
    h.engine(EngineEvent::Connected);
    assert!(!h.app.connect.showing_screen());
    assert_shows(&h.render(80, 24), "0 containers");
}

#[test]
fn req_12_only_q_esc_ctrl_c_on_connecting_screen() {
    for key in [Key::Char('x'), Key::Enter, Key::Char('h'), Key::Down, Key::Char('H')] {
        let mut h = Harness::new(Lang::En);
        attempting(&mut h, DOCKER);
        h.tick(2);
        assert!(h.key(key).is_empty(), "{key:?} non fa nulla");
        assert!(h.app.connect.showing_screen());
    }
    for key in [Key::Char('q'), Key::Esc, Key::Ctrl('c')] {
        let mut h = Harness::new(Lang::En);
        attempting(&mut h, DOCKER);
        h.tick(2);
        assert_eq!(h.key(key), vec![Effect::Quit], "{key:?} chiude il programma");
    }
}

#[test]
fn req_13_box_fills_terminal_with_margins_and_has_minimum_size() {
    let mut h = Harness::new(Lang::En);
    attempting(&mut h, DOCKER);
    h.tick(2);
    let buf = h.render(80, 24);
    assert_eq!(row_text(&buf, 0).trim(), "", "una riga libera sopra");
    assert!(row_text(&buf, 1).starts_with("  ┌"));
    assert!(row_text(&buf, 1).ends_with("┐  "));
    assert!(row_text(&buf, 22).starts_with("  └"));
    assert_eq!(row_text(&buf, 23).trim(), "", "una riga libera sotto");
    // Terminale piccolo: il riquadro resta di almeno 20x5 (se ne vede la parte che entra), nessun errore.
    let buf = h.render(12, 4);
    assert!(row_text(&buf, 1).starts_with("  ┌ ctop-rs"));
    for (w, hgt) in SCREEN_SIZES {
        let _ = h.render(w, hgt);
    }
}

#[test]
fn req_207_req_224_connection_screen_at_all_sizes_in_both_languages_without_overlap() {
    for_each_lang(|lang| {
        let mut h = Harness::new(lang);
        attempting(&mut h, PODMAN);
        h.tick(2);
        h.engine(EngineEvent::Failed(refused()));
        h.tick(1);
        for (w, hgt) in SCREEN_SIZES {
            let _ = h.render(w, hgt);
        }
        for (w, hgt) in OVERLAP_SIZES {
            let buf = h.render(w, hgt);
            // nessun testo copre il bordo destro del riquadro
            for y in 2..hgt - 2 {
                let cell = buf.cell((w - 3, y)).unwrap().symbol().to_string();
                assert_eq!(cell, "│", "{lang:?} {w}x{hgt} riga {y}:\n{}", screen_text(&buf));
            }
        }
    });
}
