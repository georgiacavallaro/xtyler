//! Rodar o daemon em segundo plano e iniciar junto com a sessão.

use crate::x::{Res, X};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Comando interno que pede ao daemon para encerrar.
pub const QUIT: &str = "__quit__";

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()))
}

fn xdg_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

pub fn log_path() -> PathBuf {
    xdg_dir("XDG_CACHE_HOME", ".cache")
        .join("xtyler")
        .join("daemon.log")
}

fn autostart_path() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join("xtyler.desktop")
}

fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    cond()
}

fn running(x: &X) -> bool {
    x.daemon_owner().ok().flatten().is_some()
}

/// Sobe o daemon em segundo plano, solto do terminal, com o log num arquivo.
pub fn start(x: &X) -> Res<()> {
    if running(x) {
        println!("o daemon já está rodando");
        return Ok(());
    }
    let log = log_path();
    std::fs::create_dir_all(log.parent().unwrap())?;
    let out = std::fs::File::create(&log)?;
    let mut child = Command::new(std::env::current_exe()?)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out)
        // Grupo de processos próprio: fechar o terminal ou apertar Ctrl+C
        // nele não derruba o daemon.
        .process_group(0)
        .spawn()?;
    let ok = wait_until(Duration::from_secs(3), || {
        running(x) || matches!(child.try_wait(), Ok(Some(_)))
    });
    if ok && running(x) {
        // Não espera o filho terminar: ele segue rodando sozinho.
        std::thread::spawn(move || child.wait());
        println!("daemon iniciado em segundo plano (log: {})", log.display());
        Ok(())
    } else {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        Err(format!("o daemon não subiu. Log ({}):\n{text}", log.display()).into())
    }
}

/// Pede ao daemon para encerrar e espera ele sair.
pub fn stop(x: &X) -> Res<bool> {
    if !running(x) {
        println!("o daemon não está rodando");
        return Ok(false);
    }
    x.send_command(QUIT)?;
    if wait_until(Duration::from_secs(3), || !running(x)) {
        println!("daemon encerrado");
        Ok(true)
    } else {
        Err("o daemon não respondeu ao pedido para encerrar".into())
    }
}

pub fn status(x: &X) {
    if running(x) {
        println!("o daemon está rodando (log: {})", log_path().display());
    } else {
        println!("o daemon não está rodando (inicie com: xtyler start)");
    }
    let auto = autostart_path();
    if auto.exists() {
        println!(
            "início automático com a sessão: ligado ({})",
            auto.display()
        );
    } else {
        println!("início automático com a sessão: desligado (ligue com: xtyler autostart)");
    }
}

/// Escapa um argumento para a linha Exec de um arquivo .desktop.
fn desktop_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    // Dentro do arquivo .desktop, a barra invertida também precisa ser dobrada.
    out.replace('\\', "\\\\")
}

/// Cria (ou remove) o arquivo que inicia o daemon junto com a sessão.
pub fn autostart(remove: bool) -> Res<()> {
    let path = autostart_path();
    if remove {
        match std::fs::remove_file(&path) {
            Ok(()) => println!("início automático desligado (removido {})", path.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("o início automático já estava desligado")
            }
            Err(e) => return Err(e.into()),
        }
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let exe = exe
        .to_str()
        .ok_or("caminho do xtyler com caracteres inválidos")?;
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=xtyler\n\
         Comment=Tiling em grade para X11\n\
         Exec={} start\n\
         Terminal=false\n\
         NoDisplay=true\n\
         X-GNOME-Autostart-enabled=true\n\
         X-GNOME-Autostart-Delay=2\n",
        desktop_quote(exe)
    );
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, content)?;
    println!("início automático ligado: {}", path.display());
    println!("comando: {exe} start");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_exec_paths() {
        assert_eq!(
            desktop_quote("/home/a/.cargo/bin/xtyler"),
            "\"/home/a/.cargo/bin/xtyler\""
        );
        assert_eq!(desktop_quote("/tmp/com espaço/x"), "\"/tmp/com espaço/x\"");
        assert_eq!(desktop_quote("/a$b"), "\"/a\\\\$b\"");
    }
}
