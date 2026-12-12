//! Dónde va cada widget en la rejilla de 12 columnas, con widgets de una a tres filas de alto.
//!
//! [`pack`] los coloca en su orden (cada uno en el primer sitio donde cabe después del anterior),
//! [`stretch`] hace crecer a los que tienen hueco a la derecha o debajo para que no queden zonas
//! negras, y [`free_runs`] dice qué queda libre, para enseñarlo y soltar ahí al personalizar.

/// Columnas de la rejilla.
pub const GRID_COLS: u16 = 12;
/// Filas que puede ocupar un widget.
pub const MAX_WIDGET_ROWS: u16 = 3;

/// El sitio de un widget: columna y fila donde empieza, y cuántas ocupa de cada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub col: u16,
    pub row: u16,
    pub span: u16,
    pub rows: u16,
}

impl Placed {
    pub fn end_col(&self) -> u16 {
        self.col + self.span
    }
    pub fn end_row(&self) -> u16 {
        self.row + self.rows
    }
}

/// Un trozo libre de una fila. `before` es el widget que va detrás (`None`: al final del tablero).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeRun {
    pub col: u16,
    pub row: u16,
    pub span: u16,
    pub before: Option<usize>,
}

#[derive(Default)]
struct Cells(Vec<[bool; GRID_COLS as usize]>);

impl Cells {
    fn of(placed: &[Placed]) -> Self {
        let mut c = Self::default();
        placed.iter().for_each(|x| c.take(*x));
        c
    }
    fn free(&self, x: Placed) -> bool {
        x.end_col() <= GRID_COLS && (x.row..x.end_row()).all(|r| self.0.get(r as usize).is_none_or(|row| (x.col..x.end_col()).all(|c| !row[c as usize])))
    }
    fn take(&mut self, x: Placed) {
        if self.0.len() < x.end_row() as usize {
            self.0.resize(x.end_row() as usize, [false; GRID_COLS as usize]);
        }
        for r in x.row..x.end_row() {
            for c in x.col..x.end_col() {
                self.0[r as usize][c as usize] = true;
            }
        }
    }
}

/// Coloca los widgets (`(columnas, filas)`) en su orden.
pub fn pack(items: &[(u16, u16)]) -> Vec<Placed> {
    let mut cells = Cells::default();
    let (mut row, mut col) = (0u16, 0u16);
    items
        .iter()
        .map(|&(span, rows)| {
            let (span, rows) = (span.clamp(1, GRID_COLS), rows.clamp(1, MAX_WIDGET_ROWS));
            let at = loop {
                let at = Placed { col, row, span, rows };
                if cells.free(at) {
                    break at;
                }
                col += 1;
                if col + span > GRID_COLS {
                    (row, col) = (row + 1, 0);
                }
            };
            cells.take(at);
            col = at.end_col();
            if col >= GRID_COLS {
                (row, col) = (row + 1, 0);
            }
            at
        })
        .collect()
}

/// Hace crecer cada widget hasta su vecino o el borde, primero a lo ancho y después hacia abajo.
pub fn stretch(placed: &mut [Placed]) {
    let mut cells = Cells::of(placed);
    let last = placed.iter().map(Placed::end_row).max().unwrap_or(0);
    for x in placed.iter_mut() {
        loop {
            let next = Placed { col: x.end_col(), span: 1, ..*x };
            if !cells.free(next) {
                break;
            }
            cells.take(next);
            x.span += 1;
        }
    }
    for x in placed.iter_mut() {
        while x.end_row() < last {
            let next = Placed { row: x.end_row(), rows: 1, ..*x };
            if !cells.free(next) {
                break;
            }
            cells.take(next);
            x.rows += 1;
        }
    }
}

/// Lo que queda libre entre los widgets y, siempre, un sitio al final donde soltar o añadir.
pub fn free_runs(placed: &[Placed]) -> Vec<FreeRun> {
    let cells = Cells::of(placed);
    let next_of = |row: u16, col: u16| placed.iter().position(|x| (x.row, x.col) > (row, col));
    let mut out = Vec::new();
    for (r, row) in cells.0.iter().enumerate() {
        let mut c = 0;
        while c < GRID_COLS as usize {
            if row[c] {
                c += 1;
                continue;
            }
            let start = c;
            while c < GRID_COLS as usize && !row[c] {
                c += 1;
            }
            out.push(FreeRun { col: start as u16, row: r as u16, span: (c - start) as u16, before: next_of(r as u16, start as u16) });
        }
    }
    if !out.iter().any(|x| x.before.is_none() && x.span >= 3) {
        out.push(FreeRun { col: 0, row: cells.0.len() as u16, span: GRID_COLS, before: None });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(v: &[Placed]) -> Vec<(u16, u16, u16, u16)> {
        v.iter().map(|x| (x.row, x.col, x.span, x.rows)).collect()
    }

    #[test]
    fn one_row_widgets_flow_like_text_and_fill_their_row() {
        let mut v = pack(&[(4, 1), (6, 1), (8, 1)]);
        assert_eq!(boxes(&v), [(0, 0, 4, 1), (0, 4, 6, 1), (1, 0, 8, 1)]);
        assert_eq!(free_runs(&v), [FreeRun { col: 10, row: 0, span: 2, before: Some(2) }, FreeRun { col: 8, row: 1, span: 4, before: None }]);
        stretch(&mut v);
        assert_eq!(boxes(&v), [(0, 0, 4, 1), (0, 4, 8, 1), (1, 0, 12, 1)]);
        assert_eq!(free_runs(&v), [FreeRun { col: 0, row: 2, span: 12, before: None }]);
    }

    #[test]
    fn a_tall_widget_keeps_neighbours_at_its_side() {
        // El feed de dos filas, con las campañas y los resultados apilados a su lado.
        let v = pack(&[(12, 1), (4, 2), (8, 1), (8, 1), (6, 1)]);
        assert_eq!(boxes(&v), [(0, 0, 12, 1), (1, 0, 4, 2), (1, 4, 8, 1), (2, 4, 8, 1), (3, 0, 6, 1)]);
        // Con un solo vecino, este crece hasta abajo en vez de dejar un hueco.
        let mut v = pack(&[(4, 3), (8, 1)]);
        stretch(&mut v);
        assert_eq!(boxes(&v), [(0, 0, 4, 3), (0, 4, 8, 3)]);
    }

    #[test]
    fn widgets_never_overlap() {
        let sizes = [3u16, 4, 6, 8, 12];
        let mut seed = 7u32;
        for _ in 0..300 {
            let items: Vec<(u16, u16)> = (0..9)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (sizes[(seed >> 16) as usize % 5], 1 + (seed >> 20) as u16 % 3)
                })
                .collect();
            for grown in [false, true] {
                let mut v = pack(&items);
                if grown {
                    stretch(&mut v);
                }
                let mut seen = std::collections::HashSet::new();
                for x in &v {
                    assert!(x.end_col() <= GRID_COLS, "{items:?}");
                    for r in x.row..x.end_row() {
                        for c in x.col..x.end_col() {
                            assert!(seen.insert((r, c)), "dos widgets en ({r},{c}): {items:?}");
                        }
                    }
                }
            }
        }
        assert_eq!(free_runs(&[]), [FreeRun { col: 0, row: 0, span: 12, before: None }]);
    }
}
