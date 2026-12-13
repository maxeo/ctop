//! Disposizione della vista singola (REQ-119, REQ-120, REQ-134) e scelta del pannello vicino (REQ-133), come
//! `layoutPanels`, `geometry` e `nearest` del mockup.

use super::state::PanelId;

/// Terminale minimo della vista (REQ-118).
pub const MIN_WIDTH: u16 = 40;
pub const MIN_HEIGHT: u16 = 16;
/// Righe della barra dei tasti (REQ-119).
pub const KEY_ROWS: i32 = 2;
/// Campi dell'intestazione (REQ-121).
pub const HEADER_FIELDS: i32 = 8;

/// Un rettangolo in celle, relativo all'area della vista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bx {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Bx {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Bx { x, y, w, h }
    }

    /// L'interno, senza il bordo.
    pub fn inner(self) -> Bx {
        Bx::new(self.x + 1, self.y + 1, self.w - 2, self.h - 2)
    }

    /// La riga sotto il rettangolo.
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
}

/// Colonne dei campi dell'intestazione: 1 sotto 64 colonne, 2 fino a 134, 3 da 135 (REQ-121).
pub fn header_cols(width: u16) -> i32 {
    if width >= 135 {
        3
    } else if width >= 64 {
        2
    } else {
        1
    }
}

/// Righe dell'intestazione: bordo, immagine e stato, campi, bordo.
pub fn header_rows(width: u16) -> i32 {
    let cols = header_cols(width);
    3 + (HEADER_FIELDS + cols - 1) / cols
}

/// I pannelli senza dettaglio; Env manca se restano meno di 3 righe (REQ-119).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panels {
    pub header: Bx,
    pub cpu: Bx,
    pub mem: Bx,
    pub net: Bx,
    pub io: Bx,
    pub env: Option<Bx>,
}

impl Panels {
    /// I rettangoli nell'ordine di [`PanelId::ALL`].
    pub fn rects(&self) -> [Option<Bx>; 6] {
        [Some(self.header), Some(self.cpu), Some(self.mem), Some(self.net), Some(self.io), self.env]
    }

    /// Il rettangolo del pannello, se si vede.
    pub fn rect(&self, p: PanelId) -> Option<Bx> {
        self.rects()[p.index()]
    }
}

/// `v` tra `lo` e `hi`; con `lo` maggiore di `hi` vince `lo`, come nel mockup.
fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    v.min(hi).max(lo)
}

/// Dà le righe `room` una per volta a ogni pannello a turno, fino ai limiti (REQ-120).
fn grow(sizes: &mut [i32; 4], limits: [i32; 4], mut room: i32) {
    while room > 0 {
        let mut grown = false;
        for i in 0..4 {
            if room > 0 && sizes[i] < limits[i] {
                sizes[i] += 1;
                room -= 1;
                grown = true;
            }
        }
        if !grown {
            return;
        }
    }
}

/// La disposizione dei pannelli in `w` x `h` con `env_vars` variabili d'ambiente (REQ-119, REQ-120).
pub fn panels(w: u16, h: u16, env_vars: usize) -> Panels {
    let (wi, hi) = (i32::from(w), i32::from(h));
    let hr = header_rows(w);
    let header = Bx::new(0, 0, wi, hr);
    let mut top = hr;
    let body = hi - KEY_ROWS - top;
    let env_want = (env_vars.max(1) as i32) + 2;
    let env_min = env_want.min(5);
    let (cpu, mem, net, io);
    if w >= 110 {
        let charts = clamp(body - env_min, 11, 16);
        let charts = clamp(body - env_want, charts, 24);
        let r1 = clamp(charts * 10 / 16, 5, 14);
        let r2 = clamp(charts - r1, 6, 10);
        let r1 = clamp(charts - r2, 5, 14);
        let left = wi / 2;
        cpu = Bx::new(0, top, left, r1);
        mem = Bx::new(left, top, wi - left, r1);
        net = Bx::new(0, top + r1, left, r2);
        io = Bx::new(left, top + r1, wi - left, r2);
        top += r1 + r2;
    } else {
        let mut sizes = [5, 4, 6, 6];
        grow(&mut sizes, [8, 5, 6, 6], body - env_min - 21);
        let used: i32 = sizes.iter().sum();
        grow(&mut sizes, [12, 9, 10, 10], body - env_want - used);
        cpu = Bx::new(0, top, wi, sizes[0]);
        mem = Bx::new(0, cpu.bottom(), wi, sizes[1]);
        net = Bx::new(0, mem.bottom(), wi, sizes[2]);
        io = Bx::new(0, net.bottom(), wi, sizes[3]);
        top = io.bottom();
    }
    let env_h = hi - KEY_ROWS - top;
    let env = (env_h >= 3).then(|| Bx::new(0, top, wi, env_h));
    Panels { header, cpu, mem, net, io, env }
}

