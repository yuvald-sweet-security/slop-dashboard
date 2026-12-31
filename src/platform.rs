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

pub const NO_WINDOW: &str = if cfg!(windows) {
    "Slop Meter's window stopped working. It needs the WebView2 Runtime, which you can get from https://developer.microsoft.com/microsoft-edge/webview2"
} else if cfg!(target_os = "macos") {
    "Slop Meter's window stopped working. Open it again from the menu bar."
} else {
    "Slop Meter's window stopped working. It needs WebKitGTK 4.1 and a graphical session."
};

pub const NO_TRAY: &str = "Slop Meter can't show its tray icon. On Linux it needs libayatana-appindicator (libayatana-appindicator on Arch, libayatana-appindicator3-1 on Debian and Ubuntu).";

/// Shows a problem in a dialog of its own, for when there is no window. Only call it on the main thread.
pub fn alert(message: &str) {
    eprintln!("{message}");
    dialog(message, true);
}

/// Like `alert`, when nothing is wrong.
pub fn inform(message: &str) {
    dialog(message, false);
}

/// Release builds for Windows start without the terminal that they were called from.
pub fn use_terminal() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: it only changes where the output of this process goes. It fails if there already is a console.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

#[cfg(not(feature = "desktop"))]
fn dialog(_: &str, _: bool) {}

#[cfg(feature = "desktop")]
fn dialog(message: &str, warning: bool) {
    #[cfg(any(target_os = "macos", windows))]
    {
        let dialog = rfd::MessageDialog::new()
            .set_level(if warning {
                rfd::MessageLevel::Warning
            } else {
                rfd::MessageLevel::Info
            })
            .set_title("Slop Meter")
            .set_description(message);
        // On Windows a dialog runs the thread's event loop, which must not happen inside an event handler.
        #[cfg(windows)]
        let _ = std::thread::spawn(move || dialog.show()).join();
        #[cfg(target_os = "macos")]
        dialog.show();
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    if gtk::init().is_ok() {
        use gtk::prelude::*;
        let dialog = gtk::MessageDialog::new(
            None::<&gtk::Window>,
            gtk::DialogFlags::empty(),
            if warning {
                gtk::MessageType::Warning
            } else {
                gtk::MessageType::Info
            },
            gtk::ButtonsType::Ok,
            message,
        );
        dialog.set_title("Slop Meter");
        dialog.run();
        // SAFETY: nothing else has a reference to the dialog.
        unsafe { dialog.destroy() };
    }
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
