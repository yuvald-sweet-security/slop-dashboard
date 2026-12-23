//! The window process. It reads the history from stdin, one JSON document per line.

use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::{Config, WindowBuilder, use_window};
use dioxus::prelude::*;
use jiff::{Zoned, civil::Date};
use tokio::sync::watch;

use crate::forge::Forge;
use crate::stats::Dashboard;
use crate::store::Store;
use crate::ui::{CSS, IDLE_JS, Page};

pub const FLAG: &str = "--window";
const SHOW: &str = "show ";
const UPDATE: &str = "update ";
const OLED: &str = "oled ";

/// The line that brings the window to the front with `date`, or today, in the main view.
pub fn show_line(date: Option<Date>) -> String {
    let date = date.map(|d| d.to_string()).unwrap_or_default();
    format!("{SHOW}{date}")
}

/// The line that offers a newer version.
pub fn update_line(version: &str) -> String {
    format!("{UPDATE}{version}")
}

/// The line that turns the protection against burn-in on or off.
pub fn oled_line(on: bool) -> String {
    format!("{OLED}{on}")
}

struct Input {
    forge: Forge,
    store: watch::Receiver<Arc<Store>>,
    show: watch::Receiver<Option<Date>>,
    update: watch::Receiver<Option<String>>,
    oled: watch::Receiver<bool>,
}
static INPUT: OnceLock<Input> = OnceLock::new();

pub fn run(forge: Forge) -> ExitCode {
    let (store_tx, store) = watch::channel(Arc::default());
    let (show_tx, show) = watch::channel(None);
    let (update_tx, update) = watch::channel(None);
    let (oled_tx, oled) = watch::channel(false);
    let _ = INPUT.set(Input {
        forge,
        store,
        show,
        update,
        oled,
    });
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if let Some(date) = line.strip_prefix(SHOW) {
                let _ = show_tx.send(date.parse().ok());
            } else if let Some(version) = line.strip_prefix(UPDATE) {
                let _ = update_tx.send(Some(version.into()));
            } else if let Some(on) = line.strip_prefix(OLED) {
                let _ = oled_tx.send(on == "true");
            } else if let Ok(store) = serde_json::from_str(&line) {
                let _ = store_tx.send(Arc::new(store));
            }
        }
        std::process::exit(0);
    });
    let window = WindowBuilder::new()
        .with_title("Slop Meter")
        .with_inner_size(LogicalSize::new(1280.0, 850.0))
        .with_min_inner_size(LogicalSize::new(860.0, 600.0));
    let mut config = Config::new()
        .with_window(window)
        .with_background_color((10, 13, 28, 255))
        .with_custom_head(format!("<style>{CSS}</style><script>{IDLE_JS}</script>"))
        .with_disable_context_menu(true);
    // Only macOS keeps the menu outside the window.
    if !cfg!(target_os = "macos") {
        config = config.with_menu(None);
    }
    LaunchBuilder::desktop().with_cfg(config).launch(App);
    ExitCode::SUCCESS
}

#[component]
fn App() -> Element {
    let input = INPUT.get().expect("set before launch");
    let mut store = use_signal(|| input.store.borrow().clone());
    let mut date = use_signal(|| *input.show.borrow());
    let mut now = use_signal(Zoned::now);
    let mut update = use_signal(|| input.update.borrow().clone());
    let mut oled = use_signal(|| *input.oled.borrow());
    let window = use_window();

    use_future(move || async move {
        let mut updates = input.store.clone();
        loop {
            let latest = updates.borrow_and_update().clone();
            store.set(latest);
            if updates.changed().await.is_err() {
                return;
            }
        }
    });
    use_future(move || {
        let window = window.clone();
        async move {
            let mut requests = input.show.clone();
            while requests.changed().await.is_ok() {
                let requested = *requests.borrow_and_update();
                date.set(requested);
                window.set_minimized(false);
                window.set_focus();
            }
        }
    });
    use_future(move || async move {
        let mut updates = input.update.clone();
        loop {
            let latest = updates.borrow_and_update().clone();
            update.set(latest);
            if updates.changed().await.is_err() {
                return;
            }
        }
    });
    use_future(move || async move {
        let mut changes = input.oled.clone();
        loop {
            let on = *changes.borrow_and_update();
            oled.set(on);
            if changes.changed().await.is_err() {
                return;
            }
        }
    });
    // A new day starts even when nothing is merged.
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let current = Zoned::now();
            if current.date() != now.peek().date() {
                now.set(current);
            }
        }
    });

    let dashboard = use_memo(move || {
        let store = store.read();
        Dashboard::new(&store.mrs, store.covered_from, &now.read(), date())
    });
    let problem = use_memo(move || store.read().problem.clone());
    let host = use_memo(move || store.read().host.clone());
    rsx! {
        Page { dashboard: dashboard(), problem: problem(), host: host(), update: update(), oled: oled(), forge: input.forge, onopen: move |path| {
            if let Some(host) = &store.peek().host {
                let _ = webbrowser::open(&format!("https://{host}/{path}"));
            }
        } }
    }
}
