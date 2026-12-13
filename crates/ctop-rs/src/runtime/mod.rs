//! L'I/O del programma: terminale, tasti, orologio, disco, motore, registro di debug. Il ciclo principale porta
//! tutto al nucleo come `Input`, esegue gli `Effect` che il nucleo restituisce e ridisegna.

pub mod browser;
pub mod clock;
pub mod debug_server;
pub mod engine_worker;
pub mod fs;
pub mod input;
pub mod signals;
pub mod terminal;
pub mod tty;

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use ctop_core::app::{App, AppInit, Effect, Input, Key};
use ctop_core::cli::RunPlan;
use ctop_core::clock::Clock;
use ctop_core::config::save_settings;
use ctop_core::engine::{EngineEvent, ShellCommand, ShellExit};
use ctop_core::env::EnvVars;
use ctop_core::screens::Screen;
use ctop_core::screens::menu::BrowserEnv;

use engine_worker::EngineWorker;
use input::InputGate;
use terminal::TerminalGuard;
use tty::RealTty;

/// Un messaggio per il ciclo principale.
pub enum Msg {
    Key(Key),
    Engine(EngineEvent),
    /// Il browser non si è potuto avviare (REQ-78).
    BrowserFailed(String),
    Redraw,
    /// Segnale di uscita (solo Linux e macOS, `signals.rs`).
    #[cfg_attr(not(unix), allow(dead_code))]
    Quit,
}

