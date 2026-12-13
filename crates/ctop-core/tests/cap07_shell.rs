//! Capitolo 7, shell nel container: apertura dall'elenco, dal menu e dalla vista singola, scelta della shell,
//! ritorno al menu, errori nella riga di stato (REQ-149 - REQ-152, REQ-154, REQ-155). In tutte le lingue.

use std::time::Duration;

use ctop_core::app::{Effect, Input, Key};
use ctop_core::cli::{RunPlan, Startup, StartupInput, startup};
use ctop_core::config::{FileValues, Settings};
use ctop_core::engine::{ShellCommand, ShellError, ShellExit};
use ctop_core::env::EnvVars;
use ctop_core::i18n::Lang;
use ctop_core::screens::Screen;
use ctop_core::screens::menu::MenuState;
use ctop_core::screens::shell::{ALLOWED_SHELLS, DEFAULT_SCRIPT, command_for};
use ctop_core::testkit::{Harness, assert_shows, fg_at, find_text, for_each_lang, sample_containers};
use ratatui::style::Color;

fn on(lang: Lang, shell: &str, name: &str) -> Harness {
    let settings = Settings { shell: shell.to_string(), ..Settings::default() };
    let mut h = Harness::connected_with(lang, settings, sample_containers());
    let id = id_of(&h, name);
    h.app.list.selected = Some(id);
    h
}

fn id_of(h: &Harness, name: &str) -> String {
    h.app.containers.iter().find(|c| c.name == name).map(|c| c.id.clone()).unwrap()
}

/// L'ultima shell chiesta.
fn last_shell(h: &Harness) -> Option<(String, ShellCommand)> {
    h.effects.iter().rev().find_map(|e| match e {
        Effect::Shell { id, command } => Some((id.clone(), command.clone())),
        _ => None,
    })
}

/// La shell termina con `result`.
fn done(h: &mut Harness, result: Result<ShellExit, ShellError>) {
    let (id, command) = last_shell(h).expect("shell chiesta");
    let out = h.app.update(Input::ShellDone { id, command, result });
    h.effects.extend(out);
}

fn exit(code: i32, secs: f64) -> Result<ShellExit, ShellError> {
    Ok(ShellExit { code, elapsed: Duration::from_secs_f64(secs) })
}

fn it_en(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    if lang == Lang::It { it } else { en }
}

/// Il messaggio della riga di stato e il suo colore.
fn status(h: &Harness) -> Option<(String, bool)> {
    h.app.active_status().map(|s| (s.text.clone(), s.error))
}

#[test]
fn req_149_e_opens_the_shell_and_the_menu_comes_back_when_it_ends() {
    for_each_lang(|lang| {
        // dall'elenco, dal menu (voce e scorciatoia) e dalla vista singola
        let ways: [&[Key]; 4] = [
            &[Key::Char('e')],
            &[Key::Enter, Key::Char('e')],
            &[Key::Enter, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Enter],
            &[Key::Char('o'), Key::Char('e')],
        ];
        for keys in ways {
            let mut h = on(lang, "/bin/sh", "grafana");
            let id = id_of(&h, "grafana");
            h.keys(keys);
            assert_eq!(h.app.screen, Screen::Shell { id: id.clone() }, "{keys:?}");
            assert_eq!(last_shell(&h).map(|(i, _)| i), Some(id.clone()));
            let buf = h.render(80, 24);
            assert!(find_text(&buf, "grafana").is_none(), "lo schermo è della shell");
            done(&mut h, exit(0, 5.0));
            assert_eq!(h.app.screen, Screen::Menu { id: id.clone() }, "riapre il menu dello stesso container");
            assert_eq!(h.app.menu, MenuState::Items { cur: 0 });
            assert_shows(&h.render(80, 24), it_en(lang, "[o] single view", "[o] vista singola"));
            // ogni tasto arriva una volta sola: Esc chiude il menu e non il programma
            let out = h.key(Key::Esc);
            assert_eq!(h.app.screen, Screen::List);
            assert!(!out.contains(&Effect::Quit));
            assert!(status(&h).is_none(), "nessun messaggio dopo una sessione normale");
        }
        // c chiude il menu senza aprire il pannello Columns
        let mut h = on(lang, "", "grafana");
        h.key(Key::Char('e'));
        done(&mut h, exit(127, 3.0));
        h.key(Key::Char('c'));
        assert_eq!(h.app.screen, Screen::List);
        assert!(h.app.list.panel.is_none());
    });
}

#[test]
fn req_150_default_shell_is_the_first_of_fish_zsh_bash_sh_as_login_shell() {
    for shell in ["/bin/sh", "sh", ""] {
        let c = command_for(shell).unwrap();
        assert_eq!(c.name, "sh");
        assert_eq!(c.argv, vec!["sh".to_string(), "-c".to_string(), DEFAULT_SCRIPT.to_string()]);
    }
    let order: Vec<usize> = ["exec fish -l", "exec zsh -l", "exec bash -l", "exec sh -l"]
        .iter()
        .map(|s| DEFAULT_SCRIPT.find(s).unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "fish, zsh, bash, sh in quest'ordine");
    let c = command_for("/usr/local/bin/zsh").unwrap();
    assert_eq!(c.argv, vec!["/usr/local/bin/zsh".to_string(), "-l".to_string()]);
    assert_eq!(c.name, "/usr/local/bin/zsh");
}

