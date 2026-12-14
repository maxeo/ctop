//! ctop-rs: monitor dei container Docker e Podman in terminale.
//!
//! Qui si legge l'ambiente, si decide l'avvio con il nucleo (`ctop_core::cli::startup`) e si apre
//! l'interfaccia (`runtime`). Tutta la logica sta in `ctop-core`; i connettori in `ctop-engine`.

mod runtime;
mod update_host;

use std::io::Write;
use std::sync::Arc;

use ctop_core::cli::{Startup, StartupInput, startup};
use ctop_core::clock::Clock;
use ctop_core::config::load_settings;
use ctop_core::debuglog::{self, DebugLog, Level};
use ctop_core::env::EnvVars;

use runtime::clock::SystemClock;
use runtime::debug_server::{DebugServer, debug_file};
use runtime::fs::RealConfigFs;

/// Nome dell'eseguibile (`<comando>`, domanda D1): è la beta di ctop e prende il suo posto.
const PROG: &str = "ctop";
/// Versione del programma.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Identificativo della build, impostato da chi compila le release con `CTOP_RS_BUILD`.
const BUILD: &str = match option_env!("CTOP_RS_BUILD") {
    Some(b) => b,
    None => "dev",
};

fn main() {
    let code = run();
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

/// Lingua del sistema (REQ-209): su Linux e macOS dalle variabili, su Windows quella dell'interfaccia utente.
fn system_lang(env: &EnvVars) -> Option<String> {
    if cfg!(windows) { sys_locale::get_locale() } else { ctop_core::i18n::system_lang_from_env(env) }
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let env: EnvVars = std::env::vars_os()
        .map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned()))
        .collect();
    let (_, file_values) = load_settings(&RealConfigFs, &env);
    let system = system_lang(&env);
    let input = StartupInput {
        args: &args,
        env: &env,
        file: file_values.as_ref(),
        system_lang: system.as_deref(),
        connectors: &ctop_engine::CONNECTORS,
        prog: PROG,
        version: VERSION,
        build: BUILD,
    };
    match startup(&input) {
        Startup::Exit(plan) => {
            print!("{}", plan.stdout);
            eprint!("{}", plan.stderr);
            plan.code
        }
        Startup::Update { args, lang } => {
            let input = ctop_core::update::UpdateInput { args: &args, lang, prog: PROG, version: VERSION };
            let mut host = update_host::RealUpdateHost::new();
            ctop_core::update::run_update(&input, &mut host, &mut std::io::stdout(), &mut std::io::stderr())
        }
        Startup::Run(plan) => {
            let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
            let (log, server) = start_debug_log(&env, clock.clone());
            log.log(Level::Info, "logger initialized");
            let result = runtime::run_ui(*plan, PROG, VERSION, &env, clock);
            log.log(Level::Info, "shutting down");
            match server {
                Some(s) => s.shutdown(log),
                None => log.close(),
            }
            match result {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("error: {e}");
                    1
                }
            }
        }
    }
}

/// Registro di debug (REQ-195 - REQ-197): sempre in memoria, nel file con `CTOP_DEBUG_FILE`, sul socket solo
/// con `CTOP_DEBUG=1`. Va preparato prima di aprire l'interfaccia, perché l'errore del file va sull'errore standard.
fn start_debug_log(env: &EnvVars, clock: Arc<dyn Clock>) -> (&'static DebugLog, Option<DebugServer>) {
    let debug = env.get("CTOP_DEBUG") == Some("1");
    let file: Option<Box<dyn Write + Send>> = match debug_file(env) {
        Ok(f) => f.map(|f| Box::new(f) as Box<dyn Write + Send>),
        Err(line) => {
            eprintln!("{line}");
            None
        }
    };
    let log = debuglog::install(DebugLog::new(debug, Box::new(move || clock.wall().hms_millis()), file));
    let server = if debug { DebugServer::start(PROG, env, log) } else { None };
    (log, server)
}
