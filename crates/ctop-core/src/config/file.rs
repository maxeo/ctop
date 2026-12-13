//! Formato del file di configurazione (REQ-164 - REQ-166): TOML con `[options]` di testi e `[toggles]` di
//! valori vero/falso, lo stesso di ctop 0.8.19.

use std::collections::BTreeMap;

use super::columns::{columns_value, parse_columns};
use super::settings::{Settings, is_sort_field};

/// I valori letti dal file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileValues {
    pub options: BTreeMap<String, String>,
    pub toggles: BTreeMap<String, bool>,
}

/// Legge il testo del file. Come ctop, un valore di tipo sbagliato in `[options]` o `[toggles]` rende il file
/// illeggibile (il programma parte allora con i valori predefiniti, REQ-165); le altre tabelle e le chiavi
/// sconosciute sono ignorate.
pub fn parse_file(contents: &str) -> Result<FileValues, String> {
    let table: toml::Table = contents.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut out = FileValues::default();
    if let Some(options) = table.get("options") {
        let options = options.as_table().ok_or("options is not a table")?;
        for (k, v) in options {
            let v = v.as_str().ok_or_else(|| format!("options.{k} is not a string"))?;
            out.options.insert(k.clone(), v.to_string());
        }
    }
    if let Some(toggles) = table.get("toggles") {
        let toggles = toggles.as_table().ok_or("toggles is not a table")?;
        for (k, v) in toggles {
            let v = v.as_bool().ok_or_else(|| format!("toggles.{k} is not a boolean"))?;
            out.toggles.insert(k.clone(), v);
        }
    }
    Ok(out)
}

/// Applica i valori del file alle impostazioni. Le chiavi sconosciute sono ignorate (REQ-165); un campo di
/// ordinamento che non esiste lascia quello predefinito (scelta prudente: l'SRS non dice nulla del file).
pub fn apply_file(settings: &mut Settings, values: &FileValues) {
    for (k, v) in &values.options {
        match k.as_str() {
            "filterStr" => settings.filter = v.clone(),
            "sortField" if is_sort_field(v) => settings.sort_field = v.clone(),
            "shell" => settings.shell = v.clone(),
            "lang" => settings.lang = v.clone(),
            "columns" if !v.trim().is_empty() => settings.columns = parse_columns(v),
            _ => {}
        }
    }
    for (k, v) in &values.toggles {
        match k.as_str() {
            "sortReversed" => settings.sort_reversed = *v,
            "allContainers" => settings.all_containers = *v,
            "fullRowCursor" => settings.full_row_cursor = *v,
            "enableHeader" => settings.enable_header = *v,
            _ => {}
        }
    }
}

/// Il testo del file da scrivere (REQ-167), nella forma che scrive ctop: chiavi in ordine alfabetico,
/// rientrate di due spazi.
pub fn serialize(settings: &Settings) -> String {
    let options = [
        ("columns", columns_value(&settings.columns)),
        ("filterStr", settings.filter.clone()),
        ("lang", settings.lang.clone()),
        ("shell", settings.shell.clone()),
        ("sortField", settings.sort_field.clone()),
    ];
    let toggles = [
        ("allContainers", settings.all_containers),
        ("enableHeader", settings.enable_header),
        ("fullRowCursor", settings.full_row_cursor),
        ("sortReversed", settings.sort_reversed),
    ];
    let mut out = String::from("[options]\n");
    for (k, v) in options {
        out.push_str(&format!("  {k} = {}\n", quote(&v)));
    }
    out.push_str("\n[toggles]\n");
    for (k, v) in toggles {
        out.push_str(&format!("  {k} = {v}\n"));
    }
    out
}

/// Una stringa TOML tra virgolette, con gli escape necessari.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
