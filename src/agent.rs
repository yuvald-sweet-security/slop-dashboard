//! The always-running menu bar (or tray) process. It has no webview; the window is a child process.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use dioxus::desktop::tao::event::{Event, StartCause};
use dioxus::desktop::tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use dioxus::desktop::trayicon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem,
};
use dioxus::desktop::trayicon::{Icon, TrayIcon, TrayIconBuilder};
use jiff::{Zoned, civil::Date};

use crate::forge::Forge;
use crate::stats::{Dashboard, compact, full};
use crate::store::Store;
use crate::{mock, platform, sync, window};

pub const BACKGROUND_FLAG: &str = "--background";

enum Msg {
    Data {
        json: Arc<str>,
        lines: u64,
        mrs: usize,
    },
    Menu(MenuId),
    Open(Option<Date>),
    WindowClosed,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Open the window on start.
    Open,
    /// Only show the menu bar item.
    Background,
    /// Like `Open`, with made-up data.
    Mock,
}

/// `date` is the day to show first instead of today.
pub fn run(forge: Forge, mode: Mode, date: Option<Date>) -> ExitCode {
    let open = mode != Mode::Background;
    let dir = forge.dir(&if mode == Mode::Mock {
        std::env::temp_dir().join("slop-meter-mock")
    } else {
        platform::data_dir()
    });
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("couldn't create {}: {e}", dir.display());
        return ExitCode::FAILURE;
    }
    let port_file = dir.join("port");
    // The lock lasts as long as this file handle, so it has to stay alive until exit.
    let lock = match std::fs::File::create(dir.join("lock")) {
        Ok(lock) => lock,
        Err(e) => {
            eprintln!("couldn't open the lock file: {e}");
            return ExitCode::FAILURE;
        }
    };
    if lock.try_lock().is_err() {
        let port = std::fs::read_to_string(&port_file)
            .ok()
            .and_then(|p| p.parse::<u16>().ok());
        if open && !port.is_some_and(|port| ask_to_open(port, date).is_ok()) {
            eprintln!("Slop Meter is already running, but didn't answer");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    #[cfg(target_os = "macos")]
    {
        use dioxus::desktop::tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
    }
    let proxy = event_loop.create_proxy();
    listen_for_open(&port_file, proxy.clone());
    MenuEvent::set_event_handler(Some({
        let proxy = proxy.clone();
        move |e: MenuEvent| drop(proxy.send_event(Msg::Menu(e.id)))
    }));

    let (refresh, refreshes) = channel();
    std::thread::spawn({
        let proxy = proxy.clone();
        move || {
            let publish = |store: &Store| publish(store, &proxy);
            match mode {
                Mode::Mock => mock::run(refreshes, publish),
                _ => sync::run(forge, dir.join("history.json"), refreshes, publish),
            }
        }
    });

    let mut tray = None;
    let mut child: Option<Sender<Arc<str>>> = None;
    let mut data: Option<Arc<str>> = None;
    let mut open_when_ready = open;
    let mut date = date;
    event_loop.run(move |event, _, flow| {
        let _ = &lock;
        *flow = ControlFlow::Wait;
        let mut show = false;
        match event {
            Event::NewEvents(StartCause::Init) => {
                tray = Tray::new(forge)
                    .map_err(|e| eprintln!("no tray icon: {e}"))
                    .ok()
            }
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } => {
                date = None;
                show = true;
            }
            Event::UserEvent(Msg::Data { json, lines, mrs }) => {
                if let Some(tray) = &tray {
                    tray.show(lines, mrs);
                }
                if let Some(child) = &child {
                    let _ = child.send(json.clone());
                }
                data = Some(json);
                show = std::mem::take(&mut open_when_ready);
            }
            Event::UserEvent(Msg::Open(requested)) => {
                date = requested;
                show = true;
            }
            Event::UserEvent(Msg::WindowClosed) => child = None,
            Event::UserEvent(Msg::Menu(id)) => match id.0.as_str() {
                OPEN => {
                    date = None;
                    show = true;
                }
                SYNC => drop(refresh.send(())),
                LOGIN => {
                    if let Some(tray) = &tray {
                        let on = tray.login.is_checked();
                        if let Err(e) = platform::set_start_at_login(on, forge, BACKGROUND_FLAG) {
                            eprintln!("couldn't change start at login: {e}");
                            tray.login.set_checked(!on);
                        }
                    }
                }
                QUIT => *flow = ControlFlow::Exit,
                _ => {}
            },
            _ => {}
        }
        if show {
            match (&child, &data) {
                (Some(child), _) => drop(child.send(window::show_line(date).into())),
                (None, Some(json)) => match spawn_window(forge, &proxy) {
                    Ok(tx) => {
                        let _ = tx.send(window::show_line(date).into());
                        let _ = tx.send(json.clone());
                        child = Some(tx);
                    }
                    Err(e) => eprintln!("couldn't open the window: {e}"),
                },
                (None, None) => open_when_ready = true,
            }
        }
    })
}

