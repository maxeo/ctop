//! I tasti della vista log (porta di `logview.go` di ctop 0.8.19): modo normale (REQ-96), campo di ricerca
//! (REQ-99 - REQ-107), ricerca attiva (REQ-108 - REQ-110), selezione del testo (REQ-111 - REQ-113), `Esc` un
//! livello alla volta (REQ-114).

use super::search::Matcher;
use super::state::{LogMsg, LogView, Prompt, WHEEL_ROWS};
use crate::app::{Effect, Key};

/// Che cosa deve fare la vista dopo un tasto.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct KeyOutcome {
    /// La vista si chiude (REQ-97).
    pub close: bool,
    pub effect: Option<Effect>,
}

impl KeyOutcome {
    fn close() -> Self {
        KeyOutcome { close: true, effect: None }
    }

    fn effect(effect: Option<Effect>) -> Self {
        KeyOutcome { close: false, effect }
    }
}

fn is_move(key: Key) -> bool {
    matches!(
        key,
        Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::CtrlUp | Key::CtrlDown | Key::Home | Key::End
    )
}

fn is_backspace(key: Key) -> bool {
    matches!(key, Key::Backspace | Key::Ctrl('h') | Key::Char('\u{7f}') | Key::Char('\u{8}'))
}

impl LogView {
    /// Un tasto nella vista.
    pub fn key(&mut self, key: Key) -> KeyOutcome {
        match key {
            Key::Click => {
                // REQ-111, REQ-113: un clic passa alla selezione (anche con il campo aperto)
                if !self.selecting {
                    self.set_selecting(true);
                }
                KeyOutcome::default()
            }
            Key::WheelUp | Key::WheelDown => KeyOutcome::effect(self.wheel(key == Key::WheelUp)),
            Key::Esc | Key::Ctrl('c') => self.escape(),
            Key::Ctrl('s') if self.prompt.is_some() => {
                self.set_selecting(!self.selecting);
                KeyOutcome::default()
            }
            k if self.prompt.is_some() && is_move(k) => {
                let effect = self.nav_key(k).flatten();
                if let Some(p) = self.prompt.as_mut() {
                    p.moved = true;
                }
                KeyOutcome::effect(effect)
            }
            k if self.prompt.is_some() => KeyOutcome::effect(self.prompt_key(k)),
            k => {
                if let Some(effect) = self.nav_key(k) {
                    return KeyOutcome::effect(effect);
                }
                if self.selecting { self.select_key(k) } else { self.normal_key(k) }
            }
        }
    }

    /// I tasti di scorrimento e `t`, uguali in ogni modo; `None` se il tasto non è di questi.
    fn nav_key(&mut self, key: Key) -> Option<Option<Effect>> {
        let page = self.text_rows();
        let effect = match key {
            Key::Up | Key::Char('k') => {
                self.older = true;
                self.scroll_up(1)
            }
            Key::Down | Key::Char('j') => {
                self.older = false;
                self.scroll_down(1)
            }
            Key::PageUp | Key::CtrlUp => {
                self.older = true;
                self.scroll_up(page)
            }
            Key::PageDown | Key::CtrlDown => {
                self.older = false;
                self.scroll_down(page)
            }
            Key::Home => {
                self.older = false;
                self.home()
            }
            Key::End => {
                self.older = true;
                self.end()
            }
            Key::Char('t') => {
                self.stamps = !self.stamps;
                None
            }
            _ => return None,
        };
        Some(effect)
    }

    fn scroll_up(&mut self, n: i64) -> Option<Effect> {
        self.scroll += n;
        None
    }

    /// Scendendo oltre la fine di una vista staccata si carica la pagina successiva (REQ-90).
    fn scroll_down(&mut self, n: i64) -> Option<Effect> {
        let at_bottom = self.scroll <= 0;
        self.scroll -= n;
        if self.detached && self.scroll < 0 {
            self.scroll = 0;
        }
        if self.detached && at_bottom { self.load_next() } else { None }
    }

    /// La rotella scorre di 3 righe (REQ-86), anche con il campo aperto (REQ-107).
    fn wheel(&mut self, up: bool) -> Option<Effect> {
        if self.selecting {
            return None;
        }
        self.older = up;
        let effect = if up { self.scroll_up(WHEEL_ROWS) } else { self.scroll_down(WHEEL_ROWS) };
        if let Some(p) = self.prompt.as_mut() {
            p.moved = true;
        }
        effect
    }

    fn set_selecting(&mut self, on: bool) {
        self.selecting = on;
        self.msg = None;
    }

    /// `Esc` e `Ctrl+C`: chiudono il campo, poi la selezione, poi la ricerca, poi la vista (REQ-114).
    fn escape(&mut self) -> KeyOutcome {
        if let Some(p) = self.prompt.take() {
            self.set_search(None);
            if !p.moved {
                self.scroll = p.anchor_scroll;
            }
            self.msg = None;
        } else if self.selecting {
            self.set_selecting(false);
        } else if self.search.is_some() {
            self.set_search(None);
            self.msg = None;
        } else {
            return KeyOutcome::close();
        }
        KeyOutcome::default()
    }

    /// I tasti della ricerca attiva (REQ-109, REQ-110); `None` se il tasto non è di questi.
    fn search_key(&mut self, key: Key) -> Option<Option<Effect>> {
        let query = self.search.as_ref()?.query.clone();
        match key {
            Key::Char('n') => self.older = true,
            Key::Char('N') => self.older = false,
            Key::Tab => {
                self.next_mode(&query);
                return Some(None);
            }
            Key::Enter => {}
            _ => return None,
        }
        Some(self.find(self.older))
    }

