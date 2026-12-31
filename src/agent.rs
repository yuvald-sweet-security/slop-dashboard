//! The always-running menu bar (or tray) process. It has no webview; the window is a child process.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::panic::catch_unwind;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use dioxus::desktop::tao::event::{Event, StartCause};
use dioxus::desktop::tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use dioxus::desktop::trayicon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem,
};
use dioxus::desktop::trayicon::{Icon, TrayIcon, TrayIconBuilder};
use jiff::{Timestamp, Zoned, civil::Date};

use crate::config::{Config, Crowd, Experiments};
use crate::forge::{Details, Forge};
use crate::stats::{Dashboard, compact, full};
use crate::store::Store;
use crate::sync::Plan;
use crate::weather::{self, Place, Point, Report, Weather};
use crate::{changelog, location, mock, platform, sync, update, window};

pub const BACKGROUND_FLAG: &str = "--background";
/// How often to look whether the computer moved.
const LOCATE_INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);

enum Msg {
    Data {
        json: Arc<str>,
        lines: u64,
        mrs: usize,
    },
    /// Everyone's merges, as a line for the window.
    Everyone(Arc<str>),
    /// What the window wants to be remembered, as JSON.
    Progress(String),
    /// The user chose other groups in the window.
    Crowd(Crowd),
    Menu(MenuId),
    Open(Option<Date>),
    Update(update::Report),
    Weather(Report),
    Locate,
    Located(Result<Point, String>),
    WindowClosed {
        failed: bool,
    },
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
pub fn run(forge: Forge, mode: Mode, date: Option<Date>, config: Config) -> ExitCode {
    let mut crowd = config.crowd();
    let Config {
        city, experiments, ..
    } = config;
    if mode == Mode::Mock {
        mock::rename_groups(&mut crowd);
    }
    let open = mode != Mode::Background;
    let dir = forge.dir(&if mode == Mode::Mock {
        std::env::temp_dir().join("slop-meter-mock")
    } else {
        platform::data_dir()
    });
    if let Err(e) = std::fs::create_dir_all(&dir) {
        platform::alert(&format!(
            "Slop Meter couldn't create {}: {e}",
            dir.display()
        ));
        return ExitCode::FAILURE;
    }
    let port_file = dir.join("port");
    // The setting is on while this file exists.
    let oled_file = dir.join("oled");
    // The weather follows the computer's location while this file exists. It has the last known one.
    let location_file = dir.join("location");
    let progress_file = dir.join("progress.json");
    let version_file = dir.join("version");
    // The lock lasts as long as this file handle, so it has to stay alive until exit.
    let lock = match std::fs::File::create(dir.join("lock")) {
        Ok(lock) => lock,
        Err(e) => {
            platform::alert(&format!(
                "Slop Meter couldn't write to {}: {e}",
                dir.display()
            ));
            return ExitCode::FAILURE;
        }
    };
    if lock.try_lock().is_err() {
        let port = std::fs::read_to_string(&port_file)
            .ok()
            .and_then(|p| p.parse::<u16>().ok());
        if open && !port.is_some_and(|port| ask_to_open(port, date).is_ok()) {
            platform::alert(
                "Slop Meter is already running, but doesn't answer. Quit it, then start it again.",
            );
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    // The version before an update, until the window has shown what is new.
    let mut updated_from =
        changelog::updated_from(&version_file, dir.join("history.json").exists());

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
        let history = dir.join("history.json");
        move || {
            let publish = |store: &Store| publish(store, &proxy);
            match mode {
                Mode::Mock => mock::run(refreshes, publish),
                _ => sync::run(
                    Plan::mine(forge, Details::default()),
                    history,
                    refreshes,
                    publish,
                ),
            }
        }
    });
    let mut group_sync = None;
    let mut sync_groups = {
        let (dir, proxy) = (dir.clone(), proxy.clone());
        let experiments = experiments.clone();
        move |crowd: &Crowd| {
            let old = group_sync.take();
            group_sync = GroupSync::start(forge, mode, &dir, crowd, &experiments, &proxy, old);
            group_sync.as_ref().map(|s| s.refresh.clone())
        }
    };
    let mut group_refresh = sync_groups(&crowd);

    let (check, checks) = channel();
    if mode != Mode::Mock {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            let report = |report| drop(proxy.send_event(Msg::Update(report)));
            update::watch(checks, update::latest, report)
        });
    }

    let (places, placed) = channel();
    std::thread::spawn({
        let proxy = proxy.clone();
        move || {
            let report = |report| drop(proxy.send_event(Msg::Weather(report)));
            match mode {
                Mode::Mock => mock::weather(placed, report),
                _ => weather::watch(placed, report),
            }
        }
    });
    let locates = city.is_none() && location_file.exists();
    if let Some(city) = &city {
        let _ = places.send(Some(Place::City(city.clone())));
    } else if let Some(point) = std::fs::read_to_string(&location_file)
        .ok()
        .and_then(|text| Point::parse(&text))
    {
        let _ = places.send(Some(Place::Point(point)));
    }
    std::thread::spawn({
        let proxy = proxy.clone();
        move || {
            while proxy.send_event(Msg::Locate).is_ok() {
                std::thread::sleep(LOCATE_INTERVAL);
            }
        }
    });

    let mut tray = None;
    let mut weather = Weather::default();
    // The user just turned the location on, and should hear if it fails.
    let mut asked_to_locate = false;
    let mut child: Option<Sender<Arc<str>>> = None;
    let mut data: Option<Arc<str>> = None;
    let mut everyone: Option<Arc<str>> = None;
    let mut newer: Option<String> = None;
    let mut open_when_ready = open;
    let mut date = date;
    event_loop.run(move |event, _, flow| {
        let _ = &lock;
        *flow = ControlFlow::Wait;
        let mut show = false;
        match event {
            Event::NewEvents(StartCause::Init) => {
                // On Linux this panics when the tray library is missing.
                tray = match catch_unwind(|| Tray::new(forge, oled_file.exists(), city.as_deref(), locates)) {
                    Ok(Ok(tray)) => Some(tray),
                    Ok(Err(e)) => {
                        eprintln!("no tray icon: {e}");
                        None
                    }
                    Err(_) => {
                        platform::alert(platform::NO_TRAY);
                        None
                    }
                }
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
            Event::UserEvent(Msg::Everyone(line)) => {
                if let Some(child) = &child {
                    let _ = child.send(line.clone());
                }
                everyone = Some(line);
            }
            Event::UserEvent(Msg::Progress(json)) => {
                if let Err(e) = std::fs::write(&progress_file, json) {
                    eprintln!("couldn't save the progress: {e}");
                }
            }
            Event::UserEvent(Msg::Crowd(chosen)) => {
                if mode != Mode::Mock
                    && let Err(e) = chosen.save(&crowd, &platform::config_file())
                {
                    platform::alert(&format!("Slop Meter couldn't save your choice. {e}"));
                }
                crowd = chosen;
                // Its thread only ends once nobody can ask it to refresh.
                drop(group_refresh.take());
                group_refresh = sync_groups(&crowd);
            }
            Event::UserEvent(Msg::Open(requested)) => {
                date = requested;
                show = true;
            }
            Event::UserEvent(Msg::Update(update::Report::Newer { version, asked })) => {
                if let Some(tray) = &mut tray {
                    tray.offer_update(&version);
                }
                if let Some(child) = &child {
                    let _ = child.send(window::update_line(&version).into());
                }
                newer = Some(version);
                if asked {
                    let _ = webbrowser::open(update::PAGE);
                }
            }
            Event::UserEvent(Msg::Update(update::Report::UpToDate)) => {
                platform::inform(concat!(
                    "Slop Meter ",
                    env!("CARGO_PKG_VERSION"),
                    " is the latest version."
                ));
            }
            Event::UserEvent(Msg::Update(update::Report::Failed)) => {
                platform::alert("Slop Meter couldn't check for updates. Try again later.");
            }
            Event::UserEvent(Msg::Weather(Report::Weather(latest))) => {
                weather = latest;
                if let Some(child) = &child {
                    let _ = child.send(window::weather_line(weather).into());
                }
            }
            Event::UserEvent(Msg::Weather(Report::UnknownCity(city))) => {
                platform::alert(&format!(
                    "Slop Meter can't find the city \"{city}\" to get its weather. Try another spelling or a bigger city nearby in {}.",
                    platform::config_file().display()
                ));
            }
            Event::UserEvent(Msg::Locate) => {
                if city.is_none() && location_file.exists() {
                    let proxy = proxy.clone();
                    location::find(move |found| drop(proxy.send_event(Msg::Located(found))));
                }
            }
            // The option may have been turned off in the meantime.
            Event::UserEvent(Msg::Located(_)) if !location_file.exists() => {}
            Event::UserEvent(Msg::Located(Ok(point))) => {
                asked_to_locate = false;
                if let Err(e) = std::fs::write(&location_file, point.to_string()) {
                    eprintln!("couldn't save the location: {e}");
                }
                let _ = places.send(Some(Place::Point(point)));
            }
            Event::UserEvent(Msg::Located(Err(message))) => {
                if std::mem::take(&mut asked_to_locate) {
                    let _ = std::fs::remove_file(&location_file);
                    if let Some(tray) = &tray {
                        tray.location.set_checked(false);
                    }
                    platform::alert(&format!(
                        "{message} You can also name a city in {}, like city = \"London\".",
                        platform::config_file().display()
                    ));
                } else {
                    eprintln!("{message}");
                }
            }
            Event::UserEvent(Msg::WindowClosed { failed }) => {
                child = None;
                if failed {
                    platform::alert(platform::NO_WINDOW);
                }
            }
            Event::UserEvent(Msg::Menu(id)) => match id.0.as_str() {
                OPEN => {
                    date = None;
                    show = true;
                }
                OLED => {
                    if let Some(tray) = &tray {
                        let on = tray.oled.is_checked();
                        let saved = if on {
                            std::fs::write(&oled_file, "")
                        } else {
                            std::fs::remove_file(&oled_file)
                        };
                        if let Err(e) = saved {
                            eprintln!("couldn't save the OLED setting: {e}");
                        }
                        if let Some(child) = &child {
                            let _ = child.send(window::oled_line(on).into());
                        }
                    }
                }
                LOCATION => {
                    if let Some(tray) = &tray {
                        asked_to_locate = tray.location.is_checked();
                        let saved = if asked_to_locate {
                            std::fs::write(&location_file, "")
                        } else {
                            let _ = places.send(None);
                            std::fs::remove_file(&location_file)
                        };
                        match saved {
                            Ok(()) => drop(proxy.send_event(Msg::Locate)),
                            Err(e) => eprintln!("couldn't save the location setting: {e}"),
                        }
                    }
                }
                CHECK => drop(check.send(())),
                UPDATE => drop(webbrowser::open(update::PAGE)),
                SYNC => {
                    let _ = refresh.send(());
                    if let Some(refresh) = &group_refresh {
                        let _ = refresh.send(());
                    }
                }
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
                        let _ = tx.send(window::experiments_line(&experiments).into());
                        let _ = tx.send(window::crowd_line(&crowd).into());
                        let saved = std::fs::read_to_string(&progress_file);
                        let _ = tx.send(window::progress_line(saved.unwrap_or_default().trim()).into());
                        let _ = tx.send(json.clone());
                        if let Some(everyone) = &everyone {
                            let _ = tx.send(everyone.clone());
                        }
                        let _ = tx.send(window::oled_line(oled_file.exists()).into());
                        let _ = tx.send(window::weather_line(weather).into());
                        if let Some(version) = &newer {
                            let _ = tx.send(window::update_line(version).into());
                        }
                        if let Some(seen) = updated_from.take() {
                            let _ = tx.send(window::news_line(&seen).into());
                        }
                        child = Some(tx);
                    }
                    Err(e) => platform::alert(&format!(
                        "Slop Meter couldn't open its window: {e}. If you moved the app, quit it and start it again."
                    )),
                },
                (None, None) => open_when_ready = true,
            }
        }
    })
}

