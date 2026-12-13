//! Disegno su buffer con dimensioni minime: una schermata che ha bisogno di almeno `min_w` x `min_h` celle si
//! disegna su un buffer virtuale di quella dimensione e se ne copia la parte che entra nel terminale. Così
//! nessuna dimensione del terminale, nemmeno 0x0, fa andare in errore il disegno (REQ-13, REQ-47).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

/// Disegna con `draw` su un'area di almeno `min_w` x `min_h` celle e copia in `buf` la parte che entra in `area`.
pub fn draw_min_size(buf: &mut Buffer, area: Rect, min_w: u16, min_h: u16, draw: impl FnOnce(&mut Buffer, Rect)) {
    let virt = Rect::new(0, 0, area.width.max(min_w), area.height.max(min_h));
    let mut tmp = Buffer::empty(virt);
    draw(&mut tmp, virt);
    let visible = area.intersection(buf.area);
    for y in 0..visible.height.min(virt.height) {
        for x in 0..visible.width.min(virt.width) {
            if let (Some(src), Some(dst)) = (tmp.cell((x, y)), buf.cell_mut((visible.x + x, visible.y + y))) {
                *dst = src.clone();
            }
        }
    }
}

/// Scrive `text` da `(x, y)` senza superare la colonna `max_x` (esclusa): i caratteri larghi contano 2 celle e
/// non vengono mai spezzati. Restituisce la colonna dopo l'ultimo carattere scritto.
pub fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, style: Style, max_x: u16) -> u16 {
    let area = buf.area;
    if y < area.y || y >= area.bottom() || x >= max_x {
        return x;
    }
    let limit = max_x.min(area.right());
    if x >= limit {
        return x;
    }
    let (end, _) = buf.set_stringn(x, y, text, usize::from(limit - x), style);
    end
}

/// Come [`put`] ma con coordinate che possono uscire dal buffer (anche negative): quello che non entra si
/// salta. Serve ai disegni che, su un terminale piccolo, cominciano sopra o a sinistra dello schermo (REQ-47).
pub fn put_at(buf: &mut Buffer, x: i32, y: i32, text: &str, style: Style, max_x: i32) -> i32 {
    let area = buf.area;
    if y < i32::from(area.y) || y >= i32::from(area.bottom()) || x >= max_x {
        return x;
    }
    if x >= 0 {
        let max = max_x.clamp(0, i32::from(u16::MAX)) as u16;
        return i32::from(put(buf, x as u16, y as u16, text, style, max));
    }
    // a sinistra dello schermo: si saltano le celle che non si vedono
    let mut cx = x;
    let mut rest = text;
    for (i, ch) in text.char_indices() {
        if cx >= 0 {
            rest = &text[i..];
            break;
        }
        cx += unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) as i32;
        rest = &text[i + ch.len_utf8()..];
    }
    if cx < 0 {
        return cx;
    }
    put_at(buf, cx, y, rest, style, max_x)
}

/// Riempie con spazi nello stile dato `w` celle della riga `y` da `x`, saltando quello che è fuori dal buffer.
pub fn fill_at(buf: &mut Buffer, x: i32, y: i32, w: i32, style: Style) {
    let area = buf.area;
    if y < i32::from(area.y) || y >= i32::from(area.bottom()) {
        return;
    }
    let from = x.max(i32::from(area.x));
    let to = (x + w).min(i32::from(area.right()));
    for cx in from..to {
        if let Some(c) = buf.cell_mut((cx as u16, y as u16)) {
            c.set_symbol(" ").set_style(style);
        }
    }
}

/// Un riquadro con il bordo a linee sottili e il titolo sul bordo in alto (dalla seconda cella); l'interno si
/// svuota. Le parti fuori dal buffer si saltano.
pub fn draw_box(buf: &mut Buffer, rect: (i32, i32, i32, i32), border: Style, title: &str, title_style: Style) {
    let (x, y, w, h) = rect;
    if w < 2 || h < 2 {
        return;
    }
    for j in y + 1..y + h - 1 {
        fill_at(buf, x + 1, j, w - 2, Style::reset());
        put_at(buf, x, j, "│", border, x + 1);
        put_at(buf, x + w - 1, j, "│", border, x + w);
    }
    for i in x + 1..x + w - 1 {
        put_at(buf, i, y, "─", border, i + 1);
        put_at(buf, i, y + h - 1, "─", border, i + 1);
    }
    put_at(buf, x, y, "┌", border, x + 1);
    put_at(buf, x + w - 1, y, "┐", border, x + w);
    put_at(buf, x, y + h - 1, "└", border, x + 1);
    put_at(buf, x + w - 1, y + h - 1, "┘", border, x + w);
    if !title.is_empty() {
        put_at(buf, x + 1, y, title, title_style, x + w - 1);
    }
}

/// Un testo tagliato con `…` perché entri in `room` celle (REQ-219); se entra, o se non c'è posto nemmeno per
/// `…`, resta com'è (lo taglia poi il disegno).
pub fn cut_with_ellipsis(text: &str, room: i32) -> String {
    if room < 1 || cells(text) as i32 <= room {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0i32;
    for ch in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) as i32;
        if used + w > room - 1 {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Larghezza in celle di un testo.
pub fn cells(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Divide un testo in righe larghe al massimo `width` celle, senza spezzare i caratteri (REQ-83 per la regola).
pub fn wrap_cells(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + w > width && !row.is_empty() {
            rows.push(std::mem::take(&mut row));
            used = 0;
        }
        row.push(ch);
        used += w;
    }
    if !row.is_empty() || rows.is_empty() {
        rows.push(row);
    }
    rows
}
