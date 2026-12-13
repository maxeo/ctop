//! Capitolo 4, menu del container e azioni (REQ-63 - REQ-72), nelle due lingue (REQ-224). Container di prova
//! da `testkit::sample_containers`. Voci che aprono altre viste, indirizzo web, `mock` e dimensioni sono in
//! `cap04_menu_web.rs`.

use ctop_core::app::{Effect, Key};
use ctop_core::engine::{ActionError, ActionRequest, ContainerAction, EngineEvent};
use ctop_core::i18n::Lang;
use ctop_core::model::State;
use ctop_core::screens::Screen;
use ctop_core::screens::menu::{COMMIT_MAX, MenuItem, MenuState, menu_items};
use ctop_core::testkit::{
    ContainerBuilder as B, Harness, assert_shows, bg_at, cells_text, fg_at, find_text, for_each_lang, row_text,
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

/// Le voci del menu come si vedono, dalla riga 2, colonna 5.
fn menu_lines(h: &Harness, n: usize) -> Vec<String> {
    let buf = h.render(120, 30);
    (0..n as u16)
        .map(|i| cells_text(&buf, 5, 2 + i, 40).split('│').next().unwrap_or("").trim_end().to_string())
        .collect()
}

fn status_at(h: &Harness) -> (String, Color) {
    let buf = h.render(120, 30);
    (row_text(&buf, 27).trim().to_string(), fg_at(&buf, 2, 27))
}

#[test]
fn req_63_enter_opens_the_menu_top_left_first_item_highlighted() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.key(Key::Enter);
        assert_eq!(h.app.screen, Screen::Menu { id: id_of(&h, "grafana") });
        let buf = h.render(120, 30);
        assert_eq!(cells_text(&buf, 1, 0, 1), "┌", "in alto a sinistra, colonna 1");
        assert_eq!(fg_at(&buf, 1, 0), Color::Cyan, "bordo azzurro");
        assert_eq!(cells_text(&buf, 2, 0, 4), "Menu");
        assert_eq!(fg_at(&buf, 2, 0), Color::Green, "titolo verde");
        assert_eq!(cells_text(&buf, 5, 2, 3), "[o]");
        assert_eq!((fg_at(&buf, 5, 2), bg_at(&buf, 5, 2)), (Color::Black, Color::White), "prima voce evidenziata");
        assert_ne!(bg_at(&buf, 5, 3), Color::White);
    });
}

#[test]
fn req_64_items_depend_on_the_state() {
    use MenuItem::*;
    let h = Harness::connected(Lang::En, sample_containers());
    let items = |name: &str| menu_items(h.app.containers.iter().find(|c| c.name == name).unwrap());
    let always_end = [Commit, Cancel];
    let mut running_port = vec![Single, Log, Stop, Pause, Restart, StopRemove, Exec, Browser];
    running_port.extend(always_end);
    assert_eq!(items("grafana"), running_port);
    assert_eq!(items("Plex"), vec![Single, Log, Stop, Pause, Restart, StopRemove, Exec, Commit, Cancel], "senza porta");
    assert_eq!(items("nextcloud-cron"), vec![Single, Log, Start, Remove, Commit, Cancel], "exited");
    assert_eq!(items("backup-restic"), vec![Single, Log, Start, Remove, Commit, Cancel], "created");
    assert_eq!(items("uptime-kuma"), vec![Single, Log, Unpause, Commit, Cancel], "paused");
    assert_eq!(items("frigate"), vec![Single, Log, Commit, Cancel], "restarting");
    let dead = B::new("old", State::Dead).build();
    assert_eq!(menu_items(&dead), vec![Single, Log, Commit, Cancel]);
    let udp = B::new("wg", State::Running).published("0.0.0.0", 51820, 51820, "udp").build();
    assert!(!menu_items(&udp).contains(&Browser), "solo una porta UDP");
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.key(Key::Enter);
        let expected: Vec<&str> = if lang == Lang::En {
            vec![
                "[o] single view",
                "[l] log view",
                "[s] stop",
                "[p] pause",
                "[r] restart",
                "[X] stop + remove",
                "[e] exec shell",
                "[w] open in browser",
                "[C] commit to image",
                "[c] cancel",
            ]
        } else {
            vec![
                "[o] vista singola",
                "[l] vista log",
                "[s] ferma",
                "[p] metti in pausa",
                "[r] riavvia",
                "[X] ferma + rimuovi",
                "[e] apri una shell",
                "[w] apri nel browser",
                "[C] salva come immagine",
                "[c] annulla",
            ]
        };
        assert_eq!(menu_lines(&h, 10), expected);
        let buf = h.render(120, 30);
        // largo quanto la voce più lunga più 4 celle per lato
        let longest = expected.iter().map(|s| s.chars().count()).max().unwrap() as u16;
        assert_eq!(cells_text(&buf, 1 + longest + 8 - 1, 0, 1), "┐");
        assert_eq!(cells_text(&buf, 1, 13, 1), "└", "alto quanto le voci più 4 righe");
    });
}

