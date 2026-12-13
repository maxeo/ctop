//! Colori dell'interfaccia. Con `-i` i testi e i bordi chiari diventano neri e il testo della riga
//! selezionata diventa bianco (REQ-49); le schermate prendono i colori da qui, mai direttamente.

use ratatui::style::{Color, Modifier, Style};

/// I colori in uso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub invert: bool,
}

impl Theme {
    /// Il tema normale o, con `invert`, quello per i terminali a sfondo chiaro.
    pub fn new(invert: bool) -> Self {
        Theme { invert }
    }

    /// Colore normale del testo e dei bordi.
    pub fn text(self) -> Color {
        if self.invert { Color::Black } else { Color::Reset }
    }

    /// Stile del testo normale.
    pub fn text_style(self) -> Style {
        Style::default().fg(self.text())
    }

    /// Avvisi ed errori di connessione (REQ-10).
    pub fn warning(self) -> Color {
        Color::Yellow
    }

    /// Intestazione dell'elenco: testo nero su sfondo bianco (REQ-18).
    pub fn header_style(self) -> Style {
        Style::default().fg(Color::Black).bg(Color::White)
    }

    /// Riga selezionata (REQ-38): testo nero su sfondo bianco; con `-i` testo bianco su sfondo nero (REQ-49).
    pub fn cursor_style(self) -> Style {
        if self.invert {
            Style::default().fg(Color::White).bg(Color::Black)
        } else {
            Style::default().fg(Color::Black).bg(Color::White)
        }
    }

    /// Verde degli stati buoni: running, healthy, barre (REQ-24, REQ-28, REQ-30, REQ-36).
    pub fn ok(self) -> Color {
        Color::Green
    }

    /// Rosso degli stati cattivi e degli errori (REQ-24, REQ-36, REQ-43).
    pub fn danger(self) -> Color {
        Color::Red
    }

    /// Bordo dei pannelli e dei riquadri (REQ-50, REQ-63): azzurro.
    pub fn border(self) -> Color {
        Color::Cyan
    }

    /// Titolo dei pannelli e dei riquadri (REQ-50, REQ-63): verde.
    pub fn title(self) -> Color {
        Color::Green
    }

    /// Barra sotto il 5%, disegnata comunque al 5% (REQ-31): nera.
    pub fn gauge_floor(self) -> Color {
        Color::Black
    }

    /// Il tasto nelle barre dei tasti, in video inverso (REQ-39).
    pub fn key_style(self) -> Style {
        Style::default().add_modifier(Modifier::REVERSED)
    }

    /// Video inverso: titolo e riga di stato della vista log (REQ-80).
    pub fn reversed_style(self) -> Style {
        Style::default().add_modifier(Modifier::REVERSED)
    }

    /// Orario all'inizio di una riga di log: azzurro (REQ-84).
    pub fn log_stamp_style(self) -> Style {
        Style::default().fg(Color::Cyan)
    }

    /// Corrispondenza della ricerca: testo nero su giallo (REQ-100).
    pub fn search_match_style(self) -> Style {
        Style::default().fg(Color::Black).bg(Color::Yellow)
    }

    /// Corrispondenza della riga attuale: testo nero su verde (REQ-100).
    pub fn search_current_style(self) -> Style {
        Style::default().fg(Color::Black).bg(Color::Green)
    }
}
