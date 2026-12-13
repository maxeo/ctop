//! Shell nel container (capitolo 7). Il nucleo sceglie la shell (REQ-150 - REQ-152), chiede all'eseguibile di
//! aprirla con `Effect::Shell` e, quando termina, riapre il menu dello stesso container (REQ-149); gli errori
//! vanno nella riga di stato quando il menu si chiude (REQ-151, REQ-154, REQ-155). Mentre la shell è aperta lo
//! schermo è suo e il programma non disegna.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{Screen, menu};
use crate::app::{App, Effect, Key};
use crate::engine::{ShellCommand, ShellError, ShellExit};
use crate::t;

/// Shell ammesse (REQ-151).
pub const ALLOWED_SHELLS: [&str; 15] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "/bin/sh",
    "/bin/bash",
    "/bin/zsh",
    "/bin/fish",
    "/usr/bin/sh",
    "/usr/bin/bash",
    "/usr/bin/zsh",
    "/usr/bin/fish",
    "/usr/local/bin/bash",
    "/usr/local/bin/zsh",
    "/usr/local/bin/fish",
];

/// Lo script della shell predefinita: la prima tra fish, zsh, bash e sh, come shell di login (REQ-150).
pub const DEFAULT_SCRIPT: &str = "if command -v fish >/dev/null 2>&1; then exec fish -l; elif command -v zsh >/dev/null 2>&1; then exec zsh -l; elif command -v bash >/dev/null 2>&1; then exec bash -l; else exec sh -l; fi";

/// Entro quanto 126 e 127 sono errori (REQ-155).
pub const QUICK_EXIT: Duration = Duration::from_secs(1);

/// Il comando per la shell configurata (REQ-150); `None` se non è ammessa (REQ-151). `/bin/sh`, `sh` e il
/// valore vuoto sono la shell predefinita.
pub fn command_for(shell: &str) -> Option<ShellCommand> {
    if matches!(shell, "" | "sh" | "/bin/sh") {
        let argv = vec!["sh".to_string(), "-c".to_string(), DEFAULT_SCRIPT.to_string()];
        return Some(ShellCommand { argv, name: "sh".to_string() });
    }
    ALLOWED_SHELLS
        .contains(&shell)
        .then(|| ShellCommand { argv: vec![shell.to_string(), "-l".to_string()], name: shell.to_string() })
}

/// Apre la shell nel container `id` (`e` sull'elenco e nella vista singola, `[e] exec shell` del menu). Con
/// una shell non ammessa non si apre nulla e torna il menu (REQ-151).
pub fn open(app: &mut App, id: &str) -> Vec<Effect> {
    match command_for(&app.settings.shell) {
        Some(command) => {
            app.screen = Screen::Shell { id: id.to_string() };
            vec![Effect::Shell { id: id.to_string(), command }]
        }
        None => {
            let text = t!(app.lang, ShellNotAllowed, shell = app.settings.shell);
            back_to_menu(app, id, Some(text));
            Vec::new()
        }
    }
}

/// La shell è terminata o non si è aperta: il programma ridisegna e riapre il menu dello stesso container;
/// l'eventuale errore va nella riga di stato quando il menu si chiude (REQ-149, REQ-154, REQ-155).
pub fn on_done(app: &mut App, id: &str, command: &ShellCommand, result: &Result<ShellExit, ShellError>) {
    let lang = app.lang;
    let msg = match result {
        Ok(exit) if exit.elapsed < QUICK_EXIT && exit.code == 127 => {
            Some(t!(lang, ShellNotFound, shell = command.name))
        }
        Ok(exit) if exit.elapsed < QUICK_EXIT && exit.code == 126 => {
            Some(t!(lang, ShellCannotRun, shell = command.name))
        }
        Ok(_) => None,
        Err(ShellError::NoCli) => Some(t!(lang, ShellNoCli)),
        Err(ShellError::Refused(cause)) => Some(t!(lang, ShellCannotOpen, cause = cause)),
    };
    back_to_menu(app, id, msg);
}

fn back_to_menu(app: &mut App, id: &str, error: Option<String>) {
    app.screen = Screen::List;
    menu::open(app, id);
    app.after_menu = error.map(|text| (text, true));
}

/// Mentre la shell è aperta il programma non disegna.
pub fn render(_app: &App, _area: Rect, _buf: &mut Buffer) {}

/// Mentre la shell è aperta i tasti vanno alla shell: se ne arriva uno al programma non fa nulla.
pub fn on_key(_app: &mut App, _key: Key) -> Vec<Effect> {
    Vec::new()
}
