//! Draws the rewards that the city wears.

use std::fmt::Write;

use super::*;
use crate::city::Point;
use crate::wardrobe::Reward;

/// What to wear of each kind. Locked rewards say which goal unlocks them.
#[component]
pub(super) fn Picker(
    career: Vec<Goal>,
    outfit: Outfit,
    onwear: EventHandler<(Kind, Option<Reward>)>,
) -> Element {
    rsx! {
        for kind in Kind::ALL {
            h2 { key: "{kind.name()}", class: "next", {kind.name()} }
            div { class: "tabs wardrobe",
                button { "aria-pressed": pressed(outfit.worn(kind).is_none()), onclick: move |_| onwear.call((kind, None)), "Plain" }
                for (goal , reward) in career.iter().filter_map(|g| Some((g, g.reward?))).filter(|(_, r)| r.kind() == kind) {
                    button { key: "{goal.id}", disabled: !goal.reached(), title: "{goal.name}: {goal.task}", "aria-pressed": pressed(outfit.worn(kind) == Some(reward)),
                        onclick: move |_| onwear.call((kind, Some(reward))),
                        {reward.name()}
                        if !goal.reached() {
                            small { "{goal.name}" }
                        }
                    }
                }
            }
        }
    }
}

/// Where a car stands while nothing moves.
pub(super) fn parked(car: &Car) -> String {
    let share = (car.delay / car.seconds).fract();
    let at = |from: f64, to: f64| (from + (to - from) * share) / W * 100.0;
    format!(
        "--xp:{:.2}cqw;--yp:{:.2}cqw",
        at(car.from.0, car.to.0),
        at(car.from.1, car.to.1)
    )
}

/// How far a hat rises above the back corner of its roof, for each unit of half the roof's width.
pub(super) fn hat_rise(hat: Reward) -> f64 {
    let height = match hat {
        Reward::Wizard => 50.0,
        Reward::TopHat => 38.0,
        Reward::Nightcap => 36.0,
        _ => 32.0,
    };
    (height - 17.0) / 34.0
}

