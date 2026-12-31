//! What stands in for the city until the first merges arrive: its plans, with buildings going up.

use super::*;
use crate::city::Building;
use crate::stats::{RepoStat, Summary};

/// How tall the buildings are, like lines of code. The biggest come first.
const SIZES: [u64; 11] = [
    90_000, 40_000, 21_000, 9_000, 4_000, 1_500, 700, 300, 120, 60, 30,
];

pub(super) fn city(daylight: bool) -> City {
    let repos = SIZES.iter().enumerate().map(|(i, lines)| RepoStat {
        repo: format!("plan/{i}"),
        color: i % 4,
        mrs: 5,
        lines: *lines,
    });
    let summary = Summary {
        repos: repos.collect(),
        ..Default::default()
    };
    let look = Look {
        mixed: true,
        daylight,
        ..Default::default()
    };
    City::new(&summary, look)
}

/// `i` is its place in the wave that goes through the city.
pub(super) fn building(i: usize, b: &Building) -> Element {
    rsx! {
        g { class: "plan", style: "--i:{i}",
            for (n , (_ , points)) in b.faces.iter().enumerate() {
                polygon { key: "{n}", class: "line", points: "{points}", path_length: "1" }
            }
            g { class: "solid",
                for (n , (_ , points)) in b.faces.iter().enumerate() {
                    polygon { key: "{n}", class: ["left", "right", "roof"][n], points: "{points}" }
                }
                path { class: "dark", d: "{b.dark_left.1}{b.dark_right.1}" }
                path { d: "{b.lit}", fill: "#ffd894" }
            }
            if i % 4 == 1 {
                g { transform: "translate({b.x + b.half:.1} {b.roof_y + b.half / 2.0:.1})", {sites::crane(State::Running)} }
            }
            if i % 4 == 3 {
                g { transform: "translate({b.x:.1} {b.roof_y + b.half / 2.0:.1}) scale({b.half / 34.0:.3})", {sites::floors()} }
            }
        }
    }
}

/// Covers the city, whose middle is on the origin.
pub(super) fn warning() -> Element {
    rsx! {
        g { class: "warning", opacity: "0.5",
            path { d: "M0-118L128 104H-128Z", fill: "#ffd21f", stroke: "#ffd21f", stroke_width: "34", stroke_linejoin: "round" }
            path { d: "M0-104L116 97H-116Z", fill: "none", stroke: "#14172b", stroke_width: "9", stroke_linejoin: "round" }
            path { d: "M-15-48H15L9 34H-9Z", fill: "#14172b", stroke: "#14172b", stroke_width: "8", stroke_linejoin: "round" }
            circle { cx: "0", cy: "66", r: "14", fill: "#14172b" }
        }
    }
}
