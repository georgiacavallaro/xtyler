use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Configuração padrão. Também é o arquivo escrito por `xtyler init-config`.
pub const DEFAULT_CONFIG: &str = include_str!("../config.example.toml");

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub grid: GridConfig,
    #[serde(default)]
    pub gaps: GapsConfig,
    #[serde(default)]
    pub screen: ScreenConfig,
    #[serde(default)]
    pub autotile: AutotileConfig,
    #[serde(default)]
    pub daemon: DaemonConfig,
    /// Sobrescreve a grade por monitor (nome do RandR, ex.: "HDMI-1", "eDP-1").
    #[serde(default)]
    pub monitors: BTreeMap<String, MonitorConfig>,
    #[serde(default)]
    pub keybindings: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct GridConfig {
    pub columns: u32,
    pub rows: u32,
    /// Ao chegar em 1 célula, a próxima redução volta ao tamanho total.
    pub cycle: bool,
}

impl Default for GridConfig {
    fn default() -> Self {
        GridConfig {
            columns: 8,
            rows: 8,
            cycle: true,
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct GapsConfig {
    /// Espaço entre janelas.
    pub inner: i32,
    /// Espaço padrão entre as janelas e a borda do monitor.
    pub outer: i32,
    pub top: Option<i32>,
    pub bottom: Option<i32>,
    pub left: Option<i32>,
    pub right: Option<i32>,
}

impl Default for GapsConfig {
    fn default() -> Self {
        GapsConfig {
            inner: 10,
            outer: 10,
            top: None,
            bottom: None,
            left: None,
            right: None,
        }
    }
}

impl GapsConfig {
    /// (topo, baixo, esquerda, direita)
    pub fn outer_sides(&self) -> (i32, i32, i32, i32) {
        (
            self.top.unwrap_or(self.outer),
            self.bottom.unwrap_or(self.outer),
            self.left.unwrap_or(self.outer),
            self.right.unwrap_or(self.outer),
        )
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct ScreenConfig {
    /// Respeita a área de trabalho informada pelo gerenciador de janelas
    /// (_NET_WORKAREA), ou seja, não cobre o painel do Cinnamon.
    pub use_workarea: bool,
}

impl Default for ScreenConfig {
    fn default() -> Self {
        ScreenConfig { use_workarea: true }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct DaemonConfig {
    /// O daemon captura os atalhos de [keybindings]. Com false, os atalhos
    /// ficam cadastrados no Cinnamon (scripts/cinnamon-instalar-atalhos.sh),
    /// que chama `xtyler <ação>`.
    pub grab_keys: bool,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        DaemonConfig { grab_keys: true }
    }
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Janela principal à esquerda, demais empilhadas à direita.
    MasterStack,
    /// Todas lado a lado em colunas.
    Columns,
    /// Todas empilhadas em linhas.
    Rows,
    /// Grade aproximadamente quadrada.
    Grid,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields, default)]
pub struct AutotileConfig {
    pub enabled: bool,
    pub layout: Layout,
    /// Largura, em colunas da grade, da janela principal no layout master-stack.
    pub master_columns: u32,
    /// Espera (ms) após uma janela abrir/fechar antes de reorganizar.
    pub delay_ms: u64,
    /// WM_CLASS (classe ou instância) de janelas que nunca entram no auto-tiling.
    pub exclude: Vec<String>,
}

impl Default for AutotileConfig {
    fn default() -> Self {
        AutotileConfig {
            enabled: true,
            layout: Layout::MasterStack,
            master_columns: 4,
            delay_ms: 120,
            exclude: vec![],
        }
    }
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct MonitorConfig {
    pub columns: Option<u32>,
    pub rows: Option<u32>,
}

pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("XTYLER_CONFIG") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into())).join(".config")
        });
    base.join("xtyler").join("config.toml")
}

impl Config {
    pub fn default_config() -> Config {
        toml::from_str(DEFAULT_CONFIG).expect("config.example.toml inválido")
    }

    /// Lê o arquivo de configuração; se não existir, usa os padrões.
    pub fn load() -> Result<Config, String> {
        let path = config_path();
        let cfg = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let mut cfg: Config = toml::from_str(&text)
                    .map_err(|e| format!("erro em {}: {e}", path.display()))?;
                if cfg.keybindings.is_empty() && !text.contains("[keybindings]") {
                    cfg.keybindings = Config::default_config().keybindings;
                }
                cfg
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default_config(),
            Err(e) => return Err(format!("não consegui ler {}: {e}", path.display())),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<(), String> {
        let check = |what: &str, v: u32| {
            if (1..=100).contains(&v) {
                Ok(())
            } else {
                Err(format!("{what} deve estar entre 1 e 100 (veio {v})"))
            }
        };
        check("grid.columns", self.grid.columns)?;
        check("grid.rows", self.grid.rows)?;
        for (name, m) in &self.monitors {
            if let Some(c) = m.columns {
                check(&format!("monitors.{name}.columns"), c)?;
            }
            if let Some(r) = m.rows {
                check(&format!("monitors.{name}.rows"), r)?;
            }
        }
        if self.gaps.inner < 0 {
            return Err("gaps.inner não pode ser negativo".into());
        }
        Ok(())
    }

    /// (colunas, linhas) para o monitor com esse nome.
    pub fn grid_for(&self, monitor: &str) -> (u32, u32) {
        let m = self.monitors.get(monitor);
        (
            m.and_then(|m| m.columns).unwrap_or(self.grid.columns),
            m.and_then(|m| m.rows).unwrap_or(self.grid.rows),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c = Config::default_config();
        c.validate().unwrap();
        assert!(!c.keybindings.is_empty());
        for action in c.keybindings.values() {
            crate::actions::Action::parse(action).unwrap();
        }
        for combo in c.keybindings.keys() {
            crate::keys::parse_combo(combo).unwrap();
        }
    }
}
