//! I pannelli sotto l'elenco: casella `Filter` (REQ-50), `Sort Field` (REQ-55) e `Columns` (REQ-59).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::state::{FILTER_MAX, Panel};
use crate::app::App;
use crate::config::{ColumnState, SORT_FIELDS};
use crate::i18n::{Lang, Text, tr};
use crate::ui::{cells, draw_box, put_at};

/// Larghezza della casella Filter: 20 caratteri più 4 celle di margine per lato (REQ-50, come nel mockup).
pub const FILTER_BOX_WIDTH: i32 = FILTER_MAX as i32 + 8;

/// Le righe del pannello Columns (REQ-59): la voce, spazi fino alla voce più lunga più 2, poi `[X]` o `[ ]`.
/// Le lunghezze sono quelle del testo tradotto.
pub fn column_items(lang: Lang, columns: &[ColumnState]) -> Vec<String> {
    let labels: Vec<String> = columns.iter().map(|c| tr(lang, c.column.label(), &[])).collect();
    let max = labels.iter().map(|l| cells(l)).max().unwrap_or(0) + 2;
    labels
        .iter()
        .zip(columns)
        .map(|(l, c)| format!("{l}{}{}", " ".repeat(max - cells(l)), if c.visible { "[X]" } else { "[ ]" }))
        .collect()
}

/// Disegna il pannello aperto con il bordo in alto alla riga `y`.
pub fn render(app: &App, panel: &Panel, area: Rect, y: i32, buf: &mut Buffer) {
    let theme = app.theme;
    let border = Style::default().fg(theme.border());
    let title_style = Style::default().fg(theme.title());
    let x = i32::from(area.x);
    match panel {
        Panel::Filter => {
            let title = tr(app.lang, Text::PanelFilter, &[]);
            draw_box(buf, (x, y, FILTER_BOX_WIDTH, 3), border, &title, title_style);
            put_at(buf, x + 4, y + 1, &app.settings.filter, theme.text_style(), x + FILTER_BOX_WIDTH - 1);
        }
        Panel::Sort { cur, .. } => {
            let items: Vec<String> = SORT_FIELDS.iter().map(|s| s.to_string()).collect();
            render_list(app, &items, *cur, Text::PanelSortField, area, y, buf);
        }
        Panel::Columns { cur } => {
            let items = column_items(app.lang, &app.settings.columns);
            render_list(app, &items, *cur, Text::PanelColumns, area, y, buf);
        }
    }
}

/// Un pannello largo quanto il terminale con una voce per riga dalla colonna 2 e il cursore nero su bianco.
fn render_list(app: &App, items: &[String], cur: usize, title: Text, area: Rect, y: i32, buf: &mut Buffer) {
    let theme = app.theme;
    let (x, w) = (i32::from(area.x), i32::from(area.width));
    let title = tr(app.lang, title, &[]);
    let border = Style::default().fg(theme.border());
    draw_box(buf, (x, y, w, items.len() as i32 + 2), border, &title, Style::default().fg(theme.title()));
    for (i, item) in items.iter().enumerate() {
        let style = if i == cur { theme.cursor_style() } else { theme.text_style() };
        put_at(buf, x + 2, y + 1 + i as i32, item, style, x + w - 1);
    }
}
