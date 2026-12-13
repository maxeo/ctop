//! Aiuti di disegno condivisi dalle schermate: buffer con dimensioni minime, testi tagliati per celle, colori.

pub mod canvas;
pub mod theme;

pub use canvas::{cells, cut_with_ellipsis, draw_box, draw_min_size, fill_at, put, put_at, wrap_cells};
pub use theme::Theme;
