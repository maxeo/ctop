//! I tasti dell'elenco (REQ-41, REQ-44 - REQ-46) e dei pannelli (REQ-52, REQ-54, REQ-56, REQ-60).

use super::sort::visible;
use super::state::{FILTER_MAX, Panel};
use crate::app::{App, Effect, Key};
use crate::config::SORT_FIELDS;
use crate::debuglog::{self, Level};
use crate::screens::{log, menu, shell, single};

/// Un tasto sull'elenco o sul pannello aperto.
pub fn on_key(app: &mut App, key: Key) -> Vec<Effect> {
    match app.list.panel.clone() {
        None => list_key(app, key),
        Some(Panel::Filter) => {
            filter_key(app, key);
            Vec::new()
        }
        Some(Panel::Sort { cur, old_field, old_reversed }) => {
            sort_key(app, key, cur, old_field, old_reversed);
            Vec::new()
        }
        Some(Panel::Columns { cur }) => {
            columns_key(app, key, cur);
            Vec::new()
        }
    }
}

/// I tasti dell'elenco senza pannelli (REQ-41). Home, Fine e gli altri tasti non fanno nulla (REQ-45).
fn list_key(app: &mut App, key: Key) -> Vec<Effect> {
    let ids: Vec<String> = visible(&app.containers, &app.settings).iter().map(|c| c.id.clone()).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let idx = app.list.selected_index(&refs);
    let current = ids.get(idx).cloned();
    let page = app.list.page();
    let last = ids.len().saturating_sub(1);
    let select = |app: &mut App, i: usize| app.list.selected = ids.get(i).cloned();
    match key {
        Key::Up | Key::Char('k') | Key::WheelUp if idx > 0 => select(app, idx - 1),
        Key::Down | Key::Char('j') | Key::WheelDown if idx < last => select(app, idx + 1),
        Key::PageUp | Key::CtrlUp if idx > 0 => {
            select(app, idx.saturating_sub(page));
            app.list.set_offset(app.list.offset().saturating_sub(page));
        }
        Key::PageDown | Key::CtrlDown if idx < last => {
            select(app, (idx + page).min(last));
            let off = (app.list.offset() + page).min(ids.len().saturating_sub(page));
            app.list.set_offset(off);
        }
        // REQ-46: con l'elenco vuoto questi tasti non fanno nulla.
        Key::Enter => {
            if let Some(id) = current {
                menu::open(app, &id);
            }
        }
        Key::Char('l') | Key::Left => {
            if let Some(id) = current {
                return log::open(app, &id);
            }
        }
        Key::Char('o') | Key::Right => {
            if let Some(id) = current {
                return single::open(app, &id);
            }
        }
        Key::Char('e') => {
            if let Some(id) = current {
                return shell::open(app, &id);
            }
        }
        Key::Char('w') => {
            if let Some(id) = current {
                return menu::open_in_browser(app, &id);
            }
        }
        Key::Char('D') => {
            // REQ-198: lo stato del container nel registro di debug, nulla a schermo.
            if let Some(c) = current.and_then(|id| app.containers.iter().find(|c| c.id == id)) {
                debuglog::log(Level::Debug, &debuglog::dump_container(c));
            }
        }
        Key::Char('a') => app.settings.all_containers = !app.settings.all_containers,
        Key::Char('r') => app.settings.sort_reversed = !app.settings.sort_reversed,
        Key::Char('f') => app.list.panel = Some(Panel::Filter),
        Key::Char('s') => {
            let cur = SORT_FIELDS.iter().position(|f| *f == app.settings.sort_field).unwrap_or(0);
            app.list.panel = Some(Panel::Sort {
                cur,
                old_field: app.settings.sort_field.clone(),
                old_reversed: app.settings.sort_reversed,
            });
        }
        Key::Char('c') => app.list.panel = Some(Panel::Columns { cur: 0 }),
        Key::Char('S') => return vec![Effect::SaveConfig(Box::new(app.settings.clone()))],
        Key::Char('H') => app.settings.enable_header = !app.settings.enable_header,
        Key::Char('h') | Key::Char('?') => app.list.help = !app.list.help,
        Key::Char('q') => return vec![Effect::Quit],
        // REQ-44: Esc e Ctrl+C chiudono prima l'aiuto completo, poi il programma.
        Key::Esc | Key::Ctrl('c') if app.list.help => app.list.help = false,
        Key::Esc | Key::Ctrl('c') => return vec![Effect::Quit],
        _ => {}
    }
    Vec::new()
}

