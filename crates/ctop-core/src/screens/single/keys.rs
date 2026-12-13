//! I tasti della vista singola (REQ-131 - REQ-137, REQ-145, REQ-147, REQ-148), come `handle` e `pressKey`
//! del mockup.

use super::layout::{self, nearest, visible_selection};
use super::state::{PanelId, SingleView};
use super::{details::env_rows, kvlist::clamp_offset, list_spec, open};
use crate::app::{App, Effect, Key};
use crate::screens::list::visible;
use crate::screens::{Screen, log, menu, shell};

/// Un tasto nella vista singola del container `id`.
pub fn on_key(app: &mut App, id: &str, key: Key) -> Vec<Effect> {
    // REQ-147: su Windows la rotella vale come ↑ e ↓ nel modo attuale
    let key = match key {
        Key::WheelUp => Key::Up,
        Key::WheelDown => Key::Down,
        k => k,
    };
    let Some(v) = app.single.as_ref() else {
        app.screen = Screen::List;
        return Vec::new();
    };
    if v.filtering {
        filter_key(app, key);
        return Vec::new();
    }
    match key {
        // REQ-131: in ogni modo, tranne mentre si scrive un filtro
        Key::Char('q') => return leave(app, id),
        Key::Char('l') => return to_list_cursor(app, id, |app| log::open(app, id)),
        Key::Char('m') => {
            return to_list_cursor(app, id, |app| {
                menu::open(app, id);
                Vec::new()
            });
        }
        Key::Char('e') => return to_list_cursor(app, id, |app| shell::open(app, id)),
        Key::Esc | Key::Ctrl('c') => return go_back(app, id),
        _ => {}
    }
    if !app.containers.iter().any(|c| c.id == id) {
        return leave(app, id);
    }
    let Some(v) = app.single.as_ref() else { return Vec::new() };
    if v.detail {
        detail_key(app, key);
        Vec::new()
    } else if v.sel.is_some() {
        select_key(app, id, key)
    } else {
        view_key(app, id, key)
    }
}

/// Lascia la vista per un'altra schermata con il cursore dell'elenco su questo container.
fn to_list_cursor(app: &mut App, id: &str, then: impl FnOnce(&mut App) -> Vec<Effect>) -> Vec<Effect> {
    app.list.selected = Some(id.to_string());
    app.single = None;
    then(app)
}

/// Torna all'elenco (REQ-131, REQ-132).
fn leave(app: &mut App, id: &str) -> Vec<Effect> {
    to_list_cursor(app, id, |app| {
        app.screen = Screen::List;
        Vec::new()
    })
}

/// `Esc` e `Ctrl+C`: indietro di un livello (filtro, dettaglio, selezione, poi l'elenco).
fn go_back(app: &mut App, id: &str) -> Vec<Effect> {
    let Some(v) = app.single.as_mut() else { return Vec::new() };
    if v.filtering || !v.filter.is_empty() {
        v.filtering = false;
        v.set_filter(String::new());
    } else if v.detail {
        v.detail = false;
        v.env_off = 0;
    } else if v.sel.is_some() {
        v.sel = None;
    } else {
        return leave(app, id);
    }
    Vec::new()
}

/// Righe e righe visibili dell'elenco che si scorre, alla dimensione dell'ultimo disegno.
fn list_size(app: &App) -> (usize, usize) {
    let Some(v) = app.single.as_ref() else { return (0, 0) };
    let Some(c) = app.containers.iter().find(|c| c.id == v.id) else { return (0, 0) };
    let (w, h) = v.size.get();
    match list_spec(app, c, v, w, h) {
        Some((rect, built, _, _)) => (built.lines.len(), (rect.h - 2).max(0) as usize),
        None => (0, 0),
    }
}

/// Scorre di `n` righe (negativo verso l'alto), senza andare oltre la fine.
fn scroll_by(app: &mut App, n: i64) {
    let (lines, vis) = list_size(app);
    if let Some(v) = app.single.as_mut() {
        let off = (v.offset() as i64 + n).max(0) as usize;
        v.set_offset(clamp_offset(off, lines, vis));
    }
}

/// Una pagina: le righe visibili meno una (REQ-136).
fn page(app: &mut App, dir: i64) {
    let (_, vis) = list_size(app);
    scroll_by(app, dir * (vis.saturating_sub(1).max(1) as i64));
}

fn to_end(app: &mut App) {
    let (lines, _) = list_size(app);
    scroll_by(app, lines as i64);
}

fn to_top(app: &mut App) {
    if let Some(v) = app.single.as_mut() {
        v.set_offset(0);
    }
}

fn start_filter(app: &mut App) {
    if let Some(v) = app.single.as_mut() {
        v.filtering = true;
    }
}