/// Sits on a roof that is 68 wide with its center on the origin.
pub(super) fn hat(hat: Reward) -> Element {
    rsx! {
        ellipse { cy: "2", rx: "25", ry: "11", fill: "#060a18", opacity: ".28" }
        match hat {
            Reward::TopHat => rsx! {
                ellipse { rx: "24", ry: "10", fill: "#2b2e47" }
                ellipse { cy: "-1.6", rx: "24", ry: "10", fill: "#474b70" }
                path { fill: "#343856", d: "M-13-1L-15-31H15L13-1A13 5.5 0 0 1-13-1Z" }
                path { fill: "#474b70", d: "M4 4.2L5-31H15L13-1A13 5.5 0 0 1 4 4.2Z" }
                path { fill: "#e0506a", d: "M-13-1L-13.5-9A13.5 5.5 0 0 0 13.5-9L13-1A13 5.5 0 0 1-13-1Z" }
                ellipse { cy: "-31", rx: "15", ry: "6", fill: "#5d628f" }
            },
            Reward::Nightcap => rsx! {
                path { fill: "#4a63c8", d: "M-18-3C-15-22-6-35 7-34C21-33 29-21 29-9C23-17 18-16 18-3Z" }
                path { fill: "#6d86ea", d: "M4 0C8-14 7-26 4-34C20-35 29-22 29-9C23-17 18-16 18-3Z" }
                path { fill: "#ffe08a", d: "M-8-18l1.5 3 3.3.4-2.4 2.3.6 3.3-3-1.6-3 1.6.6-3.3-2.4-2.3 3.3-.4ZM9-26l1.2 2.4 2.6.3-1.9 1.9.5 2.6-2.4-1.3-2.4 1.3.5-2.6-1.9-1.9 2.6-.3Z" }
                path { fill: "#cfd6ee", d: "M-21-3A21 9 0 0 0 21-3V2A21 9 0 0 1-21 2Z" }
                path { fill: "#f4f6ff", d: "M-21-3A21 9 0 0 1 21-3A21 9 0 0 1-21-3Z" }
                path { fill: "#4a63c8", d: "M-17-4A17 6.5 0 0 0 17-4L14-12H-14Z" }
                circle { cx: "29", cy: "-6", r: "5.5", fill: "#f4f6ff" }
            },
            Reward::Viking => rsx! {
                path { fill: "#d9cdb0", d: "M-16-9C-27-9-33-17-31-30C-27-22-22-19-13-19Z" }
                path { fill: "#f5ecd6", d: "M16-9C27-9 33-17 31-30C27-22 22-19 13-19Z" }
                path { fill: "#8792ac", d: "M-18 0C-18-18-10-26 0-26C10-26 18-18 18 0A18 7.5 0 0 1-18 0Z" }
                path { fill: "#b3bdd3", d: "M2-26C11-25 18-18 18 0A18 7.5 0 0 1 5 7.2Z" }
                path { fill: "#c58b2f", d: "M-18.5-3A18.5 7.5 0 0 0 18.5-3V2A18.5 7.5 0 0 1-18.5 2Z" }
                path { fill: "#efb84c", d: "M-2.5-27H2.5V10H-2.5Z" }
                path { fill: "#fff0c2", d: "M-11 1.4h2.4v2.4H-11ZM8.6 1.4H11v2.4H8.6Z" }
            },
            Reward::Wizard => rsx! {
                ellipse { cy: "1", rx: "25", ry: "10.5", fill: "#3d2a78" }
                ellipse { rx: "25", ry: "10.5", fill: "#5b41ab" }
                path { fill: "#4a3391", d: "M-14 0C-9-15-6-28 1-39C6-45 13-46 18-43C12-41 10-37 10-31C11-18 12-9 14 0A14 5.5 0 0 1-14 0Z" }
                path { fill: "#7657d1", d: "M4 5.3C5-12 4-28 6-42C10-46 14-45 18-43C12-41 10-37 10-31C11-18 12-9 14 0A14 5.5 0 0 1 4 5.3Z" }
                path { fill: "#efb84c", d: "M-14 0L-12.6-5A13 5 0 0 0 13-5L14 0A14 5.5 0 0 1-14 0Z" }
                path { fill: "#ffe08a", d: "M-2-24l1.5 3 3.3.4-2.4 2.3.6 3.3-3-1.6-3 1.6.6-3.3-2.4-2.3 3.3-.4ZM8-17l1 2 2.2.3-1.6 1.5.4 2.2-2-1-2 1 .4-2.2-1.6-1.5 2.2-.3Z" }
            },
            _ => rsx! {
                path { fill: "#a8741c", d: "M-20-4L-13-19L-7-10L0-24L7-10L13-19L20-4A20 8 0 0 0-20-4Z" }
                ellipse { cy: "-3", rx: "19", ry: "7.5", fill: "#8c2f4e" }
                path { fill: "#f0b73f", d: "M-20-3L-24-22L-13-9L-10-23L-1-5L0-19L1-5L10-23L13-9L24-22L20-3V2A20 8 0 0 1-20 2Z" }
                path { fill: "#ffd76e", d: "M0-19L1-5L10-23L13-9L24-22L20-3V2A20 8 0 0 1 0 10Z" }
                path { fill: "#c98a20", d: "M-20 0A20 8 0 0 0 20 0V2.5A20 8 0 0 1-20 2.5Z" }
                circle { cx: "-24", cy: "-23", r: "2.6", fill: "#ff6f8f" }
                circle { cx: "-10", cy: "-24", r: "2.6", fill: "#6fc8ff" }
                circle { cx: "10", cy: "-24", r: "2.6", fill: "#7be0b4" }
                circle { cx: "24", cy: "-23", r: "2.6", fill: "#ff6f8f" }
                circle { cy: "3.5", r: "3", fill: "#e0506a" }
            },
        }
    }
}