fn publish(store: &Store, proxy: &EventLoopProxy<Msg>) {
    let today = Dashboard::new(&store.mrs, store.covered_from, &Zoned::now(), None).day;
    match serde_json::to_string(store) {
        Ok(json) => drop(proxy.send_event(Msg::Data {
            json: json.into(),
            lines: today.lines(),
            mrs: today.mrs,
        })),
        Err(e) => eprintln!("couldn't encode the history: {e}"),
    }
}

fn ask_to_open(port: u16, date: Option<Date>) -> std::io::Result<()> {
    let date = date.map(|d| d.to_string()).unwrap_or_default();
    TcpStream::connect((Ipv4Addr::LOCALHOST, port))?.write_all(date.as_bytes())
}

/// Starting the app a second time connects here and sends the date to show, or nothing for today.
fn listen_for_open(port_file: &std::path::Path, proxy: EventLoopProxy<Msg>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|l| {
        std::fs::write(port_file, l.local_addr()?.port().to_string())?;
        Ok(l)
    });
    match listener {
        Ok(listener) => {
            std::thread::spawn(move || {
                listener.incoming().flatten().for_each(|stream| {
                    let mut date = String::new();
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    let _ = stream.take(16).read_to_string(&mut date);
                    let _ = proxy.send_event(Msg::Open(date.parse().ok()));
                })
            });
        }
        Err(e) => eprintln!("a second launch won't open the window: {e}"),
    }
}

/// Each line sent on the returned channel goes to the window's stdin. The window exits when its stdin closes.
fn spawn_window(forge: Forge, proxy: &EventLoopProxy<Msg>) -> std::io::Result<Sender<Arc<str>>> {
    let mut child = Command::new(std::env::current_exe()?)
        .args([window::FLAG, forge.flag()])
        .stdin(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    let (tx, rx) = channel::<Arc<str>>();
    std::thread::spawn(move || {
        let Some(mut stdin) = stdin else { return };
        for line in rx {
            if writeln!(stdin, "{line}")
                .and_then(|()| stdin.flush())
                .is_err()
            {
                return;
            }
        }
    });
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        let _ = proxy.send_event(Msg::WindowClosed);
    });
    Ok(tx)
}

const OPEN: &str = "open";
const SYNC: &str = "sync";
const LOGIN: &str = "login";
const QUIT: &str = "quit";

struct Tray {
    forge: Forge,
    icon: TrayIcon,
    login: CheckMenuItem,
}

impl Tray {
    fn new(forge: Forge) -> Result<Self, Box<dyn std::error::Error>> {
        let login = CheckMenuItem::with_id(
            LOGIN,
            "Start at Login",
            true,
            platform::starts_at_login(forge),
            None,
        );
        let menu = Menu::with_items(&[
            &MenuItem::with_id(OPEN, "Open Slop Meter", true, None),
            &MenuItem::with_id(SYNC, "Sync Now", true, None),
            &PredefinedMenuItem::separator(),
            &login,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, "Quit Slop Meter", true, None),
        ])?;
        let size = 36;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(Icon::from_rgba(
                skyline(
                    size,
                    if cfg!(target_os = "macos") {
                        [0, 0, 0]
                    } else {
                        [0xd5, 0x51, 0x81]
                    },
                ),
                size,
                size,
            )?)
            .with_icon_as_template(true)
            .build()?;
        Ok(Tray { forge, icon, login })
    }

    fn show(&self, lines: u64, mrs: usize) {
        self.icon.set_title(Some(compact(lines)));
        let plural = if mrs == 1 { "" } else { "s" };
        let _ = self.icon.set_tooltip(Some(format!(
            "Today: {} lines of slop, {mrs} {}{plural} merged",
            full(lines),
            self.forge.noun()
        )));
    }
}

/// Three buildings with cut-out windows, as RGBA.
fn skyline(size: u32, [r, g, b]: [u8; 3]) -> Vec<u8> {
    let unit = f64::from(size) / 18.0;
    let solid = |x: f64, y: f64| {
        let (left, top) = match x {
            1.0..6.0 => (1.0, 8.0),
            6.5..11.5 => (6.5, 2.0),
            12.0..17.0 => (12.0, 5.5),
            _ => return false,
        };
        let (wx, wy) = (x - left, y - top - 1.5);
        let window = wy >= 0.0
            && wy % 3.0 < 1.5
            && ((1.0..2.0).contains(&wx) || (3.0..4.0).contains(&wx))
            && y < 15.0;
        (top..17.0).contains(&y) && !window
    };
    (0..size * size)
        .flat_map(|i| {
            let hits = (0..16).filter(|s| {
                let at = |p: u32, sub: u32| (f64::from(p) + (f64::from(sub) + 0.5) / 4.0) / unit;
                solid(at(i % size, s % 4), at(i / size, s / 4))
            });
            [r, g, b, (hits.count() * 255 / 16) as u8]
        })
        .collect()
}