/// The thread that fetches everyone's merges.
struct GroupSync {
    refresh: Sender<()>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl GroupSync {
    /// Takes over from `old`, which may be in the middle of a sync. Does nothing without groups.
    fn start(
        forge: Forge,
        mode: Mode,
        dir: &Path,
        crowd: &Crowd,
        experiments: &Experiments,
        proxy: &EventLoopProxy<Msg>,
        old: Option<GroupSync>,
    ) -> Option<Self> {
        let old = old.map(|old| {
            old.stop.store(true, Relaxed);
            old.thread
        });
        let groups = crowd.groups();
        if groups.is_empty() {
            return None;
        }
        let (refresh, refreshes) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let history = dir.join("everyone.json");
        let archive = experiments
            .hall_of_fame
            .then(|| (dir.join("hall-of-fame.json"), crowd.clone()));
        let details = Details {
            authors: experiments.developer_profiles
                || experiments.league
                || experiments.hall_of_fame
                || experiments.district_wars
                || experiments.team_management
                || experiments.company_hq,
        };
        let plan = Plan::groups(forge, groups, details, stop.clone());
        let proxy = proxy.clone();
        let thread = std::thread::spawn(move || {
            // Both write to the same file.
            if let Some(old) = old {
                let _ = old.join();
            }
            let publish = |store: &Store| {
                let mut enriched;
                let data = if let Some((path, crowd)) = &archive {
                    enriched = store.clone();
                    enriched.honors = crate::honors::archive(path, crowd, store, &Zoned::now());
                    &enriched
                } else {
                    store
                };
                match serde_json::to_string(data) {
                    Ok(json) => {
                        let line = window::everyone_line(&json).into();
                        let _ = proxy.send_event(Msg::Everyone(line));
                    }
                    Err(e) => eprintln!("couldn't encode everyone's history: {e}"),
                }
            };
            match mode {
                Mode::Mock => publish(&mock::everyone(Timestamp::now())),
                _ => sync::run(plan, history, refreshes, publish),
            }
        });
        Some(GroupSync {
            refresh,
            stop,
            thread,
        })
    }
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
        .stdout(Stdio::piped())
        .spawn()?;
    if let Some(stdout) = child.stdout.take() {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(json) = window::read_progress(&line) {
                    let _ = proxy.send_event(Msg::Progress(json.into()));
                } else if let Some(crowd) = window::read_crowd(&line) {
                    let _ = proxy.send_event(Msg::Crowd(crowd));
                }
            }
        });
    }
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
        let failed = !child.wait().is_ok_and(|status| status.success());
        let _ = proxy.send_event(Msg::WindowClosed { failed });
    });
    Ok(tx)
}