#[test]
fn req_65_arrows_jk_and_wheel_move_enter_runs() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.keys(&[Key::Enter, Key::Down, Key::Char('j'), Key::WheelDown]);
        assert_eq!(h.app.menu, MenuState::Items { cur: 3 });
        h.keys(&[Key::Up, Key::Char('k'), Key::WheelUp, Key::Up]);
        assert_eq!(h.app.menu, MenuState::Items { cur: 0 }, "fermo sulla prima voce");
        h.key(Key::Down);
        let buf = h.render(120, 30);
        assert_eq!(bg_at(&buf, 5, 3), Color::White, "evidenziata la seconda");
        let out = h.key(Key::Enter);
        assert_eq!(h.app.screen, Screen::Log { id: id_of(&h, "grafana") }, "Enter su [l] log view");
        assert!(matches!(out[0], Effect::LogOpen { .. }));
    });
}

#[test]
fn req_66_shortcuts_follow_the_state() {
    let confirm = |name: &str, key: char| {
        let mut h = on(Lang::En, name);
        h.keys(&[Key::Enter, Key::Char(key)]);
        match &h.app.screen {
            Screen::Menu { .. } => match &h.app.menu {
                MenuState::Confirm { request, cur: 0 } => Some(request.clone()),
                other => panic!("{other:?}"),
            },
            _ => None,
        }
    };
    let act = |a| Some(ActionRequest::Action(a));
    assert_eq!(confirm("grafana", 's'), act(ContainerAction::Stop));
    assert_eq!(confirm("nextcloud-cron", 's'), act(ContainerAction::Start));
    assert_eq!(confirm("backup-restic", 's'), act(ContainerAction::Start));
    assert_eq!(confirm("uptime-kuma", 's'), None, "s su un container in pausa chiude il menu");
    assert_eq!(confirm("grafana", 'p'), act(ContainerAction::Pause));
    assert_eq!(confirm("uptime-kuma", 'p'), act(ContainerAction::Unpause));
    assert_eq!(confirm("nextcloud-cron", 'p'), None);
    assert_eq!(confirm("grafana", 'r'), act(ContainerAction::Restart));
    assert_eq!(confirm("frigate", 'r'), None);
    // D9: R e X in ogni stato
    assert_eq!(confirm("grafana", 'R'), act(ContainerAction::Remove));
    assert_eq!(confirm("frigate", 'X'), act(ContainerAction::StopAndRemove));
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('o')]);
    assert_eq!(h.app.screen, Screen::Single { id: id_of(&h, "grafana") });
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('C')]);
    assert_eq!(h.app.menu, MenuState::Commit { text: "grafana-snapshot".into() });
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('c')]);
    assert_eq!(h.app.screen, Screen::List);
    let mut h = on(Lang::En, "nextcloud-cron");
    h.keys(&[Key::Enter, Key::Char('e')]);
    assert_eq!(h.app.screen, Screen::List, "e solo per un container in esecuzione");
    let mut h = on(Lang::En, "Plex");
    h.keys(&[Key::Enter, Key::Char('w')]);
    assert_eq!(h.app.screen, Screen::List, "w senza porta pubblicata chiude il menu");
    assert!(h.app.active_status().is_none(), "senza messaggio");
    let mut h = on(Lang::En, "grafana");
    let out = {
        h.key(Key::Enter);
        h.key(Key::Char('w'))
    };
    assert_eq!(out, vec![Effect::OpenBrowser { url: "http://localhost:3000/".into() }]);
}

