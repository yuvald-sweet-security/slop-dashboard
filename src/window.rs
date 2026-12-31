//! The window process. It reads the history from stdin, one JSON document per line.

use std::io::Write;
use std::process::ExitCode;
use std::sync::OnceLock;

use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::{Config, WindowBuilder, use_window};
use dioxus::prelude::*;

use crate::feed::{Input, feed};
use crate::forge::Forge;
use crate::host::{Shell, page};
use crate::ui::{CSS, IDLE_JS};

pub const FLAG: &str = "--window";

static INPUT: OnceLock<Input> = OnceLock::new();

pub fn run(forge: Forge) -> ExitCode {
    let (reader, input) = feed(forge);
    let _ = INPUT.set(input);
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            reader.read(&line);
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

/// Sends a line to the agent.
fn tell(line: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

#[component]
fn App() -> Element {
    let input = INPUT.get().expect("set before launch");
    let mut date = use_signal(|| *input.show.borrow());
    let window = use_window();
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
    page(Shell {
        input,
        date,
        start: Default::default(),
        onview: |_, _| {},
        open: |url| drop(webbrowser::open(url)),
        tell,
        ongif: None,
    })
}