/// Apre l'interfaccia e la tiene aperta fino all'uscita.
pub fn run_ui(plan: RunPlan, prog: &str, version: &str, env: &EnvVars, clock: Arc<dyn Clock>) -> io::Result<()> {
    let seed =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let connector =
        ctop_engine::by_name(&plan.connector, clock.clone(), seed).ok_or_else(|| io::Error::other("connector"))?;

    let (tx, rx) = mpsc::channel::<Msg>();
    let worker = EngineWorker::new(connector, tx.clone());
    let init = AppInit {
        prog: prog.to_string(),
        version: version.to_string(),
        lang: plan.lang,
        settings: plan.settings,
        invert: plan.invert,
        connector: plan.connector,
        browser: BrowserEnv::from_env(env, cfg!(target_os = "linux")),
    };
    let (mut app, effects) = App::new(init, clock.wall());

    let mut guard = TerminalGuard::enter()?;
    let gate = Arc::new(InputGate::default());
    input::spawn(tx.clone(), gate.clone());
    signals::spawn(tx.clone());

    let ctx = EffectCtx { worker: &worker, env, tx: &tx, gate: &gate };
    if run_effects(&mut app, effects, &ctx, &mut guard) {
        return Ok(());
    }
    terminal::set_mouse(app.wants_mouse(cfg!(windows)))?;
    draw(&mut guard, &app)?;
    let mut next_tick = Duration::from_secs(1);
    let mut log_closed_at: Option<Instant> = None;
    loop {
        let now = clock.elapsed();
        let wait = next_tick.saturating_sub(now);
        let was_log = matches!(app.screen, Screen::Log { .. });
        let effects = match rx.recv_timeout(wait) {
            // REQ-115: i tasti premuti in fretta dopo la chiusura della vista log non arrivano all'elenco
            Ok(Msg::Key(_)) if log_closed_at.is_some_and(|t| t.elapsed() < KEY_BURST) => Vec::new(),
            Ok(Msg::Key(k)) => app.update(Input::Key(k)),
            Ok(Msg::Engine(event)) => app.update(Input::Engine { now: clock.elapsed(), event }),
            Ok(Msg::BrowserFailed(url)) => app.update(Input::BrowserFailed { url }),
            Ok(Msg::Redraw) => Vec::new(),
            Ok(Msg::Quit) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {
                next_tick += Duration::from_secs(1);
                app.update(Input::Tick { now: clock.elapsed(), wall: clock.wall() })
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if was_log && !matches!(app.screen, Screen::Log { .. }) {
            log_closed_at = Some(Instant::now());
            drop_queued_keys(&rx, &tx);
        }
        if run_effects(&mut app, effects, &ctx, &mut guard) {
            return Ok(());
        }
        terminal::set_mouse(app.wants_mouse(cfg!(windows)))?;
        draw(&mut guard, &app)?;
    }
}

/// Per quanto tempo dopo la chiusura della vista log i tasti si scartano (REQ-115).
const KEY_BURST: Duration = Duration::from_millis(150);

/// Scarta i tasti già in coda e rimette in coda gli altri messaggi (REQ-115).
fn drop_queued_keys(rx: &Receiver<Msg>, tx: &Sender<Msg>) {
    let rest: Vec<Msg> = rx.try_iter().filter(|m| !matches!(m, Msg::Key(_))).collect();
    for m in rest {
        let _ = tx.send(m);
    }
}

/// Quello che serve per eseguire gli effetti.
struct EffectCtx<'a> {
    worker: &'a EngineWorker,
    env: &'a EnvVars,
    tx: &'a Sender<Msg>,
    gate: &'a InputGate,
}

/// Esegue gli effetti; vero se il programma deve terminare.
fn run_effects(app: &mut App, effects: Vec<Effect>, ctx: &EffectCtx, guard: &mut TerminalGuard) -> bool {
    let (worker, env) = (ctx.worker, ctx.env);
    let mut queue = effects;
    while !queue.is_empty() {
        let mut next = Vec::new();
        for e in queue {
            match e {
                Effect::Quit => return true,
                Effect::Connect => worker.connect(),
                Effect::SaveConfig(settings) => {
                    let result = save_settings(&fs::RealConfigFs, env, &settings);
                    next.extend(app.update(Input::ConfigSaved(result)));
                }
                Effect::Action { id, request } => worker.action(id, request),
                Effect::OpenBrowser { url } => {
                    if let Err(e) = browser::open(&url) {
                        ctop_core::debuglog::log(ctop_core::debuglog::Level::Warn, &format!("browser: {e}"));
                        let _ = ctx.tx.send(Msg::BrowserFailed(url));
                    }
                }
                Effect::LogOpen { view, id, tail } => worker.log_open(view, &id, tail),
                Effect::LogLoad { view, id, job, request } => worker.log_load(view, &id, job, request),
                Effect::LogClose { view } => worker.log_close(view),
                Effect::Inspect { id } => worker.inspect(id),
                Effect::Shell { id, command } => {
                    let result = run_shell(ctx, guard, &id, &command);
                    next.extend(app.update(Input::ShellDone { id, command, result }));
                }
            }
        }
        queue = next;
    }
    false
}

/// Apre la shell sul terminale vero e lo riprende quando termina (REQ-149): la lettura dei tasti si ferma
/// mentre la shell è aperta e i tasti rimasti in coda si scartano, così ognuno arriva una volta sola.
fn run_shell(
    ctx: &EffectCtx,
    guard: &mut TerminalGuard,
    id: &str,
    command: &ShellCommand,
) -> Result<ShellExit, ctop_core::engine::ShellError> {
    ctx.gate.pause();
    let mut exec = ctx.worker.shell(id);
    let mut tty = RealTty::new(ctx.env.get("TERM").map(str::to_string));
    let start = Instant::now();
    let result = exec.run(command, &mut tty);
    let elapsed = start.elapsed();
    if tty.begun {
        if let Err(e) = terminal::resume() {
            ctop_core::debuglog::log(ctop_core::debuglog::Level::Warn, &format!("terminal: {e}"));
        }
        let _ = guard.terminal.clear();
    }
    ctx.gate.resume();
    if let Err(e) = &result {
        ctop_core::debuglog::log(ctop_core::debuglog::Level::Warn, &format!("shell in {id}: {e:?}"));
    }
    result.map(|code| ShellExit { code, elapsed })
}

fn draw(guard: &mut TerminalGuard, app: &App) -> io::Result<()> {
    guard.terminal.draw(|f| {
        let area = f.area();
        app.render(area, f.buffer_mut());
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_115_keys_queued_when_the_log_view_closes_are_dropped() {
        let (tx, rx) = mpsc::channel::<Msg>();
        for m in [Msg::Key(Key::Char('q')), Msg::Redraw, Msg::Key(Key::Esc), Msg::Key(Key::Char('q'))] {
            tx.send(m).unwrap();
        }
        drop_queued_keys(&rx, &tx);
        let left: Vec<Msg> = rx.try_iter().collect();
        assert_eq!(left.len(), 1, "resta solo il ridisegno");
        assert!(matches!(left[0], Msg::Redraw));
        assert!(KEY_BURST >= Duration::from_millis(100), "i tasti in fretta dopo la chiusura si scartano");
    }
}
