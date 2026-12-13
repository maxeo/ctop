//! L'esito delle azioni del menu nella riga di stato (REQ-70 - REQ-72; con `mock`, REQ-16).

use crate::app::App;
use crate::engine::{ActionError, ActionRequest, ContainerAction};
use crate::i18n::{Text, tr};
use crate::t;

/// Il testo dell'errore per l'azione (`cannot <verbo> container: <causa>`, REQ-71).
fn error_text(request: &ActionRequest, stop_failed: bool) -> Text {
    match request {
        ActionRequest::Commit { .. } => Text::CannotCommit,
        ActionRequest::Action(a) => match a {
            ContainerAction::Start => Text::CannotStart,
            ContainerAction::Stop => Text::CannotStop,
            ContainerAction::Remove => Text::CannotRemove,
            ContainerAction::Pause => Text::CannotPause,
            ContainerAction::Unpause => Text::CannotUnpause,
            ContainerAction::Restart => Text::CannotRestart,
            ContainerAction::StopAndRemove if stop_failed => Text::CannotStop,
            ContainerAction::StopAndRemove => Text::CannotRemove,
        },
    }
}

/// Mostra l'esito di un'azione: il commit riuscito con `committed ...`, gli errori in rosso. Dopo un'azione
/// riuscita lo stato nell'elenco cambia con l'elenco che l'eseguibile rilegge subito (REQ-70).
pub fn on_action_done(app: &mut App, id: &str, request: &ActionRequest, result: &Result<(), ActionError>) {
    let lang = app.lang;
    let name =
        app.containers.iter().find(|c| c.id == id).map_or_else(|| id.chars().take(12).collect(), |c| c.name.clone());
    match result {
        Ok(()) => {
            if let ActionRequest::Commit { repo, tag } = request {
                app.set_status(t!(lang, Committed, name = name, repo = repo, tag = tag), false);
            }
        }
        Err(ActionError::NotImplemented) => app.set_status(t!(lang, ActionNotImplemented), true),
        Err(ActionError::Inspect(cause)) => app.set_status(t!(lang, CannotInspect, cause = cause), true),
        Err(ActionError::Engine { cause, stop }) => {
            app.set_status(tr(lang, error_text(request, *stop), &[("cause", cause)]), true);
        }
    }
}
