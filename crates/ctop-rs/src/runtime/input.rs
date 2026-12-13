//! Lettura dei tasti dal terminale in un thread e traduzione negli ingressi del nucleo ([`Key`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind};
use ctop_core::app::Key;

use super::Msg;

/// Traduce un tasto del terminale; `None` per i rilasci e i tasti che non contano.
pub fn map_key(ev: KeyEvent) -> Option<Key> {
    if ev.kind == KeyEventKind::Release {
        return None;
    }
    let ctrl = ev.modifiers.contains(KeyModifiers::CONTROL);
    Some(match ev.code {
        KeyCode::Char(c) if ctrl => Key::Ctrl(c.to_ascii_lowercase()),
        KeyCode::Char(c) => Key::Char(c),
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Esc,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Tab => Key::Tab,
        KeyCode::Up if ctrl => Key::CtrlUp,
        KeyCode::Down if ctrl => Key::CtrlDown,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::Insert => Key::Insert,
        KeyCode::Delete => Key::Delete,
        KeyCode::F(n) => Key::F(n),
        _ => Key::Unknown,
    })
}

/// Traduce un evento del mouse (solo dove il programma cattura il mouse).
pub fn map_mouse(ev: MouseEvent) -> Option<Key> {
    match ev.kind {
        MouseEventKind::ScrollUp => Some(Key::WheelUp),
        MouseEventKind::ScrollDown => Some(Key::WheelDown),
        MouseEventKind::Down(_) => Some(Key::Click),
        _ => None,
    }
}

/// Quanto aspettare dopo un `Esc` per capire se è l'inizio di una sequenza del terminale (REQ-44).
pub const ESC_WAIT: Duration = Duration::from_millis(50);

/// Dopo un `Esc` premuto: se entro 50 ms arriva un altro tasto è l'inizio di una sequenza del terminale e né
/// l'`Esc` né i tasti che seguono a meno di 50 ms l'uno dall'altro contano (REQ-44, REQ-45: la `H` di `\e[H`
/// non nasconde l'intestazione). `next(attesa)` dà l'evento successivo o `None` se non arriva in tempo.
/// Restituisce l'`Esc` se era un tasto da solo e gli eventi che non sono tasti (mouse, ridimensionamento), da
/// non perdere.
pub fn after_esc(next: &mut dyn FnMut(Duration) -> Option<Event>) -> (Option<Key>, Vec<Event>) {
    let mut pass = Vec::new();
    loop {
        match next(ESC_WAIT) {
            None => return (Some(Key::Esc), pass),
            // il rilascio dell'Esc (Windows) non è un altro tasto
            Some(Event::Key(k)) if k.kind == KeyEventKind::Release => {}
            Some(Event::Key(_)) => {
                while let Some(ev) = next(ESC_WAIT) {
                    if !matches!(ev, Event::Key(_)) {
                        pass.push(ev);
                    }
                }
                return (None, pass);
            }
            Some(other) => pass.push(other),
        }
    }
}

/// Il messaggio per un evento del terminale che non è un `Esc` premuto.
fn to_msg(ev: Event) -> Option<Msg> {
    match ev {
        Event::Key(k) => map_key(k).map(Msg::Key),
        Event::Mouse(m) => map_mouse(m).map(Msg::Key),
        Event::Resize(..) => Some(Msg::Redraw),
        _ => None,
    }
}

fn read_within(wait: Duration) -> Option<Event> {
    match event::poll(wait) {
        Ok(true) => event::read().ok(),
        _ => None,
    }
}

/// Ferma la lettura del terminale mentre la shell lo usa (REQ-149): i tasti vanno alla shell e non arrivano
/// al programma dopo.
#[derive(Default)]
pub struct InputGate {
    paused: AtomicBool,
    idle: AtomicBool,
}

/// Ogni quanto il thread dei tasti guarda se deve fermarsi.
const GATE_POLL: Duration = Duration::from_millis(20);

impl InputGate {
    /// Ferma la lettura e aspetta che il thread non stia leggendo.
    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
        let start = std::time::Instant::now();
        while !self.idle.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Scarta quello che il terminale ha in coda e riprende la lettura.
    pub fn resume(&self) {
        while matches!(event::poll(Duration::ZERO), Ok(true)) {
            if event::read().is_err() {
                break;
            }
        }
        self.idle.store(false, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
    }
}

/// Avvia il thread che legge il terminale.
pub fn spawn(tx: Sender<Msg>, gate: Arc<InputGate>) {
    thread::spawn(move || {
        loop {
            if gate.paused.load(Ordering::SeqCst) {
                gate.idle.store(true, Ordering::SeqCst);
                thread::sleep(GATE_POLL);
                continue;
            }
            match event::poll(GATE_POLL) {
                Ok(true) if !gate.paused.load(Ordering::SeqCst) => {}
                Ok(_) => continue,
                Err(_) => return,
            }
            let ev = match event::read() {
                Ok(ev) => ev,
                Err(_) => return,
            };
            let mut msgs = Vec::new();
            match ev {
                Event::Key(k) if k.code == KeyCode::Esc && k.kind != KeyEventKind::Release => {
                    let (esc, pass) = after_esc(&mut read_within);
                    msgs.extend(esc.map(Msg::Key));
                    msgs.extend(pass.into_iter().filter_map(to_msg));
                }
                other => msgs.extend(to_msg(other)),
            }
            for m in msgs {
                if tx.send(m).is_err() {
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn scripted(events: Vec<Event>) -> impl FnMut(Duration) -> Option<Event> {
        let mut q: VecDeque<Event> = events.into();
        move |_| q.pop_front()
    }

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn req_44_esc_alone_is_a_key_and_its_release_does_not_count() {
        let mut release = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        let (esc, pass) = after_esc(&mut scripted(vec![Event::Key(release)]));
        assert_eq!(esc, Some(Key::Esc));
        assert!(pass.is_empty());
    }

    #[test]
    fn req_44_req_45_esc_followed_within_50ms_is_a_sequence_and_does_not_quit() {
        // \e[H mandato come tasti separati: né l'Esc né la H arrivano all'elenco.
        let (esc, pass) =
            after_esc(&mut scripted(vec![key(KeyCode::Char('[')), key(KeyCode::Char('H')), Event::Resize(80, 24)]));
        assert_eq!(esc, None);
        assert_eq!(pass, vec![Event::Resize(80, 24)], "il ridimensionamento non si perde");
    }

    fn press(code: KeyCode, m: KeyModifiers) -> Option<Key> {
        map_key(KeyEvent::new(code, m))
    }

    #[test]
    fn req_12_req_44_quit_keys_are_recognised() {
        assert_eq!(press(KeyCode::Char('c'), KeyModifiers::CONTROL), Some(Key::Ctrl('c')));
        assert_eq!(press(KeyCode::Char('q'), KeyModifiers::NONE), Some(Key::Char('q')));
        assert_eq!(press(KeyCode::Esc, KeyModifiers::NONE), Some(Key::Esc));
        assert_eq!(press(KeyCode::Up, KeyModifiers::CONTROL), Some(Key::CtrlUp));
        let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(map_key(release), None, "su Windows il rilascio non conta come un secondo tasto");
    }
}
