//! Capitolo 5, vista log: apertura, disegno, scorrimento, caricamenti, memoria, chiusura (REQ-80 - REQ-98,
//! REQ-115, REQ-116), nelle due lingue (REQ-224) e alle dimensioni di REQ-207. Il log è in memoria
//! (`testkit::MemLog`) e risponde subito alle richieste della vista.

mod comune_log;

use comune_log::*;
use ctop_core::app::{Effect, Key};
use ctop_core::engine::{LogRequest, clean_log_text};
use ctop_core::i18n::Lang;
use ctop_core::model::LogLine;
use ctop_core::screens::Screen;
use ctop_core::screens::log::{KEYS_NORMAL, MAX_LINES, MAX_PENDING, SLACK_LINES};
use ctop_core::testkit::{
    Harness, MemLog, OVERLAP_SIZES, SCREEN_SIZES, assert_shows, bg_at, cells_text, fg_at, for_each_lang, log_epoch,
    numbered_lines, reversed_at, row_text, sample_containers,
};
use ratatui::style::Color;

fn lines(from: usize, to: usize) -> Vec<String> {
    (from..to).map(|i| format!("line {i}")).collect()
}

#[test]
fn req_80_full_screen_title_text_status_and_keys() {
    for_each_lang(|lang| {
        let mut log = log_of(300);
        let h = open(lang, &mut log);
        let buf = h.render(W, H);
        let t = it_en(lang, " Logs [grafana]", " Log [grafana]");
        assert_eq!(row_text(&buf, 0).trim_end(), t);
        assert!(reversed_at(&buf, 0, 0) && reversed_at(&buf, W - 1, 0), "barra del titolo in video inverso");
        assert_eq!(cells_text(&buf, 0, 1, 8), "line 280", "righe a tutta larghezza, senza bordo");
        assert!(!reversed_at(&buf, 0, H - 3), "riga di stato vuota: niente video inverso");
        assert_eq!(cells_text(&buf, 0, H - 2, 2), "^F", "barra dei tasti su 2 righe");
        assert_eq!(cells_text(&buf, 0, H - 1, 1), "t");
        // a 80 colonne i tasti non entrano in 2 righe: 3
        let buf = h.render(80, 24);
        assert_eq!(cells_text(&buf, 0, 21, 2), "^F");
        assert_eq!(cells_text(&buf, 0, 23, 4), "Home");
    });
    // si apre anche con ← sull'elenco
    let mut h = Harness::connected(Lang::En, sample_containers());
    h.key(Key::Left);
    assert!(matches!(h.app.screen, Screen::Log { .. }));
}

#[test]
fn req_81_opens_on_the_last_20_lines_and_follows() {
    for_each_lang(|lang| {
        let mut log = log_of(300);
        let mut h = open(lang, &mut log);
        assert!(h.effects.iter().any(|e| matches!(e, Effect::LogOpen { tail: 20, .. })));
        assert_eq!(shown(&h), lines(280, 300));
        h.log_arrive(numbered_lines(306, |i| format!("line {i}"))[300..].to_vec());
        assert_eq!(shown(&h), lines(280, 306), "le righe nuove si aggiungono sotto");
        let many: Vec<LogLine> = numbered_lines(330, |i| format!("line {i}"))[306..].to_vec();
        h.log_arrive(many);
        assert_eq!(shown(&h), lines(304, 330), "piena: segue le ultime (26 righe di testo)");
    });
}

#[test]
fn req_82_binary_headers_and_ansi_sequences_never_shown() {
    for_each_lang(|lang| {
        let raw = "\u{1b}[32m2026-12-12 21:14:05 INFO\u{1b}[0m ok";
        let mut log = MemLog::new(vec![LogLine::utc(log_epoch(), &clean_log_text(raw))]);
        let h = open(lang, &mut log);
        assert_eq!(shown(&h), vec!["2026-12-12 21:14:05 INFO ok".to_string()]);
    });
}

