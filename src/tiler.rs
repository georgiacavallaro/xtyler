//! Ações sobre janelas: redimensionar na grade e auto-tiling.

use crate::actions::Action;
use crate::config::{Config, Layout};
use crate::grid::{self, Grid, Rect, Span};
use crate::x::{Monitor, Res, X};
use std::collections::{HashMap, HashSet};
use x11rb::protocol::xproto::Window;

pub struct Tiler {
    pub x: X,
    pub cfg: Config,
    /// Janelas que o usuário tirou do auto-tiling (toggle-float).
    pub floating: HashSet<Window>,
    /// Janelas que o usuário ajustou com o auto-tiling ligado, com a região
    /// escolhida (a mais recente por último). Em cada monitor, a última
    /// ajustada fica onde está e as outras ocupam o espaço que sobra.
    pub pins: Vec<(Window, Span)>,
    /// Ordem das janelas no layout (a primeira é a principal). Trocar duas
    /// janelas de lugar troca a posição delas aqui.
    pub order: Vec<Window>,
    /// Último lugar em que o auto-tiling colocou cada janela.
    pub assigned: HashMap<Window, Rect>,
}

impl Tiler {
    pub fn new(x: X, cfg: Config) -> Self {
        Tiler {
            x,
            cfg,
            floating: HashSet::new(),
            pins: vec![],
            order: vec![],
            assigned: HashMap::new(),
        }
    }

