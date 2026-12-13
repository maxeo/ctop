//! Il terminale vero: modalità grezza, schermo alternativo, cursore nascosto, e il ripristino in qualunque modo
//! il programma termini (REQ-15): uscita normale (Drop), panico (hook) e segnali (`signals.rs`).

use std::io::{self, Stdout, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::cursor::{Hide, Show};
use crossterm::execute;
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

/// Vero mentre il terminale è nello stato del programma.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Vero mentre il programma cattura il mouse.
static MOUSE: AtomicBool = AtomicBool::new(false);

/// Cattura o lascia il mouse al terminale (REQ-48, REQ-98, REQ-111); non fa nulla se è già così.
pub fn set_mouse(on: bool) -> io::Result<()> {
    if MOUSE.swap(on, Ordering::SeqCst) == on {
        return Ok(());
    }
    let mut out = io::stdout();
    if on {
        execute!(out, crossterm::event::EnableMouseCapture)
    } else {
        execute!(out, crossterm::event::DisableMouseCapture)
    }
}

/// Rimette il terminale com'era (schermo, cursore, modalità di input). Si può chiamare più volte.
pub fn restore() {
    if ACTIVE.swap(false, Ordering::SeqCst) {
        let mut out = io::stdout();
        if MOUSE.swap(false, Ordering::SeqCst) {
            let _ = execute!(out, crossterm::event::DisableMouseCapture);
        }
        let _ = execute!(out, LeaveAlternateScreen, Show);
        let _ = disable_raw_mode();
        let _ = out.flush();
    }
}

/// Lascia lo schermo alla shell (REQ-149, REQ-153): esce dallo schermo del programma, rilascia il mouse e mostra
/// il cursore. Il terminale resta in modalità grezza: la shell riceve ogni tasto, anche `Ctrl+C` (su Windows il
/// comando `docker exec -it` imposta da sé la console e la rimette com'era).
pub fn suspend() -> io::Result<()> {
    set_mouse(false)?;
    let mut out = io::stdout();
    execute!(out, LeaveAlternateScreen, Show)?;
    out.flush()
}

/// Riprende lo schermo del programma dopo la shell; il ridisegno completo lo fa il chiamante.
pub fn resume() -> io::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, Hide)
}

/// Il terminale del programma; al Drop torna com'era.
pub struct TerminalGuard {
    pub terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    /// Prepara il terminale e installa il ripristino in caso di panico.
    pub fn enter() -> io::Result<Self> {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore();
            default_hook(info);
        }));
        enable_raw_mode()?;
        ACTIVE.store(true, Ordering::SeqCst);
        let mut out = io::stdout();
        if let Err(e) = execute!(out, EnterAlternateScreen, Hide) {
            restore();
            return Err(e);
        }
        // La cattura del mouse la decide il nucleo a ogni schermata (`App::wants_mouse`, `set_mouse`).
        let terminal = match Terminal::new(CrosstermBackend::new(out)) {
            Ok(t) => t,
            Err(e) => {
                restore();
                return Err(e);
            }
        };
        Ok(TerminalGuard { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore();
    }
}
