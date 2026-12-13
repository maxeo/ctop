//! Lettura delle opzioni della riga di comando (REQ-156), con le regole del pacchetto `flag` di Go usato da
//! ctop: uno o due trattini, `-nome valore` o `-nome=valore`, le opzioni vero/falso senza valore (o con
//! `=true`/`=false`), la lettura che si ferma al primo argomento che non è un'opzione o dopo `--`.

/// Tipo di un'opzione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagKind {
    Bool,
    String,
}

/// Le opzioni conosciute, in ordine alfabetico come le elenca l'aiuto (REQ-158).
pub const FLAGS: [(&str, FlagKind); 10] = [
    ("a", FlagKind::Bool),
    ("connector", FlagKind::String),
    ("f", FlagKind::String),
    ("h", FlagKind::Bool),
    ("i", FlagKind::Bool),
    ("lang", FlagKind::String),
    ("r", FlagKind::Bool),
    ("s", FlagKind::String),
    ("shell", FlagKind::String),
    ("v", FlagKind::Bool),
];

/// Le opzioni lette.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub active_only: bool,
    pub connector: Option<String>,
    pub filter: Option<String>,
    pub help: bool,
    pub invert: bool,
    pub lang: Option<String>,
    pub reverse: bool,
    pub sort_field: Option<String>,
    pub shell: Option<String>,
    pub version: bool,
}

/// Errore nella riga di comando (REQ-160).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgError {
    /// Opzione sconosciuta.
    Undefined(String),
    /// Opzione che vuole un valore, senza valore.
    NeedsArgument(String),
    /// Argomento scritto male (per esempio `---x` o `-=x`).
    BadSyntax(String),
    /// Valore vero/falso non valido (`-a=forse`).
    BadBool { name: String, value: String },
    /// `-help` o `--help`: come in Go, l'elenco delle opzioni e codice 0.
    HelpRequested,
}

/// Legge le opzioni (senza il nome del programma).
pub fn parse_args(args: &[String]) -> Result<Flags, ArgError> {
    let mut flags = Flags::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg.len() < 2 || !arg.starts_with('-') {
            break; // primo argomento che non è un'opzione: il resto si ignora
        }
        let mut body = &arg[1..];
        if let Some(rest) = body.strip_prefix('-') {
            if rest.is_empty() {
                break; // "--" chiude le opzioni
            }
            body = rest;
        }
        if body.is_empty() || body.starts_with('-') || body.starts_with('=') {
            return Err(ArgError::BadSyntax(arg.clone()));
        }
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        let Some((_, kind)) = FLAGS.iter().find(|(n, _)| *n == name) else {
            if name == "help" {
                return Err(ArgError::HelpRequested);
            }
            return Err(ArgError::Undefined(name.to_string()));
        };
        let value = match kind {
            FlagKind::Bool => match inline {
                None => "true".to_string(),
                Some(v) => parse_bool(v)
                    .ok_or_else(|| ArgError::BadBool { name: name.to_string(), value: v.to_string() })?
                    .to_string(),
            },
            FlagKind::String => match inline {
                Some(v) => v.to_string(),
                None => {
                    i += 1;
                    args.get(i).cloned().ok_or_else(|| ArgError::NeedsArgument(name.to_string()))?
                }
            },
        };
        set(&mut flags, name, value);
        i += 1;
    }
    Ok(flags)
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Some(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}

fn set(flags: &mut Flags, name: &str, value: String) {
    let on = value == "true";
    match name {
        "a" => flags.active_only = on,
        "connector" => flags.connector = Some(value),
        "f" => flags.filter = Some(value),
        "h" => flags.help = on,
        "i" => flags.invert = on,
        "lang" => flags.lang = Some(value),
        "r" => flags.reverse = on,
        "s" => flags.sort_field = Some(value),
        "shell" => flags.shell = Some(value),
        "v" => flags.version = on,
        _ => {}
    }
}