#[test]
fn req_83_wrap_by_cells_without_splitting_characters() {
    for_each_lang(|lang| {
        let text = format!("{}日本語 città", "x".repeat(118));
        let mut log = MemLog::new(vec![LogLine::utc(log_epoch(), &text)]);
        let h = open(lang, &mut log);
        let rows = shown(&h);
        assert_eq!(rows[0], format!("{}日", "x".repeat(118)), "120 celle: il secondo carattere largo va sotto");
        assert!(rows[1].starts_with('本') && rows[1].ends_with(" città"), "{}", rows[1]);
    });
}

#[test]
fn req_84_timestamps_at_the_start_in_cyan() {
    for_each_lang(|lang| {
        let mut log = MemLog::new(vec![
            LogLine::utc(log_epoch(), "[2026-12-12 21:14:05,123] INFO x"),
            LogLine::utc(log_epoch() + 1, "INFO 2026-12-12 21:14:05 no"),
        ]);
        let mut h = open(lang, &mut log);
        let buf = h.render(W, H);
        assert_eq!(fg_at(&buf, 0, 1), Color::Cyan);
        assert_eq!(fg_at(&buf, 24, 1), Color::Cyan, "fino a ]");
        assert_eq!(fg_at(&buf, 26, 1), Color::Reset);
        assert_eq!(fg_at(&buf, 5, 2), Color::Reset, "orario non all'inizio");
        press(&mut h, &mut log, Key::Char('t'));
        let buf = h.render(W, H);
        assert_eq!(fg_at(&buf, 30, 1), Color::Cyan, "due orari consecutivi");
    });
}

#[test]
fn req_85_t_toggles_the_engine_timestamp() {
    for_each_lang(|lang| {
        let mut log = log_of(3);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Char('t'));
        assert_eq!(shown(&h)[0], "2026-12-12 20:00:00.000 line 0");
        let buf = h.render(W, H);
        assert_eq!(fg_at(&buf, 0, 1), Color::Cyan);
        press(&mut h, &mut log, Key::Char('t'));
        assert_eq!(shown(&h)[0], "line 0");
    });
}

#[test]
fn req_86_scroll_by_line_wheel_and_page() {
    for_each_lang(|lang| {
        let mut log = log_of(1000);
        let mut h = open(lang, &mut log);
        // 20 righe caricate, 26 a schermo: si sale e si carica la pagina prima (REQ-87)
        press(&mut h, &mut log, Key::Up);
        let first = shown(&h)[0].clone();
        press(&mut h, &mut log, Key::Char('k'));
        assert_ne!(shown(&h)[0], first, "k sale di una riga");
        let top = shown(&h)[0].clone();
        press(&mut h, &mut log, Key::Char('j'));
        press(&mut h, &mut log, Key::Down);
        press(&mut h, &mut log, Key::WheelUp);
        let n = |s: &str| s.trim_start_matches("line ").parse::<i64>().unwrap();
        assert_eq!(n(&shown(&h)[0]), n(&top) - 1, "giù di 2 e rotella su di 3");
        let before = n(&shown(&h)[0]);
        press(&mut h, &mut log, Key::PageUp);
        assert_eq!(n(&shown(&h)[0]), before - 26, "PgUp di una schermata");
        press(&mut h, &mut log, Key::CtrlDown);
        assert_eq!(n(&shown(&h)[0]), before);
        press(&mut h, &mut log, Key::CtrlUp);
        press(&mut h, &mut log, Key::PageDown);
        press(&mut h, &mut log, Key::WheelDown);
        assert_eq!(n(&shown(&h)[0]), before + 3);
    });
}

