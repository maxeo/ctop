//! Testi di `-h`, `-v` e degli errori delle opzioni (REQ-157, REQ-158, REQ-160), nella forma che il pacchetto
//! `flag` di Go dà all'elenco delle opzioni.

use super::args::{FLAGS, FlagKind};
use crate::i18n::{Lang, Text, tr};

/// La riga di `-v` (REQ-157), mai tradotta perché gli installatori la leggono (REQ-220).
pub fn version_line(prog: &str, version: &str, build: &str) -> String {
    format!("{prog} version {version}, build {build}")
}

fn description(name: &str) -> Text {
    match name {
        "a" => Text::FlagA,
        "connector" => Text::FlagConnector,
        "f" => Text::FlagF,
        "h" => Text::FlagH,
        "i" => Text::FlagI,
        "lang" => Text::FlagLang,
        "r" => Text::FlagR,
        "s" => Text::FlagS,
        "shell" => Text::FlagShell,
        _ => Text::FlagV,
    }
}

/// L'elenco delle opzioni, una per voce come `flag.PrintDefaults` di Go: `  -a<TAB>descrizione` per le opzioni
/// di una lettera senza valore, altrimenti nome e tipo su una riga e descrizione sotto.
pub fn options_list(lang: Lang) -> String {
    let mut out = String::new();
    for (name, kind) in FLAGS {
        let mut line = format!("  -{name}");
        if kind == FlagKind::String {
            line.push(' ');
            line.push_str(&tr(lang, Text::FlagValueString, &[]));
        }
        if line.chars().count() <= 4 {
            line.push('\t');
        } else {
            line.push_str("\n    \t");
        }
        line.push_str(&tr(lang, description(name), &[]));
        if name == "connector" {
            line.push(' ');
            line.push_str(&tr(lang, Text::HelpDefault, &[("value", &"\"docker\"")]));
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// L'aiuto di `-h` (REQ-158).
pub fn help_text(lang: Lang, prog: &str, connectors: &[&str]) -> String {
    let mut names: Vec<&str> = connectors.to_vec();
    names.sort_unstable();
    let p: [(&str, &dyn std::fmt::Display); 1] = [("prog", &prog)];
    let mut out = String::new();
    out.push_str(&tr(lang, Text::HelpTitle, &p));
    out.push_str("\n\n");
    out.push_str(&tr(lang, Text::HelpUsage, &p));
    out.push('\n');
    out.push_str(&tr(lang, Text::HelpUsageUpdate, &p));
    out.push_str("\n\n");
    out.push_str(&tr(lang, Text::HelpOptions, &[]));
    out.push_str("\n\n");
    out.push_str(&options_list(lang));
    out.push('\n');
    out.push_str(&tr(lang, Text::HelpConnectors, &[("list", &names.join(", "))]));
    out.push('\n');
    out
}

/// L'elenco delle opzioni preceduto da `Usage of <comando>:`, scritto dopo un errore delle opzioni o con
/// `-help` (REQ-160).
pub fn usage_text(lang: Lang, prog: &str) -> String {
    format!("{}\n{}", tr(lang, Text::UsageOf, &[("prog", &prog)]), options_list(lang))
}
