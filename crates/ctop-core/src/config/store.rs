//! Percorso, lettura e salvataggio del file di configurazione (REQ-163, REQ-165, REQ-167), dietro il trait
//! [`ConfigFs`] così il nucleo non tocca il disco.

use std::io;

use super::file::{FileValues, apply_file, parse_file, serialize};
use super::settings::Settings;
use crate::env::EnvVars;
use crate::i18n::{Lang, Text, tr};

/// Accesso al disco per il file di configurazione.
pub trait ConfigFs {
    /// Legge il file.
    fn read_to_string(&self, path: &str) -> io::Result<String>;
    /// Vero se la cartella esiste.
    fn dir_exists(&self, dir: &str) -> bool;
    /// Crea la cartella e quelle che mancano sopra di essa.
    fn create_dir_all(&self, dir: &str) -> io::Result<()>;
    /// Rimuove il file, se c'è.
    fn remove_file(&self, path: &str) -> io::Result<()>;
    /// Crea il file leggibile e scrivibile solo dal proprietario. Errore = apertura fallita.
    fn create_private(&self, path: &str) -> io::Result<Box<dyn io::Write>>;
}

/// Il percorso del file (REQ-163): con almeno una variabile il cui nome comincia con `XDG`,
/// `$XDG_CONFIG_HOME/ctop/config` o `$HOME/.config/ctop/config`; altrimenti `$HOME/.ctop`. `None` senza `HOME`.
pub fn config_path(env: &EnvVars) -> Option<String> {
    let home = env.get("HOME")?;
    if env.keys().any(|k| k.starts_with("XDG")) {
        let base = env.get("XDG_CONFIG_HOME").map_or_else(|| format!("{home}/.config"), str::to_string);
        Some(format!("{base}/ctop/config"))
    } else {
        Some(format!("{home}/.ctop"))
    }
}

/// Legge le impostazioni all'avvio (REQ-165): file mancante o illeggibile = valori predefiniti, senza messaggi.
/// Restituisce anche i valori letti (`None` se il file non c'era o non si leggeva).
pub fn load_settings(fs: &dyn ConfigFs, env: &EnvVars) -> (Settings, Option<FileValues>) {
    let mut settings = Settings::default();
    let values = config_path(env).and_then(|p| fs.read_to_string(&p).ok()).and_then(|text| parse_file(&text).ok());
    if let Some(v) = &values {
        apply_file(&mut settings, v);
    }
    (settings, values)
}

/// Perché il salvataggio non è riuscito (REQ-167).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    HomeNotSet,
    CreateDir { dir: String, cause: String },
    Remove { cause: String },
    Open { cause: String },
    Write { cause: String },
}

impl SaveError {
    /// Il messaggio della riga di stato, nella lingua scelta.
    pub fn message(&self, lang: Lang) -> String {
        match self {
            SaveError::HomeNotSet => tr(lang, Text::ConfigHomeNotSet, &[]),
            SaveError::CreateDir { dir, cause } => tr(lang, Text::ConfigDirFailed, &[("dir", dir), ("cause", cause)]),
            SaveError::Remove { cause } => cause.clone(),
            SaveError::Open { cause } => tr(lang, Text::ConfigOpenFailed, &[("cause", cause)]),
            SaveError::Write { cause } => tr(lang, Text::ConfigWriteFailed, &[("cause", cause)]),
        }
    }
}

/// Salva le impostazioni (REQ-167): crea la cartella se manca, sostituisce il file, lo rende leggibile e
/// scrivibile solo dal proprietario. Restituisce il percorso scritto.
pub fn save_settings(fs: &dyn ConfigFs, env: &EnvVars, settings: &Settings) -> Result<String, SaveError> {
    let path = config_path(env).ok_or(SaveError::HomeNotSet)?;
    let dir = match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => ".".to_string(),
    };
    if !fs.dir_exists(&dir) {
        fs.create_dir_all(&dir).map_err(|e| SaveError::CreateDir { dir: dir.clone(), cause: e.to_string() })?;
    }
    match fs.remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(SaveError::Remove { cause: e.to_string() }),
    }
    let mut file = fs.create_private(&path).map_err(|e| SaveError::Open { cause: e.to_string() })?;
    file.write_all(serialize(settings).as_bytes())
        .and_then(|_| file.flush())
        .map_err(|e| SaveError::Write { cause: e.to_string() })?;
    Ok(path)
}

/// Il messaggio della riga di stato dopo `S` (REQ-167): `wrote config to <percorso>` o la causa dell'errore.
/// Il secondo valore è vero per un errore (testo rosso).
pub fn save_status(lang: Lang, result: &Result<String, SaveError>) -> (String, bool) {
    match result {
        Ok(path) => (tr(lang, Text::ConfigWritten, &[("path", path)]), false),
        Err(e) => (e.message(lang), true),
    }
}
