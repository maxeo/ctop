//! I riquadri del menu sopra l'elenco: `Menu` e `Confirm` in alto a sinistra (REQ-63, REQ-68), larghi quanto il
//! testo tradotto più lungo (almeno 7) più 4 celle di margine per lato; `Commit as Image` in basso, sopra la riga
//! di stato e la barra dei tasti (REQ-72).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::MenuState;
use super::items::menu_items;
use crate::app::App;
use crate::engine::{ActionRequest, ContainerAction};
use crate::i18n::{Text, tr};
use crate::screens::list;
use crate::t;
use crate::ui::{cells, draw_box, put_at};

/// Larghezza della casella del commit: 60 caratteri più 4 celle di margine per lato (REQ-72).
pub const COMMIT_BOX_WIDTH: i32 = 68;

/// Disegna l'elenco e sopra il riquadro aperto del menu del container `id`.
pub fn render(app: &App, id: &str, area: Rect, buf: &mut Buffer) {
    list::render(app, area, buf);
    let Some(c) = app.containers.iter().find(|c| c.id == id) else { return };
    let lang = app.lang;
    match &app.menu {
        MenuState::Items { cur } => {
            let items: Vec<String> = menu_items(c).iter().map(|i| tr(lang, i.text(), &[])).collect();
            let cur = (*cur).min(items.len().saturating_sub(1));
            draw_menu_box(app, area, &t!(lang, MenuTitle), None, &items, cur, buf);
        }
        MenuState::Confirm { request, cur } => {
            let question = confirm_text(app, request, &c.name);
            let items = [t!(lang, ConfirmNo), t!(lang, ConfirmYes)];
            draw_menu_box(app, area, &t!(lang, ConfirmTitle), Some(&question), &items, *cur, buf);
        }
        MenuState::Commit { text } => {
            let lay = list::layout(app, area);
            let y = i32::from(area.bottom()) - 3 - lay.bottom();
            let x = i32::from(area.x);
            let border = Style::default().fg(app.theme.border());
            let title = Style::default().fg(app.theme.title());
            draw_box(buf, (x, y, COMMIT_BOX_WIDTH, 3), border, &t!(lang, CommitTitle), title);
            put_at(buf, x + 4, y + 1, text, app.theme.text_style(), x + COMMIT_BOX_WIDTH - 1);
        }
    }
}

/// Il testo della conferma: `<azione> container <nome>?` o `commit <nome> as <immagine>:<tag>?` (REQ-68, REQ-72).
pub fn confirm_text(app: &App, request: &ActionRequest, name: &str) -> String {
    let text = match request {
        ActionRequest::Commit { repo, tag } => return t!(app.lang, ConfirmCommit, name = name, repo = repo, tag = tag),
        ActionRequest::Action(a) => match a {
            ContainerAction::Start => Text::ConfirmStart,
            ContainerAction::Stop => Text::ConfirmStop,
            ContainerAction::Remove => Text::ConfirmRemove,
            ContainerAction::Pause => Text::ConfirmPause,
            ContainerAction::Unpause => Text::ConfirmUnpause,
            ContainerAction::Restart => Text::ConfirmRestart,
            ContainerAction::StopAndRemove => Text::ConfirmStopRemove,
        },
    };
    tr(app.lang, text, &[("name", &name)])
}

fn draw_menu_box(
    app: &App,
    area: Rect,
    title: &str,
    sub: Option<&str>,
    items: &[String],
    cur: usize,
    buf: &mut Buffer,
) {
    let mut w = items.iter().map(|s| cells(s)).max().unwrap_or(0).max(7);
    if let Some(s) = sub {
        w = w.max(cells(s));
    }
    let w = w as i32 + 8;
    let h = items.len() as i32 + if sub.is_some() { 2 } else { 0 } + 4;
    let (x, y) = (i32::from(area.x) + 1, i32::from(area.y));
    let border = Style::default().fg(app.theme.border());
    let title_style = Style::default().fg(app.theme.title());
    draw_box(buf, (x, y, w, h), border, title, title_style);
    let mut iy = y + 2;
    if let Some(s) = sub {
        put_at(buf, x + 4, iy, s, app.theme.text_style(), x + w - 1);
        iy += 2;
    }
    for (i, text) in items.iter().enumerate() {
        let style = if i == cur { app.theme.cursor_style() } else { app.theme.text_style() };
        put_at(buf, x + 4, iy + i as i32, text, style, x + w - 1);
    }
}