/// La disposizione della vista di dettaglio del pannello `p` (REQ-134): il grafico in grande (non per
/// Container ed Env) e l'elenco sotto; per Env l'elenco occupa tutto lo spazio.
pub fn detail(w: u16, h: u16, p: PanelId) -> (Option<Bx>, Bx) {
    let (wi, hi) = (i32::from(w), i32::from(h));
    let top = header_rows(w);
    let bottom = hi - KEY_ROWS;
    if matches!(p, PanelId::Container | PanelId::Env) {
        return (None, Bx::new(0, top, wi, bottom - top));
    }
    let ch = clamp((bottom - top) * 2 / 5, 6, 18);
    (Some(Bx::new(0, top, wi, ch)), Bx::new(0, top + ch, wi, bottom - top - ch))
}

/// Il pannello selezionato che si vede: se non c'è più (terminale ristretto) quello più in basso, cioè quello
/// che finisce più in basso tra i visibili (Env è l'unico che può sparire ed è in fondo).
pub fn visible_selection(panels: &Panels, sel: PanelId) -> PanelId {
    if panels.rect(sel).is_some() {
        return sel;
    }
    let rects = panels.rects();
    let mut best = PanelId::Container;
    for p in PanelId::ALL {
        if let (Some(r), Some(b)) = (rects[p.index()], rects[best.index()])
            && r.bottom() > b.bottom()
        {
            best = p;
        }
    }
    best
}

fn span_offset(a0: i32, a1: i32, b0: i32, b1: i32) -> i32 {
    if b1 <= a0 {
        a0 - b1 + 1
    } else if b0 >= a1 {
        b0 - a1 + 1
    } else {
        0
    }
}

/// Il pannello più vicino a `from` nella direzione `(dx, dy)`, preferendo quelli allineati (REQ-133).
pub fn nearest(panels: &Panels, from: PanelId, dx: i32, dy: i32) -> Option<PanelId> {
    let rects = panels.rects();
    let c = rects[from.index()]?;
    let mut best: Option<(PanelId, i32)> = None;
    for p in PanelId::ALL {
        let Some(r) = rects[p.index()].filter(|r| p != from && r.w > 0 && r.h > 0) else { continue };
        let (gap, off) = if dx > 0 && r.x >= c.x + c.w {
            (r.x - (c.x + c.w), span_offset(c.y, c.bottom(), r.y, r.bottom()))
        } else if dx < 0 && r.x + r.w <= c.x {
            (c.x - (r.x + r.w), span_offset(c.y, c.bottom(), r.y, r.bottom()))
        } else if dy > 0 && r.y >= c.bottom() {
            (r.y - c.bottom(), span_offset(c.x, c.x + c.w, r.x, r.x + r.w))
        } else if dy < 0 && r.bottom() <= c.y {
            (c.y - r.bottom(), span_offset(c.x, c.x + c.w, r.x, r.x + r.w))
        } else {
            continue;
        };
        let score = gap + 4 * off;
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((p, score));
        }
    }
    best.map(|(p, _)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_120_wide_layout_heights() {
        // 120x40 con molte variabili: intestazione 3 + 4 righe, CPU|MEM 10, NET|IO 6 (preferite), Env il resto
        let p = panels(120, 40, 40);
        assert_eq!(p.header.h, 7);
        assert_eq!((p.cpu.h, p.net.h), (10, 6));
        assert_eq!(p.cpu.w + p.mem.w, 120);
        assert_eq!(p.env.unwrap().h, 40 - 2 - 7 - 16);
        // poche variabili: i pannelli salgono fino alla massima
        let p = panels(120, 60, 2);
        assert_eq!((p.cpu.h, p.net.h), (14, 10));
        assert_eq!(p.env.unwrap().h, 60 - 2 - 7 - 24);
    }

    #[test]
    fn req_120_narrow_layout_heights() {
        let p = panels(100, 50, 40);
        assert_eq!((p.cpu.h, p.mem.h, p.net.h, p.io.h), (8, 5, 6, 6));
        let p = panels(100, 80, 1);
        assert_eq!((p.cpu.h, p.mem.h, p.net.h, p.io.h), (12, 9, 10, 10));
        assert_eq!(p.env.unwrap().h, 80 - 2 - 7 - 41);
        // Env sparisce con meno di 3 righe
        assert!(panels(80, 24, 5).env.is_none());
    }

    #[test]
    fn req_133_nearest_prefers_aligned_panels() {
        let p = panels(120, 40, 5);
        assert_eq!(nearest(&p, PanelId::Cpu, 1, 0), Some(PanelId::Mem));
        assert_eq!(nearest(&p, PanelId::Mem, 0, 1), Some(PanelId::Io));
        assert_eq!(nearest(&p, PanelId::Io, 0, -1), Some(PanelId::Mem));
        assert_eq!(nearest(&p, PanelId::Container, 0, -1), None);
        assert_eq!(nearest(&p, PanelId::Net, -1, 0), None);
    }
}
