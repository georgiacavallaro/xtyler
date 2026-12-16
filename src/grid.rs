//! Matemática da grade: sem nenhuma dependência do X11, para poder ser testada.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 > x0 && y1 > y0 {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    /// Encolhe o retângulo pelas margens (topo, baixo, esquerda, direita).
    pub fn inset(&self, top: i32, bottom: i32, left: i32, right: i32) -> Rect {
        Rect::new(
            self.x + left,
            self.y + top,
            (self.w - left - right).max(1),
            (self.h - top - bottom).max(1),
        )
    }
}

/// Região da grade em células: colunas [c0, c1) e linhas [r0, r1).
/// Usa f64 para que o auto-tiling possa dividir uma região em frações
/// quando há mais janelas do que células.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub c0: f64,
    pub c1: f64,
    pub r0: f64,
    pub r1: f64,
}

impl Span {
    pub fn new(c0: f64, c1: f64, r0: f64, r1: f64) -> Self {
        Span { c0, c1, r0, r1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

pub struct Grid {
    /// Área útil (monitor ∩ área de trabalho, já descontadas as margens externas).
    pub area: Rect,
    pub cols: u32,
    pub rows: u32,
    /// Espaço entre janelas vizinhas, em pixels.
    pub gap: i32,
}

const EPS: f64 = 1e-6;

impl Grid {
    fn col_line(&self, c: f64) -> f64 {
        self.area.x as f64 + c * self.area.w as f64 / self.cols as f64
    }

    fn row_line(&self, r: f64) -> f64 {
        self.area.y as f64 + r * self.area.h as f64 / self.rows as f64
    }

    /// Retângulo em pixels de uma região da grade. Bordas internas recebem
    /// metade do espaçamento de cada lado, de modo que duas janelas vizinhas
    /// fiquem separadas por exatamente `gap` pixels.
    pub fn rect(&self, s: Span) -> Rect {
        let half = self.gap as f64 / 2.0;
        let (cols, rows) = (self.cols as f64, self.rows as f64);
        let x0 = self.col_line(s.c0) + if s.c0 > EPS { half } else { 0.0 };
        let x1 = self.col_line(s.c1) - if s.c1 < cols - EPS { half } else { 0.0 };
        let y0 = self.row_line(s.r0) + if s.r0 > EPS { half } else { 0.0 };
        let y1 = self.row_line(s.r1) - if s.r1 < rows - EPS { half } else { 0.0 };
        let (x0, x1, y0, y1) = (
            x0.round() as i32,
            x1.round() as i32,
            y0.round() as i32,
            y1.round() as i32,
        );
        Rect::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1))
    }

    /// Converte a geometria atual de uma janela na região de células mais próxima.
    pub fn snap(&self, r: &Rect) -> Span {
        let cw = self.area.w as f64 / self.cols as f64;
        let ch = self.area.h as f64 / self.rows as f64;
        let snap1 = |v: i32, origin: i32, size: f64, n: u32| -> f64 {
            (((v - origin) as f64 / size).round()).clamp(0.0, n as f64)
        };
        let mut c0 = snap1(r.x, self.area.x, cw, self.cols);
        let mut c1 = snap1(r.right(), self.area.x, cw, self.cols);
        let mut r0 = snap1(r.y, self.area.y, ch, self.rows);
        let mut r1 = snap1(r.bottom(), self.area.y, ch, self.rows);
        if c1 <= c0 {
            if c0 >= self.cols as f64 {
                c0 = self.cols as f64 - 1.0;
            }
            c1 = c0 + 1.0;
        }
        if r1 <= r0 {
            if r0 >= self.rows as f64 {
                r0 = self.rows as f64 - 1.0;
            }
            r1 = r0 + 1.0;
        }
        Span::new(c0, c1, r0, r1)
    }

    pub fn full(&self) -> Span {
        Span::new(0.0, self.cols as f64, 0.0, self.rows as f64)
    }
}

/// Reduzir: a borda *oposta* à seta anda uma célula na direção da seta
/// (Super+← traz a borda direita para a esquerda). A janela não sai do lugar.
/// Devolve `None` se a janela já tem só 1 célula nesse eixo.
pub fn shrink(s: Span, dir: Dir) -> Option<Span> {
    let can = |a: f64, b: f64| b - a > 1.0 + EPS;
    match dir {
        Dir::Left if can(s.c0, s.c1) => Some(Span {
            c1: s.c1 - 1.0,
            ..s
        }),
        Dir::Right if can(s.c0, s.c1) => Some(Span {
            c0: s.c0 + 1.0,
            ..s
        }),
        Dir::Up if can(s.r0, s.r1) => Some(Span {
            r1: s.r1 - 1.0,
            ..s
        }),
        Dir::Down if can(s.r0, s.r1) => Some(Span {
            r0: s.r0 + 1.0,
            ..s
        }),
        _ => None,
    }
}

/// Aumentar: a borda *do lado* da seta anda uma célula na direção da seta
/// (Super+Ctrl+→ leva a borda direita para a direita).
pub fn grow(s: Span, dir: Dir, cols: u32, rows: u32) -> Span {
    let (c, r) = (cols as f64, rows as f64);
    match dir {
        Dir::Left => Span {
            c0: (s.c0 - 1.0).max(0.0),
            ..s
        },
        Dir::Right => Span {
            c1: (s.c1 + 1.0).min(c),
            ..s
        },
        Dir::Up => Span {
            r0: (s.r0 - 1.0).max(0.0),
            ..s
        },
        Dir::Down => Span {
            r1: (s.r1 + 1.0).min(r),
            ..s
        },
    }
}

/// Ocupa o eixo inteiro da direção (largura toda para ←/→, altura toda para ↑/↓).
pub fn full_axis(s: Span, dir: Dir, cols: u32, rows: u32) -> Span {
    match dir {
        Dir::Left | Dir::Right => Span {
            c0: 0.0,
            c1: cols as f64,
            ..s
        },
        Dir::Up | Dir::Down => Span {
            r0: 0.0,
            r1: rows as f64,
            ..s
        },
    }
}

fn move_axis(a: f64, b: f64, n: f64, forward: bool) -> (f64, f64) {
    if forward {
        let d = 1.0f64.min(n - b);
        (a + d, b + d)
    } else {
        let d = 1.0f64.min(a);
        (a - d, b - d)
    }
}

/// Move a janela uma célula na direção, mantendo o tamanho.
pub fn shift(s: Span, dir: Dir, cols: u32, rows: u32) -> Span {
    let (c, r) = (cols as f64, rows as f64);
    match dir {
        Dir::Left => {
            let (c0, c1) = move_axis(s.c0, s.c1, c, false);
            Span { c0, c1, ..s }
        }
        Dir::Right => {
            let (c0, c1) = move_axis(s.c0, s.c1, c, true);
            Span { c0, c1, ..s }
        }
        Dir::Up => {
            let (r0, r1) = move_axis(s.r0, s.r1, r, false);
            Span { r0, r1, ..s }
        }
        Dir::Down => {
            let (r0, r1) = move_axis(s.r0, s.r1, r, true);
            Span { r0, r1, ..s }
        }
    }
}

impl Grid {
    /// O espaço livre ao redor de `pin`, dividido em retângulos de duas
    /// formas: com as faixas laterais na altura toda (e as de cima/baixo só
    /// na largura de `pin`) ou com as de cima/baixo na largura toda.
    pub fn complement(&self, pin: Span) -> [Vec<Span>; 2] {
        let (c, r) = (self.cols as f64, self.rows as f64);
        let keep = |v: [Span; 4]| -> Vec<Span> {
            v.into_iter()
                .filter(|s| s.c1 - s.c0 > EPS && s.r1 - s.r0 > EPS)
                .collect()
        };
        let vertical = keep([
            Span::new(0.0, pin.c0, 0.0, r),
            Span::new(pin.c1, c, 0.0, r),
            Span::new(pin.c0, pin.c1, 0.0, pin.r0),
            Span::new(pin.c0, pin.c1, pin.r1, r),
        ]);
        let horizontal = keep([
            Span::new(0.0, c, 0.0, pin.r0),
            Span::new(0.0, c, pin.r1, r),
            Span::new(0.0, pin.c0, pin.r0, pin.r1),
            Span::new(pin.c1, c, pin.r0, pin.r1),
        ]);
        [vertical, horizontal]
    }

