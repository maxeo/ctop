//! Le colonne dell'elenco (tabella di REQ-22) e la loro lettura dall'opzione `columns` (REQ-166).

use crate::i18n::Text;

/// Una delle 16 colonne dell'elenco.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Status,
    Name,
    Id,
    Image,
    Ports,
    Ips,
    Created,
    Cpu,
    Cpus,
    Mem,
    Net,
    Io,
    Pids,
    Uptime,
    Health,
    Restarts,
}

impl Column {
    /// Le colonne nell'ordine della tabella di REQ-22.
    pub const ALL: [Column; 16] = [
        Column::Status,
        Column::Name,
        Column::Id,
        Column::Image,
        Column::Ports,
        Column::Ips,
        Column::Created,
        Column::Cpu,
        Column::Cpus,
        Column::Mem,
        Column::Net,
        Column::Io,
        Column::Pids,
        Column::Uptime,
        Column::Health,
        Column::Restarts,
    ];

    /// Colonne attive di partenza (REQ-22, REQ-164).
    pub const DEFAULT_VISIBLE: [Column; 9] = [
        Column::Status,
        Column::Name,
        Column::Id,
        Column::Cpu,
        Column::Mem,
        Column::Net,
        Column::Io,
        Column::Pids,
        Column::Uptime,
    ];

    /// Il nome nella configurazione (non si traduce, REQ-214).
    pub fn key(self) -> &'static str {
        match self {
            Column::Status => "status",
            Column::Name => "name",
            Column::Id => "id",
            Column::Image => "image",
            Column::Ports => "ports",
            Column::Ips => "IPs",
            Column::Created => "created",
            Column::Cpu => "cpu",
            Column::Cpus => "cpus",
            Column::Mem => "mem",
            Column::Net => "net",
            Column::Io => "io",
            Column::Pids => "pids",
            Column::Uptime => "uptime",
            Column::Health => "health",
            Column::Restarts => "restarts",
        }
    }

    /// Il titolo nell'elenco (`None` per l'indicatore di stato, che non ha titolo).
    pub fn title(self) -> Option<Text> {
        Some(match self {
            Column::Status => return None,
            Column::Name => Text::ColTitleName,
            Column::Id => Text::ColTitleId,
            Column::Image => Text::ColTitleImage,
            Column::Ports => Text::ColTitlePorts,
            Column::Ips => Text::ColTitleIps,
            Column::Created => Text::ColTitleCreated,
            Column::Cpu => Text::ColTitleCpu,
            Column::Cpus => Text::ColTitleCpus,
            Column::Mem => Text::ColTitleMem,
            Column::Net => Text::ColTitleNet,
            Column::Io => Text::ColTitleIo,
            Column::Pids => Text::ColTitlePids,
            Column::Uptime => Text::ColTitleUptime,
            Column::Health => Text::ColTitleHealth,
            Column::Restarts => Text::ColTitleRestarts,
        })
    }

    /// La voce nel pannello Columns.
    pub fn label(self) -> Text {
        match self {
            Column::Status => Text::ColLabelStatus,
            Column::Name => Text::ColLabelName,
            Column::Id => Text::ColLabelId,
            Column::Image => Text::ColLabelImage,
            Column::Ports => Text::ColLabelPorts,
            Column::Ips => Text::ColLabelIps,
            Column::Created => Text::ColLabelCreated,
            Column::Cpu => Text::ColLabelCpu,
            Column::Cpus => Text::ColLabelCpus,
            Column::Mem => Text::ColLabelMem,
            Column::Net => Text::ColLabelNet,
            Column::Io => Text::ColLabelIo,
            Column::Pids => Text::ColLabelPids,
            Column::Uptime => Text::ColLabelUptime,
            Column::Health => Text::ColLabelHealth,
            Column::Restarts => Text::ColLabelRestarts,
        }
    }

    /// Larghezza fissa in celle, `None` per le colonne a larghezza variabile (REQ-22, REQ-23).
    pub fn fixed_width(self) -> Option<u16> {
        match self {
            Column::Status => Some(3),
            Column::Name => Some(30),
            Column::Id => Some(12),
            Column::Created => Some(19),
            Column::Pids => Some(4),
            Column::Health => Some(10),
            Column::Restarts => Some(8),
            _ => None,
        }
    }

    /// La colonna dal nome nella configurazione (esatto).
    pub fn from_key(key: &str) -> Option<Column> {
        Column::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// Una colonna con la sua visibilità, nell'ordine attuale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnState {
    pub column: Column,
    pub visible: bool,
}

/// Le 16 colonne nell'ordine della tabella, visibili quelle di partenza.
pub fn default_columns() -> Vec<ColumnState> {
    Column::ALL
        .into_iter()
        .map(|column| ColumnState { column, visible: Column::DEFAULT_VISIBLE.contains(&column) })
        .collect()
}

/// Le colonne dall'opzione `columns` (REQ-166): spazi intorno ai nomi ignorati, voci vuote saltate; le colonne
/// elencate sono visibili nell'ordine indicato, le altre nascoste e messe dopo nel loro ordine. Un nome
/// sconosciuto si salta (scelta prudente in attesa della domanda D2) e un nome ripetuto conta una volta.
pub fn parse_columns(value: &str) -> Vec<ColumnState> {
    let mut listed: Vec<Column> = Vec::new();
    for name in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(c) = Column::from_key(name)
            && !listed.contains(&c)
        {
            listed.push(c);
        }
    }
    let mut out: Vec<ColumnState> = listed.iter().map(|&column| ColumnState { column, visible: true }).collect();
    out.extend(
        Column::ALL.into_iter().filter(|c| !listed.contains(c)).map(|column| ColumnState { column, visible: false }),
    );
    out
}

/// Il valore dell'opzione `columns` da scrivere nel file: le colonne visibili in ordine, separate da virgole.
pub fn columns_value(columns: &[ColumnState]) -> String {
    columns.iter().filter(|c| c.visible).map(|c| c.column.key()).collect::<Vec<_>>().join(",")
}
