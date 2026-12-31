//! Geometry of the city scene, in a 1360 × 610 drawing.

use std::fmt::Write;

use crate::ruins::{self, Ruin};
use crate::stats::{RepoStat, Summary};

pub const W: f64 = 1360.0;
pub const H: f64 = 610.0;
pub const COLORS: [&str; 10] = [
    "#d55181", "#3987e5", "#c98500", "#199e70", "#8f7bf0", "#25b0c4", "#e2662f", "#86b01e",
    "#b84fd0", "#a8623f",
];
/// The same as `COLORS`.
pub const RGB: [[u8; 3]; COLORS.len()] = [
    [213, 81, 129],
    [57, 135, 229],
    [201, 133, 0],
    [25, 158, 112],
    [143, 123, 240],
    [37, 176, 196],
    [226, 102, 47],
    [134, 176, 30],
    [184, 79, 208],
    [168, 98, 63],
];
pub const NIGHT: [f64; 3] = [10.0, 13.0, 28.0];
pub const LIGHT: [f64; 3] = [236.0, 234.0, 246.0];
const CENTER_X: f64 = 442.0;
const MIN_HEIGHT: f64 = 35.0;
/// Lots per district side, for a day and for longer periods or more people.
const MAX_LOTS: usize = 4;
const MAX_LOTS_CROWDED: usize = 7;

pub type Point = (f64, f64);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Makes room for more repositories than a day has.
    pub crowded: bool,
    /// Spreads the groups over all districts, instead of one each.
    pub mixed: bool,
    /// Keeps repositories with the same color apart. Needs `mixed` and many colors.
    pub varied: bool,
    pub daylight: bool,
}

