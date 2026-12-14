//! Capitolo 8, suggerimenti per le parole scritte male (REQ-228): opzioni, opzioni di `update`, campo di
//! ordinamento, connettore e comando. Il programma suggerisce e non esegue mai la parola suggerita.

use ctop_core::cli::{ExitPlan, Startup, StartupInput, did_you_mean, edit_distance, similar, startup};
use ctop_core::env::EnvVars;
use ctop_core::i18n::Lang;
use ctop_core::update::{HttpReply, UpdateHost, UpdateInput, run_update};

const CONNECTORS: [&str; 3] = ["docker", "mock", "podman"];

fn run_lang(list: &[&str], lang: &str) -> Startup {
    let a: Vec<String> = list.iter().map(|s| s.to_string()).collect();
    let env = EnvVars::new().with("CTOP_LANG", lang);
    startup(&StartupInput {
        args: &a,
        env: &env,
        file: None,
        system_lang: None,
        connectors: &CONNECTORS,
        prog: "ctop",
        version: "0.9.0",
        build: "abc123",
    })
}

fn exit_of(s: Startup) -> ExitPlan {
    match s {
        Startup::Exit(e) => e,
        other => panic!("atteso un'uscita, ottenuto {other:?}"),
    }
}

/// Un host che non deve mai essere usato: un'opzione sbagliata si ferma prima di ogni richiesta.
struct NoHost;

impl UpdateHost for NoHost {
    fn get(&mut self, url: &str) -> Result<HttpReply, String> {
        panic!("GET {url}")
    }
    fn head(&mut self, url: &str) -> Result<HttpReply, String> {
        panic!("HEAD {url}")
    }
    fn current_exe(&mut self) -> Result<String, String> {
        panic!("current_exe")
    }
    fn dir_writable(&mut self, _dir: &str) -> bool {
        panic!("dir_writable")
    }
    fn is_windows(&self) -> bool {
        false
    }
    fn run_installer(&mut self, _script: &[u8], _name: &str, _args: &[String]) -> Result<(), String> {
        panic!("run_installer")
    }
}

fn update(args: &[&str], lang: Lang) -> (i32, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let input = UpdateInput { args: &args, lang, prog: "ctop", version: "0.9.0" };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_update(&input, &mut NoHost, &mut out, &mut err);
    assert!(out.is_empty());
    (code, String::from_utf8(err).unwrap())
}

#[test]
fn req_228_distance_counts_swapped_letters_as_one() {
    assert_eq!(edit_distance("instll", "install"), 1);
    assert_eq!(edit_distance("isntall", "install"), 1, "lettere vicine scambiate");
    assert_eq!(edit_distance("chek", "check"), 1);
    assert_eq!(edit_distance("updte", "update"), 1);
    assert_eq!(edit_distance("lnag", "lang"), 1);
    assert_eq!(edit_distance("", "abc"), 3);
    assert_eq!(edit_distance("same", "same"), 0);
}

#[test]
fn req_228_only_close_words_and_only_the_closest() {
    assert_eq!(similar("instll", &["beta", "check", "help", "install"]), ["install"]);
    assert_eq!(similar("LANG", &["lang", "a"]), ["lang"], "senza distinguere maiuscole e minuscole");
    // al massimo 2 modifiche e non più di metà della parola suggerita
    assert!(similar("x", &["a", "f", "h"]).is_empty());
    assert!(similar("foo", &["beta", "check", "install"]).is_empty());
    assert!(similar("nope", &["name"]).is_empty(), "2 modifiche su 4 lettere: metà, non meno");
    assert_eq!(similar("instaaall", &["install"]), ["install"], "2 modifiche");
    assert!(similar("instaaaall", &["install"]).is_empty(), "3 modifiche");
    // a pari distanza tutte, in ordine alfabetico
    assert_eq!(similar("mem%", &["cpu", "mem %", "mem", "name"]), ["mem", "mem %"]);
    // una parola giusta non riceve suggerimenti
    assert!(similar("install", &["install"]).is_empty());
    assert_eq!(did_you_mean(Lang::En, "mem%", &["mem", "mem %"], ""), Some("did you mean mem or \"mem %\"?".into()));
    assert_eq!(did_you_mean(Lang::It, "bta", &["beta"], "--"), Some("forse intendevi --beta?".into()));
    assert_eq!(did_you_mean(Lang::En, "zzz", &["beta"], "--"), None);
}