    /// `Tab` con una ricerca attiva: la stessa ricerca nel modo successivo; un'espressione non valida passa al
    /// modo dopo Regex (REQ-110).
    fn next_mode(&mut self, query: &str) {
        self.mode = self.mode.next();
        let (m, err) = match Matcher::new(self.mode, query) {
            Ok(m) => (m, None),
            Err(e) => {
                self.mode = self.mode.next();
                (Matcher::new(self.mode, query).ok().flatten(), Some(e))
            }
        };
        self.set_search(m);
        self.msg = err.map(LogMsg::NotValidRegex);
    }

    fn start_prompt(&mut self) {
        let (anchor, anchor_scroll) = self.typing_anchor();
        self.prompt = Some(Prompt { query: String::new(), matched: true, anchor, anchor_scroll, ..Prompt::default() });
        self.set_search(None);
        self.msg = None;
    }

    /// Da dove parte la ricerca mentre si scrive: l'ultima riga a schermo e lo scorrimento attuale.
    fn typing_anchor(&self) -> (i64, i64) {
        let anchor = self.shown.map_or(self.hi() - 1, |(_, last)| last);
        (anchor, self.scroll)
    }

    /// Ripete la ricerca a ogni tasto (REQ-100): la riga più vicina sopra la partenza, altrimenti sotto; se
    /// nessuna riga caricata corrisponde la vista torna dov'era. Vero se una riga corrisponde (o il testo è vuoto).
    fn search_typing(&mut self, m: Option<Matcher>) -> bool {
        if self.prompt.as_ref().is_some_and(|p| p.moved) {
            let (anchor, anchor_scroll) = self.typing_anchor();
            if let Some(p) = self.prompt.as_mut() {
                p.moved = false;
                p.anchor = anchor;
                p.anchor_scroll = anchor_scroll;
            }
        }
        let empty = m.is_none();
        self.set_search(m);
        let (anchor, anchor_scroll) = self.prompt.as_ref().map_or((0, 0), |p| (p.anchor, p.anchor_scroll));
        if !empty && (self.find_from(anchor, true) || self.find_from(anchor + 1, false)) {
            return true;
        }
        self.scroll = anchor_scroll;
        empty
    }

    /// Un tasto nel campo di ricerca (REQ-101 - REQ-105).
    fn prompt_key(&mut self, key: Key) -> Option<Effect> {
        let p = self.prompt.as_mut()?;
        match key {
            Key::Enter => {
                let (query, matched) = (p.query.clone(), p.matched);
                match Matcher::new(self.mode, &query) {
                    Err(e) => {
                        // REQ-104: il campo resta aperto con l'errore
                        p.bad = e;
                        self.msg = None;
                        return None;
                    }
                    Ok(None) => {
                        self.prompt = None;
                        self.set_search(None);
                        self.msg = None;
                        return None;
                    }
                    Ok(Some(_)) => {
                        self.prompt = None;
                        if matched {
                            self.msg = None;
                            return None;
                        }
                        return self.find_anywhere();
                    }
                }
            }
            Key::Tab => self.mode = self.mode.next(),
            k if is_backspace(k) => {
                p.query.pop()?;
            }
            Key::Ctrl('u') => p.query.clear(),
            Key::Char(c) => p.query.push(c),
            _ => return None,
        }
        let query = self.prompt.as_ref().map(|p| p.query.clone()).unwrap_or_default();
        match Matcher::new(self.mode, &query) {
            Err(e) => {
                let anchor_scroll = self.prompt.as_ref().map_or(self.scroll, |p| p.anchor_scroll);
                self.set_search(None);
                self.scroll = anchor_scroll;
                if let Some(p) = self.prompt.as_mut() {
                    p.bad = e;
                    p.matched = true;
                }
            }
            Ok(m) => {
                let matched = self.search_typing(m);
                if let Some(p) = self.prompt.as_mut() {
                    p.bad.clear();
                    p.matched = matched;
                }
            }
        }
        self.msg = None;
        None
    }

    /// Modo normale (REQ-96): ogni tasto senza significato chiude la vista, tranne le sequenze sconosciute.
    fn normal_key(&mut self, key: Key) -> KeyOutcome {
        match key {
            // REQ-95: una sequenza sconosciuta del terminale non chiude la vista
            Key::Unknown => {}
            Key::Ctrl('f') | Key::Char('/') => self.start_prompt(),
            Key::Char('s') | Key::Ctrl('s') => self.set_selecting(true),
            k => match self.search_key(k) {
                Some(effect) => return KeyOutcome::effect(effect),
                None => return KeyOutcome::close(),
            },
        }
        KeyOutcome::default()
    }

    /// Selezione (REQ-112): gli altri tasti non fanno nulla, così le scorciatoie di copia non chiudono la vista.
    fn select_key(&mut self, key: Key) -> KeyOutcome {
        match key {
            Key::Char('s') | Key::Ctrl('s') => self.set_selecting(false),
            Key::Ctrl('f') | Key::Char('/') => self.start_prompt(),
            Key::Char('q') | Key::Left | Key::Right => return KeyOutcome::close(),
            k => {
                if let Some(effect) = self.search_key(k) {
                    return KeyOutcome::effect(effect);
                }
            }
        }
        KeyOutcome::default()
    }
}