#[test]
fn req_67_any_other_key_closes_the_menu_without_doing_anything() {
    for key in [Key::Esc, Key::Char('q'), Key::Ctrl('c'), Key::Char('z'), Key::Tab, Key::Home, Key::Unknown] {
        let mut h = on(Lang::En, "grafana");
        h.key(Key::Enter);
        let out = h.key(key);
        assert!(out.is_empty(), "{key:?} non fa nulla: {out:?}");
        assert_eq!(h.app.screen, Screen::List, "{key:?} torna all'elenco");
    }
}

#[test]
fn req_68_confirm_box_with_cancel_and_yes() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.keys(&[Key::Enter, Key::Char('s')]);
        let buf = h.render(120, 30);
        assert_eq!(cells_text(&buf, 2, 0, 8).trim_end_matches('─'), it_en(lang, "Confirm", "Conferma"));
        let at = |y| cells_text(&buf, 5, y, 40).split('│').next().unwrap_or("").trim_end().to_string();
        assert_eq!(at(2), it_en(lang, "stop container grafana?", "fermare il container grafana?"));
        assert_eq!(at(4), it_en(lang, "[c]ancel", "[c] annulla"));
        assert_eq!(at(5), it_en(lang, "[y]es", "[y] sì"));
        assert_eq!(bg_at(&buf, 5, 4), Color::White, "cursore su [c]ancel");
        // y esegue
        assert_eq!(
            h.key(Key::Char('y')),
            vec![Effect::Action { id: id_of(&h, "grafana"), request: ActionRequest::Action(ContainerAction::Stop) }]
        );
    });
    let texts = [
        ('s', "nextcloud-cron", "start container nextcloud-cron?"),
        ('R', "nextcloud-cron", "remove container nextcloud-cron?"),
        ('p', "grafana", "pause container grafana?"),
        ('p', "uptime-kuma", "unpause container uptime-kuma?"),
        ('r', "grafana", "restart container grafana?"),
        ('X', "grafana", "stop and remove container grafana?"),
    ];
    for (k, name, text) in texts {
        let mut h = on(Lang::En, name);
        h.keys(&[Key::Enter, Key::Char(k)]);
        assert_shows(&h.render(120, 30), text);
    }
    // Enter su [c]ancel, c, q, Esc, Ctrl+C annullano; ↓ (o j, rotella) ed Enter eseguono
    for cancel in [vec![Key::Enter], vec![Key::Char('c')], vec![Key::Char('q')], vec![Key::Esc], vec![Key::Ctrl('c')]] {
        let mut h = on(Lang::En, "grafana");
        h.keys(&[Key::Enter, Key::Char('s')]);
        h.keys(&cancel);
        assert!(!h.effects.iter().any(|e| matches!(e, Effect::Action { .. })), "{cancel:?} annulla");
    }
    for down in [Key::Down, Key::Char('j'), Key::WheelDown] {
        let mut h = on(Lang::En, "grafana");
        h.keys(&[Key::Enter, Key::Char('s'), down]);
        assert!(matches!(h.key(Key::Enter)[..], [Effect::Action { .. }]), "{down:?} poi Enter esegue");
    }
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('s'), Key::Down, Key::Char('k')]);
    assert_eq!(h.app.menu, MenuState::Confirm { request: ActionRequest::Action(ContainerAction::Stop), cur: 0 });
    h.key(Key::Char('z'));
    assert!(matches!(h.app.screen, Screen::Menu { .. }), "un altro tasto non fa nulla");
}