#[test]
fn req_87_scrolling_above_the_top_loads_200_older_lines() {
    for_each_lang(|lang| {
        let mut log = log_of(1000);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Up);
        assert_eq!(view(&h).lines.len(), 220, "le 200 righe precedenti");
        let first = numbered_lines(1000, |i| format!("line {i}"))[980].nanos;
        assert_eq!(
            log.requests[0],
            LogRequest::Older { before: Some(ctop_core::engine::LogCursor { nanos: first, same: 1 }), skip: Some(20) }
        );
        while view(&h).lines.len() == 220 {
            press(&mut h, &mut log, Key::Up);
        }
        assert_eq!(shown(&h)[0], "line 780", "arrivata la pagina, lo schermo resta fermo");
        press(&mut h, &mut log, Key::Up);
        assert_eq!(shown(&h)[0], "line 779", "si sale per vedere le nuove");
        for _ in 0..1000 {
            press(&mut h, &mut log, Key::PageUp);
        }
        assert_eq!(shown(&h)[0], "line 0");
        assert!(view(&h).start_loaded);
        let asked = log.requests.len();
        press(&mut h, &mut log, Key::Up);
        assert_eq!(log.requests.len(), asked, "in cima al log non si carica più nulla");
    });
}

#[test]
fn req_88_empty_rows_below_the_last_line_keep_at_least_20() {
    for_each_lang(|lang| {
        let mut log = log_of(100);
        let mut h = open(lang, &mut log);
        for _ in 0..10 {
            press(&mut h, &mut log, Key::Down);
        }
        let rows = text_rows(&h);
        assert_eq!(rows[..20].to_vec(), lines(80, 100), "restano 20 righe di log");
        assert!(rows[20..].iter().all(String::is_empty), "righe vuote sotto");
        h.log_arrive(numbered_lines(103, |i| format!("line {i}"))[100..].to_vec());
        assert_eq!(text_rows(&h)[..23].to_vec(), lines(80, 103), "le nuove riempiono lo spazio");
        h.log_arrive(numbered_lines(120, |i| format!("line {i}"))[103..].to_vec());
        assert_eq!(shown(&h), lines(94, 120), "poi la vista le segue");
    });
}

#[test]
fn req_89_new_lines_do_not_move_a_view_that_is_not_at_the_bottom() {
    for_each_lang(|lang| {
        let mut log = log_of(1000);
        let mut h = open(lang, &mut log);
        press_all(&mut h, &mut log, &[Key::Up, Key::Up, Key::Up]);
        let before = shown(&h);
        h.log_arrive(numbered_lines(1010, |i| format!("line {i}"))[1000..].to_vec());
        assert_eq!(shown(&h), before);
        press_all(&mut h, &mut log, &[Key::PageDown, Key::PageDown]);
        assert_eq!(shown(&h).last().map(String::as_str), Some("line 1009"), "in fondo segue di nuovo");
        h.log_arrive(numbered_lines(1011, |i| format!("line {i}"))[1010..].to_vec());
        assert_eq!(shown(&h).last().map(String::as_str), Some("line 1010"));
    });
}

#[test]
fn req_90_home_shows_the_start_and_scrolling_down_loads_the_next_pages() {
    for_each_lang(|lang| {
        let mut log = log_of(500);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Home);
        assert_eq!(shown(&h)[0], "line 0");
        assert_eq!(view(&h).lines.len(), 200, "le prime 200 righe");
        assert!(view(&h).detached);
        h.log_arrive(numbered_lines(505, |i| format!("line {i}"))[500..].to_vec());
        assert_eq!(view(&h).pending.len(), 5, "le righe nuove restano da parte");
        for _ in 0..40 {
            press(&mut h, &mut log, Key::PageDown);
        }
        assert!(!view(&h).detached, "raggiunte le righe più recenti torna a seguire");
        assert_eq!(view(&h).lines.len(), 505, "nessuna riga saltata o ripetuta");
        h.log_arrive(numbered_lines(506, |i| format!("line {i}"))[505..].to_vec());
        assert_eq!(view(&h).lines.back().map(|l| l.text.as_str()), Some("line 505"));
        // log che sta in 200 righe: tutto, e si seguono le nuove
        let mut log = log_of(120);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Home);
        assert_eq!(view(&h).lines.len(), 120);
        assert!(!view(&h).detached);
        assert_eq!(shown(&h)[0], "line 0");
        // inizio già caricato: porta solo in cima
        let asked = log.requests.len();
        press_all(&mut h, &mut log, &[Key::End, Key::Home]);
        assert_eq!(log.requests.len(), asked);
        assert_eq!(shown(&h)[0], "line 0");
    });
}

