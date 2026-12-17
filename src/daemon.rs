//! Processo residente: captura os atalhos de teclado e faz o auto-tiling.

use crate::actions::Action;
use crate::config::Config;
use crate::keys::{self, Combo, LOCK_VARIANTS, RELEVANT_MODS};
use crate::tiler::Tiler;
use crate::x::{Res, X};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux, EventMask, GrabMode, Keycode,
    Window, WindowClass,
};

struct Binding {
    keycode: Keycode,
    mods: u16,
    action: Action,
}

pub struct Daemon {
    t: Tiler,
    bindings: Vec<Binding>,
    /// Janelas cujas propriedades estamos observando.
    watched: HashSet<Window>,
    /// Última lista de janelas organizadas (para só reorganizar quando mudar).
    last_tiled: Vec<Window>,
    /// Moldura (janela criada pelo gerenciador em volta do programa) -> janela.
    frames: HashMap<Window, Window>,
    /// Janela sendo arrastada/redimensionada com o mouse.
    dragging: Option<Window>,
}

impl Daemon {
    pub fn new(x: X, cfg: Config) -> Res<Daemon> {
        // Garante uma única instância: o daemon é dono de uma seleção X, que
        // some sozinha quando o processo termina.
        if x.daemon_owner()?.is_some() {
            return Err("já existe um daemon do xtyler rodando".into());
        }
        let win = x.conn.generate_id()?;
        x.conn.create_window(
            0,
            win,
            x.root,
            -1,
            -1,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new(),
        )?;
        x.conn
            .set_selection_owner(win, x.atoms._XTYLER_DAEMON, x11rb::CURRENT_TIME)?;
        x.conn.change_window_attributes(
            x.root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE | EventMask::SUBSTRUCTURE_NOTIFY),
        )?;
        // Descarta um comando antigo que tenha sobrado.
        let _ = x.take_command();
        let mut d = Daemon {
            t: Tiler::new(x, cfg),
            bindings: vec![],
            watched: HashSet::new(),
            last_tiled: vec![],
            frames: HashMap::new(),
            dragging: None,
        };
        d.grab_keys()?;
        d.watch_clients()?;
        if d.t.cfg.autotile.enabled {
            d.retile()?;
        }
        d.t.x.flush()?;
        Ok(d)
    }

    fn keycodes_for(&self, keysym: u32) -> Res<Vec<Keycode>> {
        let setup = self.t.x.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let map = self
            .t
            .x
            .conn
            .get_keyboard_mapping(min, max - min + 1)?
            .reply()?;
        let per = map.keysyms_per_keycode as usize;
        let mut first_col = vec![];
        let mut any_col = vec![];
        for (i, syms) in map.keysyms.chunks(per.max(1)).enumerate() {
            let code = min + i as u8;
            if syms.first() == Some(&keysym) {
                first_col.push(code);
            } else if syms.contains(&keysym) {
                any_col.push(code);
            }
        }
        Ok(if first_col.is_empty() {
            any_col
        } else {
            first_col
        })
    }

    fn grab_keys(&mut self) -> Res<()> {
        let x = &self.t.x;
        x.conn.ungrab_key(
            x11rb::protocol::xproto::Grab::ANY,
            x.root,
            x11rb::protocol::xproto::ModMask::ANY,
        )?;
        self.bindings.clear();
        if !self.t.cfg.daemon.grab_keys {
            debug!("atalhos tratados fora do daemon (daemon.grab_keys = false)");
            return Ok(());
        }
        let mut failed = vec![];
        for (combo_text, action_text) in self.t.cfg.keybindings.clone() {
            let action = match Action::parse(&action_text) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("xtyler: {e} (atalho {combo_text})");
                    continue;
                }
            };
            let Combo { mods, keysym } = match keys::parse_combo(&combo_text) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("xtyler: {e}");
                    continue;
                }
            };
            let codes = self.keycodes_for(keysym)?;
            if codes.is_empty() {
                eprintln!("xtyler: a tecla de \"{combo_text}\" não existe no teclado atual");
                continue;
            }
            let mut ok = false;
            for &code in &codes {
                let mut grabbed = true;
                for extra in LOCK_VARIANTS {
                    let res = self
                        .t
                        .x
                        .conn
                        .grab_key(
                            true,
                            self.t.x.root,
                            keys::modmask(mods | extra),
                            code,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                        )?
                        .check();
                    if let Err(ReplyError::X11Error(_)) = res {
                        grabbed = false;
                    }
                }
                if grabbed {
                    ok = true;
                    self.bindings.push(Binding {
                        keycode: code,
                        mods,
                        action,
                    });
                }
            }
            if !ok {
                failed.push(combo_text);
            }
        }
        if !failed.is_empty() {
            eprintln!(
                "xtyler: estes atalhos já são usados por outro programa (provavelmente o Cinnamon) \
                 e foram ignorados: {}\n        Libere-os em Configurações > Teclado > Atalhos \
                 ou rode scripts/cinnamon-liberar-atalhos.sh",
                failed.join(", ")
            );
        }
        eprintln!("xtyler: {} atalho(s) ativo(s)", self.bindings.len());
        Ok(())
    }

    /// Observa mudanças de estado/área de trabalho de cada janela.
    fn watch_clients(&mut self) -> Res<()> {
        let clients = self.t.x.client_list()?;
        for &w in &clients {
            if self.watched.insert(w) {
                let _ = self.t.x.conn.change_window_attributes(
                    w,
                    &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
                );
            }
        }
        // As janelas que o gerenciador cria em volta de cada programa
        // (moldura) são as que se movem quando o usuário arrasta.
        self.frames.clear();
        for &w in &clients {
            if let Some(top) = self.top_level(w) {
                self.frames.insert(top, w);
            }
            self.frames.insert(w, w);
        }
        let alive: HashSet<Window> = clients.into_iter().collect();
        self.watched.retain(|w| alive.contains(w));
        self.t.floating.retain(|w| alive.contains(w));
        self.t.pins.retain(|(w, _)| alive.contains(w));
        self.t.order.retain(|w| alive.contains(w));
        self.t.assigned.retain(|w, _| alive.contains(w));
        Ok(())
    }

    /// Ancestral de `w` que é filho direto da raiz (a moldura).
    fn top_level(&self, mut w: Window) -> Option<Window> {
        for _ in 0..16 {
            let tree = self.t.x.conn.query_tree(w).ok()?.reply().ok()?;
            if tree.parent == self.t.x.root || tree.parent == 0 {
                return Some(w);
            }
            w = tree.parent;
        }
        None
    }

    /// Algum botão do mouse está apertado? Devolve também a posição.
    fn pointer(&self) -> Res<(bool, i32, i32)> {
        let p = self.t.x.conn.query_pointer(self.t.x.root)?.reply()?;
        let buttons = u16::from(p.mask) & (0x100 | 0x200 | 0x400); // botões 1, 2 e 3
        Ok((buttons != 0, p.root_x as i32, p.root_y as i32))
    }

    /// Espera o usuário soltar o mouse e então trata o fim do arraste.
    fn finish_drag(&mut self, win: Window) -> Res<()> {
        let start = std::time::Instant::now();
        let (px, py) = loop {
            let (pressed, x, y) = self.pointer()?;
            if !pressed || start.elapsed() > Duration::from_secs(120) {
                break (x, y);
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        // Deixa o gerenciador terminar de soltar a janela.
        std::thread::sleep(Duration::from_millis(60));
        while let Some(ev) = self.t.x.conn.poll_for_event()? {
            self.handle(ev)?;
        }
        self.dragging = None;
        debug!("arraste terminou em ({px}, {py})");
        self.t.handle_drop(win, px, py)?;
        self.last_tiled = self.t.tileable_windows()?;
        Ok(())
    }

    fn retile(&mut self) -> Res<()> {
        self.t.retile()?;
        self.last_tiled = self.t.tileable_windows()?;
        Ok(())
    }

    fn run_action(&mut self, action: Action) -> Res<()> {
        match action {
            Action::ReloadConfig => match Config::load() {
                Ok(cfg) => {
                    self.t.cfg = cfg;
                    self.grab_keys()?;
                    eprintln!("xtyler: configuração recarregada");
                    if self.t.cfg.autotile.enabled {
                        self.retile()?;
                    }
                }
                Err(e) => eprintln!("xtyler: {e}"),
            },
            _ => {
                self.t.run(action)?;
                if self.t.cfg.autotile.enabled {
                    self.last_tiled = self.t.tileable_windows()?;
                }
            }
        }
        self.t.x.flush()
    }

    /// Trata um evento. Devolve true se a lista de janelas pode ter mudado.
    fn handle(&mut self, ev: Event) -> Res<bool> {
        let a = &self.t.x.atoms;
        match ev {
            Event::KeyPress(k) => {
                let mods = u16::from(k.state) & RELEVANT_MODS;
                if let Some(b) = self
                    .bindings
                    .iter()
                    .find(|b| b.keycode == k.detail && b.mods == mods)
                {
                    let action = b.action;
                    debug!("atalho: {}", action.name());
                    if let Err(e) = self.run_action(action) {
                        eprintln!("xtyler: erro em {}: {e}", action.name());
                    }
                }
            }
            Event::MappingNotify(_) => self.grab_keys()?,
            Event::ConfigureNotify(c) => {
                // Uma janela organizada mudou de lugar ou de tamanho com o
                // botão do mouse apertado: o usuário está arrastando.
                if self.dragging.is_none()
                    && self.t.cfg.autotile.enabled
                    && let Some(&client) = self.frames.get(&c.window)
                    && self.last_tiled.contains(&client)
                    && self.pointer()?.0
                {
                    debug!("arrastando 0x{client:x}");
                    self.dragging = Some(client);
                }
            }
            Event::PropertyNotify(p) => {
                if p.window == self.t.x.root {
                    if p.atom == a._XTYLER_COMMAND {
                        if let Some(cmd) = self.t.x.take_command()? {
                            debug!("comando recebido: {cmd}");
                            if cmd == crate::service::QUIT {
                                eprintln!("xtyler: daemon encerrado a pedido (xtyler stop)");
                                std::process::exit(0);
                            }
                            match Action::parse(&cmd) {
                                Ok(action) => {
                                    if let Err(e) = self.run_action(action) {
                                        eprintln!("xtyler: erro em {cmd}: {e}");
                                    }
                                }
                                Err(e) => eprintln!("xtyler: {e}"),
                            }
                        }
                    } else if p.atom == a._NET_CLIENT_LIST || p.atom == a._NET_CURRENT_DESKTOP {
                        return Ok(true);
                    }
                } else if p.atom == a._NET_WM_STATE || p.atom == a._NET_WM_DESKTOP {
                    return Ok(true);
                }
            }
            _ => {}
        }
        Ok(false)
    }

    pub fn run(mut self) -> Res<()> {
        eprintln!(
            "xtyler: daemon iniciado (grade {}x{}, auto-tiling {})",
            self.t.cfg.grid.columns,
            self.t.cfg.grid.rows,
            if self.t.cfg.autotile.enabled {
                "ligado"
            } else {
                "desligado"
            }
        );
        loop {
            // Perder a conexão com o X encerra o daemon; qualquer outro erro
            // (uma janela que fechou no meio de uma operação, por exemplo)
            // só é registrado.
            let ev = self.t.x.conn.wait_for_event()?;
            if let Err(e) = self.step(ev) {
                eprintln!("xtyler: erro: {e}");
            }
        }
    }

    fn step(&mut self, ev: Event) -> Res<()> {
        let mut dirty = self.handle(ev)?;
        if let Some(w) = self.dragging {
            self.finish_drag(w)?;
        }
        if !dirty {
            return Ok(());
        }
        // Espera um pouco para o gerenciador de janelas terminar de
        // posicionar a janela nova, juntando eventos em sequência.
        std::thread::sleep(Duration::from_millis(self.t.cfg.autotile.delay_ms));
        while let Some(ev) = self.t.x.conn.poll_for_event()? {
            dirty |= self.handle(ev)?;
        }
        self.watch_clients()?;
        if dirty && self.t.cfg.autotile.enabled {
            let now = self.t.tileable_windows()?;
            // Só reorganiza quando o conjunto de janelas muda; maximizar
            // uma janela à mão, por exemplo, não desfaz nada.
            if now != self.last_tiled {
                debug!(
                    "janelas mudaram: {} -> {}",
                    self.last_tiled.len(),
                    now.len()
                );
                self.retile()?;
            }
        }
        self.t.x.flush()
    }
}