fn mix(color: usize, share: f64, with: [f64; 3]) -> String {
    let [r, g, b] = blend(RGB[color].map(f64::from), share, with).map(|v| v.round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn blend(color: [f64; 3], share: f64, with: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| color[i] * share + with[i] * (1.0 - share))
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
    /// The top of the roof, which is its back corner.
    pub roof_y: f64,
    /// Half of the roof's width. Its height is half as much.
    pub half: f64,
    /// Fill and corner points of the left wall, right wall and roof.
    pub faces: [(String, String); 3],
    pub dark_left: (String, String),
    pub dark_right: (String, String),
    pub lit: String,
    pub label: Option<f64>,
    /// Replaces the walls, roof and windows.
    pub ruin: Option<Ruin>,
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
    /// The centers of the same lots.
    pub yards: Vec<Point>,
    /// Half the width of a lot with its margin.
    pub tile: f64,
    /// Back to front.
    pub buildings: Vec<Building>,
    pub cars: Vec<Car>,
    /// Repositories that didn't fit.
    pub hidden: usize,
}

impl City {
    pub fn new(summary: &Summary, look: Look) -> Self {
        Self::with_ruins(summary, &[], look)
    }

    /// `idle` repositories, with all their merges and the days since the last change, only take lots that nobody else needs.
    pub fn with_ruins(summary: &Summary, idle: &[(RepoStat, u64)], look: Look) -> Self {
        let mut districts: [Vec<&RepoStat>; 4] = Default::default();
        for (i, repo) in summary.repos.iter().enumerate() {
            districts[if look.mixed { i % 4 } else { repo.color.min(3) }].push(repo);
        }
        let max = if look.crowded {
            MAX_LOTS_CROWDED
        } else {
            MAX_LOTS
        };
        let largest = districts.iter().map(Vec::len).max().unwrap_or(0);
        let side = (2..max).find(|n| n * n >= largest).unwrap_or(max);
        let n = side as f64;
        let reach = n + 1.0;
        let tile = (189.0 / reach).min(58.0);
        let center_y = H - 34.0 - reach * tile;
        let at = |a: f64, b: f64| (CENTER_X + (a - b) * tile, center_y + (a + b) * tile * 0.5);
        let max_height = (H * 0.42).min(center_y - (n + 0.35) * tile - 62.0);
        let most = summary.repos.first().map_or(1, |r| r.lines.max(1)) as f64;

        // The biggest repositories take the back lots, where they hide the least.
        let mut slots: Vec<(usize, usize)> =
            (0..side * side).map(|i| (i / side, i % side)).collect();
        slots.sort_by_key(|(a, b)| (a + b, *a));

        // The lot for a slot of a district.
        let lot = |d: usize, slot: (usize, usize)| {
            let start = |far: bool| if far { n + 0.7 } else { 0.0 };
            (
                start(d % 2 == 1) + slot.0 as f64 - n + 0.15,
                start(d >= 2) + slot.1 as f64 - n + 0.15,
            )
        };
        if look.varied {
            let mut repos: Vec<&RepoStat> = summary.repos.iter().collect();
            let shown = repos.len().min(4 * slots.len());
            let spots: Vec<Point> = (0..shown).map(|i| lot(i % 4, slots[i / 4])).collect();
            keep_colors_apart(&mut repos[..shown], &spots);
            districts = Default::default();
            for (i, repo) in repos.into_iter().enumerate() {
                districts[i % 4].push(repo);
            }
        }

        let half = tile * 0.8;
        let mut free = Vec::new();
        let mut placed = Vec::new();
        for (d, repos) in districts.iter().enumerate() {
            for (i, slot) in slots.iter().enumerate() {
                let (a, b) = lot(d, *slot);
                let (x, y) = at(a, b);
                match repos.get(i) {
                    Some(repo) => {
                        let size = (repo.lines as f64).ln_1p() / most.ln_1p();
                        let height = MIN_HEIGHT + size * (max_height + 7.0 - MIN_HEIGHT);
                        placed.push((a + b, building(repo, look.daylight, x, y, half, height)));
                    }
                    None => free.push((a + b, (x, y))),
                }
            }
        }
        let most = idle.iter().map(|(repo, _)| repo.mrs).max().unwrap_or(0);
        for (repo, days) in idle {
            // Little stands in front of the outermost lot.
            let away = |i: &usize| (free[*i].1.0 - CENTER_X).abs();
            let best = (0..free.len()).max_by(|i, j| away(i).total_cmp(&away(j)));
            let Some(best) = best else { break };
            let (depth, (x, y)) = free.swap_remove(best);
            let height = ruins::height(repo.mrs, most);
            let mut b = building(repo, look.daylight, x, y, half * 0.85, height);
            b.ruin = Some(Ruin::new(&b, height, *days, look.daylight));
            placed.push((depth, b));
        }
        free.sort_by(|a, b| a.0.total_cmp(&b.0));
        let yards = free.iter().map(|f| f.1).collect();
        let lots = free
            .into_iter()
            .map(|(_, (x, y))| {
                polygon(&[
                    (x, y - half / 2.0),
                    (x + half, y),
                    (x, y + half / 2.0),
                    (x - half, y),
                ])
            })
            .collect();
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
            yards,
            tile,
            hidden: districts
                .iter()
                .map(|r| r.len().saturating_sub(side * side))
                .sum(),
            buildings,
            cars,
        }
    }
}

/// Reorders `repos` so that none has the color of a neighbor, and moves as few as it can. `spots` are their lots.
fn keep_colors_apart(repos: &mut [&RepoStat], spots: &[Point]) {
    // Lots across a street count too.
    let near = |i: usize, j: usize| {
        i != j && (spots[i].0 - spots[j].0).abs() < 1.8 && (spots[i].1 - spots[j].1).abs() < 1.8
    };
    let clashes = |repos: &[&RepoStat], i: usize, among: usize| {
        (0..among).any(|j| near(i, j) && repos[i].color == repos[j].color)
    };
    let all = repos.len();
    for i in 0..all {
        let fits = |j: &usize| (0..i).all(|k| !near(i, k) || repos[k].color != repos[*j].color);
        if let Some(j) = (i..all).find(fits) {
            repos[i..=j].rotate_right(1);
        }
    }
    // The last ones had little choice.
    for i in 0..all {
        if clashes(repos, i, all) {
            // Similar sizes trade places first, so that big ones stay in the back.
            let mut others: Vec<usize> = (0..all).collect();
            others.sort_by_key(|j| j.abs_diff(i));
            for j in others {
                repos.swap(i, j);
                if !clashes(repos, i, all) && !clashes(repos, j, all) {
                    break;
                }
                repos.swap(i, j);
            }
        }
    }
}