#[test]
fn req_91_end_reloads_the_newest_lines_and_follows() {
    for_each_lang(|lang| {
        let mut log = log_of(1000);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Home);
        let more = numbered_lines(1003, |i| format!("line {i}"))[1000..].to_vec();
        log.lines.extend(more.clone());
        h.log_arrive(more);
        press(&mut h, &mut log, Key::End);
        assert!(!view(&h).detached);
        assert_eq!(view(&h).lines.len(), 200, "le ultime 200 righe");
        let rows = text_rows(&h);
        assert_eq!(rows[..20].to_vec(), lines(983, 1003), "le ultime 20 in alto");
        assert!(rows[20..].iter().all(String::is_empty), "spazio per le nuove");
        // senza vista staccata End porta solo in fondo
        let asked = log.requests.len();
        press_all(&mut h, &mut log, &[Key::Up, Key::End]);
        assert_eq!(log.requests.len(), asked);
    });
}

#[test]
fn req_92_loading_in_the_title() {
    for_each_lang(|lang| {
        let mut log = log_of(500);
        let mut h = open(lang, &mut log);
        h.key(Key::Home);
        let t = it_en(lang, " Logs [grafana] (loading...)", " Log [grafana] (caricamento...)");
        assert_eq!(title(&h), t);
        h.serve_logs(&mut log);
        assert_eq!(title(&h), it_en(lang, " Logs [grafana]", " Log [grafana]"));
    });
}

#[test]
fn req_93_pages_never_skip_or_repeat_lines_with_the_same_time() {
    // gruppi di 7 righe con lo stesso orario: i confini delle pagine cadono dentro i gruppi
    let all: Vec<LogLine> =
        (0..1000).map(|i| LogLine::utc(log_epoch() + (i / 7) as i64 * 1_000_000, &format!("line {i}"))).collect();
    let mut log = MemLog::new(all);
    let mut h = open(Lang::En, &mut log);
    for _ in 0..200 {
        press(&mut h, &mut log, Key::PageUp);
    }
    let got: Vec<String> = view(&h).lines.iter().map(|l| l.text.clone()).collect();
    assert_eq!(got, lines(0, 1000));
    press(&mut h, &mut log, Key::Home);
    for _ in 0..200 {
        press(&mut h, &mut log, Key::PageDown);
    }
    let got: Vec<String> = view(&h).lines.iter().map(|l| l.text.clone()).collect();
    assert_eq!(got, lines(0, 1000), "scendendo dall'inizio");
}

