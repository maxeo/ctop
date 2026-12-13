//! Capitolo 11, lingue dell'interfaccia (REQ-208 - REQ-222) e controllo del catalogo (REQ-223).

use ctop_core::config::Column;
use ctop_core::engine::ConnectFailure;
use ctop_core::env::EnvVars;
use ctop_core::i18n::{
    CatalogProblem, DurationUnit, Lang, LangSource, Text, catalog, check_catalog, duration_unit, localize_created,
    parse_lang, placeholders, resolve_lang, system_lang_from_env,
};

#[test]
fn req_223_every_text_has_a_translation_with_the_same_data() {
    for &lang in Lang::ALL {
        let problems = check_catalog(lang, Text::ALL, Text::en, catalog(lang));
        assert!(problems.is_empty(), "catalogo {lang:?}: {problems:#?}");
    }
}

#[test]
fn req_223_check_fails_when_a_translation_is_missing_or_changes_the_data() {
    fn partial(t: Text) -> Option<&'static str> {
        match t {
            Text::ConnectingTo => None,
            Text::ConfigWritten => Some("configurazione scritta"),
            Text::ErrorTitle => Some(" "),
            other => Some(other.en()),
        }
    }
    let problems =
        check_catalog(Lang::It, &[Text::ConnectingTo, Text::ConfigWritten, Text::ErrorTitle], Text::en, partial);
    assert!(matches!(problems[0], CatalogProblem::Missing { text: "ConnectingTo", .. }));
    assert!(matches!(problems[1], CatalogProblem::DifferentData { text: "ConfigWritten", .. }));
    assert!(matches!(problems[2], CatalogProblem::Empty { text: "ErrorTitle", .. }));
}

#[test]
fn req_208_english_and_italian_are_available() {
    assert_eq!(Lang::ALL, &[Lang::En, Lang::It]);
    assert_eq!(Lang::En.code(), "en");
    assert_eq!(Lang::It.code(), "it");
}

#[test]
fn req_209_first_source_with_a_value_wins() {
    assert_eq!(resolve_lang(Some("it"), "en", Some("en"), Some("en")), Ok((Lang::It, LangSource::Flag)));
    assert_eq!(resolve_lang(None, "it", Some("en"), Some("en")), Ok((Lang::It, LangSource::File)));
    assert_eq!(resolve_lang(Some(""), "", Some("it"), Some("en")), Ok((Lang::It, LangSource::Env)));
    assert_eq!(resolve_lang(None, "", None, Some("it_IT.UTF-8")), Ok((Lang::It, LangSource::System)));
    assert_eq!(resolve_lang(None, "", None, None), Ok((Lang::En, LangSource::Default)));
}

#[test]
fn req_209_system_language_from_lc_all_lc_messages_lang() {
    let env = EnvVars::new().with("LANG", "it_IT.UTF-8").with("LC_MESSAGES", "").with("LC_ALL", "");
    assert_eq!(system_lang_from_env(&env).as_deref(), Some("it_IT.UTF-8"));
    let env = env.with("LC_MESSAGES", "en_US.UTF-8");
    assert_eq!(system_lang_from_env(&env).as_deref(), Some("en_US.UTF-8"));
    let env = env.with("LC_ALL", "it");
    assert_eq!(system_lang_from_env(&env).as_deref(), Some("it"));
}

#[test]
fn req_210_language_values_recognised() {
    for v in ["it", "IT", "it_IT", "it-IT", "it_IT.UTF-8", "it_IT@euro"] {
        assert_eq!(parse_lang(v), Some(Lang::It), "{v}");
    }
    for v in ["en", "en_US.UTF-8", "C", "POSIX", "c.UTF-8"] {
        assert_eq!(parse_lang(v), Some(Lang::En), "{v}");
    }
    assert_eq!(parse_lang("fr_FR.UTF-8"), None);
}

#[test]
fn req_211_unknown_language_from_file_env_or_system_means_english_without_falling_through() {
    assert_eq!(resolve_lang(None, "fr", Some("it"), Some("it")), Ok((Lang::En, LangSource::File)));
    assert_eq!(resolve_lang(None, "", Some("xx"), Some("it")), Ok((Lang::En, LangSource::Env)));
    assert_eq!(resolve_lang(None, "", None, Some("fr_FR.UTF-8")), Ok((Lang::En, LangSource::System)));
}

#[test]
fn req_212_unknown_language_from_option_is_an_error() {
    assert_eq!(resolve_lang(Some("xx"), "it", None, None), Err("xx".to_string()));
    let it = ctop_core::t!(Lang::It, InvalidLanguage, value = "xx");
    assert_eq!(it, "lingua non valida: xx (disponibili: en, it)");
}

#[test]
fn req_213_connection_screen_and_column_texts_are_translated() {
    assert_eq!(ctop_core::t!(Lang::It, ConnectingTitle, prog = "ctop-rs"), "ctop-rs - connessione");
    assert_eq!(ctop_core::t!(Lang::It, ErrorTitle, prog = "ctop-rs"), "ctop-rs - errore");
    assert_eq!(ctop_core::t!(Lang::It, RetryingIn3s), "(nuovo tentativo tra 3 s)");
    assert_eq!(ctop_core::t!(Lang::It, ActionNotImplemented), "azione non implementata");
    let t = |c: Column| ctop_core::i18n::tr(Lang::It, c.title().unwrap(), &[]);
    assert_eq!(t(Column::Name), "NOME");
    assert_eq!(t(Column::Uptime), "ATTIVO DA");
}