fn building(stat: &RepoStat, daylight: bool, x: f64, y: f64, half: f64, h: f64) -> Building {
    let color = stat.color;
    // How much of its color each wall, and each dark window, has.
    let [left, right, dark_left_share, dark_right_share] = if daylight {
        [0.55, 0.75, 0.38, 0.52]
    } else {
        [0.2, 0.36, 0.3, 0.5]
    };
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
        half,
        faces: [
            (
                mix(color, left, NIGHT),
                polygon(&[(x - half, y), (x, y + q), (x, y + q - h), (x - half, y - h)]),
            ),
            (
                mix(color, right, NIGHT),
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
        dark_left: (mix(color, dark_left_share, NIGHT), dark_left),
        dark_right: (mix(color, dark_right_share, NIGHT), dark_right),
        lit,
        label: None,
        ruin: None,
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
                color: i * 7 % COLORS.len(),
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
            let city = City::new(&day(repos), Look::default());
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
    fn a_month_has_room_for_more_repositories() {
        for mixed in [false, true] {
            let look = Look {
                crowded: true,
                mixed,
                ..Look::default()
            };
            let city = City::new(&day(49), look);
            assert_eq!((city.buildings.len(), city.hidden), (49, 0));
            assert!(city.buildings.iter().all(|b| b.roof_y > 40.0));
        }
    }

    #[test]
    fn neighbors_have_different_colors() {
        for repos in [6, 12, 19, 37, 51, 64] {
            let mut day = day(repos);
            for (i, repo) in day.repos.iter_mut().enumerate() {
                repo.color = i * i % 23 % COLORS.len();
            }
            let look = Look {
                crowded: true,
                mixed: true,
                varied: true,
                daylight: false,
            };
            let buildings = City::new(&day, look).buildings;
            assert_eq!(buildings.len(), repos);
            for (i, a) in buildings.iter().enumerate() {
                for b in &buildings[..i] {
                    let ground = |b: &Building| {
                        let (_, wall) = &b.faces[0];
                        let y = wall.split([' ', ',']).nth(1).unwrap();
                        y.parse::<f64>().unwrap()
                    };
                    let touch = (a.x - b.x).abs() < a.half * 1.5
                        && (ground(a) - ground(b)).abs() < a.half * 0.75;
                    assert!(
                        !touch || a.stat.color != b.stat.color,
                        "{} and {} of {repos}",
                        a.stat.repo,
                        b.stat.repo
                    );
                }
            }
        }
    }

    #[test]
    fn both_color_lists_agree() {
        for (hex, [r, g, b]) in COLORS.iter().zip(RGB) {
            assert_eq!(*hex, format!("#{r:02x}{g:02x}{b:02x}"));
        }
    }

    #[test]
    fn one_huge_repository_leaves_the_others_visible() {
        let mut day = day(3);
        for (repo, lines) in day.repos.iter_mut().zip([100_000, 100, 0]) {
            repo.lines = lines;
        }
        let city = City::new(&day, Look::default());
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
        assert!(empty >= MIN_HEIGHT - 0.1 && empty < small);
    }

    #[test]
    fn ruins_only_take_free_lots() {
        let ruin = |i: usize| {
            let stat = RepoStat {
                repo: format!("ghost/r{i}"),
                color: i % 4,
                mrs: 0,
                lines: 0,
            };
            (stat, 20)
        };
        let ruins: Vec<_> = (0..3).map(ruin).collect();
        for mixed in [false, true] {
            let look = Look {
                mixed,
                ..Look::default()
            };
            for (repos, room) in [(0, 3), (5, 3), (15, 1), (16, 0)] {
                let mut day = day(repos);
                for (i, repo) in day.repos.iter_mut().enumerate() {
                    repo.color = i % 4;
                }
                let before = City::new(&day, look);
                let after = City::with_ruins(&day, &ruins, look);
                let (idle, active): (Vec<_>, Vec<_>) =
                    after.buildings.iter().partition(|b| b.ruin.is_some());
                assert_eq!(idle.len(), room, "{repos} repos");
                assert_eq!(after.lots.len(), before.lots.len() - room);
                let same = |(a, b): (&&Building, &Building)| (a.x, a.roof_y) == (b.x, b.roof_y);
                assert!(active.iter().zip(&before.buildings).all(same));
            }
        }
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
