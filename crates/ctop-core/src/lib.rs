//! Nucleo di ctop-rs: tutto quello che si può provare senza terminale, senza motore e senza disco.
//!
//! - [`model`]: container e metriche.
//! - [`app`]: l'applicazione come macchina a stati (ingressi, effetti, disegno su buffer).
//! - [`connect`]: avvio e connessione (capitolo 1).
//! - [`screens`]: le schermate (elenco, menu, log, vista singola, shell).
//! - [`config`], [`cli`]: file di configurazione e riga di comando (capitolo 8).
//! - [`update`]: `<comando> update` (capitolo 9), con rete e disco dietro un trait.
//! - [`redact`], [`debuglog`]: segreti oscurati e registro di debug (capitolo 10).
//! - [`i18n`]: lingue (capitolo 11).
//! - [`engine`], [`clock`], [`env`]: i confini verso l'I/O (motore, tempo, ambiente) dietro trait e valori.
//! - [`testkit`]: aiuti per i test di schermata (capitolo 12).

pub mod app;
pub mod cli;
pub mod clock;
pub mod config;
pub mod connect;
pub mod debuglog;
pub mod engine;
pub mod env;
pub mod i18n;
pub mod model;
pub mod redact;
pub mod screens;
pub mod testkit;
pub mod ui;
pub mod update;