#[test]
fn req_214_engine_causes_and_config_names_are_not_translated() {
    let cause = ConnectFailure::Other("dial unix /x: connect: refused".to_string());
    assert_eq!(cause.message(Lang::It), "dial unix /x: connect: refused");
    assert_eq!(Column::Ips.key(), "IPs");
    // i nomi dei campi di ordinamento e i valori dello stato restano inglesi
    assert_eq!(ctop_core::config::SORT_FIELDS[4], "mem %");
}

#[test]
fn req_216_durations_with_singular_and_plural() {
    assert_eq!(duration_unit(Lang::En, DurationUnit::Day, 1), "1 day");
    assert_eq!(duration_unit(Lang::It, DurationUnit::Day, 1), "1 giorno");
    assert_eq!(duration_unit(Lang::En, DurationUnit::Week, 3), "3 weeks");
    assert_eq!(duration_unit(Lang::It, DurationUnit::Week, 3), "3 settimane");
    assert_eq!(duration_unit(Lang::En, DurationUnit::Hour, 2), "2 hours");
    assert_eq!(duration_unit(Lang::It, DurationUnit::Hour, 2), "2 ore");
    assert_eq!(duration_unit(Lang::En, DurationUnit::Second, 45), "45 seconds");
    assert_eq!(duration_unit(Lang::It, DurationUnit::Second, 45), "45 secondi");
    assert_eq!(ctop_core::t!(Lang::En, ContainerCount, n = 1), "1 containers");
    assert_eq!(ctop_core::t!(Lang::It, ContainerCount, n = 1), "1 container");
    assert_eq!(ctop_core::t!(Lang::It, ContainerCount, n = 3), "3 container");
}

#[test]
fn req_217_created_keeps_19_chars_with_localized_day_and_month() {
    assert_eq!(localize_created(Lang::En, "Thu Nov 26 07:44:03"), "Thu Nov 26 07:44:03");
    assert_eq!(localize_created(Lang::It, "Thu Nov 26 07:44:03"), "gio 26 nov 07:44:03");
    assert_eq!(localize_created(Lang::It, "Sat Sep  5 10:21:41"), "sab  5 set 10:21:41");
    assert_eq!(localize_created(Lang::It, "Sat Sep  5 10:21:41").chars().count(), 19);
}

#[test]
fn req_218_messages_with_data_keep_the_same_data() {
    for &text in Text::ALL {
        assert_eq!(placeholders(text.en()), placeholders(catalog(Lang::It)(text).unwrap()), "{}", text.id());
    }
    assert_eq!(
        ctop_core::t!(Lang::It, ConfigWritten, path = "/home/u/.ctop"),
        "configurazione scritta in /home/u/.ctop"
    );
}

#[test]
fn req_220_option_errors_and_help_are_translated_version_is_not() {
    let help = ctop_core::cli::help_text(Lang::It, "ctop-rs", &["docker", "mock", "podman"]);
    assert!(help.starts_with("ctop-rs - visualizzatore interattivo dei container\n\nuso: ctop-rs [opzioni]\n"));
    assert!(help.ends_with("connettori disponibili: docker, mock, podman\n"));
    assert_eq!(ctop_core::t!(Lang::It, InvalidSortField, field = "x"), "campo di ordinamento non valido: x");
    assert_eq!(
        ctop_core::t!(Lang::It, InvalidConnector, name = "pippo"),
        "errore: tipo di connettore non valido \"pippo\""
    );
    assert_eq!(ctop_core::cli::version_line("ctop-rs", "0.1.0", "dev"), "ctop-rs version 0.1.0, build dev");
}

#[test]
fn req_222_glossary_terms_are_used() {
    let it = catalog(Lang::It);
    assert_eq!(it(Text::HeaderFilter), Some("filtro: {f}"));
    assert_eq!(it(Text::ContainerCount), Some("{n} container"));
}

#[test]
fn req_221_save_writes_the_lang_of_the_flag_or_of_the_file() {
    use ctop_core::cli::{Startup, StartupInput, startup};
    use ctop_core::config::{parse_file, serialize};
    let plan = |args: &[&str], file: &str, env: &[(&str, &str)]| {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let env: EnvVars = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let values = parse_file(file).unwrap();
        let input = StartupInput {
            args: &args,
            env: &env,
            file: Some(&values),
            system_lang: Some("it_IT.UTF-8"),
            connectors: &["docker", "mock"],
            prog: "ctop-rs",
            version: "0.1.0",
            build: "dev",
        };
        match startup(&input) {
            Startup::Run(p) => p,
            other => panic!("{other:?}"),
        }
    };
    // -lang: scritta
    let p = plan(&["-lang", "it"], "[options]\nlang = \"en\"\n", &[]);
    assert!(serialize(&p.settings).contains("lang = \"it\""), "{}", serialize(&p.settings));
    // senza -lang: il valore del file, anche vuoto; CTOP_LANG e la lingua del sistema non si scrivono
    let p = plan(&[], "[options]\nlang = \"en\"\n", &[("CTOP_LANG", "it")]);
    assert!(serialize(&p.settings).contains("lang = \"en\""));
    let p = plan(&[], "[options]\n", &[("CTOP_LANG", "it")]);
    assert_eq!(p.lang, Lang::It);
    assert!(!serialize(&p.settings).contains("lang = \"it\""), "{}", serialize(&p.settings));
}