/// Goes around the walls right below a roof that is 68 wide with its center on the origin.
pub(super) fn scarf(scarf: Reward) -> Element {
    match scarf {
        Reward::Wool => rsx! {
            path { fill: "#cdbba6", d: "M-36 2Q-37 8-36 13L0 31V20Z" }
            path { fill: "#f6e8d5", d: "M36 2Q37 8 36 13L0 31V20Z" }
            path { stroke: "#d9445e", stroke_width: "2", fill: "none", d: "M-36.4 6.2L0 24.4L36.4 6.2" }
            path { fill: "#bfae9a", d: "M3 24L12 20L11 41L1 46Z" }
            path { fill: "#f6e8d5", d: "M9 22L20 16.5L23 36L12 41.5Z" }
            path { fill: "#d9445e", d: "M10.4 30.6L21.4 25.1L21.8 27.7L10.8 33.2ZM11.2 35.6L22.2 30.1L22.6 32.7L11.6 38.2Z" }
            path { stroke: "#f6e8d5", stroke_width: "1.3", d: "M13 41v4.4M16 39.5v4.4M19 38v4.4M22 36.5v4.4" }
            path { fill: "#fff5e6", d: "M5 18Q12 11 21 11Q24 16 21.5 21Q14 28 7 27.5Q3 23 5 18Z" }
        },
        Reward::BowTie => rsx! {
            path { fill: "#1d2f66", d: "M-34.6 4L0 21.3V25.3L-34.6 8Z" }
            path { fill: "#2c4694", d: "M34.6 4L0 21.3V25.3L34.6 8Z" }
            path { fill: "#3558c9", d: "M0 21L-18 6V29L0 26Z" }
            path { fill: "#5b80f2", d: "M0 21L18 6V29L0 26Z" }
            path { fill: "#c9d6ff", d: "M-14 12h2.6v2.6H-14ZM-9 17h2.6v2.6H-9ZM-14.4 21h2.6v2.6h-2.6ZM11.4 12H14v2.6h-2.6ZM6.4 17H9v2.6H6.4ZM11.8 21h2.6v2.6h-2.6Z" }
            rect { x: "-4", y: "18.5", width: "8", height: "10", rx: "2.5", fill: "#27409a" }
        },
        _ => rsx! {
            path { fill: "#2b62b8", d: "M-34.6 1.5L-27 5.3L2 27L-4 30Z" }
            path { fill: "#f4f6ff", d: "M-30.6 3.5L-28.6 4.5L-1 28L-2.6 29Z" }
            path { fill: "#4a8be6", d: "M34.6 1.5L27 5.3L-2 27L4 30Z" }
            path { fill: "#f4f6ff", d: "M30.6 3.5L28.6 4.5L1 28L2.6 29Z" }
            circle { cy: "33", r: "9", fill: "#c98a20" }
            circle { cy: "32.4", r: "8", fill: "#ffd166" }
            path { fill: "#a8741c", d: "M-2.6 29.6L1.6 27V38H-.9V30.6L-2.6 31.6Z" }
        },
    }
}

