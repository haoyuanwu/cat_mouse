use mewstep_core::stage::*;
use std::{fs, path::PathBuf};
mod fullscreen;
mod settings;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{error, run};
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::{error, run};

fn data_dir() -> PathBuf {
    #[cfg(windows)]
    let home = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let home =
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    home.unwrap_or_else(std::env::temp_dir).join("Mewstep")
}
pub fn diagnostic_file() -> Option<PathBuf> {
    if std::env::args_os().nth(1)?.to_str()? == "--smoke-test" {
        Some(PathBuf::from(std::env::args_os().nth(2)?))
    } else {
        None
    }
}
fn load() -> Prefs {
    fs::read_to_string(data_dir().join(SETTINGS))
        .ok()
        .map_or_else(Prefs::default, |s| Prefs::decode(&s))
}
fn save(p: &Prefs) -> std::io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("settings.tmp");
    fs::write(&tmp, p.encode())?;
    fs::rename(tmp, dir.join(SETTINGS))
}
fn studio_path() -> Result<PathBuf, String> {
    let embedded = include_bytes!(concat!(env!("OUT_DIR"), "/Mewstep.html"));
    if !embedded.is_empty() {
        let dir = data_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let p = dir.join(STUDIO_NAME);
        if fs::read(&p).ok().as_deref() != Some(embedded) {
            fs::write(&p, embedded).map_err(|e| e.to_string())?;
        }
        return Ok(p);
    }
    if let Some(path) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(STUDIO_NAME)))
    {
        if path.is_file() {
            return Ok(path);
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web/standalone.html");
    if dev.is_file() {
        Ok(dev)
    } else {
        Err("找不到离线游乐场，请运行 tools/build_web.py 后重新编译。".into())
    }
}
