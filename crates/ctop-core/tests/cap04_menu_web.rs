//! Capitolo 4, voci che aprono le viste, indirizzo web (REQ-73 - REQ-79), risposta del `mock` di REQ-16 e
//! riquadri del menu a ogni dimensione (REQ-207) nelle due lingue (REQ-224).

use ctop_core::app::{Effect, Input, Key};
use ctop_core::engine::{ActionError, ActionRequest, ContainerAction, EngineEvent};
use ctop_core::env::EnvVars;
use ctop_core::i18n::Lang;
use ctop_core::model::State;
use ctop_core::screens::Screen;
use ctop_core::screens::menu::{BrowserEnv, web_url};
use ctop_core::testkit::{
    ContainerBuilder as B, Harness, OVERLAP_SIZES, SCREEN_SIZES, assert_shows, fg_at, for_each_lang, row_text,
    sample_containers,
};
use ratatui::style::Color;

fn on(lang: Lang, name: &str) -> Harness {
    let mut h = Harness::connected(lang, sample_containers());
    select(&mut h, name);
    h
}

fn select(h: &mut Harness, name: &str) {
    let id = h.app.containers.iter().find(|c| c.name == name).map(|c| c.id.clone()).expect("container di prova");
    h.app.list.selected = Some(id);
}

fn id_of(h: &Harness, name: &str) -> String {
    h.app.containers.iter().find(|c| c.name == name).map(|c| c.id.clone()).unwrap()
}

fn it_en(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    if lang == Lang::En { en } else { it }
}

fn status_at(h: &Harness) -> (String, Color) {
    let buf = h.render(120, 30);
    (row_text(&buf, 27).trim().to_string(), fg_at(&buf, 2, 27))
}

#[test]
fn req_73_items_open_single_view_log_view_and_shell() {
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('l')]);
    assert_eq!(h.app.screen, Screen::Log { id: id_of(&h, "grafana") });
    assert!(h.effects.iter().any(|e| matches!(e, Effect::LogOpen { tail: 20, .. })));
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Enter]);
    assert_eq!(h.app.screen, Screen::Shell { id: id_of(&h, "grafana") }, "[e] exec shell");
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Enter]);
    assert_eq!(h.app.screen, Screen::Single { id: id_of(&h, "grafana") }, "[o] single view");
}

#[test]
fn req_74_url_of_the_lowest_published_tcp_port() {
    let env = BrowserEnv::default();
    let url = |c| web_url(&c, &env);
    let traefik =
        B::new("t", State::Running).published("0.0.0.0", 443, 443, "tcp").published("0.0.0.0", 80, 80, "tcp").build();
    assert_eq!(url(traefik).as_deref(), Some("http://localhost:80/"));
    let sync = B::new("s", State::Running)
        .published("::", 8384, 8384, "tcp")
        .published("192.168.1.20", 8384, 8384, "tcp")
        .published("0.0.0.0", 443, 443, "udp")
        .build();
    assert_eq!(url(sync).as_deref(), Some("http://192.168.1.20:8384/"), "IPv4 a parità, UDP escluse");
    let ntfy = B::new("n", State::Running).published("::1", 8090, 80, "tcp").build();
    assert_eq!(url(ntfy).as_deref(), Some("http://[::1]:8090/"));
    let empty = B::new("z", State::Running).published("", 8080, 8080, "tcp").build();
    assert_eq!(url(empty).as_deref(), Some("http://localhost:8080/"));
    let v6any = B::new("v", State::Running).published("::", 9000, 9000, "tcp").build();
    assert_eq!(url(v6any).as_deref(), Some("http://localhost:9000/"));
    let udp = B::new("w", State::Running).published("0.0.0.0", 51820, 51820, "udp").exposed(80, "tcp").build();
    assert_eq!(url(udp), None);
}

#[test]
fn req_75_on_a_desktop_the_browser_is_opened_by_the_program() {
    let mut h = on(Lang::En, "grafana");
    assert_eq!(h.key(Key::Char('w')), vec![Effect::OpenBrowser { url: "http://localhost:3000/".into() }]);
    assert!(h.app.active_status().is_none(), "nulla a schermo");
}