#[test]
fn req_69_after_the_confirmation_back_to_the_list() {
    for last in [Key::Char('y'), Key::Char('c')] {
        let mut h = on(Lang::En, "grafana");
        h.keys(&[Key::Enter, Key::Char('s'), last]);
        assert_eq!(h.app.screen, Screen::List, "{last:?}: elenco, non menu");
    }
}

#[test]
fn req_70_successful_action_changes_the_state_in_the_list() {
    assert_eq!(ContainerAction::STOP_TIMEOUT_SECS, 3);
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.keys(&[Key::Enter, Key::Char('s'), Key::Char('y')]);
        let id = id_of(&h, "grafana");
        h.engine(EngineEvent::ActionDone {
            id: id.clone(),
            request: ActionRequest::Action(ContainerAction::Stop),
            result: Ok(()),
        });
        assert!(h.app.active_status().is_none(), "nessun messaggio per un'azione riuscita");
        // l'eseguibile rilegge subito l'elenco (runtime/engine_worker.rs)
        let mut list = sample_containers();
        list.iter_mut().find(|c| c.name == "grafana").unwrap().state = State::Exited;
        h.containers(list);
        assert_eq!(h.selected_name().as_deref(), Some("grafana"), "il cursore resta su grafana");
        let buf = h.render(120, 30);
        let (_, y) = find_text(&buf, "grafana").unwrap();
        assert_eq!((cells_text(&buf, 3, y, 1), fg_at(&buf, 3, y)), ("■".to_string(), Color::Red), "stato exited");
    });
}

#[test]
fn req_71_failed_action_shows_the_engine_error_in_red() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        let id = id_of(&h, "grafana");
        let cause = "cannot remove container \"/grafana\": container is running";
        h.engine(EngineEvent::ActionDone {
            id: id.clone(),
            request: ActionRequest::Action(ContainerAction::Remove),
            result: Err(ActionError::engine(cause)),
        });
        let (text, color) = status_at(&h);
        let prefix = it_en(lang, "cannot remove container: ", "impossibile rimuovere il container: ");
        assert_eq!(text, format!("{prefix}{cause}"));
        assert_eq!(color, Color::Red);
        h.engine(EngineEvent::ActionDone {
            id: id.clone(),
            request: ActionRequest::Action(ContainerAction::Start),
            result: Err(ActionError::Inspect("No such container: x".into())),
        });
        let prefix = it_en(lang, "cannot inspect container: ", "impossibile leggere il container: ");
        assert_eq!(status_at(&h).0, format!("{prefix}No such container: x"));
        h.engine(EngineEvent::ActionDone {
            id: id.clone(),
            request: ActionRequest::Action(ContainerAction::StopAndRemove),
            result: Err(ActionError::Engine { cause: "timeout".into(), stop: true }),
        });
        assert_eq!(
            status_at(&h).0,
            it_en(lang, "cannot stop container: timeout", "impossibile fermare il container: timeout")
        );
    });
    let verbs = [
        (ContainerAction::Start, "start"),
        (ContainerAction::Stop, "stop"),
        (ContainerAction::Pause, "pause"),
        (ContainerAction::Unpause, "unpause"),
        (ContainerAction::Restart, "restart"),
        (ContainerAction::StopAndRemove, "remove"),
    ];
    for (a, verb) in verbs {
        let mut h = on(Lang::En, "grafana");
        let id = id_of(&h, "grafana");
        h.engine(EngineEvent::ActionDone {
            id,
            request: ActionRequest::Action(a),
            result: Err(ActionError::engine("x")),
        });
        assert_eq!(status_at(&h).0, format!("cannot {verb} container: x"));
    }
}

