//! Aiuti comuni ai test della vista singola (capitolo 6): apertura su un container con storia e dettagli,
//! lettura di righe e colori.

#![allow(dead_code)]

use ctop_core::app::Key;
use ctop_core::i18n::Lang;
use ctop_core::model::Container;
use ctop_core::screens::single::SingleView;
use ctop_core::testkit::{
    GIB, Harness, MIB, find_text, nextcloud, nextcloud_details, row_text, sample_containers, screen_text,
};
use ratatui::buffer::Buffer;

/// Terminale largo dei test (CPU|MEM affiancati).
pub const W: u16 = 120;
pub const H: u16 = 40;

/// I container dei test: nextcloud-app più i dodici dell'elenco del mockup.
pub fn containers() -> Vec<Container> {
    let mut list = sample_containers();
    list.insert(0, nextcloud());
    list
}

/// L'ID del container con questo nome.
pub fn id_of(h: &Harness, name: &str) -> String {
    h.app.containers.iter().find(|c| c.name == name).map(|c| c.id.clone()).expect("container")
}

/// Metriche che cambiano a ogni lettura: CPU 0-12% sull'host, memoria che sale, rete e disco che crescono.
pub fn step(i: u64, c: &mut Container) {
    let m = &mut c.metrics;
    m.cpu_host_pct = (i % 7) as f64 * 2.0;
    m.mem_used = 600 * MIB + i * MIB;
    m.mem_limit = 2 * GIB;
    m.net_rx += 1000 * (i % 5 + 1);
    m.net_tx += 500;
    m.io_read += 2048;
    m.io_write += 1024;
}

/// L'elenco con il cursore su `name`.
pub fn on_list(lang: Lang, name: &str) -> Harness {
    let mut h = Harness::connected(lang, containers());
    h.app.list.selected = Some(id_of(&h, name));
    h
}

/// La vista singola di `name` aperta con `o`, con `readings` letture e, se dati, i dettagli del motore; un
/// disegno a `W` x `H` (come fa il programma prima dei tasti).
pub fn open_on(lang: Lang, name: &str, readings: u64, details: bool) -> Harness {
    let mut h = on_list(lang, name);
    h.key(Key::Char('o'));
    if details && name == "nextcloud-app" {
        h.answer_inspect(Some(nextcloud_details()));
    }
    h.readings(readings, step);
    let _ = h.render(W, H);
    h
}

/// La vista di nextcloud-app con 90 letture e i dettagli.
pub fn open(lang: Lang) -> Harness {
    open_on(lang, "nextcloud-app", 90, true)
}

/// La vista aperta.
pub fn view(h: &Harness) -> &SingleView {
    h.app.single.as_ref().expect("vista singola aperta")
}

/// Il testo inglese o italiano secondo la lingua.
pub fn it_en(lang: Lang, en: &'static str, it: &'static str) -> &'static str {
    if lang == Lang::It { it } else { en }
}

/// La riga di schermo che contiene `needle`, senza spazi in fondo.
pub fn line_with(buf: &Buffer, needle: &str) -> String {
    match find_text(buf, needle) {
        Some((_, y)) => row_text(buf, y).trim_end().to_string(),
        None => panic!("manca {needle:?}:\n{}", screen_text(buf)),
    }
}

/// Le righe interne dell'elenco (Env o dettaglio) dal riquadro con il titolo che comincia con `title`.
pub fn list_rows(buf: &Buffer, title: &str) -> Vec<String> {
    let (_, y) = find_text(buf, &format!("┌{title}")).unwrap_or_else(|| panic!("manca {title}:\n{}", screen_text(buf)));
    let mut out = Vec::new();
    for row in y + 1..buf.area.height {
        let t = row_text(buf, row);
        if t.starts_with('└') {
            break;
        }
        out.push(t.trim_start_matches('│').trim_end().trim_end_matches(['│', '▲', '▼']).trim().to_string());
    }
    out
}
