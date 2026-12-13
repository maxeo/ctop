//! Le voci del menu secondo lo stato del container (REQ-64).

use super::browser::web_port;
use crate::i18n::Text;
use crate::model::{Container, State};

/// Una voce del menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Single,
    Log,
    Stop,
    Pause,
    Restart,
    StopRemove,
    Exec,
    Browser,
    Start,
    Remove,
    Unpause,
    Commit,
    Cancel,
}

impl MenuItem {
    /// Il testo della voce; la lettera tra parentesi è il tasto, uguale in ogni lingua (REQ-215).
    pub fn text(self) -> Text {
        match self {
            MenuItem::Single => Text::MenuSingle,
            MenuItem::Log => Text::MenuLog,
            MenuItem::Stop => Text::MenuStop,
            MenuItem::Pause => Text::MenuPause,
            MenuItem::Restart => Text::MenuRestart,
            MenuItem::StopRemove => Text::MenuStopRemove,
            MenuItem::Exec => Text::MenuExec,
            MenuItem::Browser => Text::MenuBrowser,
            MenuItem::Start => Text::MenuStart,
            MenuItem::Remove => Text::MenuRemove,
            MenuItem::Unpause => Text::MenuUnpause,
            MenuItem::Commit => Text::MenuCommit,
            MenuItem::Cancel => Text::MenuCancel,
        }
    }
}

/// Le voci del menu per il container, in ordine (REQ-64).
pub fn menu_items(c: &Container) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::Single, MenuItem::Log];
    match c.state {
        State::Running => {
            items.extend([MenuItem::Stop, MenuItem::Pause, MenuItem::Restart, MenuItem::StopRemove, MenuItem::Exec]);
            if web_port(c).is_some() {
                items.push(MenuItem::Browser);
            }
        }
        State::Exited | State::Created => items.extend([MenuItem::Start, MenuItem::Remove]),
        State::Paused => items.push(MenuItem::Unpause),
        _ => {}
    }
    items.extend([MenuItem::Commit, MenuItem::Cancel]);
    items
}