    pub fn area(&self, s: Span) -> i64 {
        let px = self.rect(s);
        px.w as i64 * px.h as i64
    }

    /// Distribui `n` janelas nos retângulos de `regions`: usa os maiores
    /// (no máximo `n`) e dá mais janelas aos maiores. Devolve as posições.
    pub fn fill(&self, regions: &[Span], n: usize) -> Vec<Span> {
        let mut regions = regions.to_vec();
        regions.sort_by_key(|s| std::cmp::Reverse(self.area(*s)));
        regions.truncate(n);
        if regions.is_empty() {
            return vec![];
        }
        let mut counts = vec![1usize; regions.len()];
        for _ in regions.len()..n {
            // Próxima janela vai para a região com mais área por janela.
            let i = (0..regions.len())
                .max_by(|&a, &b| {
                    let fa = self.area(regions[a]) as f64 / counts[a] as f64;
                    let fb = self.area(regions[b]) as f64 / counts[b] as f64;
                    fa.total_cmp(&fb)
                })
                .unwrap();
            counts[i] += 1;
        }
        regions
            .iter()
            .zip(counts)
            .flat_map(|(r, k)| self.split_region(*r, k))
            .collect()
    }

    /// Divide uma região em `n` partes ao longo do seu lado mais comprido.
    pub fn split_region(&self, region: Span, n: usize) -> Vec<Span> {
        let px = self.rect(region);
        if px.w >= px.h {
            split(region.c0, region.c1, n)
                .into_iter()
                .map(|(a, b)| Span::new(a, b, region.r0, region.r1))
                .collect()
        } else {
            split(region.r0, region.r1, n)
                .into_iter()
                .map(|(a, b)| Span::new(region.c0, region.c1, a, b))
                .collect()
        }
    }
}

/// Divide o intervalo de células [a, b) em `n` partes. Se couber, as partes
/// ficam alinhadas à grade (as primeiras recebem a célula que sobrar);
/// senão, divide em frações iguais.
pub fn split(a: f64, b: f64, n: usize) -> Vec<(f64, f64)> {
    if n == 0 {
        return vec![];
    }
    let len = b - a;
    let cells = len.round() as usize;
    let mut out = Vec::with_capacity(n);
    if (len - cells as f64).abs() < EPS && n <= cells {
        let base = cells / n;
        let extra = cells % n;
        let mut pos = a;
        for i in 0..n {
            let size = (base + usize::from(i < extra)) as f64;
            out.push((pos, pos + size));
            pos += size;
        }
    } else {
        let step = len / n as f64;
        for i in 0..n {
            out.push((a + step * i as f64, a + step * (i + 1) as f64));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Grid {
        Grid {
            area: Rect::new(0, 0, 1200, 600),
            cols: 6,
            rows: 6,
            gap: 10,
        }
    }

    #[test]
    fn shrink_keeps_window_in_place() {
        // Janela no meio: colunas 1..5, linhas 1..5.
        let s = Span::new(1.0, 5.0, 1.0, 5.0);
        assert_eq!(shrink(s, Dir::Left), Some(Span::new(1.0, 4.0, 1.0, 5.0)));
        assert_eq!(shrink(s, Dir::Right), Some(Span::new(2.0, 5.0, 1.0, 5.0)));
        assert_eq!(shrink(s, Dir::Up), Some(Span::new(1.0, 5.0, 1.0, 4.0)));
        assert_eq!(shrink(s, Dir::Down), Some(Span::new(1.0, 5.0, 2.0, 5.0)));
    }

    #[test]
    fn shrink_stops_at_one_cell() {
        let s = Span::new(2.0, 3.0, 0.0, 6.0);
        assert_eq!(shrink(s, Dir::Left), None);
        assert_eq!(shrink(s, Dir::Right), None);
        assert_eq!(full_axis(s, Dir::Left, 6, 6), Span::new(0.0, 6.0, 0.0, 6.0));
    }

    #[test]
    fn grow_moves_edge_towards_arrow() {
        let s = Span::new(2.0, 4.0, 2.0, 4.0);
        assert_eq!(grow(s, Dir::Left, 6, 6), Span::new(1.0, 4.0, 2.0, 4.0));
        assert_eq!(grow(s, Dir::Right, 6, 6), Span::new(2.0, 5.0, 2.0, 4.0));
        assert_eq!(grow(s, Dir::Up, 6, 6), Span::new(2.0, 4.0, 1.0, 4.0));
        assert_eq!(grow(s, Dir::Down, 6, 6), Span::new(2.0, 4.0, 2.0, 5.0));
        let edge = Span::new(0.0, 6.0, 0.0, 6.0);
        assert_eq!(grow(edge, Dir::Left, 6, 6), edge);
    }

    #[test]
    fn shift_moves_one_cell() {
        let s = Span::new(4.0, 6.0, 0.0, 6.0);
        assert_eq!(shift(s, Dir::Right, 6, 6), s);
        assert_eq!(shift(s, Dir::Left, 6, 6), Span::new(3.0, 5.0, 0.0, 6.0));
    }

    #[test]
    fn complement_and_fill() {
        let g = grid();
        // Janela no canto inferior direito, colunas 3..5, linhas 3..6.
        let pin = Span::new(3.0, 5.0, 3.0, 6.0);
        let [v, h] = g.complement(pin);
        assert_eq!(v.len(), 3); // esquerda, direita, acima
        assert_eq!(h.len(), 3); // acima, esquerda, direita
        // Com 3 janelas, todo o espaço livre é ocupado.
        let placed = g.fill(&v, 3);
        assert_eq!(placed.len(), 3);
        let cells: f64 = placed.iter().map(|s| (s.c1 - s.c0) * (s.r1 - s.r0)).sum();
        assert_eq!(cells, 36.0 - 6.0);
        // Com 5 janelas, as regiões maiores recebem mais janelas.
        assert_eq!(g.fill(&v, 5).len(), 5);
        assert!(g.complement(g.full())[0].is_empty());
    }

    #[test]
    fn rect_has_gaps_between_neighbours() {
        let g = grid();
        let left = g.rect(Span::new(0.0, 3.0, 0.0, 6.0));
        let right = g.rect(Span::new(3.0, 6.0, 0.0, 6.0));
        assert_eq!(left, Rect::new(0, 0, 595, 600));
        assert_eq!(right, Rect::new(605, 0, 595, 600));
        assert_eq!(right.x - left.right(), 10);
    }

    #[test]
    fn snap_roundtrip() {
        let g = grid();
        for s in [
            Span::new(0.0, 3.0, 0.0, 6.0),
            Span::new(2.0, 5.0, 1.0, 4.0),
            g.full(),
        ] {
            assert_eq!(g.snap(&g.rect(s)), s);
        }
    }

    #[test]
    fn split_cells() {
        assert_eq!(
            split(0.0, 6.0, 4),
            vec![(0.0, 2.0), (2.0, 4.0), (4.0, 5.0), (5.0, 6.0)]
        );
        let f = split(0.0, 2.0, 4);
        assert_eq!(f.len(), 4);
        assert!((f[3].1 - 2.0).abs() < 1e-9);
    }
}