const OPEN: &str = "open";
const UPDATE: &str = "update";
const CHECK: &str = "check";
const SYNC: &str = "sync";
const OLED: &str = "oled";
const LOCATION: &str = "location";
const LOGIN: &str = "login";
const QUIT: &str = "quit";

struct Tray {
    forge: Forge,
    icon: TrayIcon,
    menu: Menu,
    login: CheckMenuItem,
    oled: CheckMenuItem,
    location: CheckMenuItem,
    update: Option<MenuItem>,
}

impl Tray {
    /// `city` is the one from the config file, which wins over the location.
    fn new(
        forge: Forge,
        oled: bool,
        city: Option<&str>,
        locates: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let login = CheckMenuItem::with_id(
            LOGIN,
            "Start at Login",
            true,
            platform::starts_at_login(forge),
            None,
        );
        let oled = CheckMenuItem::with_id(OLED, "Protect OLED Screen", true, oled, None);
        let location = match city {
            Some(city) => {
                let text = format!("Weather in {}", city.replace('&', "&&"));
                CheckMenuItem::with_id(LOCATION, text, false, true, None)
            }
            None => {
                CheckMenuItem::with_id(LOCATION, "Use My Location for Weather", true, locates, None)
            }
        };
        let menu = Menu::with_items(&[
            &MenuItem::with_id(OPEN, "Open Slop Meter", true, None),
            &MenuItem::with_id(SYNC, "Sync Now", true, None),
            &MenuItem::with_id(CHECK, "Check for Updates", true, None),
            &PredefinedMenuItem::separator(),
            &login,
            &oled,
            &location,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, "Quit Slop Meter", true, None),
        ])?;
        let size = 36;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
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
        Ok(Tray {
            forge,
            icon,
            menu,
            login,
            oled,
            location,
            update: None,
        })
    }

    fn offer_update(&mut self, version: &str) {
        let text = format!("Get Slop Meter {version}");
        match &self.update {
            Some(item) => item.set_text(text),
            None => {
                let item = MenuItem::with_id(UPDATE, text, true, None);
                if let Err(e) = self.menu.insert(&item, 0) {
                    eprintln!("couldn't add the update to the menu: {e}");
                }
                self.update = Some(item);
            }
        }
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
