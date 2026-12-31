//! Open MRs or PRs as building sites.

use dioxus::prelude::*;

use crate::forge::Forge;
use crate::sites::{Site, State};

/// What is known about the open work.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    pub sites: Vec<Site>,
    /// Why there is nothing, or nothing new, to show.
    pub note: Option<&'static str>,
}

/// Hangs on the right wall of a building, whose roof has its right corner on the origin.
pub(super) fn crane(state: State) -> Element {
    rsx! {
        // Easier to point at than the thin lines.
        path { fill: "transparent", d: "M-32-46L22-14V26H1V-5H-32Z" }
        path { stroke: "#c98a2e", stroke_width: "2", d: "M0 5H6M0 19H6" }
        path { stroke: "#ffbe52", stroke_width: "1.4", fill: "none", d: "M5 25V-8M10 25V-8M5 25L10 19L5 13L10 7L5 1L10-5" }
        path { stroke: "#c98a2e", stroke_width: "1.2", fill: "none", d: "M10-9L15-25L18-9M15-25L-24-42" }
        path { stroke: "#ffbe52", stroke_width: "1.4", fill: "none", d: "M4-10L-24-42L9-10M4-10V-14L0-14.6M-2-17V-21.5L-6-21.5M-8-24V-28.5L-12-28.5" }
        path { stroke: "#ffbe52", stroke_width: "2.6", d: "M2-9H20" }
        path { fill: "#8d92b5", d: "M14-8h7v7h-7Z" }
        path { fill: "#eceaf6", d: "M0-16h5v6h-5Z" }
        path { class: "cable", stroke: "#d7dcf2", stroke_width: "1.2", d: "M-24-42V-20" }
        g { class: "load",
            path { stroke: "#d7dcf2", stroke_width: "1.2", fill: "none", d: "M-30-14L-24-20L-18-14" }
            path { fill: "#ff905b", d: "M-30-14h12v7h-12Z" }
        }
        if state != State::Open {
            circle { class: "signal", cx: "-24", cy: "-42", r: "3.6", fill: "#fff675" }
        }
    }
}

/// The steel frame of new floors, on a roof that is 68 wide with its center on the origin. It is 43 high.
pub(super) fn floors() -> Element {
    rsx! {
        g { class: "floors",
            // Easier to point at than the thin lines.
            path { fill: "transparent", d: "M-34 0V-26L0-43L34-13V0L0 17Z" }
            path { stroke: "#c98a2e", stroke_width: "1.8", fill: "none", d: "M0-17V-43M-34-13L0-30L34-13M-17-21.5V-34.5" }
            path { stroke: "#ffbe52", stroke_width: "2.4", fill: "none", d: "M-34 0V-26M0 17V-9M34 0V-13M-17 8.5V-17.5M17 8.5V-4.5M-34-13L0 4L34-13M-34-26L0-43M-34-26L0-9" }
            path { stroke: "#ff905b", stroke_width: "3", d: "M0-9L22-20" }
            g { class: "spark",
                path { stroke: "#fff675", stroke_width: "1.8", d: "M0-16V-23M6-14L12-19M-6-14L-12-19" }
                circle { cx: "0", cy: "-9", r: "3.2", fill: "#fff675" }
            }
        }
    }
}

/// Stands on the origin, about 45 high.
pub(super) fn icon(state: State) -> Element {
    rsx! {
        match state {
            State::Failed => rsx! {
                g { class: "flame",
                    path { fill: "#ff563b", d: "M0 0Q-20-1-12-23L-7-16Q1-26-4-40Q10-33 9-18L14-24Q22-3 0 0Z" }
                    path { fill: "#ffdc62", d: "M0 0Q-10-3 1-21Q13-2 0 0Z" }
                }
            },
            State::Fixed => rsx! {
                path { fill: "#ff5860", d: "M-19-17H4V-12H13L19-5V0H-19Z" }
                path { stroke: "#fff", stroke_width: "3", d: "M-16-11H1M8-8H12" }
                circle { cx: "-11", cy: "0", r: "4", fill: "#11152e" }
                circle { cx: "11", cy: "0", r: "4", fill: "#11152e" }
            },
            State::Draft => rsx! {
                g { transform: "scale(1.4)",
                    path { fill: "#5d9bea", d: "M-15-5L0 2L15-5L0-12Z" }
                    path { stroke: "#ffbe52", stroke_width: "1.8", fill: "none", d: "M-15-5V-17M0 2V-10M15-5V-11M-15-17L0-24M-15-17L0-10M0-12V-24M-15-11L0-4L15-11" }
                    circle { cx: "0", cy: "-10", r: "2.8", fill: "#fff675" }
                }
            },
            State::Open | State::Running | State::Retrying => rsx! {
                g { transform: "translate(4 -15) scale(.76)",
                    path { stroke: "#8d92b5", stroke_width: "3", d: "M0 26H15" }
                    {crane(state)}
                }
            },
        }
    }
}

#[component]
pub(super) fn SiteList(work: Work, forge: Forge, onopen: EventHandler<String>) -> Element {
    rsx! {
        div { class: "sites",
            if let Some(note) = work.note {
                span { "{note}" }
            }
            for site in work.sites {
                button { key: "{site.repo} {site.id}",
                    onclick: {
                        let path = site.path(forge);
                        move |_| onopen.call(path.clone())
                    },
                    svg { view_box: "-24 -46 48 54", {icon(site.state)} }
                    span { {site.name()} small { {site.state.label()} } }
                }
            }
        }
    }
}