#[test]
fn req_94_memory_limits() {
    use ctop_core::engine::LogSource;
    use ctop_core::screens::log::{LogView, Matcher, SearchMode};
    assert_eq!((MAX_LINES, SLACK_LINES, MAX_PENDING), (50_000, 5_000, 10_000));
    let all = numbered_lines(70_000, |i| format!("line {i}"));
    // salendo oltre il limite più il 10% si scartano le righe più nuove e la vista si stacca
    let mut v = LogView::new(1, "id", "grafana", Lang::En);
    v.size.set((W, H));
    v.append(all[16_000..70_000].to_vec());
    assert_eq!(v.lines.len(), 54_000, "entro il margine non si scarta nulla");
    v.prepend(all[14_000..16_000].to_vec());
    assert_eq!(v.lines.len(), MAX_LINES);
    assert!(v.detached, "le righe più nuove scartate: vista staccata");
    assert_eq!(v.lines.front().map(|l| l.text.as_str()), Some("line 14000"));
    // seguendo la coda si scartano le più vecchie
    let mut v = LogView::new(2, "id", "grafana", Lang::En);
    v.size.set((W, H));
    v.append(all[..54_000].to_vec());
    v.append(all[54_000..56_000].to_vec());
    assert_eq!(v.lines.len(), MAX_LINES);
    assert_eq!(v.lines.front().map(|l| l.text.as_str()), Some("line 6000"));
    assert!(!v.detached);
    // righe nuove tenute da parte: al massimo 10.000, scartate le più vecchie
    v.detached = true;
    v.arrive(numbered_lines(MAX_PENDING + 50, |i| format!("new {i}")));
    assert_eq!(v.pending.len(), MAX_PENDING);
    assert_eq!(v.pending.front().map(|l| l.text.as_str()), Some("new 50"));
    // la ricerca nell'intero log tiene solo le righe intorno alla corrispondenza
    let mut log = MemLog::new(all.clone());
    let m = Matcher::new(SearchMode::Base, "line 30000").unwrap().unwrap();
    let cur = ctop_core::engine::LogCursor { nanos: all[69_999].nanos, same: 1 };
    let found = log.find_older(cur, &m).unwrap().unwrap();
    assert_eq!(found.len(), 201, "100 prima, la corrispondenza e 100 dopo");
    assert_eq!(found[100].text, "line 30000");
}

#[test]
fn req_95_home_end_work_and_unknown_sequences_do_not_close() {
    for_each_lang(|lang| {
        let mut log = log_of(500);
        let mut h = open(lang, &mut log);
        press(&mut h, &mut log, Key::Unknown);
        assert!(matches!(h.app.screen, Screen::Log { .. }), "una sequenza sconosciuta non chiude la vista");
        press(&mut h, &mut log, Key::Home);
        assert_eq!(shown(&h)[0], "line 0");
        press(&mut h, &mut log, Key::End);
        assert_eq!(text_rows(&h)[19], "line 499");
    });
}

#[test]
fn req_96_normal_mode_keys_and_bar() {
    for_each_lang(|lang| {
        let mut log = log_of(50);
        let h = open(lang, &mut log);
        let buf = h.render(W, H);
        let labels: Vec<&str> = if lang == Lang::En {
            vec![
                "Search",
                "Timestamps",
                "Start of log",
                "Newest lines",
                "Page up",
                "Page down",
                "Select text",
                "Select text",
                "Close",
                "Close",
            ]
        } else {
            vec![
                "Cerca",
                "Orari",
                "Inizio del log",
                "Righe recenti",
                "Pagina su",
                "Pagina giù",
                "Seleziona testo",
                "Seleziona testo",
                "Chiudi",
                "Chiudi",
            ]
        };
        for (i, ((key, _), label)) in KEYS_NORMAL.iter().zip(labels).enumerate() {
            let (x, y) = ((i / 2) as u16 * 24, H - 2 + (i % 2) as u16);
            let cell = cells_text(&buf, x, y, 23);
            assert_eq!(cell.trim_end(), format!("{key} {label}"));
            assert!(reversed_at(&buf, x, y), "il tasto in video inverso");
        }
    });
    for key in [Key::Char('q'), Key::Left, Key::Right, Key::Enter, Key::Tab, Key::Char('x'), Key::F(1)] {
        let mut log = log_of(50);
        let mut h = open(Lang::En, &mut log);
        let out = h.key(key);
        assert_eq!(h.app.screen, Screen::List, "{key:?} chiude la vista");
        assert!(matches!(out[..], [Effect::LogClose { .. }]));
    }
    let mut log = log_of(50);
    let mut h = open(Lang::En, &mut log);
    press(&mut h, &mut log, Key::Ctrl('f'));
    assert!(view(&h).prompt.is_some());
    let mut h = open(Lang::En, &mut log);
    press(&mut h, &mut log, Key::Char('/'));
    assert!(view(&h).prompt.is_some());
    for k in [Key::Char('s'), Key::Ctrl('s'), Key::Click] {
        let mut h = open(Lang::En, &mut log);
        press(&mut h, &mut log, k);
        assert!(view(&h).selecting, "{k:?} passa alla selezione");
    }
}

