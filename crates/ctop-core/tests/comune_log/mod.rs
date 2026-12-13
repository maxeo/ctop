//! Aiuti comuni ai test della vista log (capitolo 5): apertura su un log in memoria e lettura dello schermo.

#![allow(dead_code)]

use ctop_core::app::Key;
use ctop_core::i18n::Lang;
use ctop_core::screens::log::LogView;
use ctop_core::testkit::{Harness, MemLog, numbered_lines, row_text, sample_containers};

/// Terminale largo dei test: barra dei tasti su 2 righe, 26 righe di testo.
pub const W: u16 = 120;
pub const H: u16 = 30;

/// Un log di `n` righe `line <i>`.
pub fn log_of(n: usize) -> MemLog {
    MemLog::new(numbered_lines(n, |i| format!("line {i}")))
}

/// La vista log di grafana aperta con `l` sull'elenco, con le prime righe già arrivate dal flusso.
pub fn open(lang: Lang, log: &mut MemLog) -> Harness {
    let mut h = Harness::connected(lang, sample_containers());
    let id = h.app.containers.iter().find(|c| c.name == "grafana").map(|c| c.id.clone()).unwrap();
    h.app.list.selected = Some(id);
    h.key(Key::Char('l'));
    let _ = h.render(W, H);
    h.serve_logs(log);
    h
}

/// Un tasto, poi le risposte del log e un disegno (come fa il programma).
pub fn press(h: &mut Harness, log: &mut MemLog, key: Key) {
    h.key(key);
    h.serve_logs(log);
    let _ = h.render(W, H);
    h.serve_logs(log);
}

/// Più tasti con [`press`].
pub fn press_all(h: &mut Harness, log: &mut MemLog, keys: &[Key]) {
    for k in keys {
        press(h, log, *k);
    }
}

/// Scrive del testo con [`press`].
pub fn type_in(h: &mut Harness, log: &mut MemLog, text: &str) {
    for c in text.chars() {
        press(h, log, Key::Char(c));
    }
}

pub fn view(h: &Harness) -> &LogView {
    h.app.log.as_ref().expect("vista log aperta")
}

/// Le righe di testo a schermo, senza gli spazi in fondo.
pub fn text_rows(h: &Harness) -> Vec<String> {
    h.log_rows(W, H)
}

/// Le righe di log non vuote a schermo.
pub fn shown(h: &Harness) -> Vec<String> {
    text_rows(h).into_iter().filter(|r| !r.is_empty()).collect()
}

/// Il testo della riga di stato della vista (penultima riga sopra la barra dei tasti), senza lo spazio iniziale.
pub fn status(h: &Harness) -> String {
    let buf = h.render(W, H);
    let kr = if view(h).text_rows() == i64::from(H) - 4 { 2 } else { 3 };
    row_text(&buf, H - 1 - kr).trim().to_string()
}

/// Il titolo della vista.
pub fn title(h: &Harness) -> String {
    row_text(&h.render(W, H), 0).trim_end().to_string()
}

pub fn it_en(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    if lang == Lang::En { en } else { it }
}
