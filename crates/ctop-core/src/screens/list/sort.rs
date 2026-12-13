//! Quali container si vedono e in che ordine: filtro (REQ-53), solo in esecuzione con `a` (REQ-41),
//! ordinamento (REQ-57, REQ-58).

use std::cmp::Ordering;

use regex::Regex;

use super::cells::shown_uptime;
use crate::config::Settings;
use crate::model::{Container, State};

/// I container da mostrare, filtrati e ordinati secondo le impostazioni.
pub fn visible<'a>(containers: &'a [Container], settings: &Settings) -> Vec<&'a Container> {
    let filter = compile_filter(&settings.filter);
    let mut list: Vec<&Container> = containers
        .iter()
        .filter(|c| settings.all_containers || c.state.is_running())
        .filter(|c| filter.as_ref().is_none_or(|re| re.is_match(&c.name)))
        .collect();
    let field = settings.sort_field.as_str();
    if settings.sort_reversed {
        list.sort_by(|a, b| compare(field, b, a));
    } else {
        list.sort_by(|a, b| compare(field, a, b));
    }
    list
}

/// Il filtro come espressione regolare, con distinzione tra maiuscole e minuscole (REQ-53). Un filtro vuoto
/// non filtra; uno che non è un'espressione valida (possibile solo da `-f` o dal file, domanda D3) non filtra
/// nemmeno, come nel mockup.
pub fn compile_filter(filter: &str) -> Option<Regex> {
    if filter.is_empty() { None } else { Regex::new(filter).ok() }
}

/// Posizione di uno stato nell'ordinamento `state`: running, paused, exited, poi created e gli altri (REQ-57).
fn state_rank(state: &State) -> u8 {
    match state {
        State::Running => 3,
        State::Paused => 2,
        State::Exited => 1,
        _ => 0,
    }
}

/// Il valore di una metrica per l'ordinamento; un container non in esecuzione vale 0 (mostra `-`, REQ-37).
fn metric(field: &str, c: &Container) -> f64 {
    if !c.state.is_running() {
        return 0.0;
    }
    let m = &c.metrics;
    match field {
        "cpu" => m.cpu_pct,
        "mem" => m.mem_used as f64,
        "mem %" => m.mem_pct(),
        "net" => (m.net_rx + m.net_tx) as f64,
        "io" => (m.io_read + m.io_write) as f64,
        _ => f64::from(m.pids),
    }
}

/// L'ordine di due container per un campo (REQ-57): `id` e `name` crescenti, con le maiuscole prima delle
/// minuscole; gli altri dal valore più alto; a parità decide il nome, crescente. Un campo sconosciuto vale
/// `state`. `uptime` confronta la durata mostrata (una sola unità), non il testo, come nel mockup.
pub fn compare(field: &str, a: &Container, b: &Container) -> Ordering {
    let by_name = || a.name.cmp(&b.name);
    match field {
        "id" => a.id.cmp(&b.id),
        "name" => by_name(),
        "uptime" => shown_uptime(b.uptime_secs).cmp(&shown_uptime(a.uptime_secs)).then_with(by_name),
        "cpu" | "mem" | "mem %" | "net" | "io" | "pids" => {
            metric(field, b).partial_cmp(&metric(field, a)).unwrap_or(Ordering::Equal).then_with(by_name)
        }
        _ => state_rank(&b.state).cmp(&state_rank(&a.state)).then_with(by_name),
    }
}