#[test]
fn req_72_commit_box_tag_and_confirmation() {
    for_each_lang(|lang| {
        let mut h = on(lang, "grafana");
        h.keys(&[Key::Enter, Key::Char('C')]);
        let buf = h.render(120, 30);
        // in basso, sopra la barra dei tasti (righe 28-29): righe 25-27, larga 68
        assert_eq!(cells_text(&buf, 0, 25, 1), "┌");
        assert_eq!(cells_text(&buf, 67, 25, 1), "┐");
        assert_eq!(
            cells_text(&buf, 1, 25, 20).trim_end().trim_end_matches('─'),
            it_en(lang, "Commit as Image", "Salva come immagine")
        );
        assert_eq!(cells_text(&buf, 4, 26, 30).trim_end(), "grafana-snapshot");
        for _ in 0.."snapshot".len() {
            h.key(Key::Backspace);
        }
        h.keys(&[Key::Char('!'), Key::Char(' ')]);
        h.type_text("backup:2026-12-12");
        assert_eq!(h.app.menu, MenuState::Commit { text: "grafana-backup:2026-12-12".into() }, "! e spazio ignorati");
        h.key(Key::Enter);
        let q = it_en(
            lang,
            "commit grafana as grafana-backup:2026-12-12?",
            "salvare grafana come grafana-backup:2026-12-12?",
        );
        assert_shows(&h.render(120, 30), q);
        let out = h.key(Key::Char('y'));
        let request = ActionRequest::Commit { repo: "grafana-backup".into(), tag: "2026-12-12".into() };
        assert_eq!(out, vec![Effect::Action { id: id_of(&h, "grafana"), request: request.clone() }]);
        h.engine(EngineEvent::ActionDone { id: id_of(&h, "grafana"), request, result: Ok(()) });
        let ok = it_en(
            lang,
            "committed grafana as grafana-backup:2026-12-12",
            "grafana salvato come grafana-backup:2026-12-12",
        );
        assert_eq!(status_at(&h), (ok.to_string(), Color::Black));
    });
    // senza ":" il tag è latest; ":" al primo posto non conta
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('C'), Key::Enter]);
    assert_eq!(
        h.app.menu,
        MenuState::Confirm {
            request: ActionRequest::Commit { repo: "grafana-snapshot".into(), tag: "latest".into() },
            cur: 0
        }
    );
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('C'), Key::Ctrl('u')]);
    h.type_text(":x");
    h.key(Key::Enter);
    assert_eq!(
        h.app.menu,
        MenuState::Confirm { request: ActionRequest::Commit { repo: ":x".into(), tag: "latest".into() }, cur: 0 }
    );
    // casella vuota: Enter non fa nulla e torna all'elenco
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('C'), Key::Ctrl('u'), Key::Enter]);
    assert_eq!(h.app.screen, Screen::List);
    assert!(h.effects.iter().all(|e| !matches!(e, Effect::Action { .. })));
    // 60 caratteri al massimo
    let mut h = on(Lang::En, "grafana");
    h.keys(&[Key::Enter, Key::Char('C')]);
    h.type_text(&"x".repeat(80));
    assert!(matches!(&h.app.menu, MenuState::Commit { text } if text.chars().count() == COMMIT_MAX));
    // Esc e Ctrl+C annullano
    for k in [Key::Esc, Key::Ctrl('c')] {
        let mut h = on(Lang::En, "grafana");
        h.keys(&[Key::Enter, Key::Char('C'), k]);
        assert_eq!(h.app.screen, Screen::List);
    }
    // in ogni stato
    let mut h = on(Lang::En, "frigate");
    h.keys(&[Key::Enter, Key::Char('C'), Key::Enter, Key::Char('y')]);
    assert!(matches!(h.effects.last(), Some(Effect::Action { request: ActionRequest::Commit { .. }, .. })));
    // errore del commit
    let mut h = on(Lang::En, "grafana");
    let request = ActionRequest::Commit { repo: "Grafana".into(), tag: "latest".into() };
    h.engine(EngineEvent::ActionDone {
        id: id_of(&h, "grafana"),
        request,
        result: Err(ActionError::engine("invalid reference format")),
    });
    assert_eq!(status_at(&h), ("cannot commit container: invalid reference format".into(), Color::Red));
}
