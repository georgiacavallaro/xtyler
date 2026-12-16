//! Ações sobre janelas: redimensionar na grade e auto-tiling.

use crate::actions::Action;
use crate::config::{Config, Layout};
use crate::grid::{self, Grid, Rect, Span};
use crate::x::{Monitor, Res, X};
use std::collections::HashSet;
use x11rb::protocol::xproto::Window;

pub struct Tiler {
    pub x: X,
    pub cfg: Config,
    /// Janelas que o usuário tirou do auto-tiling (toggle-float).
    pub floating: HashSet<Window>,
}

impl Tiler {
    pub fn new(x: X, cfg: Config) -> Self {
        Tiler {
            x,
            cfg,
            floating: HashSet::new(),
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
            Action::Retile => self.retile()?,
            Action::ToggleAutotile => {
                self.cfg.autotile.enabled = !self.cfg.autotile.enabled;
                eprintln!(
                    "xtyler: auto-tiling {}",
                    if self.cfg.autotile.enabled {
                        "ligado"
                    } else {
                        "desligado"
                    }
                );
                if self.cfg.autotile.enabled {
                    self.retile()?;
                }
            }
            Action::ToggleFloat => {
                if let Some(w) = self.x.active_window()? {
                    if !self.floating.remove(&w) {
                        self.floating.insert(w);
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

    fn resize_active(&self, action: Action) -> Res<()> {
        let Some(win) = self.x.active_window()? else {
            return Ok(());
        };
        if !self.is_regular(win)? {
            return Ok(());
        }
        let monitors = self.x.monitors()?;
        let current = self.x.visible_geometry(win)?;
        let mon = &monitors[self.monitor_for(&monitors, &current)];
        let g = self.grid_for(mon, self.x.workarea()?);
        let (cols, rows, cycle) = (g.cols, g.rows, self.cfg.grid.cycle);

        let a = &self.x.atoms;
        let state = self.x.wm_state(win)?;
        let span = if state.contains(&a._NET_WM_STATE_MAXIMIZED_VERT)
            && state.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ)
            || state.contains(&a._NET_WM_STATE_FULLSCREEN)
        {
            g.full()
        } else {
            g.snap(&current)
        };

        let new = match action {
            Action::Shrink(d) => grid::shrink(span, d, cols, rows, cycle),
            Action::Grow(d) => grid::grow(span, d, cols, rows, cycle),
            Action::Move(d) => grid::shift(span, d, cols, rows),
            Action::Maximize => g.full(),
            _ => unreachable!(),
        };
        self.x.place(win, g.rect(new))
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

    pub fn retile(&self) -> Res<()> {
        let windows = self.tileable_windows()?;
        debug!("retile: {} janela(s)", windows.len());
        let monitors = self.x.monitors()?;
        let workarea = self.x.workarea()?;
        let mut per_monitor: Vec<Vec<Window>> = vec![vec![]; monitors.len()];
        for w in windows {
            let Ok(r) = self.x.visible_geometry(w) else {
                continue;
            };
            per_monitor[self.monitor_for(&monitors, &r)].push(w);
        }
        let mut targets = vec![];
        for (mon, wins) in monitors.iter().zip(per_monitor) {
            if wins.is_empty() {
                continue;
            }
            let g = self.grid_for(mon, workarea);
            let spans = layout(
                self.cfg.autotile.layout,
                wins.len(),
                g.cols,
                g.rows,
                self.cfg.autotile.master_columns,
            );
            targets.extend(wins.iter().zip(spans).map(|(w, s)| (*w, g.rect(s))));
        }
        self.x.place_many(&targets)
    }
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