/// Mentre si scrive il filtro (REQ-137).
fn filter_key(app: &mut App, key: Key) {
    match key {
        Key::Up => scroll_by(app, -1),
        Key::Down => scroll_by(app, 1),
        Key::PageUp => page(app, -1),
        Key::PageDown => page(app, 1),
        _ => {}
    }
    let Some(v) = app.single.as_mut() else { return };
    match key {
        Key::Enter => v.filtering = false,
        Key::Esc | Key::Ctrl('c') => {
            v.filtering = false;
            v.set_filter(String::new());
        }
        Key::Backspace | Key::Ctrl('h') | Key::Char('\u{7f}') | Key::Char('\u{8}') => {
            let mut f = v.filter.clone();
            f.pop();
            v.set_filter(f);
        }
        Key::Ctrl('u') => v.set_filter(String::new()),
        Key::Char(c) => {
            let f = format!("{}{c}", v.filter);
            v.set_filter(f);
        }
        _ => {}
    }
}

/// Il container precedente o successivo nell'elenco come è mostrato ora, fermo al primo e all'ultimo; la vista
/// si riapre su di esso (REQ-132, REQ-145).
fn step_container(app: &mut App, id: &str, d: i64) -> Vec<Effect> {
    let ids: Vec<String> = visible(&app.containers, &app.settings).iter().map(|c| c.id.clone()).collect();
    let Some(i) = ids.iter().position(|x| x == id) else { return Vec::new() };
    let j = i as i64 + d;
    if j < 0 || j as usize >= ids.len() {
        return Vec::new();
    }
    open(app, &ids[j as usize])
}

/// Nessun pannello selezionato (REQ-132).
fn view_key(app: &mut App, id: &str, key: Key) -> Vec<Effect> {
    match key {
        Key::Up | Key::Char('k') => scroll_by(app, -1),
        Key::Down | Key::Char('j') => scroll_by(app, 1),
        Key::Home => to_top(app),
        Key::End => to_end(app),
        Key::PageUp => return step_container(app, id, -1),
        Key::PageDown => return step_container(app, id, 1),
        Key::Left | Key::Right => return leave(app, id),
        Key::Enter => {
            if let Some(v) = app.single.as_mut() {
                v.sel = Some(PanelId::Container);
            }
        }
        Key::Char('/') | Key::Ctrl('f') => start_filter(app),
        _ => {}
    }
    Vec::new()
}

/// I pannelli come sono disposti all'ultimo disegno.
fn main_panels(app: &App, v: &SingleView) -> layout::Panels {
    let env = app.containers.iter().find(|c| c.id == v.id).map_or(0, |c| env_rows(c).len());
    let (w, h) = v.size.get();
    layout::panels(w, h, env)
}

/// Un pannello selezionato (REQ-133).
fn select_key(app: &mut App, id: &str, key: Key) -> Vec<Effect> {
    let dir = match key {
        Key::Up | Key::Char('k') => Some((0, -1)),
        Key::Down | Key::Char('j') => Some((0, 1)),
        Key::Left | Key::Char('h') => Some((-1, 0)),
        Key::Right => Some((1, 0)),
        _ => None,
    };
    if let Some((dx, dy)) = dir {
        let Some(v) = app.single.as_ref() else { return Vec::new() };
        let panels = main_panels(app, v);
        let from = visible_selection(&panels, v.sel.unwrap_or(PanelId::Container));
        let to = nearest(&panels, from, dx, dy).unwrap_or(from);
        if let Some(v) = app.single.as_mut() {
            v.sel = Some(to);
        }
        return Vec::new();
    }
    match key {
        Key::PageUp => step_container(app, id, -1),
        Key::PageDown => step_container(app, id, 1),
        Key::Enter => {
            let Some(v) = app.single.as_ref() else { return Vec::new() };
            let sel = visible_selection(&main_panels(app, v), v.sel.unwrap_or(PanelId::Container));
            let Some(v) = app.single.as_mut() else { return Vec::new() };
            v.sel = Some(sel);
            v.filtering = false;
            v.filter.clear();
            v.detail = true;
            v.list_off = 0;
            v.env_off = 0;
            // i dettagli si rileggono: stato, salute e ultimo controllo cambiano
            vec![Effect::Inspect { id: id.to_string() }]
        }
        _ => Vec::new(),
    }
}

/// La vista di dettaglio (REQ-136).
fn detail_key(app: &mut App, key: Key) {
    match key {
        Key::Up | Key::Char('k') => scroll_by(app, -1),
        Key::Down | Key::Char('j') => scroll_by(app, 1),
        Key::PageUp => page(app, -1),
        Key::PageDown | Key::Char(' ') => page(app, 1),
        Key::Home => to_top(app),
        Key::End => to_end(app),
        Key::Left | Key::Right => {
            let Some(v) = app.single.as_mut() else { return };
            v.filtering = false;
            v.filter.clear();
            let i = v.sel.unwrap_or(PanelId::Container).index() as i64 + if key == Key::Left { -1 } else { 1 };
            if (0..PanelId::ALL.len() as i64).contains(&i) {
                v.sel = Some(PanelId::ALL[i as usize]);
                v.list_off = 0;
                v.env_off = 0;
            }
        }
        Key::Char('/') | Key::Ctrl('f') => start_filter(app),
        _ => {}
    }
}