/// Un carattere ammesso nella casella Filter (REQ-52).
pub fn filter_char_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_./:@".contains(c)
}

/// La casella Filter (REQ-51, REQ-52, REQ-54): il filtro cambia a ogni tasto.
fn filter_key(app: &mut App, key: Key) {
    let filter = &mut app.settings.filter;
    match key {
        Key::Enter => app.list.panel = None,
        Key::Esc | Key::Ctrl('c') => {
            filter.clear();
            app.list.panel = None;
        }
        // Backspace come 0x7F o 0x08 (Ctrl+H).
        Key::Backspace | Key::Ctrl('h') | Key::Char('\u{7f}') | Key::Char('\u{8}') => {
            filter.pop();
        }
        Key::Ctrl('u') => filter.clear(),
        Key::Char(c) if filter_char_allowed(c) && filter.chars().count() < FILTER_MAX => filter.push(c),
        _ => {}
    }
}

/// Il pannello Sort Field (REQ-56): il campo cambia subito; Esc, q, Ctrl+C rimettono campo e verso di prima.
fn sort_key(app: &mut App, key: Key, cur: usize, old_field: String, old_reversed: bool) {
    let cur = match key {
        Key::Up | Key::Char('k') | Key::WheelUp => cur.saturating_sub(1),
        Key::Down | Key::Char('j') | Key::WheelDown => (cur + 1).min(SORT_FIELDS.len() - 1),
        Key::Char('r') => {
            app.settings.sort_reversed = !app.settings.sort_reversed;
            return;
        }
        Key::Enter | Key::Char('s') => {
            app.list.panel = None;
            return;
        }
        Key::Esc | Key::Char('q') | Key::Ctrl('c') => {
            app.settings.sort_field = old_field;
            app.settings.sort_reversed = old_reversed;
            app.list.panel = None;
            return;
        }
        _ => return,
    };
    app.settings.sort_field = SORT_FIELDS[cur].to_string();
    app.list.panel = Some(Panel::Sort { cur, old_field, old_reversed });
}

/// Il pannello Columns (REQ-60): ogni modifica vale subito; i tasti di chiusura tengono le modifiche.
fn columns_key(app: &mut App, key: Key, cur: usize) {
    let cols = &mut app.settings.columns;
    let last = cols.len().saturating_sub(1);
    let mut cur = cur.min(last);
    match key {
        Key::Up | Key::Char('k') | Key::WheelUp => cur = cur.saturating_sub(1),
        Key::Down | Key::Char('j') | Key::WheelDown => cur = (cur + 1).min(last),
        Key::Enter | Key::Char(' ') | Key::Char('x') => {
            if let Some(c) = cols.get_mut(cur) {
                c.visible = !c.visible;
            }
        }
        Key::PageUp | Key::CtrlUp if cur > 0 => {
            cols.swap(cur, cur - 1);
            cur -= 1;
        }
        Key::PageDown | Key::CtrlDown if cur < last => {
            cols.swap(cur, cur + 1);
            cur += 1;
        }
        Key::Esc | Key::Char('q') | Key::Ctrl('c') | Key::Char('c') => {
            app.list.panel = None;
            return;
        }
        _ => {}
    }
    app.list.panel = Some(Panel::Columns { cur });
}
