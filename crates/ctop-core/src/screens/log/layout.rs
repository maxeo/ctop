//! Le righe di schermo della vista log, come in ctop: lo scorrimento conta le righe di schermo sotto il bordo in
//! basso; le righe lunghe vanno a capo per celle (REQ-83) e di nuovo a ogni cambio di larghezza (REQ-116).

use std::borrow::Cow;

use unicode_width::UnicodeWidthChar;

use super::keybar;
use super::state::{FIRST_LINES, LogView};

/// Una riga di schermo: la riga di log `src` e il pezzo `part` del suo a capo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub src: i64,
    pub part: usize,
}

/// Il risultato della disposizione: le righe a schermo dall'alto, lo scorrimento corretto e se si è arrivati
/// sopra la riga più vecchia caricata.
#[derive(Debug, Default)]
pub struct Placed {
    pub rows: Vec<Row>,
    pub scroll: i64,
    pub at_top: bool,
}

/// Le parti di un testo largo al massimo `width` celle, come intervalli di caratteri: i caratteri larghi contano
/// 2 celle, un carattere non si spezza e uno che non entra passa alla riga sotto (REQ-83). Un testo vuoto non
/// occupa righe (domanda D11, come ctop).
pub fn wrap_ranges(text: &str, width: usize) -> Vec<(usize, usize)> {
    if text.is_empty() {
        return Vec::new();
    }
    let width = width.max(1);
    let mut out = Vec::new();
    let (mut start, mut used) = (0usize, 0usize);
    for (i, ch) in text.chars().enumerate() {
        let w = ch.width().unwrap_or(0);
        if used + w > width && i > start {
            out.push((start, i));
            start = i;
            used = 0;
        }
        used += w;
    }
    out.push((start, text.chars().count()));
    out
}

impl LogView {
    /// Il testo della riga come si vede, con l'orario davanti se `t` è attivo (REQ-85).
    pub fn line_text(&self, seq: i64) -> Cow<'_, str> {
        match self.line(seq) {
            None => Cow::Borrowed(""),
            Some(l) if self.stamps => Cow::Owned(format!("{} {}", l.stamp, l.text)),
            Some(l) => Cow::Borrowed(&l.text),
        }
    }

    /// Larghezza del testo: quella del terminale (almeno 1).
    pub fn width(&self) -> u16 {
        self.size.get().0.max(1)
    }

    /// Righe di testo a schermo: tutte tranne titolo, riga di stato e barra dei tasti (REQ-80, REQ-86).
    pub fn text_rows(&self) -> i64 {
        let (w, h) = self.size.get();
        (i64::from(h) - 2 - keybar::rows(self, w)).max(1)
    }

    /// Righe di schermo della riga `seq`.
    pub fn rows_of(&self, seq: i64) -> usize {
        let width = self.width();
        let mut cache = self.wraps.borrow_mut();
        if cache.width != width || cache.stamps != self.stamps {
            cache.rows.clear();
            cache.width = width;
            cache.stamps = self.stamps;
        }
        if let Some(n) = cache.rows.get(&seq) {
            return *n;
        }
        let n = wrap_ranges(&self.line_text(seq), usize::from(width)).len();
        cache.rows.insert(seq, n);
        n
    }

    /// Righe di schermo delle righe da `a` a `b` escluso.
    pub fn rows_between(&self, a: i64, b: i64) -> i64 {
        (a.max(self.lo)..b.min(self.hi())).map(|s| self.rows_of(s) as i64).sum()
    }

    /// Le righe a schermo con lo scorrimento `scroll` (il calcolo di ctop): con lo scorrimento negativo restano
    /// almeno 20 righe di log, o tutte se sono meno o se lo schermo è più basso (REQ-88).
    pub fn place(&self, scroll: i64) -> Placed {
        let h = self.text_rows();
        let mut scroll = scroll;
        if self.detached && scroll < 0 {
            scroll = 0;
        }
        let need = (h + scroll).max(h);
        let mut rows: Vec<Row> = Vec::new();
        let mut i = self.hi() - 1;
        while i >= self.lo && (rows.len() as i64) < need {
            for part in (0..self.rows_of(i)).rev() {
                rows.push(Row { src: i, part });
            }
            i -= 1;
        }
        rows.reverse();
        let total = rows.len() as i64;
        let mut at_top = false;
        let max = total - h;
        if scroll > 0 && scroll >= max && i < self.lo {
            at_top = true;
            scroll = max.max(0);
        }
        if scroll < 0 {
            let keep = (FIRST_LINES as i64).min(total).min(h);
            let mut vis = h + scroll;
            if vis < keep {
                vis = keep;
                scroll = vis - h;
            }
            let from = (total - vis).max(0) as usize;
            return Placed { rows: rows[from..].to_vec(), scroll, at_top: false };
        }
        let end = (total - scroll).max(0);
        let from = (end - h).max(0) as usize;
        Placed { rows: rows[from..end as usize].to_vec(), scroll, at_top }
    }

    /// Porta la riga `seq` al centro dello schermo (REQ-100).
    pub fn scroll_to_line(&mut self, seq: i64) {
        self.scroll = (self.rows_between(seq + 1, self.hi()) - self.text_rows() / 2).max(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_83_wide_characters_wrap_whole() {
        // 5 celle: "ab" + "日" (2) = 4, il secondo "日" non entra e passa sotto
        assert_eq!(wrap_ranges("ab日日c", 5), vec![(0, 3), (3, 5)]);
        assert_eq!(wrap_ranges("è".repeat(3).as_str(), 2), vec![(0, 2), (2, 3)]);
        assert_eq!(wrap_ranges("", 10), Vec::<(usize, usize)>::new());
        assert_eq!(wrap_ranges("日", 1), vec![(0, 1)]);
    }
}
