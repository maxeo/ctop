//! Dall'avvio all'interfaccia (capitolo 8): opzioni, file, variabili d'ambiente e lingua diventano un piano di
//! esecuzione, oppure un'uscita con il testo e il codice esatti (REQ-14, REQ-157 - REQ-162, REQ-209 - REQ-212,
//! REQ-228).

use super::args::{ArgError, FLAGS, parse_args};
use super::help::{help_text, usage_text, version_line};
use super::suggest::did_you_mean;
use crate::config::{FileValues, SORT_FIELDS, Settings, apply_file, is_sort_field};
use crate::env::EnvVars;
use crate::i18n::{Lang, LangSource, Text, resolve_lang, tr};

/// Quello che serve per decidere l'avvio.
pub struct StartupInput<'a> {
    /// Argomenti senza il nome del programma.
    pub args: &'a [String],
    pub env: &'a EnvVars,
    /// Valori letti dal file di configurazione, se il file c'era ed era leggibile (REQ-165).
    pub file: Option<&'a FileValues>,
    /// Lingua del sistema (REQ-209), già letta dalla piattaforma.
    pub system_lang: Option<&'a str>,
    /// Nomi dei connettori disponibili.
    pub connectors: &'a [&'a str],
    pub prog: &'a str,
    pub version: &'a str,
    pub build: &'a str,
}

/// Il programma termina subito: testo sull'uscita standard, sull'errore standard e codice di uscita.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitPlan {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

/// Il programma apre l'interfaccia con queste impostazioni.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunPlan {
    pub settings: Settings,
    pub lang: Lang,
    pub lang_source: LangSource,
    pub connector: String,
    pub invert: bool,
}

/// Esito dell'avvio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Startup {
    Exit(ExitPlan),
    /// `update` come primo argomento (capitolo 9): gli argomenti che seguono e la lingua dei messaggi (REQ-220,
    /// scelta senza `-lang`).
    Update {
        args: Vec<String>,
        lang: Lang,
    },
    Run(Box<RunPlan>),
}

fn exit(stdout: String, stderr: String, code: i32) -> Startup {
    Startup::Exit(ExitPlan { stdout, stderr, code })
}

/// Il messaggio d'errore seguito, se c'è, dal suggerimento (REQ-228).
fn with_hint(line: String, hint: Option<String>) -> String {
    match hint {
        Some(h) => format!("{line}\n{h}\n"),
        None => format!("{line}\n"),
    }
}

/// Decide l'avvio.
pub fn startup(input: &StartupInput) -> Startup {
    let parsed = parse_args(input.args);

    let mut settings = Settings::default();
    if let Some(values) = input.file {
        apply_file(&mut settings, values);
    }
    let ctop_lang = input.env.get("CTOP_LANG");
    // La lingua dei messaggi senza l'opzione: serve se l'opzione manca, è sbagliata o la riga non si legge.
    let (fallback_lang, _) =
        resolve_lang(None, &settings.lang, ctop_lang, input.system_lang).unwrap_or((Lang::En, LangSource::Default));
    if input.args.first().map(String::as_str) == Some("update") {
        return Startup::Update { args: input.args[1..].to_vec(), lang: fallback_lang };
    }
    // REQ-228: un primo argomento che non è un'opzione e somiglia a `update` (`updte`) è un comando scritto
    // male: errore con il suggerimento invece di aprire l'interfaccia ignorandolo.
    if let Some(first) = input.args.first().filter(|a| !a.starts_with('-'))
        && let Some(hint) = did_you_mean(fallback_lang, first, &["update"], "")
    {
        let line = tr(fallback_lang, Text::UnknownCommand, &[("prog", &input.prog), ("name", first)]);
        return exit(String::new(), with_hint(line, Some(hint)), 2);
    }

    let flags = match parsed {
        Ok(f) => f,
        Err(ArgError::HelpRequested) => return exit(String::new(), usage_text(fallback_lang, input.prog), 0),
        Err(e) => {
            let lang = fallback_lang;
            let line = match &e {
                ArgError::Undefined(n) => {
                    let names: Vec<&str> = FLAGS.iter().map(|(n, _)| *n).chain(["help"]).collect();
                    let line = tr(lang, Text::FlagUndefined, &[("name", n)]);
                    match did_you_mean(lang, n, &names, "-") {
                        Some(hint) => format!("{line}\n{hint}"),
                        None => line,
                    }
                }
                ArgError::NeedsArgument(n) => tr(lang, Text::FlagNeedsArgument, &[("name", n)]),
                ArgError::BadSyntax(a) => tr(lang, Text::FlagBadSyntax, &[("arg", a)]),
                ArgError::BadBool { name, value } => tr(lang, Text::FlagBadBool, &[("name", name), ("value", value)]),
                ArgError::HelpRequested => String::new(),
            };
            return exit(String::new(), format!("{line}\n{}", usage_text(lang, input.prog)), 2);
        }
    };

    if flags.version {
        return exit(format!("{}\n", version_line(input.prog, input.version, input.build)), String::new(), 0);
    }

    let (lang, lang_source) = match resolve_lang(flags.lang.as_deref(), &settings.lang, ctop_lang, input.system_lang) {
        Ok(v) => v,
        Err(value) => {
            let msg = tr(fallback_lang, Text::InvalidLanguage, &[("value", &value)]);
            return exit(String::new(), format!("{msg}\n"), 1);
        }
    };
    if flags.help {
        return exit(help_text(lang, input.prog, input.connectors), String::new(), 0);
    }

    if let Some(field) = flags.sort_field.as_deref().filter(|s| !s.is_empty()) {
        if !is_sort_field(field) {
            let msg = tr(lang, Text::InvalidSortField, &[("field", &field)]);
            return exit(String::new(), with_hint(msg, did_you_mean(lang, field, &SORT_FIELDS, "")), 1);
        }
        settings.sort_field = field.to_string();
    }

    let connector = flags.connector.clone().unwrap_or_else(|| "docker".to_string());
    if !input.connectors.contains(&connector.as_str()) {
        let msg = tr(lang, Text::InvalidConnector, &[("name", &connector)]);
        return exit(String::new(), with_hint(msg, did_you_mean(lang, &connector, input.connectors, "")), 1);
    }

    // Precedenza (REQ-162): opzioni, poi CTOP_SHELL, poi file, poi valori predefiniti.
    if let Some(shell) = input.env.get("CTOP_SHELL") {
        settings.shell = shell.to_string();
    }
    if let Some(f) = flags.filter.filter(|s| !s.is_empty()) {
        settings.filter = f;
    }
    if let Some(s) = flags.shell.filter(|s| !s.is_empty()) {
        settings.shell = s;
    }
    // REQ-161: -a e -r invertono il valore che viene dalla configurazione.
    if flags.active_only {
        settings.all_containers = !settings.all_containers;
    }
    if flags.reverse {
        settings.sort_reversed = !settings.sort_reversed;
    }
    // REQ-221: `S` scriverà la lingua di -lang, altrimenti il valore che `lang` aveva nel file.
    if let Some(l) = flags.lang.filter(|s| !s.is_empty()) {
        settings.lang = l;
    }

    Startup::Run(Box::new(RunPlan { settings, lang, lang_source, connector, invert: flags.invert }))
}