#[test]
fn req_151_a_shell_not_allowed_opens_nothing_and_the_menu_shows_the_error_when_closed() {
    assert_eq!(ALLOWED_SHELLS.len(), 15);
    for s in ALLOWED_SHELLS {
        assert!(command_for(s).is_some(), "{s}");
    }
    for s in ["/opt/bin/bash", "/usr/local/bin/sh", "ksh", "/bin/sh -x"] {
        assert!(command_for(s).is_none(), "{s}");
    }
    for_each_lang(|lang| {
        let mut h = on(lang, "/opt/bin/bash", "grafana");
        let id = id_of(&h, "grafana");
        let out = h.key(Key::Char('e'));
        assert!(out.is_empty(), "non si apre nulla");
        assert_eq!(h.app.screen, Screen::Menu { id });
        assert!(status(&h).is_none(), "il messaggio arriva quando il menu si chiude");
        h.key(Key::Esc);
        let text = it_en(
            lang,
            "shell not allowed: /opt/bin/bash (allowed: sh, bash, zsh, fish, or absolute paths under /bin/ /usr/bin/)",
            "shell non ammessa: /opt/bin/bash (ammesse: sh, bash, zsh, fish, o percorsi assoluti sotto /bin/ /usr/bin/)",
        );
        assert_eq!(status(&h), Some((text.to_string(), true)));
        let buf = h.render(200, 24);
        let (x, y) = find_text(&buf, &text[..20]).unwrap();
        assert_eq!(fg_at(&buf, x, y), Color::Red, "in rosso");
    });
}

fn plan(args: &[&str], env: &EnvVars, file: Option<&FileValues>) -> RunPlan {
    let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let s = startup(&StartupInput {
        args: &a,
        env,
        file,
        system_lang: None,
        connectors: &["docker", "mock", "podman"],
        prog: "ctop-rs",
        version: "0.1.0",
        build: "dev",
    });
    match s {
        Startup::Run(p) => *p,
        other => panic!("atteso l'avvio: {other:?}"),
    }
}

#[test]
fn req_152_shell_precedence_option_env_file_default() {
    let mut file = FileValues::default();
    file.options.insert("shell".to_string(), "/bin/bash".to_string());
    let none = EnvVars::new();
    let env = EnvVars::new().with("CTOP_SHELL", "/usr/local/bin/zsh");
    assert_eq!(plan(&[], &none, None).settings.shell, "/bin/sh");
    assert_eq!(plan(&[], &none, Some(&file)).settings.shell, "/bin/bash");
    assert_eq!(plan(&[], &env, Some(&file)).settings.shell, "/usr/local/bin/zsh");
    assert_eq!(plan(&["-shell", "sh"], &env, Some(&file)).settings.shell, "sh");
    // la shell scelta è quella che si apre
    let mut h = on(Lang::En, "/usr/local/bin/zsh", "grafana");
    h.key(Key::Char('e'));
    assert_eq!(last_shell(&h).unwrap().1.argv[0], "/usr/local/bin/zsh");
}

#[test]
fn req_154_without_docker_or_podman_on_windows_the_status_line_says_so() {
    for_each_lang(|lang| {
        let mut h = on(lang, "/bin/sh", "grafana");
        h.key(Key::Char('e'));
        done(&mut h, Err(ShellError::NoCli));
        h.key(Key::Esc);
        let text = it_en(
            lang,
            "cannot open a shell: neither the docker nor the podman command is in PATH; install one of them",
            "impossibile aprire una shell: nel PATH non c'è né il comando docker né podman; installane uno",
        );
        assert_eq!(status(&h), Some((text.to_string(), true)));
    });
}

#[test]
fn req_155_shell_errors_in_the_status_line_when_the_menu_closes() {
    for_each_lang(|lang| {
        let cases: [(&str, Result<ShellExit, ShellError>, Option<&str>); 6] = [
            (
                "/bin/sh",
                exit(127, 0.2),
                Some(it_en(
                    lang,
                    "sh not found in the container (exit code 127)",
                    "sh non trovata nel container (codice di uscita 127)",
                )),
            ),
            (
                "/bin/bash",
                exit(127, 0.5),
                Some(it_en(
                    lang,
                    "/bin/bash not found in the container (exit code 127)",
                    "/bin/bash non trovata nel container (codice di uscita 127)",
                )),
            ),
            (
                "sh",
                exit(126, 0.1),
                Some(it_en(
                    lang,
                    "cannot run sh in the container (exit code 126)",
                    "impossibile eseguire sh nel container (codice di uscita 126)",
                )),
            ),
            ("/bin/sh", exit(127, 3.0), None),
            ("/bin/sh", exit(1, 0.1), None),
            (
                "/bin/sh",
                Err(ShellError::Refused("API error (409): Container abc is not running".into())),
                Some(it_en(
                    lang,
                    "cannot open a shell: API error (409): Container abc is not running",
                    "impossibile aprire una shell: API error (409): Container abc is not running",
                )),
            ),
        ];
        for (shell, result, msg) in cases {
            let mut h = on(lang, shell, "nextcloud-cron");
            h.key(Key::Char('e'));
            done(&mut h, result.clone());
            assert!(matches!(h.app.screen, Screen::Menu { .. }));
            assert!(status(&h).is_none());
            h.key(Key::Esc);
            assert_eq!(status(&h), msg.map(|m| (m.to_string(), true)), "{shell} {result:?}");
        }
    });
}

#[test]
fn req_149_the_shell_screen_draws_nothing_and_ignores_stray_keys() {
    let mut h = on(Lang::En, "/bin/sh", "grafana");
    h.key(Key::Char('e'));
    let out = h.key(Key::Char('q'));
    assert!(out.is_empty());
    assert!(matches!(h.app.screen, Screen::Shell { .. }));
}
