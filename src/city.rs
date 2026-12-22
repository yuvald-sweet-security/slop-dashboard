//! Geometry of the city scene, in a 1360 × 610 drawing.

use std::fmt::Write;

use crate::stats::{RepoStat, Summary};

pub const W: f64 = 1360.0;
pub const H: f64 = 610.0;
pub const COLORS: [&str; 4] = ["#d55181", "#3987e5", "#c98500", "#199e70"];
const RGB: [[f64; 3]; 4] = [
    [213.0, 81.0, 129.0],
    [57.0, 135.0, 229.0],
    [201.0, 133.0, 0.0],
    [25.0, 158.0, 112.0],
];
const NIGHT: [f64; 3] = [10.0, 13.0, 28.0];
const LIGHT: [f64; 3] = [236.0, 234.0, 246.0];
const CENTER_X: f64 = 442.0;
/// Lots per district side.
const MAX_LOTS: usize = 4;

type Point = (f64, f64);

fn mix(color: usize, share: f64, with: [f64; 3]) -> String {
    let [r, g, b] =
        std::array::from_fn(|i| (RGB[color][i] * share + with[i] * (1.0 - share)).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn polygon(points: &[Point]) -> String {
    points
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub stat: RepoStat,
    pub x: f64,
    pub roof_y: f64,
    /// Fill and corner points of the left wall, right wall and roof.
    pub faces: [(String, String); 3],
    pub dark_left: (String, String),
    pub dark_right: (String, String),
    pub lit: String,
    pub label: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    pub from: Point,
    pub to: Point,
    pub seconds: f64,
    pub delay: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct City {
    pub ground: String,
    pub lots: Vec<String>,
    /// Back to front.
    pub buildings: Vec<Building>,
    pub cars: Vec<Car>,
    /// Repositories that didn't fit.
    pub hidden: usize,
}

impl City {
    pub fn new(day: &Summary) -> Self {
        let mut districts: [Vec<&RepoStat>; 4] = Default::default();
        for repo in &day.repos {
            districts[repo.group].push(repo);
        }
        let largest = districts.iter().map(Vec::len).max().unwrap_or(0);
        let side = (2..MAX_LOTS).find(|n| n * n >= largest).unwrap_or(MAX_LOTS);
        let n = side as f64;
        let reach = n + 1.0;
        let tile = (189.0 / reach).min(58.0);
        let center_y = H - 34.0 - reach * tile;
        let at = |a: f64, b: f64| (CENTER_X + (a - b) * tile, center_y + (a + b) * tile * 0.5);
        let max_height = (H * 0.42).min(center_y - (n + 0.35) * tile - 62.0);
        let most = day.repos.first().map_or(1, |r| r.lines.max(1)) as f64;

        // The biggest repositories take the back lots, where they hide the least.
        let mut slots: Vec<(usize, usize)> =
            (0..side * side).map(|i| (i / side, i % side)).collect();
        slots.sort_by_key(|(a, b)| (a + b, *a));

        let half = tile * 0.8;
        let mut lots = Vec::new();
        let mut placed = Vec::new();
        for (d, repos) in districts.iter().enumerate() {
            let origin = (
                if d % 2 == 1 { n + 0.7 } else { 0.0 },
                if d >= 2 { n + 0.7 } else { 0.0 },
            );
            for (i, slot) in slots.iter().enumerate() {
                let (a, b) = (
                    origin.0 + slot.0 as f64 - n + 0.15,
                    origin.1 + slot.1 as f64 - n + 0.15,
                );
                let (x, y) = at(a, b);
                match repos.get(i) {
                    Some(repo) => {
                        let height = 7.0 + (repo.lines as f64).ln_1p() / most.ln_1p() * max_height;
                        placed.push((a + b, building(repo, d, x, y, half, height)));
                    }
                    None => lots.push(polygon(&[
                        (x, y - half / 2.0),
                        (x + half, y),
                        (x, y + half / 2.0),
                        (x - half, y),
                    ])),
                }
            }
        }
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut buildings: Vec<Building> = placed.into_iter().map(|p| p.1).collect();
        label_tallest(&mut buildings, 5);

        let road = reach - 0.3;
        let cars = (0..10)
            .map(|i| {
                let dir = if i % 4 < 2 { 1.0 } else { -1.0 };
                let lane = dir * 0.13;
                let end = |s: f64| {
                    if i % 2 == 0 {
                        at(lane, s * road * dir)
                    } else {
                        at(s * road * dir, lane)
                    }
                };
                Car {
                    from: end(-1.0),
                    to: end(1.0),
                    seconds: 9.0 + f64::from(i * 7 % 9),
                    delay: f64::from(i * 5 % 13),
                }
            })
            .collect();
        City {
            ground: polygon(&[
                at(-reach, -reach),
                at(reach, -reach),
                at(reach, reach),
                at(-reach, reach),
            ]),
            lots,
            hidden: districts
                .iter()
                .map(|r| r.len().saturating_sub(side * side))
                .sum(),
            buildings,
            cars,
        }
    }
}

fn building(stat: &RepoStat, color: usize, x: f64, y: f64, half: f64, h: f64) -> Building {
    let q = half / 2.0;
    let mut windows: Vec<(f64, bool, String)> = Vec::new();
    let seed = stat
        .repo
        .bytes()
        .fold(7_u32, |s, b| s.wrapping_mul(31).wrapping_add(b.into()));
    const COLUMNS: usize = 3;
    for row in 0..((h - 8.0) / 11.0).max(0.0) as usize {
        for column in 0..COLUMNS * 2 {
            let left = column < COLUMNS;
            let along = ((column % COLUMNS) as f64 + 0.5) / COLUMNS as f64;
            let (cx, slope) = if left {
                (x - half * (1.0 - along), 0.5)
            } else {
                (x + half * (1.0 - along), -0.5)
            };
            let (cy, r) = (y + q * along - h + 7.0 + row as f64 * 11.0, half * 0.1);
            let dy = r * slope;
            let path = format!(
                "M{:.1},{:.1}L{:.1},{:.1}v5L{:.1},{:.1}z",
                cx - r,
                cy - dy,
                cx + r,
                cy + dy,
                cx - r,
                cy - dy + 5.0
            );
            let order = ((row * 6 + column) as f64 * 12.9 + f64::from(seed % 1000))
                .sin()
                .abs()
                * 43.7
                % 1.0;
            windows.push((order, left, path));
        }
    }
    windows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [mut lit, mut dark_left, mut dark_right] = [const { String::new() }; 3];
    for (i, (_, left, path)) in windows.iter().enumerate() {
        let out = if i < stat.mrs {
            &mut lit
        } else if *left {
            &mut dark_left
        } else {
            &mut dark_right
        };
        let _ = out.write_str(path);
    }
    Building {
        stat: stat.clone(),
        x,
        roof_y: y - q - h,
        faces: [
            (
                mix(color, 0.2, NIGHT),
                polygon(&[(x - half, y), (x, y + q), (x, y + q - h), (x - half, y - h)]),
            ),
            (
                mix(color, 0.36, NIGHT),
                polygon(&[(x + half, y), (x, y + q), (x, y + q - h), (x + half, y - h)]),
            ),
            (
                mix(color, 0.8, LIGHT),
                polygon(&[
                    (x, y - q - h),
                    (x + half, y - h),
                    (x, y + q - h),
                    (x - half, y - h),
                ]),
            ),
        ],
        dark_left: (mix(color, 0.3, NIGHT), dark_left),
        dark_right: (mix(color, 0.5, NIGHT), dark_right),
        lit,
        label: None,
    }
}

fn label_tallest(buildings: &mut [Building], count: usize) {
    let mut order: Vec<usize> = (0..buildings.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(buildings[*i].stat.lines));
    let mut taken: Vec<(f64, f64, f64)> = Vec::new();
    for i in order.into_iter().take(count) {
        let b = &mut buildings[i];
        let (y, half) = (
            b.roof_y - 9.0,
            b.stat.name().chars().count() as f64 * 4.3 + 5.0,
        );
        if taken
            .iter()
            .all(|t| (t.0 - b.x).abs() >= t.2 + half || (t.1 - y).abs() >= 18.0)
        {
            taken.push((b.x, y, half));
            b.label = Some(y);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The MR tower: windows fill from the bottom row up, with room to spare on a quiet day.
#[derive(Clone, Debug, PartialEq)]
pub struct Tower {
    pub cells: Vec<Cell>,
}

impl Tower {
    pub const X: f64 = 1015.0;
    pub const TOP: f64 = 171.0;
    pub const WIDTH: f64 = 268.0;
    pub const BOTTOM: f64 = H - 34.0;

    pub fn new(mrs: usize) -> Self {
        const MIN_CELLS: usize = 24;
        const RATIO: f64 = 0.8;
        let (width, height) = (Self::WIDTH - 34.0, Self::BOTTOM - Self::TOP - 52.0);
        let need = mrs.max(MIN_CELLS);
        let (columns, cell, rows) = (3..=40_usize)
            .map(|c| {
                let cell = (width / c as f64).min(62.0);
                (c, cell, (height / (cell * RATIO)) as usize)
            })
            .find(|(c, _, rows)| rows * c >= need)
            .unwrap_or((40, width / 40.0, (height / (width / 40.0 * RATIO)) as usize));
        let (tall, pad) = (cell * RATIO, (cell * 0.13).max(1.0));
        let left = Self::X + (Self::WIDTH - columns as f64 * cell) / 2.0;
        let floor = Self::BOTTOM - 38.0;
        let cells = (0..rows * columns).map(|i| Cell {
            x: left + (i % columns) as f64 * cell + pad,
            y: floor - (i / columns + 1) as f64 * tall + pad,
            w: cell - 2.0 * pad,
            h: tall - 2.0 * pad,
        });
        Tower {
            cells: cells.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(repos: usize) -> Summary {
        let repos = (0..repos)
            .map(|i| RepoStat {
                repo: format!("town/r{i}"),
                group: 0,
                mrs: 1,
                lines: 1000 - i as u64,
            })
            .collect();
        Summary {
            repos,
            ..Default::default()
        }
    }

    #[test]
    fn empty_and_crowded_days_stay_on_canvas() {
        for repos in [0, 1, 5, 16, 30] {
            let city = City::new(&day(repos));
            assert_eq!(city.buildings.len() + city.hidden, repos);
            assert!(
                city.buildings
                    .iter()
                    .all(|b| b.roof_y > 40.0 && b.roof_y < H),
                "{repos} repos"
            );
        }
    }

    #[test]
    fn one_huge_repository_leaves_the_others_visible() {
        let mut day = day(3);
        for (repo, lines) in day.repos.iter_mut().zip([100_000, 100, 0]) {
            repo.lines = lines;
        }
        let city = City::new(&day);
        let height = |name: &str| {
            let b = city.buildings.iter().find(|b| b.stat.repo == name).unwrap();
            let (_, wall) = &b.faces[0];
            let ys: Vec<f64> = wall
                .split(' ')
                .map(|p| p.split_once(',').unwrap().1.parse().unwrap())
                .collect();
            ys[0] - ys[3]
        };
        let (huge, small, empty) = (height("town/r0"), height("town/r1"), height("town/r2"));
        assert!(small > huge * 0.35 && small < huge, "{small} of {huge}");
        assert!(empty > 0.0 && empty < small);
    }

    #[test]
    fn every_mr_gets_a_window_inside_the_tower() {
        for mrs in [0, 8, 110, 900] {
            let tower = Tower::new(mrs);
            assert!(tower.cells.len() >= mrs, "{mrs}");
            assert!(
                tower
                    .cells
                    .iter()
                    .all(|c| c.y > Tower::TOP && c.w > 0.0 && c.h > 0.0),
                "{mrs}"
            );
        }
    }
}
