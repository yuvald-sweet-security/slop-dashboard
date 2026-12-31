//! The dialog that replays a period.

use std::fmt::Write;
use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;

use super::pressed;
use crate::cinema::{HEIGHT, PALETTE, WIDTH, frame, gif, save};
use crate::stats::{Dashboard, Period, full};

/// Gets a GIF, and returns what to say about it. `None` saves it in the home folder.
pub type OnGif = Option<Callback<Vec<u8>, String>>;

/// How long a replay takes at normal speed, and the most steps in it.
const LENGTH_MS: usize = 30_000;
const MOST_STEPS: usize = 300;

/// Shows the merges as they were when it opened.
#[component]
pub(super) fn Cinema(
    dashboard: ReadSignal<Dashboard>,
    initial: Period,
    ongif: OnGif,
    onclose: EventHandler<()>,
) -> Element {
    let d = use_hook(|| Arc::new(dashboard.peek().clone()));
    let mut period = use_signal(|| initial);
    let mut position = use_signal(|| 0);
    let mut playing = use_signal(|| true);
    let mut speed = use_signal(|| 1);
    let mut status = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut timer = use_signal(|| None::<dioxus::core::Task>);
    use_effect({
        let d = d.clone();
        move || {
            if let Some(task) = timer.write().take() {
                task.cancel();
            }
            let (now, end) = (position(), d.changes(period()).len());
            let pause = LENGTH_MS / end.clamp(1, MOST_STEPS) / speed();
            if playing() && now < end {
                timer.set(Some(spawn(async move {
                    tokio::time::sleep(Duration::from_millis(pause.clamp(25, 1200) as u64)).await;
                    position.set((now + end.div_ceil(MOST_STEPS)).min(end));
                })));
            }
        }
    });
    let mut play = move || {
        position.set(0);
        playing.set(true);
    };
    let shown = period();
    let total = d.summary(shown);
    let mrs = d.changes(shown);
    let count = position().min(mrs.len());
    let ended = count == mrs.len();
    let periods = [
        (Period::Day, &d.names.day),
        (Period::Week, &d.names.week),
        (Period::Month, &d.names.month),
    ];
    rsx! {
        div { class: "backdrop", onclick: move |_| onclose.call(()),
            div { class: "dialog cinema", role: "dialog", "aria-modal": "true", "aria-label": "Slop cinema", tabindex: "-1",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| if e.key() == Key::Escape { onclose.call(()) },
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                div { class: "top",
                    h2 { "Slop cinema" }
                    button { onclick: move |_| onclose.call(()), "Close" }
                }
                div { class: "tabs",
                    for (choice , name) in periods {
                        button { "aria-pressed": pressed(choice == shown),
                            onclick: move |_| {
                                period.set(choice);
                                play();
                            },
                            "{name}"
                        }
                    }
                }
                if mrs.is_empty() {
                    p { "Nothing merged." }
                } else {
                    svg { view_box: "0 0 {WIDTH} {HEIGHT}", shape_rendering: "crispEdges",
                        for (i , (color , path)) in paths(&d, shown, count).into_iter().enumerate() {
                            path { key: "{i}", d: "{path}", fill: "{color}" }
                        }
                    }
                    input { r#type: "range", "aria-label": "Merges", min: "0", max: "{mrs.len()}", value: "{count}",
                        oninput: move |e| {
                            playing.set(false);
                            position.set(e.value().parse().unwrap_or(0));
                        }
                    }
                    div { class: "tabs",
                        button { onclick: move |_| if ended { play() } else { playing.toggle() },
                            if ended { "Replay" } else if playing() { "Pause" } else { "Play" }
                        }
                        for rate in [1, 2, 4] {
                            button { "aria-pressed": pressed(rate == speed()), onclick: move |_| speed.set(rate), "{rate}×" }
                        }
                        // Disabling it would take the focus, and Escape with it.
                        button { "aria-disabled": pressed(saving()),
                            onclick: {
                                let d = d.clone();
                                move |_| {
                                    if saving() {
                                        return;
                                    }
                                    let d = d.clone();
                                    saving.set(true);
                                    status.set("Saving…".into());
                                    spawn(async move {
                                        let make = move || gif(&d, shown).map_err(|e| e.to_string());
                                        status.set(match (tokio::task::spawn_blocking(make).await, ongif) {
                                            (Ok(Ok(gif)), Some(ongif)) => ongif.call(gif),
                                            (Ok(Ok(gif)), None) => match save(&gif) {
                                                Ok(path) => format!("Saved {}", path.display()),
                                                Err(message) => message,
                                            },
                                            (Ok(Err(message)), _) => message,
                                            (Err(e), _) => e.to_string(),
                                        });
                                        saving.set(false);
                                    });
                                }
                            },
                            "Save GIF"
                        }
                    }
                    if ended {
                        p { "{full(total.mrs as u64)} merges · {total.repos.len()} repositories · {full(total.lines())} lines" }
                        if let Some(repo) = total.repos.first() {
                            p { "Most changed: {repo.repo}, {full(repo.lines)} lines" }
                        }
                    } else if let Some(mr) = count.checked_sub(1).and_then(|i| mrs.get(i)) {
                        p { "{mr.name()} · +{full(mr.added)} −{full(mr.deleted)}" }
                    }
                }
                p { role: "status", "{status}" }
            }
        }
    }
}

/// The frame as few paths, each with its color.
fn paths(d: &Dashboard, period: Period, count: usize) -> Vec<(String, String)> {
    let mut paths: Vec<(usize, String)> = Vec::new();
    for b in frame(d, period, count) {
        if paths.last().is_none_or(|(color, _)| *color != b.color) {
            paths.push((b.color, String::new()));
        }
        if let Some((_, path)) = paths.last_mut() {
            let _ = write!(path, "M{} {}h{}v{}h-{}Z", b.x, b.y, b.w, b.h, b.w);
        }
    }
    let rgb = |[r, g, b]: [u8; 3]| format!("rgb({r},{g},{b})");
    paths
        .into_iter()
        .map(|(color, path)| (rgb(PALETTE[color]), path))
        .collect()
}