/// Replaces a crane. Hangs on the right wall like it, with its hook in the same place.
pub(super) fn crane(crane: Reward, state: State) -> Element {
    rsx! {
        path { fill: "transparent", d: "M-32-46L22-14V26H1V-5H-32Z" }
        match crane {
            Reward::Giraffe => rsx! {
                path { stroke: "#a8741c", stroke_width: "2", d: "M0 6H6M0 20H6" }
                path { stroke: "#d99a2b", stroke_width: "3.4", stroke_linecap: "round", d: "M7-4V24M15-4V21" }
                path { stroke: "#5b3a1e", stroke_width: "3.6", d: "M7 22.5V26M15 19.5V23" }
                path { stroke: "#a8741c", stroke_width: "1.4", fill: "none", d: "M18-9q5 3 3 10" }
                path { fill: "#f6c14f", d: "M3-12Q3-17 9-17Q19-17 19-8Q19-1 13-1H7Q2-1 3-12Z" }
                path { stroke: "#f6c14f", stroke_width: "6", stroke_linecap: "round", d: "M8-11L-13-39" }
                path { stroke: "#b5702a", stroke_width: "1.6", d: "M10-15L-10-41" }
                path { fill: "#b5702a", d: "M7-10h4v4H7ZM13-13h4v4h-4ZM13-6h3v3h-3ZM3-19l3-1 1 3-3 1ZM-2-22l3-2 1 3-3 1ZM-5-30l3-1 1 3-3 1ZM-9-32l2-2 2 2-2 2Z" }
                path { fill: "#f6c14f", d: "M-9-44Q-11-48-15-46L-25-42Q-28-40-26-37L-14-36Q-8-37-9-44Z" }
                path { stroke: "#a8741c", stroke_width: "1.5", stroke_linecap: "round", d: "M-13-46V-51M-10-45L-8-50" }
                circle { cx: "-16", cy: "-42", r: "1.3", fill: "#2a1a10" }
            },
            Reward::Flamingo => rsx! {
                path { stroke: "#c94f7c", stroke_width: "2", d: "M0 19H8" }
                path { stroke: "#ff8fb0", stroke_width: "2.2", fill: "none", stroke_linejoin: "round", d: "M9-2V25H4M12-2L18 7L10 11" }
                path { fill: "#ff7fa6", d: "M1-9Q3-19 13-18Q22-17 25-9Q18-1 9-1Q1-2 1-9Z" }
                path { fill: "#e85f8d", d: "M8-12Q17-14 25-9Q17-3 10-5Z" }
                path { stroke: "#ff7fa6", stroke_width: "4.6", stroke_linecap: "round", fill: "none", d: "M4-9C-6-14 8-26-2-32C-7-35-9-41-14-42" }
                path { fill: "#ff7fa6", d: "M-9-42Q-10-48-16-47Q-21-46-21-41L-13-38Q-9-38-9-42Z" }
                path { fill: "#ffe3d6", d: "M-20-44L-25-41L-22-38L-17-40Z" }
                path { fill: "#2a1a28", d: "M-25-41.5Q-27-37-23-35L-21-39Z" }
                circle { cx: "-15", cy: "-43.5", r: "1.2", fill: "#2a1a28" }
            },
            _ => rsx! {
                path { stroke: "#a8b0cc", stroke_width: "2", d: "M0 5H6M0 19H6" }
                path { stroke: "#fff", stroke_width: "6", stroke_linecap: "round", stroke_linejoin: "round", fill: "none", d: "M8 24V-20C8-36-4-46-15-46C-21-46-24-44-24-39" }
                path { stroke: "#e23d55", stroke_width: "6", stroke_dasharray: "4.5 4.5", fill: "none", d: "M8 24V-20C8-36-4-46-15-46C-21-46-24-44-24-39" }
                path { fill: "#2fa66a", d: "M8-4L0-10V2ZM8-4L16-10V2Z" }
                circle { cx: "8", cy: "-4", r: "2.6", fill: "#7be0b4" }
            },
        }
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

/// Replaces the ball of the wrecking crew. The end of its rope is at 0, 48.
pub(super) fn ball(ball: Reward) -> Element {
    match ball {
        Reward::Disco => rsx! {
            circle { cy: "57", r: "10", fill: "#8f9bc8" }
            path { fill: "#c9d3f5", d: "M-8 51A10 10 0 0 1 4 47.9L2 53H-8.6ZM-9.8 55H1V60H-9.6Z" }
            path { fill: "#ff8fc0", d: "M4 55H9.8V60H4Z" }
            path { fill: "#7fe3ff", d: "M-6 61H1L0 67Q-5 66-7.6 63Z" }
            path { fill: "#ffe08a", d: "M4 49L8 51.5L8.6 53H4Z" }
            path { stroke: "#4c5788", stroke_width: ".8", fill: "none", d: "M-9 53H9M-10 57H10M-9 61H9M0 47V67M-5 48.4Q-8 57-5 65.6M5 48.4Q8 57 5 65.6" }
            path { fill: "#fff", d: "M-12 44l1.2 3.4 3.4 1.2-3.4 1.2-1.2 3.4-1.2-3.4-3.4-1.2 3.4-1.2ZM13 60l.9 2.6 2.6.9-2.6.9-.9 2.6-.9-2.6-2.6-.9 2.6-.9Z" }
        },
        _ => rsx! {
            circle { cy: "57", r: "10.5", fill: "#b9c8ea" }
            circle { cx: "1.4", cy: "55.6", r: "8.6", fill: "#eef4ff" }
            circle { cx: "3.6", cy: "53", r: "4.4", fill: "#fff" }
            path { stroke: "#9fb2dc", stroke_width: "1", stroke_linecap: "round", fill: "none", d: "M-6 58q2 2 4 1M0 63q3 1 5-1M-4 51q1-1 3-1" }
        },
    }
}

/// A box that is lined up with the streets: from and to along the way, across it, and up.
type Block = ([f64; 2], [f64; 2], [f64; 2]);

/// Which way a car goes: along the street that runs down to the left or to the right, and whether it goes up instead.
#[derive(Clone, Copy)]
struct Way {
    left: bool,
    up: bool,
}

impl Way {
    /// `u` is along the way, `v` across it and `w` up, in lots.
    fn at(self, u: f64, v: f64, w: f64, tile: f64) -> Point {
        let sign = if self.up { -1.0 } else { 1.0 };
        let (a, b) = if self.left {
            (-v * sign, u * sign)
        } else {
            (u * sign, v * sign)
        };
        ((a - b) * tile, ((a + b) * 0.5 - w) * tile)
    }

    fn face(self, tile: f64, corners: [(f64, f64, f64); 4]) -> String {
        let mut path = String::new();
        for (i, (u, v, w)) in corners.into_iter().enumerate() {
            let (x, y) = self.at(u, v, w, tile);
            let _ = write!(path, "{}{x:.2},{y:.2}", if i == 0 { 'M' } else { 'L' });
        }
        path + "z"
    }

    /// The top, the side and the end of a block that one can see. The end is the front of what comes down.
    fn block(self, tile: f64, (u, v, w): Block) -> [String; 3] {
        let end = if self.up { u[0] } else { u[1] };
        // The side that faces down the picture.
        let side = if self.up { v[0] } else { v[1] };
        [
            self.face(
                tile,
                [
                    (u[0], v[0], w[1]),
                    (u[1], v[0], w[1]),
                    (u[1], v[1], w[1]),
                    (u[0], v[1], w[1]),
                ],
            ),
            self.face(
                tile,
                [
                    (u[0], side, w[0]),
                    (u[1], side, w[0]),
                    (u[1], side, w[1]),
                    (u[0], side, w[1]),
                ],
            ),
            self.face(
                tile,
                [
                    (end, v[0], w[0]),
                    (end, v[1], w[0]),
                    (end, v[1], w[1]),
                    (end, v[0], w[1]),
                ],
            ),
        ]
    }
}

/// Stands on the origin. `i` is the car's place in `City::cars`, and `tile` half the width of a lot.
pub(super) fn car(car: Reward, i: usize, tile: f64) -> Element {
    let way = Way {
        left: i.is_multiple_of(2),
        up: i % 4 >= 2,
    };
    if car == Reward::Saucer {
        return rsx! {
            g { transform: "scale({tile / 47.0:.3})",
                path { fill: "#b8ffd9", opacity: ".3", d: "M-5-9H5L10 1A10 4 0 0 1-10 1Z" }
                ellipse { cy: "-11", rx: "12", ry: "4.6", fill: "#5c678f" }
                ellipse { cy: "-12.4", rx: "12", ry: "4.2", fill: "#aab6de" }
                path { fill: "#8df0c4", d: "M-6-13.4Q-6-20 0-20Q6-20 6-13.4A6 2.2 0 0 1-6-13.4Z" }
                path { fill: "#e4fff3", d: "M-3.6-15Q-3-18.4 0-18.6Q-1.6-17-1.8-14.6Z" }
                circle { cx: "-7.6", cy: "-10.6", r: "1.1", fill: "#ffe08a" }
                circle { cy: "-9.4", r: "1.1", fill: "#ff8fc0" }
                circle { cx: "7.6", cy: "-10.6", r: "1.1", fill: "#ffe08a" }
            }
        };
    }
    let (length, [top, side, end]) = match car {
        Reward::Limousine => (0.36, ["#fbfcff", "#c9cfe6", "#a4accb"]),
        _ => (0.19, ["#ffd43b", "#e8a917", "#c98a0c"]),
    };
    let paint = |faces: [String; 3], fills: [&'static str; 3]| {
        faces
            .into_iter()
            .zip(fills)
            .map(|(d, fill)| rsx! { path { key: "{d}", d: "{d}", fill } })
    };
    let body = way.block(tile, ([-length, length], [-0.09, 0.09], [0.03, 0.12]));
    let cabin = way.block(
        tile,
        (
            [-length * 0.72, length * 0.45],
            [-0.075, 0.075],
            [0.12, 0.2],
        ),
    );
    let glass = ["#3a4468", "#232b4a"];
    let sign = way.block(tile, ([-0.05, 0.03], [-0.05, 0.05], [0.2, 0.25]));
    // Head lights on what comes down, tail lights on what goes up.
    let (front, light) = if way.up {
        (-length, "#ff4d5e")
    } else {
        (length, "#fff6c9")
    };
    let lamps = [-0.075, 0.035].map(|v| {
        way.face(
            tile,
            [
                (front, v, 0.06),
                (front, v + 0.04, 0.06),
                (front, v + 0.04, 0.1),
                (front, v, 0.1),
            ],
        )
    });
    rsx! {
        path { d: way.face(tile, [(-length, -0.11, 0.0), (length, -0.11, 0.0), (length, 0.11, 0.0), (-length, 0.11, 0.0)]), fill: "#060a18", opacity: ".45" }
        {paint(body, [top, side, end])}
        {paint(cabin, [top, glass[0], glass[1]])}
        if car == Reward::Taxi {
            {paint(sign, ["#fffbe6", "#ffe9a3", "#f5cf6b"])}
        }
        path { d: "{lamps[0]}{lamps[1]}", fill: light }
    }
}

/// On the roof of the tower, whose antenna stands on the origin. The edges of the steps below it are 32 and 58 further down.
pub(super) fn tower(top: Reward) -> Element {
    match top {
        Reward::GolfFlag => rsx! {
            ellipse { rx: "52", ry: "9", fill: "#2f8f57" }
            ellipse { cy: "-1.6", rx: "52", ry: "8.4", fill: "#4cc07a" }
            ellipse { cy: "-1", rx: "6", ry: "2", fill: "#12301f" }
            path { stroke: "#f4f6ff", stroke_width: "2.6", d: "M0-1V-35" }
            path { fill: "#e0506a", d: "M1-35L32-26L1-16Z" }
            path { fill: "#ff7d92", d: "M1-35L32-26L1-26Z" }
            circle { cx: "17", cy: "-3.4", r: "3", fill: "#fff" }
        },
        _ => rsx! {
            // The far wing.
            path { fill: "#1f7a55", d: "M22 2C28-22 48-40 78-44C72-34 73-28 78-20C68-21 62-16 62-6C54-12 46-8 42 4Z" }
            // The tail hangs down the side.
            path { fill: "#2c9a69", d: "M56 10C100 8 138 26 146 66C151 92 148 118 154 142H147C138 118 138 94 132 72C124 44 96 30 56 32Z" }
            path { fill: "#f0b73f", d: "M150 134L163 152L151 164L141 150Z" }
            // The body lies across the steps.
            path { fill: "#2c9a69", d: "M-52 22C-48-2-18-12 12-10C44-8 74 2 78 22C80 32 70 34 56 34H-36C-50 34-54 32-52 22Z" }
            path { fill: "#f3d98b", d: "M-48 26C-36 20 30 20 58 28C62 32 60 34 56 34H-36C-46 34-50 32-48 26Z" }
            // Its feet hold on to the edge.
            path { fill: "#23845a", d: "M-32 22H-14V38Q-14 43-20 43H-34Q-40 43-38 37ZM38 22H56V38Q56 43 50 43H36Q30 43 32 37Z" }
            path { fill: "#fff3d0", d: "M-37 41l3 7 3-6ZM-28 42l3 7 3-7ZM-20 42l3 6 2-7ZM33 41l3 7 3-6ZM42 42l3 7 3-7ZM50 42l3 6 2-7Z" }
            // The spikes on its back.
            path { fill: "#f0b73f", d: "M-22-6l5-12 8 9ZM-2-10l7-13 7 13ZM19-9l8-12 5 14ZM40-5l9-10 3 15ZM60 5l10-6-1 13ZM92 22l10-6-1 13ZM114 32l11-4-4 13Z" }
            // The neck and the head.
            path { stroke: "#2c9a69", stroke_width: "19", stroke_linecap: "round", fill: "none", d: "M-38 20C-62 14-66-6-58-24" }
            path { stroke: "#f3d98b", stroke_width: "6", stroke_linecap: "round", fill: "none", d: "M-46 22C-70 14-72-6-66-20" }
            path { fill: "#f0b73f", d: "M-56-46L-42-62L-46-42ZM-66-48L-60-66L-56-44ZM-48-30l12-3-7 11ZM-51-14l11 0-9 9Z" }
            path { fill: "#2c9a69", d: "M-48-36C-48-50-62-52-72-46L-98-38C-104-35-103-28-97-27L-72-24C-58-20-48-26-48-36Z" }
            path { fill: "#23845a", d: "M-99-29L-74-28L-70-22L-94-22C-99-23-101-26-99-29Z" }
            path { fill: "#fff3d0", d: "M-95-28l2 5 2-5ZM-88-28l2 5 2-5Z" }
            circle { cx: "-72", cy: "-39", r: "4", fill: "#fff6b8" }
            circle { cx: "-73", cy: "-39", r: "1.7", fill: "#20140c" }
            circle { cx: "-97", cy: "-34", r: "1.3", fill: "#14442f" }
            path { fill: "#ff7a3c", d: "M-104-30C-116-38-128-36-140-28C-132-28-130-25-136-20C-124-18-112-20-104-26Z" }
            path { fill: "#ffdc62", d: "M-105-29C-113-33-120-32-127-27C-120-26-113-24-105-27Z" }
            // The near wing.
            path { fill: "#37b57d", d: "M-14 14C-22-18-8-46 24-58C20-46 24-38 32-32C20-30 16-22 20-10C10-14 4-8 8 6Z" }
            path { stroke: "#1f7a55", stroke_width: "1.8", fill: "none", d: "M-8 10C-10-16 2-40 24-58M-4 8C2-8 12-24 32-32M0 7C6-2 12-8 20-10" }
        },
    }
}

/// On every lot in `yards`, which are the centers of the free ones. A lot is 1.6 `tile` wide.
pub(super) fn garden(garden: Reward, yards: &[Point], tile: f64) -> Element {
    let mut layers = [const { String::new() }; 4];
    let half = tile * 0.8;
    for (n, (x, y)) in yards.iter().enumerate() {
        let _ = write!(
            layers[0],
            "M{:.1},{y:.1}L{x:.1},{:.1}L{:.1},{y:.1}L{x:.1},{:.1}z",
            x - half,
            y - half / 2.0,
            x + half,
            y + half / 2.0
        );
        if garden == Reward::Trees {
            for (dx, dy, size) in [
                (0.05, -0.24, 0.8),
                (-0.42, 0.0, 0.9),
                (0.4, 0.02, 1.0),
                (-0.04, 0.25, 0.75),
            ] {
                // Every lot looks a bit different.
                let s =
                    half * 0.5 * size * (0.85 + 0.15 * ((n * 7 + (dx * 10.0) as usize) % 3) as f64);
                let (x, y) = (x + dx * half, y + dy * half);
                let _ = write!(
                    layers[1],
                    "M{:.1},{:.1}h{:.1}v{:.1}h-{:.1}z",
                    x - s * 0.08,
                    y - s * 0.25,
                    s * 0.16,
                    s * 0.3,
                    s * 0.16
                );
                for (low, wide, high) in [(0.2, 0.36, 0.8), (0.6, 0.27, 1.3)] {
                    let _ = write!(
                        layers[2],
                        "M{x:.1},{:.1}L{:.1},{:.1}Q{x:.1},{:.1} {x:.1},{:.1}z",
                        y - s * high,
                        x - s * wide,
                        y - s * low,
                        y - s * (low - 0.12),
                        y - s * (low - 0.1)
                    );
                    let _ = write!(
                        layers[3],
                        "M{x:.1},{:.1}L{:.1},{:.1}Q{x:.1},{:.1} {x:.1},{:.1}z",
                        y - s * high,
                        x + s * wide,
                        y - s * low,
                        y - s * (low - 0.12),
                        y - s * (low - 0.1)
                    );
                }
            }
        } else {
            for i in 0..16 {
                let (a, b) = (f64::from(i % 4) - 1.5, f64::from(i / 4) - 1.5);
                let (x, y) = (x + (a - b) * half * 0.23, y + (a + b) * half * 0.115);
                let r = half * 0.075;
                let _ = write!(
                    layers[1 + (i / 4) as usize % 3],
                    "M{:.1},{y:.1}a{r:.1},{:.1} 0 1 0 {:.1},0a{r:.1},{:.1} 0 1 0 -{:.1},0z",
                    x - r,
                    r * 0.8,
                    r * 2.0,
                    r * 0.8,
                    r * 2.0
                );
            }
        }
    }
    let fills = if garden == Reward::Trees {
        ["#1f4a3c", "#6b4a2f", "#1f7a55", "#35a374"]
    } else {
        ["#2b5c43", "#ff7fa6", "#ffd166", "#b48cff"]
    };
    rsx! {
        g { class: "garden",
            for (d , fill) in layers.iter().zip(fills) {
                path { key: "{fill}", d: "{d}", fill }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;

    /// The page of made-up merges.
    fn page(extras: Extras) -> String {
        #[component]
        fn Root(dashboard: Dashboard, extras: Extras) -> Element {
            rsx! { Page { dashboard, problem: None, host: None, update: None, oled: false, weather: Weather::default(), forge: Forge::GitLab, extras, onopen: |_| {} } }
        }
        let now: jiff::Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let store = mock::store(now.timestamp());
        let dashboard = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let mut dom = VirtualDom::new_with_props(Root, RootProps { dashboard, extras });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn with_work(rewards: &[Reward]) -> Extras {
        let mut outfit = Outfit::default();
        rewards.iter().for_each(|r| outfit.wear(*r));
        Extras {
            outfit,
            work: Some(Work {
                sites: mock::sites(),
                note: None,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn every_reward_changes_the_city() {
        let plain = page(with_work(&[]));
        assert!(
            !["\"worn\"", "\"garden\"", "ride"]
                .iter()
                .any(|s| plain.contains(s))
        );
        let mut seen = vec![plain];
        for reward in Reward::ALL {
            let html = page(with_work(&[reward]));
            assert!(!html.contains("NaN") && !seen.contains(&html), "{reward:?}");
            seen.push(html);
        }
    }

    #[test]
    fn hats_leave_roofs_to_open_work() {
        let hats = |extras| page(extras).matches("\"worn\"").count();
        let busy = with_work(&[Reward::Crown]);
        let free = Extras {
            work: None,
            ..busy.clone()
        };
        let (busy, free) = (hats(busy), hats(free));
        assert!(busy > 0 && busy < free, "{busy} of {free}");
    }

    #[test]
    fn locked_rewards_name_their_goal() {
        #[component]
        fn Root(career: Vec<Goal>, outfit: Outfit) -> Element {
            rsx! { Picker { career, outfit, onwear: |_| {} } }
        }
        let mr = Mr {
            added: 1,
            ..Default::default()
        };
        let career = crate::career::goals(&[mr], &jiff::tz::TimeZone::UTC, Forge::GitLab);
        let outfit = with_work(&[Reward::GolfFlag]).outfit;
        let mut dom = VirtualDom::new_with_props(Root, RootProps { career, outfit });
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("disabled").count(), Reward::ALL.len() - 1);
        assert!(html.contains("<small>Here be dragons</small>"));
        assert!(!html.contains("<small>Hole in one</small>"));
        // Every kind but the tower wears nothing.
        assert_eq!(
            html.matches("aria-pressed=\"true\"").count(),
            Kind::ALL.len()
        );
    }
}
