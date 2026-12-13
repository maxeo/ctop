//! Aiuti per i test di schermata (REQ-207, REQ-224): un'applicazione guidata da un orologio simulato, il
//! disegno su un terminale simulato (ratatui `TestBackend`) di dimensione data, la lettura di testi e colori
//! delle celle, e container di prova. Si usano dai test di tutte le fasi; vedere
//! `docs/spec/avanzamento-codice.md`, "Architettura".

mod details;
mod fixtures;
mod harness;
mod logs;

pub use details::{nextcloud, nextcloud_details};
pub use fixtures::{ContainerBuilder, GIB, KIB, MIB, sample_containers};
pub use harness::*;
pub use logs::{MemLog, log_epoch, numbered_lines};
