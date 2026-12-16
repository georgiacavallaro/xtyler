/// Mensagens de diagnóstico, ativadas com XTYLER_DEBUG=1.
macro_rules! debug {
    ($($t:tt)*) => {
        if std::env::var_os("XTYLER_DEBUG").is_some() {
            eprintln!("xtyler[debug]: {}", format!($($t)*));
        }
    };
}

mod actions;
mod config;
mod daemon;
mod grid;
mod keys;
mod service;
mod tiler;
mod x;

use actions::Action;
use config::{Config, DEFAULT_CONFIG, config_path};
use std::process::ExitCode;

const USAGE: &str = "\
xtyler - tiling em grade para X11 (Linux Mint Cinnamon e outros)

Uso:
  xtyler start             inicia o daemon em segundo plano (atalhos + auto-tiling)
  xtyler stop              encerra o daemon
  xtyler restart           reinicia o daemon (por exemplo, depois de atualizar)
  xtyler status            mostra se o daemon está rodando
  xtyler autostart         inicia o daemon junto com a sessão
  xtyler autostart --remover   deixa de iniciar junto com a sessão
  xtyler daemon            roda o daemon neste terminal (para ver o log)
  xtyler <ação>            executa uma ação na janela ativa e sai
  xtyler init-config       cria ~/.config/xtyler/config.toml com os padrões
  xtyler info              mostra monitores, área de trabalho e a janela ativa
  xtyler list-bindings     lista os atalhos no formato do Cinnamon
  xtyler config-path       mostra o caminho do arquivo de configuração
  xtyler help              esta ajuda

Ações (a seta indica para onde a borda da janela anda):
  shrink-left|right|up|down   reduz uma célula (a borda oposta anda na direção)
  grow-left|right|up|down     aumenta uma célula (a borda do lado anda na direção)
  move-left|right|up|down     move uma célula
  maximize                    ocupa a grade inteira
  retile                      organiza as janelas da área de trabalho atual
  toggle-autotile             liga/desliga o auto-tiling   (precisa do daemon)
  toggle-float                tira/põe a janela do tiling  (precisa do daemon)
  reload-config               relê a configuração          (precisa do daemon)
";

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtyler: {e}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> x::Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{USAGE}");
        return Ok(());
    };
    match cmd {
        "help" | "-h" | "--help" => print!("{USAGE}"),
        "info" => {
            let x = x::X::connect()?;
            println!("monitores: {:?}", x.monitors()?);
            println!("área de trabalho: {:?}", x.workarea()?);
            println!("daemon rodando: {}", x.daemon_owner()?.is_some());
            if let Some(w) = x.active_window()? {
                println!("janela ativa: 0x{w:x} {:?}", x.wm_class(w)?);
                println!("  geometria visível: {:?}", x.visible_geometry(w)?);
            }
        }
        "list-bindings" => {
            // Usado por scripts/cinnamon-instalar-atalhos.sh: "atalho<TAB>ação".
            let cfg = Config::load()?;
            for (combo, action) in &cfg.keybindings {
                let action = Action::parse(action)?;
                println!("{}\t{}", keys::to_accel(combo)?, action.name());
            }
        }
        "config-path" => println!("{}", config_path().display()),
        "init-config" => {
            let path = config_path();
            if path.exists() {
                return Err(format!("{} já existe; não vou sobrescrever", path.display()).into());
            }
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(&path, DEFAULT_CONFIG)?;
            println!("criado {}", path.display());
        }
        "start" => service::start(&x::X::connect()?)?,
        "stop" => {
            service::stop(&x::X::connect()?)?;
        }
        "restart" => {
            let x = x::X::connect()?;
            service::stop(&x)?;
            service::start(&x)?;
        }
        "status" => service::status(&x::X::connect()?),
        "autostart" => {
            let remove = matches!(
                args.get(1).map(String::as_str),
                Some("--remover" | "--remove")
            );
            service::autostart(remove)?;
        }
        "daemon" => {
            let cfg = Config::load()?;
            let x = x::X::connect()?;
            daemon::Daemon::new(x, cfg)?.run()?;
        }
        other => {
            let action = Action::parse(other).map_err(|e| format!("{e}\n\n{USAGE}"))?;
            let x = x::X::connect()?;
            // Com o daemon rodando, ele executa a ação (assim o estado de
            // auto-tiling e de janelas flutuantes fica num só lugar).
            if x.daemon_owner()?.is_some() {
                x.send_command(&action.name())?;
                return Ok(());
            }
            if action.needs_daemon() {
                return Err(
                    format!("\"{}\" precisa do daemon (xtyler daemon)", action.name()).into(),
                );
            }
            let cfg = Config::load()?;
            tiler::Tiler::new(x, cfg).run(action)?;
        }
    }
    Ok(())
}
