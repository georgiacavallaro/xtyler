use crate::grid::Dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Shrink(Dir),
    Grow(Dir),
    Move(Dir),
    Maximize,
    Retile,
    ToggleAutotile,
    ToggleFloat,
    ReloadConfig,
}

const DIRS: [(&str, Dir); 4] = [
    ("left", Dir::Left),
    ("right", Dir::Right),
    ("up", Dir::Up),
    ("down", Dir::Down),
];

impl Action {
    pub fn parse(s: &str) -> Result<Action, String> {
        let s = s.trim().to_ascii_lowercase();
        match s.as_str() {
            "maximize" => return Ok(Action::Maximize),
            "retile" => return Ok(Action::Retile),
            "toggle-autotile" => return Ok(Action::ToggleAutotile),
            "toggle-float" => return Ok(Action::ToggleFloat),
            "reload-config" => return Ok(Action::ReloadConfig),
            _ => {}
        }
        if let Some((verb, dir)) = s.split_once('-')
            && let Some(&(_, d)) = DIRS.iter().find(|(n, _)| *n == dir)
        {
            match verb {
                "shrink" => return Ok(Action::Shrink(d)),
                "grow" => return Ok(Action::Grow(d)),
                "move" => return Ok(Action::Move(d)),
                _ => {}
            }
        }
        Err(format!("ação desconhecida: \"{s}\""))
    }

    pub fn name(&self) -> String {
        let dir = |d: &Dir| DIRS.iter().find(|(_, x)| x == d).unwrap().0;
        match self {
            Action::Shrink(d) => format!("shrink-{}", dir(d)),
            Action::Grow(d) => format!("grow-{}", dir(d)),
            Action::Move(d) => format!("move-{}", dir(d)),
            Action::Maximize => "maximize".into(),
            Action::Retile => "retile".into(),
            Action::ToggleAutotile => "toggle-autotile".into(),
            Action::ToggleFloat => "toggle-float".into(),
            Action::ReloadConfig => "reload-config".into(),
        }
    }

    /// Ações que dependem do estado do daemon. Pela linha de comando, elas
    /// são repassadas ao daemon em execução.
    pub fn needs_daemon(&self) -> bool {
        matches!(
            self,
            Action::ToggleAutotile | Action::ToggleFloat | Action::ReloadConfig
        )
    }
}
