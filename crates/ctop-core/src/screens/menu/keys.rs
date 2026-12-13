//! I tasti del menu (REQ-65 - REQ-67, REQ-73), della conferma (REQ-68, REQ-69) e della casella del commit
//! (REQ-72).

use super::MenuState;
use super::browser::{open_in_browser, web_port};
use super::items::{MenuItem, menu_items};
use crate::app::{App, Effect, Key};
use crate::engine::{ActionRequest, ContainerAction};
use crate::model::State;
use crate::screens::list::filter_char_allowed;
use crate::screens::{Screen, log, shell, single};

/// Caratteri al massimo nella casella `Commit as Image` (REQ-72).
pub const COMMIT_MAX: usize = 60;

/// Un tasto nel menu del container `id`.
pub fn on_key(app: &mut App, id: &str, key: Key) -> Vec<Effect> {
    let Some(c) = app.containers.iter().find(|c| c.id == id) else {
        // il container non c'è più: si torna all'elenco
        app.screen = Screen::List;
        return Vec::new();
    };
    let state = c.state.clone();
    match app.menu.clone() {
        MenuState::Items { cur } => {
            let items = menu_items(c);
            let has_port = web_port(c).is_some();
            items_key(app, id, key, cur, &items, &state, has_port)
        }
        MenuState::Confirm { request, cur } => confirm_key(app, id, key, request, cur),
        MenuState::Commit { text } => {
            commit_key(app, key, text);
            Vec::new()
        }
    }
}

fn items_key(
    app: &mut App,
    id: &str,
    key: Key,
    cur: usize,
    items: &[MenuItem],
    state: &State,
    has_port: bool,
) -> Vec<Effect> {
    let cur = cur.min(items.len().saturating_sub(1));
    let running = *state == State::Running;
    let stopped = matches!(state, State::Exited | State::Created);
    let item = match key {
        Key::Up | Key::Char('k') | Key::WheelUp => {
            app.menu = MenuState::Items { cur: cur.saturating_sub(1) };
            return Vec::new();
        }
        Key::Down | Key::Char('j') | Key::WheelDown => {
            app.menu = MenuState::Items { cur: (cur + 1).min(items.len().saturating_sub(1)) };
            return Vec::new();
        }
        Key::Enter => Some(items[cur]),
        Key::Char('o') => Some(MenuItem::Single),
        Key::Char('l') => Some(MenuItem::Log),
        Key::Char('C') => Some(MenuItem::Commit),
        Key::Char('c') => Some(MenuItem::Cancel),
        // REQ-66 (D9): R e X in ogni stato
        Key::Char('R') => Some(MenuItem::Remove),
        Key::Char('X') => Some(MenuItem::StopRemove),
        Key::Char('s') if running => Some(MenuItem::Stop),
        Key::Char('s') if stopped => Some(MenuItem::Start),
        Key::Char('p') if running => Some(MenuItem::Pause),
        Key::Char('p') if *state == State::Paused => Some(MenuItem::Unpause),
        Key::Char('r') if running => Some(MenuItem::Restart),
        Key::Char('e') if running => Some(MenuItem::Exec),
        Key::Char('w') if running && has_port => Some(MenuItem::Browser),
        // REQ-67: ogni altro tasto (Esc, q, Ctrl+C compresi) chiude il menu senza fare nulla
        _ => None,
    };
    match item {
        Some(item) => choose(app, id, item),
        None => {
            app.screen = Screen::List;
            Vec::new()
        }
    }
}

/// Esegue una voce del menu (REQ-73 e le azioni con conferma, REQ-68).
fn choose(app: &mut App, id: &str, item: MenuItem) -> Vec<Effect> {
    let action = |a| ActionRequest::Action(a);
    let request = match item {
        MenuItem::Single => return single::open(app, id),
        MenuItem::Log => return log::open(app, id),
        MenuItem::Exec => return shell::open(app, id),
        MenuItem::Browser => {
            app.screen = Screen::List;
            return open_in_browser(app, id);
        }
        MenuItem::Commit => {
            let name = app.containers.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
            app.menu = MenuState::Commit { text: format!("{}-snapshot", name.replace('/', "-")) };
            return Vec::new();
        }
        MenuItem::Cancel => {
            app.screen = Screen::List;
            return Vec::new();
        }
        MenuItem::Stop => action(ContainerAction::Stop),
        MenuItem::Pause => action(ContainerAction::Pause),
        MenuItem::Restart => action(ContainerAction::Restart),
        MenuItem::StopRemove => action(ContainerAction::StopAndRemove),
        MenuItem::Start => action(ContainerAction::Start),
        MenuItem::Remove => action(ContainerAction::Remove),
        MenuItem::Unpause => action(ContainerAction::Unpause),
    };
    app.menu = MenuState::Confirm { request, cur: 0 };
    Vec::new()
}

/// La conferma (REQ-68): dopo, eseguita o annullata, si torna all'elenco (REQ-69).
fn confirm_key(app: &mut App, id: &str, key: Key, request: ActionRequest, cur: usize) -> Vec<Effect> {
    let yes = match key {
        Key::Up | Key::Char('k') | Key::WheelUp => {
            app.menu = MenuState::Confirm { request, cur: 0 };
            return Vec::new();
        }
        Key::Down | Key::Char('j') | Key::WheelDown => {
            app.menu = MenuState::Confirm { request, cur: 1 };
            return Vec::new();
        }
        Key::Char('y') => true,
        Key::Enter => cur == 1,
        Key::Char('c') | Key::Char('q') | Key::Esc | Key::Ctrl('c') => false,
        _ => return Vec::new(),
    };
    app.screen = Screen::List;
    if yes { vec![Effect::Action { id: id.to_string(), request }] } else { Vec::new() }
}

/// La casella `Commit as Image` (REQ-72): si scrive come nella casella del filtro, fino a 60 caratteri.
fn commit_key(app: &mut App, key: Key, mut text: String) {
    match key {
        Key::Enter if text.is_empty() => app.screen = Screen::List,
        Key::Enter => {
            let (repo, tag) = match text.rfind(':') {
                Some(i) if i > 0 => (text[..i].to_string(), text[i + 1..].to_string()),
                _ => (text.clone(), "latest".to_string()),
            };
            app.menu = MenuState::Confirm { request: ActionRequest::Commit { repo, tag }, cur: 0 };
        }
        Key::Esc | Key::Ctrl('c') => app.screen = Screen::List,
        Key::Backspace | Key::Ctrl('h') | Key::Char('\u{7f}') | Key::Char('\u{8}') => {
            text.pop();
            app.menu = MenuState::Commit { text };
        }
        Key::Ctrl('u') => app.menu = MenuState::Commit { text: String::new() },
        Key::Char(c) if filter_char_allowed(c) && text.chars().count() < COMMIT_MAX => {
            text.push(c);
            app.menu = MenuState::Commit { text };
        }
        _ => {}
    }
}
