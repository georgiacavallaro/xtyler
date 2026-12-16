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

/// Operações num único eixo. `a`/`b` são o início e o fim da região,
/// `n` o número de células. "Âncora no início" = esquerda/topo.
fn shrink_axis(a: f64, b: f64, n: f64, anchor_start: bool, cycle: bool) -> (f64, f64) {
    let len = b - a;
    if anchor_start {
        if a > EPS {
            // Ainda não está encostada: encosta mantendo o tamanho.
            (0.0, len)
        } else if len > 1.0 + EPS {
            (0.0, b - 1.0)
        } else if cycle {
            (0.0, n)
        } else {
            (a, b)
        }
    } else if b < n - EPS {
        (n - len, n)
    } else if len > 1.0 + EPS {
        (a + 1.0, n)
    } else if cycle {
        (0.0, n)
    } else {
        (a, b)
    }
}

fn grow_axis(a: f64, b: f64, n: f64, anchor_start: bool, cycle: bool) -> (f64, f64) {
    let len = b - a;
    if anchor_start {
        if a > EPS {
            (0.0, len)
        } else if b < n - EPS {
            (0.0, b + 1.0)
        } else if cycle {
            (0.0, 1.0)
        } else {
            (a, b)
        }
    } else if b < n - EPS {
        (n - len, n)
    } else if a > EPS {
        (a - 1.0, n)
    } else if cycle {
        (n - 1.0, n)
    } else {
        (a, b)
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

/// Super+seta: a janela fica presa no lado `dir` e perde uma célula do lado oposto.
pub fn shrink(s: Span, dir: Dir, cols: u32, rows: u32, cycle: bool) -> Span {
    let (c, r) = (cols as f64, rows as f64);
    match dir {
        Dir::Left => {
            let (c0, c1) = shrink_axis(s.c0, s.c1, c, true, cycle);
            Span { c0, c1, ..s }
        }
        Dir::Right => {
            let (c0, c1) = shrink_axis(s.c0, s.c1, c, false, cycle);
            Span { c0, c1, ..s }
        }
        Dir::Up => {
            let (r0, r1) = shrink_axis(s.r0, s.r1, r, true, cycle);
            Span { r0, r1, ..s }
        }
        Dir::Down => {
            let (r0, r1) = shrink_axis(s.r0, s.r1, r, false, cycle);
            Span { r0, r1, ..s }
        }
    }
}

/// O inverso: a janela fica presa no lado `dir` e ganha uma célula do lado oposto.
pub fn grow(s: Span, dir: Dir, cols: u32, rows: u32, cycle: bool) -> Span {
    let (c, r) = (cols as f64, rows as f64);
    match dir {
        Dir::Left => {
            let (c0, c1) = grow_axis(s.c0, s.c1, c, true, cycle);
            Span { c0, c1, ..s }
        }
        Dir::Right => {
            let (c0, c1) = grow_axis(s.c0, s.c1, c, false, cycle);
            Span { c0, c1, ..s }
        }
        Dir::Up => {
            let (r0, r1) = grow_axis(s.r0, s.r1, r, true, cycle);
            Span { r0, r1, ..s }
        }
        Dir::Down => {
            let (r0, r1) = grow_axis(s.r0, s.r1, r, false, cycle);
            Span { r0, r1, ..s }
        }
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
    fn shrink_left_from_full() {
        let s = grid().full();
        let s = shrink(s, Dir::Left, 6, 6, true);
        assert_eq!(s, Span::new(0.0, 5.0, 0.0, 6.0));
        let s = shrink(s, Dir::Left, 6, 6, true);
        assert_eq!(s, Span::new(0.0, 4.0, 0.0, 6.0));
    }

    #[test]
    fn shrink_cycles_back_to_full() {
        let s = Span::new(0.0, 1.0, 0.0, 6.0);
        assert_eq!(
            shrink(s, Dir::Left, 6, 6, true),
            Span::new(0.0, 6.0, 0.0, 6.0)
        );
        assert_eq!(shrink(s, Dir::Left, 6, 6, false), s);
    }

    #[test]
    fn shrink_right_anchors_right() {
        let s = Span::new(0.0, 3.0, 0.0, 6.0);
        // Primeiro encosta à direita mantendo a largura...
        let s = shrink(s, Dir::Right, 6, 6, true);
        assert_eq!(s, Span::new(3.0, 6.0, 0.0, 6.0));
        // ...depois encolhe da esquerda para a direita.
        let s = shrink(s, Dir::Right, 6, 6, true);
        assert_eq!(s, Span::new(4.0, 6.0, 0.0, 6.0));
    }

    #[test]
    fn shrink_up_and_down_keep_columns() {
        let s = Span::new(0.0, 3.0, 0.0, 6.0);
        let s = shrink(s, Dir::Up, 6, 6, true);
        assert_eq!(s, Span::new(0.0, 3.0, 0.0, 5.0));
        let s = shrink(s, Dir::Down, 6, 6, true);
        assert_eq!(s, Span::new(0.0, 3.0, 1.0, 6.0));
        let s = shrink(s, Dir::Down, 6, 6, true);
        assert_eq!(s, Span::new(0.0, 3.0, 2.0, 6.0));
    }

    #[test]
    fn grow_and_shift() {
        let s = Span::new(0.0, 2.0, 0.0, 6.0);
        assert_eq!(
            grow(s, Dir::Left, 6, 6, true),
            Span::new(0.0, 3.0, 0.0, 6.0)
        );
        let s = Span::new(4.0, 6.0, 0.0, 6.0);
        assert_eq!(
            grow(s, Dir::Right, 6, 6, true),
            Span::new(3.0, 6.0, 0.0, 6.0)
        );
        assert_eq!(shift(s, Dir::Right, 6, 6), s);
        assert_eq!(shift(s, Dir::Left, 6, 6), Span::new(3.0, 5.0, 0.0, 6.0));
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
