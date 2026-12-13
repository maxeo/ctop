//! Il disegno della vista singola (REQ-118, REQ-119, REQ-134): intestazione, pannelli o vista di dettaglio,
//! barra dei tasti nelle ultime 2 righe.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::charts::{self, Rates, on_host_network};
use super::details::env_rows;
use super::draw::header;
use super::keybar::current_keys;
use super::kvlist::{self, KvStyle};
use super::layout::{self, Bx, KEY_ROWS, MIN_HEIGHT, MIN_WIDTH, visible_selection};
use super::list_spec;
use super::state::PanelId;
use crate::app::App;
use crate::screens::list::render_keys;
use crate::t;
use crate::ui::{fill_at, put_at};

/// Sposta un rettangolo relativo alla vista nell'area vera.
fn at(b: Bx, area: Rect) -> Bx {
    Bx::new(b.x + i32::from(area.x), b.y + i32::from(area.y), b.w, b.h)
}

/// Disegna la vista singola del container `id`.
pub fn render(app: &App, id: &str, area: Rect, buf: &mut Buffer) {
    let Some(v) = app.single.as_ref() else { return };
    v.size.set((area.width, area.height));
    if area.width == 0 || area.height == 0 {
        return;
    }
    let (lang, theme) = (app.lang, app.theme);
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        // REQ-118: solo il messaggio, in alto a sinistra
        let right = i32::from(area.right());
        put_at(buf, i32::from(area.x), i32::from(area.y), &t!(lang, SvTooSmall), theme.text_style(), right);
        return;
    }
    let Some(c) = app.containers.iter().find(|c| c.id == id) else { return };
    let (w, h) = (area.width, area.height);
    let main = layout::panels(w, h, env_rows(c).len());
    let sel = if v.detail { None } else { v.sel.map(|s| visible_selection(&main, s)) };
    let is = |p: PanelId| sel == Some(p);
    header(buf, at(main.header, area), c, is(PanelId::Container), lang, theme, w);

    let list = list_spec(app, c, v, w, h);
    let host = on_host_network(c);
    let hist = &v.history;
    if v.detail {
        let p = v.sel.unwrap_or(PanelId::Container);
        if let (Some(chart), _) = layout::detail(w, h, p) {
            let r = at(chart, area);
            match p {
                PanelId::Cpu => charts::cpu(buf, r, hist, false, lang, theme),
                PanelId::Mem => charts::mem(buf, r, c, hist, false, lang, theme),
                PanelId::Net => charts::rates(buf, r, Rates::Net, hist, host, false, lang, theme),
                PanelId::Io => charts::rates(buf, r, Rates::Io, hist, false, false, lang, theme),
                _ => {}
            }
        }
    } else {
        charts::cpu(buf, at(main.cpu, area), hist, is(PanelId::Cpu), lang, theme);
        charts::mem(buf, at(main.mem, area), c, hist, is(PanelId::Mem), lang, theme);
        charts::rates(buf, at(main.net, area), Rates::Net, hist, host, is(PanelId::Net), lang, theme);
        charts::rates(buf, at(main.io, area), Rates::Io, hist, false, is(PanelId::Io), lang, theme);
    }
    if let Some((rect, built, title, empty)) = list {
        let st = KvStyle {
            lang,
            theme,
            title: &title,
            empty: &empty,
            filter: &v.filter,
            filtering: v.filtering,
            selected: !v.detail && is(PanelId::Env),
        };
        kvlist::draw(buf, at(rect, area), &built, v.offset(), &st);
    }

    // barra dei tasti nelle ultime 2 righe, sopra a quello che non entra (REQ-119, REQ-224)
    let y = i32::from(area.bottom()) - KEY_ROWS;
    for row in y..y + KEY_ROWS {
        fill_at(buf, i32::from(area.x), row, i32::from(area.width), Style::reset());
    }
    render_keys(current_keys(v), KEY_ROWS, None, lang, theme, area, y, buf);
}
