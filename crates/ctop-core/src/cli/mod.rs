//! Riga di comando (capitolo 8): lettura delle opzioni, aiuto, versione e decisione dell'avvio.

mod args;
mod help;
mod startup;

pub use args::{ArgError, FLAGS, FlagKind, Flags, parse_args};
pub use help::{help_text, options_list, usage_text, version_line};
pub use startup::{ExitPlan, RunPlan, Startup, StartupInput, startup};
