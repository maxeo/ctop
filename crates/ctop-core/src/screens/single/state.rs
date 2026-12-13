//! Lo stato della vista singola: container, pannello selezionato, modo, filtro, scorrimento, storici e
//! dettagli letti dal motore.

use std::cell::Cell;

use super::history::History;
use crate::i18n::Text;
use crate::model::ContainerDetails;

/// Un pannello, nell'ordine del dettaglio (`←` `→`, REQ-136).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelId {
    Container,
    Cpu,
    Mem,
    Net,
    Io,
    Env,
}

impl PanelId {
    /// Tutti i pannelli nell'ordine del dettaglio.
    pub const ALL: [PanelId; 6] =
        [PanelId::Container, PanelId::Cpu, PanelId::Mem, PanelId::Net, PanelId::Io, PanelId::Env];

    /// La posizione nell'ordine.
    pub fn index(self) -> usize {
        PanelId::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    /// Il nome del pannello nei titoli del dettaglio (REQ-134).
    pub fn name(self) -> Text {
        match self {
            PanelId::Container => Text::SvPanelContainer,
            PanelId::Cpu => Text::SvPanelCpu,
            PanelId::Mem => Text::SvPanelMem,
            PanelId::Net => Text::SvPanelNet,
            PanelId::Io => Text::SvPanelIo,
            PanelId::Env => Text::SvPanelEnv,
        }
    }
}

/// La vista singola aperta su un container.
#[derive(Clone, Debug)]
pub struct SingleView {
    /// ID del container mostrato.
    pub id: String,
    /// Pannello selezionato (REQ-133); con `detail` è il pannello del dettaglio.
    pub sel: Option<PanelId>,
    /// Vista di dettaglio aperta (REQ-134).
    pub detail: bool,
    /// Si sta scrivendo il filtro (REQ-137).
    pub filtering: bool,
    /// Testo del filtro, scritto o tenuto con `Enter`.
    pub filter: String,
    /// Prima riga visibile di Env e del dettaglio di Env.
    pub env_off: usize,
    /// Prima riga visibile dell'elenco del dettaglio.
    pub list_off: usize,
    /// Storici dei grafici dalla (ri)apertura (REQ-128).
    pub history: History,
    /// Dettagli letti dal motore; `None` finché non arrivano o se il connettore non li fornisce (REQ-146).
    pub details: Option<ContainerDetails>,
    /// Dimensione del terminale all'ultimo disegno: serve ai tasti che scorrono di una pagina.
    pub size: Cell<(u16, u16)>,
}

impl SingleView {
    /// La vista appena aperta: nessun pannello selezionato, nessun filtro, grafici vuoti (REQ-145).
    pub fn new(id: &str) -> Self {
        SingleView {
            id: id.to_string(),
            sel: None,
            detail: false,
            filtering: false,
            filter: String::new(),
            env_off: 0,
            list_off: 0,
            history: History::default(),
            details: None,
            size: Cell::new((0, 0)),
        }
    }

    /// Vero se si scorre l'elenco del dettaglio (non Env).
    pub fn on_detail_list(&self) -> bool {
        self.detail && self.sel != Some(PanelId::Env)
    }

    /// La prima riga visibile dell'elenco che si scorre ora.
    pub fn offset(&self) -> usize {
        if self.on_detail_list() { self.list_off } else { self.env_off }
    }

    /// Imposta la prima riga visibile dell'elenco che si scorre ora.
    pub fn set_offset(&mut self, off: usize) {
        if self.on_detail_list() {
            self.list_off = off;
        } else {
            self.env_off = off;
        }
    }

    /// Cambia il filtro; l'elenco riparte dall'inizio a ogni modifica (REQ-137).
    pub fn set_filter(&mut self, filter: String) {
        if filter != self.filter {
            self.filter = filter;
            self.set_offset(0);
        }
    }
}
