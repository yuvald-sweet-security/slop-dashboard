//! Everything that differs between macOS, Windows and Linux.

use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::forge::Forge;

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

fn env_dir(name: &str, fallback: &str) -> PathBuf {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

/// `SLOP_METER_DATA_DIR` replaces the usual place, which also allows a second copy to run.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SLOP_METER_DATA_DIR") {
        dir.into()
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Slop Meter")
    } else if cfg!(windows) {
        env_dir("LOCALAPPDATA", "AppData/Local").join("Slop Meter")
    } else {
        env_dir("XDG_DATA_HOME", ".local/share").join("slop-meter")
    }
}

pub fn config_file() -> PathBuf {
    let dir = if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Slop Meter")
    } else if cfg!(windows) {
        env_dir("APPDATA", "AppData/Roaming").join("Slop Meter")
    } else {
        env_dir("XDG_CONFIG_HOME", ".config").join("slop-meter")
    };
    dir.join("config.toml")
}

/// `glab` or `gh`, also from the usual install locations: apps started at login don't get the shell's PATH.
pub fn cli(name: &str) -> Command {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let usual = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/home/linuxbrew/.linuxbrew/bin",
        "/snap/bin",
    ]
    .map(PathBuf::from);
    let found = std::env::split_paths(&path)
        .chain(usual)
        .chain([home().join(".local/bin"), home().join("go/bin")])
        .map(|dir| dir.join(&name))
        .find(|p| p.is_file());
    #[allow(unused_mut)]
    let mut command = Command::new(found.unwrap_or_else(|| name.into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(target_os = "macos")]
mod login {
    use super::*;

    fn file(id: &str) -> PathBuf {
        home().join(format!("Library/LaunchAgents/com.yuvald.{id}.plist"))
    }
    pub fn enabled(id: &str) -> bool {
        file(id).is_file()
    }
    pub fn enable(id: &str, exe: &str, flags: [&str; 2]) -> io::Result<()> {
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        std::fs::create_dir_all(home().join("Library/LaunchAgents"))?;
        std::fs::write(
            file(id),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.yuvald.{id}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>{}</string><string>{}</string></array>
<key>RunAtLoad</key><true/>
<key>ProcessType</key><string>Interactive</string>
</dict></plist>
"#,
                flags[0], flags[1]
            ),
        )
    }
    pub fn disable(id: &str) -> io::Result<()> {
        std::fs::remove_file(file(id))
    }
}

#[cfg(windows)]
mod login {
    use super::*;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

    fn reg(args: &[&str]) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        let status = Command::new("reg")
            .args(args)
            .creation_flags(0x0800_0000)
            .output()?
            .status;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("reg failed"))
        }
    }
    pub fn enabled(id: &str) -> bool {
        reg(&["query", KEY, "/v", id]).is_ok()
    }
    pub fn enable(id: &str, exe: &str, flags: [&str; 2]) -> io::Result<()> {
        reg(&[
            "add",
            KEY,
            "/v",
            id,
            "/t",
            "REG_SZ",
            "/f",
            "/d",
            &format!("\"{exe}\" {}", flags.join(" ")),
        ])
    }
    pub fn disable(id: &str) -> io::Result<()> {
        reg(&["delete", KEY, "/v", id, "/f"])
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod login {
    use super::*;

    fn file(id: &str) -> PathBuf {
        env_dir("XDG_CONFIG_HOME", ".config").join(format!("autostart/{id}.desktop"))
    }
    pub fn enabled(id: &str) -> bool {
        file(id).is_file()
    }
    pub fn enable(id: &str, exe: &str, flags: [&str; 2]) -> io::Result<()> {
        std::fs::create_dir_all(file(id).parent().unwrap_or(&home()))?;
        std::fs::write(
            file(id),
            format!(
                "[Desktop Entry]\nType=Application\nName=Slop Meter\nExec=\"{exe}\" {}\n",
                flags.join(" ")
            ),
        )
    }
    pub fn disable(id: &str) -> io::Result<()> {
        std::fs::remove_file(file(id))
    }
}

fn login_id(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "slop-meter",
        Forge::GitHub => "slop-meter-github",
    }
}

pub fn starts_at_login(forge: Forge) -> bool {
    login::enabled(login_id(forge))
}

pub fn set_start_at_login(on: bool, forge: Forge, flag: &str) -> io::Result<()> {
    let id = login_id(forge);
    if !on {
        return login::disable(id);
    }
    let exe = std::env::current_exe()?;
    login::enable(id, &exe.to_string_lossy(), [forge.flag(), flag])
}