#[test]
fn req_228_req_160_unknown_option_suggests_the_closest() {
    let e = exit_of(run_lang(&["-lnag", "it"], "en"));
    assert_eq!(e.code, 2);
    assert!(
        e.stderr.starts_with("flag provided but not defined: -lnag\ndid you mean -lang?\nUsage of ctop:\n"),
        "{}",
        e.stderr
    );
    let e = exit_of(run_lang(&["--hepl"], "en"));
    assert!(e.stderr.starts_with("flag provided but not defined: -hepl\ndid you mean -help?\n"), "{}", e.stderr);
    // niente di vicino: solo errore e aiuto, come prima
    let e = exit_of(run_lang(&["-x"], "en"));
    assert!(e.stderr.starts_with("flag provided but not defined: -x\nUsage of ctop:\n"), "{}", e.stderr);
    let e = exit_of(run_lang(&["-lnag", "it"], "it"));
    assert!(e.stderr.starts_with("opzione non definita: -lnag\nforse intendevi -lang?\n"), "{}", e.stderr);
}

#[test]
fn req_228_req_176_update_options_suggest_the_closest() {
    let (code, err) = update(&["--instll", "0.8.22"], Lang::En);
    assert_eq!(code, 2, "solo un suggerimento: niente aggiornamento");
    assert!(
        err.starts_with("flag provided but not defined: -instll\ndid you mean --install?\nusage: ctop update "),
        "{err}"
    );
    let (_, err) = update(&["--bta"], Lang::En);
    assert!(err.starts_with("flag provided but not defined: -bta\ndid you mean --beta?\n"), "{err}");
    let (_, err) = update(&["--chek"], Lang::En);
    assert!(err.starts_with("flag provided but not defined: -chek\ndid you mean --check?\n"), "{err}");
    let (_, err) = update(&["--foo"], Lang::En);
    assert!(err.starts_with("flag provided but not defined: -foo\nusage: "), "{err}");
    let (_, err) = update(&["--instll", "0.8.22"], Lang::It);
    assert!(err.starts_with("opzione non definita: -instll\nforse intendevi --install?\nuso: "), "{err}");
    // il segnaposto di --install è tradotto
    assert!(err.contains("  --install versione\n"), "{err}");
}

#[test]
fn req_228_req_159_req_14_sort_field_and_connector() {
    let e = exit_of(run_lang(&["-s", "nmae"], "en"));
    assert_eq!((e.code, e.stderr.as_str()), (1, "invalid sort field: nmae\ndid you mean name?\n"));
    let e = exit_of(run_lang(&["-s", "mem%"], "en"));
    assert_eq!(e.stderr, "invalid sort field: mem%\ndid you mean mem or \"mem %\"?\n");
    let e = exit_of(run_lang(&["-connector", "dokcer"], "en"));
    assert_eq!((e.code, e.stderr.as_str()), (1, "error: invalid connector type \"dokcer\"\ndid you mean docker?\n"));
    // niente di vicino: il messaggio di prima
    let e = exit_of(run_lang(&["-connector", "pippo"], "en"));
    assert_eq!(e.stderr, "error: invalid connector type \"pippo\"\n");
}

#[test]
fn req_228_a_command_like_update_is_an_error_with_the_suggestion() {
    for typo in ["updte", "updat", "upadte", "UPDATE"] {
        let e = exit_of(run_lang(&[typo, "--beta"], "en"));
        assert_eq!(e.code, 2, "{typo}");
        assert_eq!(e.stderr, format!("ctop: \"{typo}\" is not a command\ndid you mean update?\n"));
        assert!(e.stdout.is_empty());
    }
    let e = exit_of(run_lang(&["updte"], "it"));
    assert_eq!(e.stderr, "ctop: \"updte\" non è un comando\nforse intendevi update?\n");
    // un argomento che non somiglia a nessun comando resta ignorato: si apre l'interfaccia
    assert!(matches!(run_lang(&["pippo"], "en"), Startup::Run(_)));
    assert!(matches!(run_lang(&["update", "--check"], "en"), Startup::Update { .. }));
}