    fn monitor_for(&self, monitors: &[Monitor], r: &Rect) -> usize {
        let (cx, cy) = r.center();
        if let Some(i) = monitors.iter().position(|m| m.rect.contains(cx, cy)) {
            return i;
        }
        // Centro fora de qualquer monitor: escolhe o de maior interseção.
        monitors
            .iter()
            .enumerate()
            .max_by_key(|(_, m)| {
                m.rect
                    .intersect(r)
                    .map(|i| i.w as i64 * i.h as i64)
                    .unwrap_or(0)
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    /// Grade do monitor: (monitor ∩ área de trabalho) menos as margens.
    fn grid_for(&self, mon: &Monitor, workarea: Option<Rect>) -> Grid {
        let mut area = mon.rect;
        if self.cfg.screen.use_workarea
            && let Some(wa) = workarea
        {
            area = area.intersect(&wa).unwrap_or(area);
        }
        let (t, b, l, r) = self.cfg.gaps.outer_sides();
        let (cols, rows) = self.cfg.grid_for(&mon.name);
        Grid {
            area: area.inset(t, b, l, r),
            cols,
            rows,
            gap: self.cfg.gaps.inner,
        }
    }

    pub fn run(&mut self, action: Action) -> Res<()> {
        match action {
            Action::Shrink(_) | Action::Grow(_) | Action::Move(_) | Action::Maximize => {
                self.resize_active(action)?
            }
            Action::Retile => {
                // Recomeça do zero: esquece os ajustes manuais.
                self.pins.clear();
                self.retile()?
            }
            Action::ToggleAutotile => {
                self.cfg.autotile.enabled = !self.cfg.autotile.enabled;
                self.pins.clear();
                let state = if self.cfg.autotile.enabled {
                    "ligado"
                } else {
                    "desligado"
                };
                eprintln!("xtyler: auto-tiling {state}");
                notify(&format!("Auto-tiling {state}"));
                if self.cfg.autotile.enabled {
                    self.pin_active_as_is()?;
                    self.retile()?;
                }
            }
            Action::ToggleFloat => {
                if let Some(w) = self.x.active_window()? {
                    if !self.floating.remove(&w) {
                        self.floating.insert(w);
                        self.pins.retain(|(p, _)| *p != w);
                    }
                    if self.cfg.autotile.enabled {
                        self.retile()?;
                    }
                }
            }
            Action::ReloadConfig => {} // tratado pelo daemon
        }
        self.x.flush()
    }

    fn pin(&mut self, win: Window, span: Span) {
        self.pins.retain(|(w, _)| *w != win);
        self.pins.push((win, span));
    }

    /// Ao ligar o auto-tiling, a janela ativa fica do jeito que está (a não
    /// ser que ocupe a tela toda) e as outras se ajeitam ao redor dela.
    fn pin_active_as_is(&mut self) -> Res<()> {
        let Some(win) = self.x.active_window()? else {
            return Ok(());
        };
        if !self.tileable_windows()?.contains(&win) || self.x_is_maximized(win) {
            return Ok(());
        }
        let monitors = self.x.monitors()?;
        let current = self.x.visible_geometry(win)?;
        let g = self.grid_for(
            &monitors[self.monitor_for(&monitors, &current)],
            self.x.workarea()?,
        );
        let span = g.snap(&current);
        if !g.complement(span)[0].is_empty() {
            self.pin(win, span);
        }
        Ok(())
    }

    fn x_is_maximized(&self, win: Window) -> bool {
        let a = &self.x.atoms;
        self.x.wm_state(win).is_ok_and(|st| {
            st.contains(&a._NET_WM_STATE_FULLSCREEN)
                || (st.contains(&a._NET_WM_STATE_MAXIMIZED_VERT)
                    && st.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ))
        })
    }

    fn resize_active(&mut self, action: Action) -> Res<()> {
        let Some(win) = self.x.active_window()? else {
            return Ok(());
        };
        if !self.is_regular(win)? {
            return Ok(());
        }
        let monitors = self.x.monitors()?;
        let current = self.x.visible_geometry(win)?;
        let g = self.grid_for(
            &monitors[self.monitor_for(&monitors, &current)],
            self.x.workarea()?,
        );
        let (cols, rows, cycle) = (g.cols, g.rows, self.cfg.grid.cycle);
        let autotile = self.cfg.autotile.enabled && self.tileable_windows()?.contains(&win);

        let pinned = self.pins.iter().find(|(w, _)| *w == win).map(|(_, s)| *s);
        let span = match pinned {
            Some(s) if autotile => s,
            _ if self.x_is_maximized(win) => g.full(),
            _ => g.snap(&current),
        };

        let new = match action {
            Action::Shrink(d) => {
                // Se a janela já está no mínimo (1 célula, ou o menor tamanho
                // que o programa aceita), volta a ocupar o eixo inteiro.
                let lim = self.x.size_limits(win);
                let fits = |s: Span| {
                    let r = g.rect(s);
                    match d {
                        grid::Dir::Left | grid::Dir::Right => r.w >= lim.min_w,
                        grid::Dir::Up | grid::Dir::Down => r.h >= lim.min_h,
                    }
                };
                match grid::shrink(span, d) {
                    Some(n) if fits(n) => n,
                    _ if cycle => grid::full_axis(span, d, cols, rows),
                    _ => span,
                }
            }
            Action::Grow(d) => grid::grow(span, d, cols, rows),
            Action::Move(d) => grid::shift(span, d, cols, rows),
            Action::Maximize => g.full(),
            _ => unreachable!(),
        };
        debug!("{}: {:?} -> {:?}", action.name(), span, new);

        if autotile {
            // As outras janelas se adaptam ao novo tamanho desta.
            self.pin(win, new);
            self.retile()
        } else {
            self.x.place(win, g.rect(new))
        }
    }

    /// Janela "normal": não é painel, desktop, diálogo, menu etc.
    fn is_regular(&self, win: Window) -> Res<bool> {
        let types = self.x.window_types(win)?;
        if !types.is_empty() && !types.contains(&self.x.atoms._NET_WM_WINDOW_TYPE_NORMAL) {
            return Ok(false);
        }
        Ok(true)
    }

    /// Janelas que participam do auto-tiling, na ordem em que foram abertas.
    pub fn tileable_windows(&self) -> Res<Vec<Window>> {
        let a = &self.x.atoms;
        let desk = self.x.current_desktop()?;
        let mut out = vec![];
        for w in self.x.client_list()? {
            // A janela pode ter fechado no meio do caminho: ignora erros.
            let ok =
                (|| -> Res<bool> {
                    if self.floating.contains(&w)
                        || !self.is_regular(w)?
                        || self.x.transient_for(w)?.is_some()
                    {
                        return Ok(false);
                    }
                    match self.x.window_desktop(w)? {
                        Some(d) if d == desk => {}
                        _ => return Ok(false), // outra área de trabalho ou "fixa em todas"
                    }
                    let state = self.x.wm_state(w)?;
                    for s in [
                        a._NET_WM_STATE_HIDDEN,
                        a._NET_WM_STATE_SKIP_TASKBAR,
                        a._NET_WM_STATE_MODAL,
                        a._NET_WM_STATE_FULLSCREEN,
                    ] {
                        if state.contains(&s) {
                            return Ok(false);
                        }
                    }
                    let (inst, class) = self.x.wm_class(w)?;
                    let excluded =
                        self.cfg.autotile.exclude.iter().any(|e| {
                            e.eq_ignore_ascii_case(&inst) || e.eq_ignore_ascii_case(&class)
                        });
                    Ok(!excluded)
                })()
                .unwrap_or(false);
            if ok {
                out.push(w);
            }
        }
        Ok(out)
    }

    pub fn retile(&mut self) -> Res<()> {
        let mut windows = self.tileable_windows()?;
        // Ordem combinada (trocas feitas pelo usuário); janelas novas no fim.
        windows.sort_by_key(|w| self.order.iter().position(|o| o == w).unwrap_or(usize::MAX));
        self.order = windows.clone();
        debug!("retile: {} janela(s)", windows.len());
        let monitors = self.x.monitors()?;
        let workarea = self.x.workarea()?;
        let mut per_monitor: Vec<Vec<Window>> = vec![vec![]; monitors.len()];
        // Onde cada janela "mora": o lugar que o auto-tiling deu a ela (não
        // onde ela está agora, que pode ser no meio de um arraste) ou, para
        // janelas novas, a posição atual.
        let mut geom = HashMap::new();
        for w in windows {
            let r = match self.assigned.get(&w) {
                Some(r) => *r,
                None => match self.x.visible_geometry(w) {
                    Ok(r) => r,
                    Err(_) => continue,
                },
            };
            per_monitor[self.monitor_for(&monitors, &r)].push(w);
            geom.insert(w, r);
        }
        let mut targets = vec![];
        for (mon, wins) in monitors.iter().zip(per_monitor) {
            if wins.is_empty() {
                continue;
            }
            let g = self.grid_for(mon, workarea);
            let pinned = self
                .pins
                .iter()
                .rev()
                .find(|(w, _)| wins.contains(w))
                .copied();
            if let Some((pw, ps)) = pinned {
                // A janela ajustada fica onde o usuário colocou; as outras
                // dividem a maior faixa livre ao lado dela.
                targets.push((pw, g.rect(ps)));
                let others: Vec<Window> = wins.iter().copied().filter(|w| *w != pw).collect();
                if let Some(placed) = self.fill_around(&g, ps, &others, &geom) {
                    targets.extend(placed);
                }
                // Sem espaço livre (a janela ocupa a tela toda), as outras
                // ficam como estão, atrás dela.
                continue;
            }
            let spans = layout(
                self.cfg.autotile.layout,
                wins.len(),
                g.cols,
                g.rows,
                self.cfg.autotile.master_columns,
            );
            targets.extend(wins.iter().zip(spans).map(|(w, s)| (*w, g.rect(s))));
        }
        for &(w, r) in &targets {
            self.assigned.insert(w, r);
        }
        self.x.place_many(&targets)
    }

    /// Troca duas janelas de lugar no auto-tiling.
    pub fn swap(&mut self, a: Window, b: Window) {
        for w in [a, b] {
            if !self.order.contains(&w) {
                self.order.push(w);
            }
        }
        let ia = self.order.iter().position(|w| *w == a).unwrap();
        let ib = self.order.iter().position(|w| *w == b).unwrap();
        self.order.swap(ia, ib);
        let (ra, rb) = (self.assigned.remove(&a), self.assigned.remove(&b));
        if let Some(r) = rb {
            self.assigned.insert(a, r);
        }
        if let Some(r) = ra {
            self.assigned.insert(b, r);
        }
        // Quem estava fixado passa o lugar fixo para a outra janela.
        for (w, _) in self.pins.iter_mut() {
            if *w == a {
                *w = b;
            } else if *w == b {
                *w = a;
            }
        }
    }

    /// O usuário terminou de arrastar ou redimensionar `win` com o mouse,
    /// soltando o botão em (`px`, `py`).
    pub fn handle_drop(&mut self, win: Window, px: i32, py: i32) -> Res<()> {
        if !self.cfg.autotile.enabled {
            return Ok(());
        }
        let Some(slot) = self.assigned.get(&win).copied() else {
            return self.retile();
        };
        let now = self.x.visible_geometry(win)?;
        let lim = self.x.size_limits(win);
        let tol_w = 24.max(lim.inc_w * 3 / 2);
        let tol_h = 24.max(lim.inc_h * 3 / 2);
        let exp_w = slot.w.clamp(lim.min_w, lim.max_w.max(lim.min_w));
        let exp_h = slot.h.clamp(lim.min_h, lim.max_h.max(lim.min_h));
        let resized = (now.w - exp_w).abs() > tol_w || (now.h - exp_h).abs() > tol_h;
        let moved = (now.x - slot.x).abs() > 10 || (now.y - slot.y).abs() > 10;

        if resized {
            // Redimensionada com o mouse: fica do tamanho que o usuário
            // deixou (alinhado à grade) e as outras se adaptam.
            let monitors = self.x.monitors()?;
            let g = self.grid_for(
                &monitors[self.monitor_for(&monitors, &now)],
                self.x.workarea()?,
            );
            let span = g.snap(&now);
            debug!("redimensionada com o mouse: {span:?}");
            self.pin(win, span);
            return self.retile();
        }
        if moved {
            let target = self
                .tileable_windows()?
                .into_iter()
                .filter(|w| *w != win)
                .find(|w| self.assigned.get(w).is_some_and(|r| r.contains(px, py)));
            match target {
                Some(t) => {
                    debug!("trocando 0x{win:x} com 0x{t:x}");
                    self.swap(win, t);
                }
                None => debug!("solta fora de outra janela: volta ao lugar"),
            }
            return self.retile();
        }
        Ok(())
    }

    /// Posiciona `others` no espaço ao redor da janela fixada `pin`.
    /// Testa as duas formas de dividir esse espaço e escolhe a que deixa
    /// menos buraco; no empate, a que menos mexe nas janelas.
    fn fill_around(
        &self,
        g: &Grid,
        pin: Span,
        others: &[Window],
        geom: &std::collections::HashMap<Window, Rect>,
    ) -> Option<Vec<(Window, Rect)>> {
        if others.is_empty() {
            return None;
        }
        let mut plans = vec![];
        for regions in g.complement(pin) {
            let slots: Vec<Rect> = g
                .fill(&regions, others.len())
                .into_iter()
                .map(|s| g.rect(s))
                .collect();
            if slots.len() < others.len() {
                continue;
            }
            let covered: i64 = slots.iter().map(|r| r.w as i64 * r.h as i64).sum();
            let placed = assign_least_movement(others, &slots, geom);
            let unmoved: i64 = placed
                .iter()
                .filter_map(|(w, r)| geom.get(w)?.intersect(r))
                .map(|i| i.w as i64 * i.h as i64)
                .sum();
            plans.push((covered, unmoved, placed));
        }
        let best = plans.iter().map(|p| p.0).max()?;
        plans
            .into_iter()
            .filter(|p| p.0 * 100 >= best * 98)
            .max_by_key(|p| p.1)
            .map(|p| p.2)
    }
}

/// Mostra uma notificação na área de trabalho (se o notify-send existir).
fn notify(text: &str) {
    let child = std::process::Command::new("notify-send")
        .args(["-a", "xtyler", "-t", "1500", "xtyler", text])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    // Espera o processo terminar em segundo plano (não deixa processo zumbi).
    if let Ok(mut c) = child {
        std::thread::spawn(move || c.wait());
    }
}

/// Associa cada janela a um lugar, preferindo deixá-las onde já estão
/// (maior sobreposição primeiro).
fn assign_least_movement(
    wins: &[Window],
    slots: &[Rect],
    geom: &std::collections::HashMap<Window, Rect>,
) -> Vec<(Window, Rect)> {
    let mut pairs = vec![];
    for (wi, w) in wins.iter().enumerate() {
        for (si, s) in slots.iter().enumerate() {
            let ov = geom
                .get(w)
                .and_then(|r| r.intersect(s))
                .map(|i| i.w as i64 * i.h as i64)
                .unwrap_or(0);
            pairs.push((ov, wi, si));
        }
    }
    pairs.sort_by_key(|&(ov, wi, si)| (std::cmp::Reverse(ov), wi, si));
    let mut used_w = vec![false; wins.len()];
    let mut used_s = vec![false; slots.len()];
    let mut out = vec![];
    for (_, wi, si) in pairs {
        if !used_w[wi] && !used_s[si] {
            used_w[wi] = true;
            used_s[si] = true;
            out.push((wins[wi], slots[si]));
        }
    }
    out
}

/// Calcula a região de cada uma das `n` janelas.
pub fn layout(kind: Layout, n: usize, cols: u32, rows: u32, master_cols: u32) -> Vec<Span> {
    let (c, r) = (cols as f64, rows as f64);
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![Span::new(0.0, c, 0.0, r)];
    }
    match kind {
        Layout::Columns => grid::split(0.0, c, n)
            .into_iter()
            .map(|(a, b)| Span::new(a, b, 0.0, r))
            .collect(),
        Layout::Rows => grid::split(0.0, r, n)
            .into_iter()
            .map(|(a, b)| Span::new(0.0, c, a, b))
            .collect(),
        Layout::MasterStack => {
            if cols < 2 {
                return layout(Layout::Rows, n, cols, rows, master_cols);
            }
            let m = master_cols.clamp(1, cols - 1) as f64;
            let mut out = vec![Span::new(0.0, m, 0.0, r)];
            out.extend(
                grid::split(0.0, r, n - 1)
                    .into_iter()
                    .map(|(a, b)| Span::new(m, c, a, b)),
            );
            out
        }
        Layout::Grid => {
            let ncols = (n as f64).sqrt().ceil() as usize;
            let nrows = n.div_ceil(ncols);
            let row_spans = grid::split(0.0, r, nrows);
            let mut out = vec![];
            for (i, (r0, r1)) in row_spans.into_iter().enumerate() {
                let in_row = if i + 1 == nrows {
                    n - ncols * (nrows - 1)
                } else {
                    ncols
                };
                out.extend(
                    grid::split(0.0, c, in_row)
                        .into_iter()
                        .map(|(a, b)| Span::new(a, b, r0, r1)),
                );
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_cover_n_windows() {
        for kind in [
            Layout::MasterStack,
            Layout::Columns,
            Layout::Rows,
            Layout::Grid,
        ] {
            for n in 1..12 {
                assert_eq!(layout(kind, n, 6, 6, 3).len(), n, "{kind:?} n={n}");
            }
        }
    }

    #[test]
    fn master_stack_shape() {
        let l = layout(Layout::MasterStack, 3, 6, 6, 3);
        assert_eq!(l[0], Span::new(0.0, 3.0, 0.0, 6.0));
        assert_eq!(l[1], Span::new(3.0, 6.0, 0.0, 3.0));
        assert_eq!(l[2], Span::new(3.0, 6.0, 3.0, 6.0));
    }
}
