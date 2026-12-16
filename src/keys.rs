//! Conversão de textos como "Super+Shift+Left" em (modificadores, keysym).

use x11rb::protocol::xproto::ModMask;

pub const MOD_SHIFT: u16 = 1 << 0;
pub const MOD_LOCK: u16 = 1 << 1;
pub const MOD_CTRL: u16 = 1 << 2;
pub const MOD_ALT: u16 = 1 << 3; // Mod1
pub const MOD_NUMLOCK: u16 = 1 << 4; // Mod2
pub const MOD_SUPER: u16 = 1 << 6; // Mod4

/// Modificadores que interessam para comparar atalhos (ignora NumLock/CapsLock).
pub const RELEVANT_MODS: u16 = MOD_SHIFT | MOD_CTRL | MOD_ALT | MOD_SUPER;

/// Variações de NumLock/CapsLock que também precisam ser capturadas.
pub const LOCK_VARIANTS: [u16; 4] = [0, MOD_LOCK, MOD_NUMLOCK, MOD_LOCK | MOD_NUMLOCK];

pub fn modmask(bits: u16) -> ModMask {
    ModMask::from(bits)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub mods: u16,
    pub keysym: u32,
}

pub fn parse_combo(s: &str) -> Result<Combo, String> {
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    let (key, mods) = parts
        .split_last()
        .ok_or_else(|| format!("atalho vazio: \"{s}\""))?;
    let mut bits = 0u16;
    for m in mods {
        bits |= match m.to_ascii_lowercase().as_str() {
            "super" | "win" | "mod4" | "meta" => MOD_SUPER,
            "shift" => MOD_SHIFT,
            "ctrl" | "control" => MOD_CTRL,
            "alt" | "mod1" => MOD_ALT,
            other => return Err(format!("modificador desconhecido \"{other}\" em \"{s}\"")),
        };
    }
    let keysym =
        keysym_from_name(key).ok_or_else(|| format!("tecla desconhecida \"{key}\" em \"{s}\""))?;
    Ok(Combo { mods: bits, keysym })
}

pub fn keysym_from_name(name: &str) -> Option<u32> {
    let named: &[(&str, u32)] = &[
        ("left", 0xff51),
        ("up", 0xff52),
        ("right", 0xff53),
        ("down", 0xff54),
        ("return", 0xff0d),
        ("enter", 0xff0d),
        ("space", 0x20),
        ("tab", 0xff09),
        ("escape", 0xff1b),
        ("backspace", 0xff08),
        ("delete", 0xffff),
        ("insert", 0xff63),
        ("home", 0xff50),
        ("end", 0xff57),
        ("page_up", 0xff55),
        ("pageup", 0xff55),
        ("prior", 0xff55),
        ("page_down", 0xff56),
        ("pagedown", 0xff56),
        ("next", 0xff56),
        ("minus", 0x2d),
        ("equal", 0x3d),
        ("plus", 0x2b),
        ("comma", 0x2c),
        ("period", 0x2e),
        ("slash", 0x2f),
        ("semicolon", 0x3b),
        ("apostrophe", 0x27),
        ("grave", 0x60),
        ("backslash", 0x5c),
        ("bracketleft", 0x5b),
        ("bracketright", 0x5d),
        ("kp_enter", 0xff8d),
        ("kp_add", 0xffab),
        ("kp_subtract", 0xffad),
        ("kp_multiply", 0xffaa),
        ("kp_divide", 0xffaf),
    ];
    let lower = name.to_ascii_lowercase();
    if let Some(&(_, sym)) = named.iter().find(|(n, _)| *n == lower) {
        return Some(sym);
    }
    // Letras e dígitos: o keysym é o próprio código ASCII (letra minúscula).
    let mut chars = lower.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && (c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        return Some(c as u32);
    }
    // F1..F35
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=35).contains(&n)
    {
        return Some(0xffbe + n - 1);
    }
    // KP_0..KP_9
    if let Some(n) = lower
        .strip_prefix("kp_")
        .and_then(|n| n.parse::<u32>().ok())
        && n <= 9
    {
        return Some(0xffb0 + n);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        assert_eq!(
            parse_combo("Super+Left").unwrap(),
            Combo {
                mods: MOD_SUPER,
                keysym: 0xff51
            }
        );
        assert_eq!(
            parse_combo("Super+Shift+T").unwrap(),
            Combo {
                mods: MOD_SUPER | MOD_SHIFT,
                keysym: b't' as u32
            }
        );
        assert_eq!(parse_combo("ctrl+alt+F1").unwrap().keysym, 0xffbe);
        assert!(parse_combo("Hyper+x").is_err());
        assert!(parse_combo("Super+nada").is_err());
    }
}
