//! Conversa com o servidor X e com o gerenciador de janelas (Muffin) via EWMH.

use crate::grid::Rect;
use std::error::Error;
use x11rb::connection::Connection;
use x11rb::properties::WmSizeHints;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, PropMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub type Res<T> = Result<T, Box<dyn Error>>;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        UTF8_STRING,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CURRENT_DESKTOP,
        _NET_WM_DESKTOP,
        _NET_WORKAREA,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_WM_STATE,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_MODAL,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _XTYLER_COMMAND,
        _XTYLER_DAEMON,
    }
}

#[derive(Debug, Clone)]
pub struct Monitor {
    pub name: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy)]
pub struct SizeLimits {
    pub min_w: i32,
    pub min_h: i32,
    pub max_w: i32,
    pub max_h: i32,
    pub inc_w: i32,
    pub inc_h: i32,
}

/// Bordas (esquerda, direita, topo, baixo).
#[derive(Debug, Clone, Copy, Default)]
struct Extents {
    l: i32,
    r: i32,
    t: i32,
    b: i32,
}

pub struct X {
    pub conn: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
}

impl X {
    pub fn connect() -> Res<X> {
        let (conn, screen) = x11rb::connect(None).map_err(|e| {
            format!("não consegui conectar ao servidor X (DISPLAY está definido?): {e}")
        })?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn)?.reply()?;
        Ok(X { conn, root, atoms })
    }

    pub fn flush(&self) -> Res<()> {
        self.conn.flush()?;
        Ok(())
    }

    fn prop32(&self, win: Window, prop: u32) -> Res<Vec<u32>> {
        let reply = self
            .conn
            .get_property(false, win, prop, AtomEnum::ANY, 0, 4096)?
            .reply()?;
        Ok(reply.value32().map(|v| v.collect()).unwrap_or_default())
    }

    pub fn active_window(&self) -> Res<Option<Window>> {
        let v = self.prop32(self.root, self.atoms._NET_ACTIVE_WINDOW)?;
        Ok(v.first().copied().filter(|&w| w != 0 && w != self.root))
    }

    pub fn client_list(&self) -> Res<Vec<Window>> {
        self.prop32(self.root, self.atoms._NET_CLIENT_LIST)
    }

    pub fn current_desktop(&self) -> Res<u32> {
        Ok(self
            .prop32(self.root, self.atoms._NET_CURRENT_DESKTOP)?
            .first()
            .copied()
            .unwrap_or(0))
    }

    pub fn window_desktop(&self, win: Window) -> Res<Option<u32>> {
        Ok(self
            .prop32(win, self.atoms._NET_WM_DESKTOP)?
            .first()
            .copied())
    }

    pub fn wm_state(&self, win: Window) -> Res<Vec<u32>> {
        self.prop32(win, self.atoms._NET_WM_STATE)
    }

    pub fn window_types(&self, win: Window) -> Res<Vec<u32>> {
        self.prop32(win, self.atoms._NET_WM_WINDOW_TYPE)
    }

    pub fn transient_for(&self, win: Window) -> Res<Option<Window>> {
        Ok(self
            .prop32(win, AtomEnum::WM_TRANSIENT_FOR.into())?
            .first()
            .copied()
            .filter(|&w| w != 0))
    }

    /// (instância, classe) do WM_CLASS.
    pub fn wm_class(&self, win: Window) -> Res<(String, String)> {
        let reply = self
            .conn
            .get_property(false, win, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
            .reply()?;
        let mut parts = reply
            .value
            .split(|&b| b == 0)
            .map(|p| String::from_utf8_lossy(p).into_owned());
        Ok((
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        ))
    }

    fn extents(&self, win: Window, prop: u32) -> Extents {
        match self.prop32(win, prop) {
            Ok(v) if v.len() >= 4 => Extents {
                l: v[0] as i32,
                r: v[1] as i32,
                t: v[2] as i32,
                b: v[3] as i32,
            },
            _ => Extents::default(),
        }
    }

    /// Monitores via RandR (com fallback para a tela inteira).
    pub fn monitors(&self) -> Res<Vec<Monitor>> {
        let mut out = vec![];
        if let Ok(cookie) = self.conn.randr_get_monitors(self.root, true)
            && let Ok(reply) = cookie.reply()
        {
            for m in reply.monitors {
                let name = self
                    .conn
                    .get_atom_name(m.name)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .map(|r| String::from_utf8_lossy(&r.name).into_owned())
                    .unwrap_or_default();
                out.push(Monitor {
                    name,
                    rect: Rect::new(m.x as i32, m.y as i32, m.width as i32, m.height as i32),
                });
            }
        }
        if out.is_empty() {
            let s = &self.conn.setup().roots[0];
            out.push(Monitor {
                name: String::new(),
                rect: Rect::new(0, 0, s.width_in_pixels as i32, s.height_in_pixels as i32),
            });
        }
        Ok(out)
    }

    /// Área de trabalho (tela menos painéis) da área de trabalho atual.
    pub fn workarea(&self) -> Res<Option<Rect>> {
        let v = self.prop32(self.root, self.atoms._NET_WORKAREA)?;
        let desk = self.current_desktop()? as usize;
        let chunk = v
            .chunks_exact(4)
            .nth(desk)
            .or_else(|| v.chunks_exact(4).next());
        Ok(chunk.map(|c| Rect::new(c[0] as i32, c[1] as i32, c[2] as i32, c[3] as i32)))
    }

    /// Retângulo visível da janela, incluindo a decoração do gerenciador de
    /// janelas e descontando as sombras invisíveis de janelas GTK (CSD).
    pub fn visible_geometry(&self, win: Window) -> Res<Rect> {
        let geom = self.conn.get_geometry(win)?.reply()?;
        let pos = self
            .conn
            .translate_coordinates(win, self.root, 0, 0)?
            .reply()?;
        let fe = self.extents(win, self.atoms._NET_FRAME_EXTENTS);
        let gtk = self.extents(win, self.atoms._GTK_FRAME_EXTENTS);
        Ok(Rect::new(
            pos.dst_x as i32 - fe.l + gtk.l,
            pos.dst_y as i32 - fe.t + gtk.t,
            geom.width as i32 + fe.l + fe.r - gtk.l - gtk.r,
            geom.height as i32 + fe.t + fe.b - gtk.t - gtk.b,
        ))
    }

    fn send_root_message(&self, win: Window, msg_type: u32, data: [u32; 5]) -> Res<()> {
        let ev = ClientMessageEvent::new(32, win, msg_type, data);
        self.conn.send_event(
            false,
            self.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ev,
        )?;
        Ok(())
    }

    fn is_maximized(&self, win: Window) -> bool {
        let a = &self.atoms;
        self.wm_state(win).is_ok_and(|st| {
            st.contains(&a._NET_WM_STATE_FULLSCREEN)
                || st.contains(&a._NET_WM_STATE_MAXIMIZED_VERT)
                || st.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ)
        })
    }

    /// Tira a janela de maximizado / tela cheia. Devolve true se precisou.
    fn unmaximize(&self, win: Window) -> Res<bool> {
        let a = &self.atoms;
        let state = self.wm_state(win)?;
        const REMOVE: u32 = 0;
        let mut changed = false;
        if state.contains(&a._NET_WM_STATE_FULLSCREEN) {
            self.send_root_message(
                win,
                a._NET_WM_STATE,
                [REMOVE, a._NET_WM_STATE_FULLSCREEN, 0, 2, 0],
            )?;
            changed = true;
        }
        if state.contains(&a._NET_WM_STATE_MAXIMIZED_VERT)
            || state.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ)
        {
            self.send_root_message(
                win,
                a._NET_WM_STATE,
                [
                    REMOVE,
                    a._NET_WM_STATE_MAXIMIZED_VERT,
                    a._NET_WM_STATE_MAXIMIZED_HORZ,
                    2,
                    0,
                ],
            )?;
            changed = true;
        }
        Ok(changed)
    }

    /// Limites de tamanho do retângulo visível da janela: (mínimo, máximo,
    /// incremento), a partir de WM_NORMAL_HINTS. Terminais, por exemplo, só
    /// mudam de tamanho em múltiplos do tamanho do caractere.
    pub fn size_limits(&self, win: Window) -> SizeLimits {
        let fe = self.extents(win, self.atoms._NET_FRAME_EXTENTS);
        let gtk = self.extents(win, self.atoms._GTK_FRAME_EXTENTS);
        let (dw, dh) = (fe.l + fe.r - gtk.l - gtk.r, fe.t + fe.b - gtk.t - gtk.b);
        let hints = WmSizeHints::get_normal_hints(&self.conn, win)
            .ok()
            .and_then(|c| c.reply().ok())
            .flatten();
        let mut lim = SizeLimits {
            min_w: 1,
            min_h: 1,
            max_w: i32::MAX,
            max_h: i32::MAX,
            inc_w: 1,
            inc_h: 1,
        };
        if let Some(h) = hints {
            if let Some((w, hh)) = h.min_size {
                lim.min_w = w + dw;
                lim.min_h = hh + dh;
            }
            if let Some((w, hh)) = h.max_size.filter(|&(w, hh)| w > 0 && hh > 0) {
                lim.max_w = w + dw;
                lim.max_h = hh + dh;
            }
            if let Some((w, hh)) = h.size_increment {
                lim.inc_w = w.max(1);
                lim.inc_h = hh.max(1);
            }
        }
        lim
    }

    fn request_geometry(&self, win: Window, target: Rect) -> Res<()> {
        let fe = self.extents(win, self.atoms._NET_FRAME_EXTENTS);
        let gtk = self.extents(win, self.atoms._GTK_FRAME_EXTENTS);
        // Com gravidade NorthWest, (x, y) é o canto do quadro (decoração) e
        // (w, h) é o tamanho da área do cliente.
        let x = target.x - gtk.l;
        let y = target.y - gtk.t;
        let w = (target.w - fe.l - fe.r + gtk.l + gtk.r).max(1);
        let h = (target.h - fe.t - fe.b + gtk.t + gtk.b).max(1);
        const NORTH_WEST: u32 = 1;
        const ALL_FIELDS: u32 = 0b1111 << 8;
        const FROM_PAGER: u32 = 2 << 12;
        self.send_root_message(
            win,
            self.atoms._NET_MOVERESIZE_WINDOW,
            [
                NORTH_WEST | ALL_FIELDS | FROM_PAGER,
                x as u32,
                y as u32,
                w as u32,
                h as u32,
            ],
        )
    }

    /// A geometria atual já é a melhor possível para o alvo, considerando
    /// tamanho mínimo/máximo e incrementos da janela?
    fn matches(&self, g: &Rect, t: &Rect, lim: &SizeLimits) -> bool {
        let ok_size = |actual: i32, target: i32, min: i32, max: i32, inc: i32| {
            let expected = target.clamp(min, max.max(min));
            actual <= expected + 1 && actual > expected - inc.max(2) - 1
        };
        (g.x - t.x).abs() <= 1
            && (g.y - t.y).abs() <= 1
            && ok_size(g.w, t.w, lim.min_w, lim.max_w, lim.inc_w)
            && ok_size(g.h, t.h, lim.min_h, lim.max_h, lim.inc_h)
    }

    /// Espera as janelas chegarem ao alvo. Devolve as que não chegaram.
    fn wait_settle(
        &self,
        pending: &[(Window, Rect, SizeLimits)],
        timeout_ms: u64,
    ) -> Vec<(Window, Rect, SizeLimits)> {
        let mut pending = pending.to_vec();
        let start = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            pending.retain(|(w, t, lim)| match self.visible_geometry(*w) {
                Ok(g) => !self.matches(&g, t, lim),
                Err(_) => false, // a janela fechou
            });
            if pending.is_empty() || start.elapsed().as_millis() as u64 >= timeout_ms {
                return pending;
            }
        }
    }

    /// Faz o retângulo *visível* de cada janela ficar igual ao seu alvo.
    ///
    /// O gerenciador de janelas pode demorar para tirar uma janela de
    /// maximizado (e restaurar o tamanho antigo por cima do nosso pedido), e
    /// gerenciadores diferentes interpretam a posição pedida de jeitos
    /// diferentes. Por isso o resultado é conferido e o pedido, refeito.
    pub fn place_many(&self, targets: &[(Window, Rect)]) -> Res<()> {
        let mut any_unmax = false;
        for &(win, _) in targets {
            any_unmax |= self.unmaximize(win).unwrap_or(false);
        }
        self.flush()?;
        if any_unmax {
            let start = std::time::Instant::now();
            while targets.iter().any(|&(w, _)| self.is_maximized(w))
                && start.elapsed().as_millis() < 400
            {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            // Dá tempo de o gerenciador aplicar o tamanho "restaurado" antes
            // de pedirmos o nosso.
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let mut pending: Vec<(Window, Rect, SizeLimits)> = targets
            .iter()
            .map(|&(w, t)| (w, t, self.size_limits(w)))
            .collect();
        for &(win, target, _) in &pending {
            let _ = self.request_geometry(win, target);
        }
        self.flush()?;
        for attempt in 0..2 {
            pending = self.wait_settle(&pending, if attempt == 0 { 250 } else { 200 });
            if pending.is_empty() {
                return Ok(());
            }
            for &(win, target, _) in &pending {
                let Ok(g) = self.visible_geometry(win) else {
                    continue;
                };
                let (dx, dy) = (g.x - target.x, g.y - target.y);
                // Desvios do tamanho de uma decoração são corrigidos; os
                // maiores são restrições do gerenciador de janelas.
                let fixed = if dx.abs() <= 64 && dy.abs() <= 64 && (dx, dy) != (0, 0) {
                    Rect::new(target.x - dx, target.y - dy, target.w, target.h)
                } else {
                    target
                };
                let _ = self.request_geometry(win, fixed);
            }
            self.flush()?;
        }
        Ok(())
    }

    pub fn place(&self, win: Window, target: Rect) -> Res<()> {
        self.place_many(&[(win, target)])
    }

    // ---- comunicação CLI -> daemon -------------------------------------

    /// Janela dona da seleção do daemon, se houver um daemon rodando.
    pub fn daemon_owner(&self) -> Res<Option<Window>> {
        let owner = self
            .conn
            .get_selection_owner(self.atoms._XTYLER_DAEMON)?
            .reply()?
            .owner;
        Ok(Some(owner).filter(|&w| w != 0))
    }

    pub fn send_command(&self, cmd: &str) -> Res<()> {
        self.conn
            .change_property8(
                PropMode::REPLACE,
                self.root,
                self.atoms._XTYLER_COMMAND,
                self.atoms.UTF8_STRING,
                cmd.as_bytes(),
            )?
            .check()?;
        self.flush()
    }

    /// Lê e apaga o comando pendente.
    pub fn take_command(&self) -> Res<Option<String>> {
        let reply = self
            .conn
            .get_property(
                true,
                self.root,
                self.atoms._XTYLER_COMMAND,
                AtomEnum::ANY,
                0,
                1024,
            )?
            .reply()?;
        if reply.value.is_empty() {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&reply.value).into_owned()))
    }
}