#[test]
fn req_97_closing_always_returns_to_the_list() {
    let mut log = log_of(50);
    let mut h = open(Lang::En, &mut log);
    let view_id = view(&h).view;
    assert_eq!(h.key(Key::Char('q')), vec![Effect::LogClose { view: view_id }]);
    assert_eq!(h.app.screen, Screen::List);
    assert!(h.app.log.is_none());
    // aperta dal menu: chiusa torna all'elenco, non al menu
    h.keys(&[Key::Enter, Key::Char('l')]);
    h.serve_logs(&mut log);
    h.key(Key::Esc);
    assert_eq!(h.app.screen, Screen::List);
}

#[test]
fn req_98_mouse_captured_in_normal_mode_on_every_system() {
    let mut log = log_of(50);
    let mut h = open(Lang::En, &mut log);
    assert!(h.app.wants_mouse(false), "anche su Linux e macOS");
    assert!(h.app.wants_mouse(true));
    press(&mut h, &mut log, Key::Char('s'));
    assert!(!h.app.wants_mouse(true), "nella selezione il mouse è del terminale, anche su Windows");
    press(&mut h, &mut log, Key::Char('q'));
    assert!(!h.app.wants_mouse(false), "sull'elenco su Linux no (REQ-48)");
    assert!(h.app.wants_mouse(true), "sull'elenco su Windows sì (REQ-48)");
}

#[test]
fn req_115_quick_keys_close_at_most_the_log_view() {
    let mut log = log_of(50);
    let mut h = open(Lang::En, &mut log);
    let out = h.key(Key::Char('q'));
    assert!(!out.contains(&Effect::Quit), "q chiude solo la vista");
    // i tasti arrivati in fretta dopo la chiusura li scarta l'eseguibile (runtime/mod.rs, test req_115_*)
}

#[test]
fn req_116_lines_wrap_again_on_resize() {
    for_each_lang(|lang| {
        let mut log = MemLog::new(vec![LogLine::utc(log_epoch(), &"abcdefghij".repeat(10))]);
        let h = open(lang, &mut log);
        let buf = h.render(40, 16);
        assert_eq!(cells_text(&buf, 0, 3, 20), "abcdefghijabcdefghij", "3 righe a 40 colonne");
        assert!(row_text(&buf, 4).trim().is_empty());
        let buf = h.render(W, H);
        assert_eq!(row_text(&buf, 1).trim_end(), "abcdefghij".repeat(10), "una riga a 120 colonne");
    });
}

#[test]
fn req_207_req_224_log_view_at_every_size_and_language() {
    for_each_lang(|lang| {
        let mut log = MemLog::new(numbered_lines(300, |i| format!("riga {i} città 日本語 {}", "x".repeat(i % 90))));
        let modes: Vec<Vec<Key>> = vec![
            vec![],
            vec![Key::Ctrl('f'), Key::Char('r')],
            vec![Key::Ctrl('f'), Key::Char('2'), Key::Enter],
            vec![Key::Char('s')],
            vec![Key::Ctrl('f'), Key::Char('2'), Key::Enter, Key::Char('s')],
        ];
        for keys in modes {
            let mut h = open(lang, &mut log);
            press_all(&mut h, &mut log, &keys);
            for (w, hh) in SCREEN_SIZES {
                let _ = h.render(w, hh);
            }
            for (w, hh) in OVERLAP_SIZES {
                let buf = h.render(w, hh);
                assert_shows(&buf, "PgUp");
                assert_shows(&buf, "PgDn");
                assert!(reversed_at(&buf, 0, 0), "titolo");
                let _ = bg_at(&buf, 0, 1);
            }
        }
    });
}