#[test]
fn req_76_over_ssh_the_address_goes_to_the_status_line() {
    let env = EnvVars::new().with("SSH_CONNECTION", "192.168.1.50 51822 192.168.1.10 22");
    let b = BrowserEnv::from_env(&env, true);
    assert!(b.ssh);
    assert_eq!(b.ssh_server.as_deref(), Some("192.168.1.10"));
    assert!(BrowserEnv::from_env(&EnvVars::new().with("SSH_TTY", "/dev/pts/0").with("DISPLAY", ":0"), true).ssh);
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.app.browser = b.clone();
        assert!(h.key(Key::Char('w')).is_empty(), "il browser non si apre");
        let text =
            it_en(lang, "open http://192.168.1.10:3000/ in your browser", "apri http://192.168.1.10:3000/ nel browser");
        assert_eq!(status_at(&h), (text.to_string(), Color::Black));
    });
}

#[test]
fn req_77_linux_without_display_shows_the_address() {
    assert!(BrowserEnv::from_env(&EnvVars::new(), true).no_gui);
    assert!(!BrowserEnv::from_env(&EnvVars::new().with("WAYLAND_DISPLAY", "wayland-0"), true).no_gui);
    assert!(!BrowserEnv::from_env(&EnvVars::new(), false).no_gui, "solo su Linux");
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.app.browser = BrowserEnv::from_env(&EnvVars::new(), true);
        assert!(h.key(Key::Char('w')).is_empty());
        let text =
            it_en(lang, "open http://localhost:3000/ in your browser", "apri http://localhost:3000/ nel browser");
        assert_eq!(status_at(&h).0, text);
    });
}

#[test]
fn req_78_browser_that_cannot_start() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.app.update(Input::BrowserFailed { url: "http://localhost:3000/".into() });
        let text = it_en(
            lang,
            "cannot open a browser here, open http://localhost:3000/",
            "qui non si può aprire un browser, apri http://localhost:3000/",
        );
        assert_eq!(status_at(&h).0, text);
    });
}

#[test]
fn req_79_w_without_a_tcp_port_says_so() {
    for_each_lang(|lang| {
        let mut h = on(lang, "Plex");
        assert!(h.key(Key::Char('w')).is_empty());
        let text = it_en(lang, "Plex has no published TCP port to open", "Plex non ha porte TCP pubblicate da aprire");
        assert_eq!(status_at(&h).0, text);
    });
}

#[test]
fn req_16_mock_actions_answer_action_not_implemented() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.engine(EngineEvent::ActionDone {
            id: id_of(&h, "grafana"),
            request: ActionRequest::Action(ContainerAction::Stop),
            result: Err(ActionError::NotImplemented),
        });
        let text = it_en(lang, "action not implemented", "azione non implementata");
        assert_eq!(status_at(&h), (text.to_string(), Color::Red));
    });
}

#[test]
fn req_207_req_224_menu_boxes_at_every_size_and_language() {
    for_each_lang(|lang| {
        for keys in [vec![Key::Enter], vec![Key::Enter, Key::Char('s')], vec![Key::Enter, Key::Char('C')]] {
            let mut h = on(lang, "grafana");
            h.keys(&keys);
            for (w, hh) in SCREEN_SIZES {
                let _ = h.render(w, hh);
            }
        }
        // a 80x24 e 40x16 i riquadri entrano interi, con la barra dei tasti visibile
        for (w, hh) in OVERLAP_SIZES {
            let mut h = on(lang, "grafana");
            h.key(Key::Enter);
            let buf = h.render(w, hh);
            assert_shows(&buf, it_en(lang, "[w] open in browser", "[w] apri nel browser"));
            assert_shows(&buf, it_en(lang, "[C] commit to image", "[C] salva come immagine"));
            assert_shows(&buf, "q Esc");
            h.key(Key::Char('s'));
            let buf = h.render(w, hh);
            assert_shows(&buf, it_en(lang, "stop container grafana?", "fermare il container grafana?"));
            assert_shows(&buf, it_en(lang, "[y]es", "[y] sì"));
            let mut h = on(lang, "grafana");
            h.keys(&[Key::Enter, Key::Char('C')]);
            let buf = h.render(w, hh);
            assert_shows(&buf, "grafana-snapshot");
        }
    });
}
