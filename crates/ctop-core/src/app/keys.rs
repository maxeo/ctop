//! I tasti come li vede il nucleo, indipendenti dalla libreria del terminale. L'eseguibile traduce gli eventi
//! del terminale in [`Key`]; i test scrivono direttamente questi valori.

/// Un tasto premuto (o un evento del mouse che vale come tasto).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Un carattere stampabile, maiuscole comprese.
    Char(char),
    /// `Ctrl` + lettera minuscola (`Ctrl+C` è `Ctrl('c')`).
    Ctrl(char),
    Enter,
    Esc,
    Backspace,
    Tab,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    CtrlUp,
    CtrlDown,
    Home,
    End,
    Insert,
    Delete,
    /// Tasto funzione `F<n>`.
    F(u8),
    WheelUp,
    WheelDown,
    /// Clic di un tasto qualunque del mouse.
    Click,
    /// Una sequenza che il programma non conosce: non fa nulla (REQ-95).
    Unknown,
}

impl Key {
    /// Vero per i tasti che chiudono il programma o il livello attuale: `q`, `Esc`, `Ctrl+C`.
    pub fn is_quit(self) -> bool {
        matches!(self, Key::Char('q') | Key::Esc | Key::Ctrl('c'))
    }
}
