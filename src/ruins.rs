//! Buildings that fall apart while nobody merges into their repository.

use std::fmt::Write;

use crate::city::{Building, LIGHT, NIGHT, Point, RGB, blend};

/// Days without a merge until a building starts to crumble, and until its lot is empty again.
pub const AGES: std::ops::RangeInclusive<u64> = 7..=90;
/// How tall buildings are when they start to crumble.
const HEIGHTS: std::ops::RangeInclusive<f64> = 18.0..=50.0;

/// A building is made of `SIDE` × `SIDE` columns, up to `LEVELS` high.
const SIDE: usize = 6;
const LEVELS: f64 = 12.0;
const DUST: [f64; 3] = [122.0, 120.0, 132.0];

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub fill: String,
    pub path: String,
    /// Whether it faces the sky.
    pub top: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ruin {
    pub days: u64,
    /// Back to front.
    pub pieces: Vec<Piece>,
    pub cracks: String,
}

/// The height of a building with so many merges, before it crumbles. The `most` that any ruin has make it the tallest.
pub fn height(merges: usize, most: usize) -> f64 {
    let size = (merges as f64).ln_1p() / (most.max(1) as f64).ln_1p();
    HEIGHTS.start() + size.min(1.0) * (HEIGHTS.end() - HEIGHTS.start())
}

/// 0 for a building in good shape, 1 when only a shell is left.
fn wear(days: u64) -> f64 {
    if days < *AGES.start() {
        return 0.0;
    }
    (0.1 + 0.9 * ((days - AGES.start()) as f64 / 53.0).powf(0.62)).min(1.0)
}

/// The same number from 0 to 1 every time, so that a building looks the same on every day.
fn chance(numbers: &[usize]) -> f64 {
    let mut h = 2_166_136_261_u32;
    for n in numbers {
        h = (h ^ (*n as u32).wrapping_add(977)).wrapping_mul(16_777_619);
        h ^= h >> 13;
    }
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    f64::from(h ^ (h >> 13)) / 4_294_967_296.0
}

/// Joins shapes of the same color that follow each other.
#[derive(Default)]
struct Pieces(Vec<Piece>);

impl Pieces {
    fn add(&mut self, fill: &str, top: bool, corners: [Point; 4]) {
        if self.0.last().is_none_or(|p| p.fill != fill || p.top != top) {
            self.0.push(Piece {
                fill: fill.into(),
                path: String::new(),
                top,
            });
        }
        let path = &mut self.0.last_mut().expect("just added").path;
        for (i, (x, y)) in corners.into_iter().enumerate() {
            let _ = write!(path, "{}{x:.1},{y:.1}", if i == 0 { 'M' } else { 'L' });
        }
        path.push('z');
    }
}

/// How high each column still is. `weak` is the column where the damage starts.
fn columns(seed: usize, wear: f64, weak: Point) -> [[f64; SIDE]; SIDE] {
    std::array::from_fn(|a| {
        std::array::from_fn(|b| {
            let distance = (a as f64 - weak.0).hypot(b as f64 - weak.1) / (SIDE as f64 * 1.18);
            let noise = chance(&[seed, a / 2, b / 2]) * 0.6 + chance(&[seed, a, b, 3]) * 0.4 - 0.5;
            let hit = wear * 1.32 - distance + noise * (0.16 + 0.3 * wear);
            if wear == 0.0 || hit <= 0.0 {
                return LEVELS;
            }
            let left = LEVELS * (1.0 - (hit * (0.4 + 0.5 * wear) + 0.06).min(0.93));
            let half_levels = |v: f64| (v * 2.0).round() / 2.0;
            if outside(a, b) {
                return half_levels(left).max(0.8);
            }
            // Inside, what is left are floors.
            let mut floor = left;
            if hit > 0.05 {
                floor = floor.min(((left - 1.0) / 4.0).floor() * 4.0 + 0.6);
            }
            if wear > 0.85 {
                floor = floor.min(1.0 + chance(&[seed, a, b]) * 2.4);
            }
            half_levels(floor).max(0.4)
        })
    })
}

fn outside(a: usize, b: usize) -> bool {
    [a, b].iter().any(|i| *i == 0 || *i == SIDE - 1)
}

impl Ruin {
    /// What is left of `b`, which was `height` tall, after so many days.
    pub fn new(b: &Building, height: f64, days: u64, daylight: bool) -> Self {
        let wear = wear(days);
        let n = SIDE as f64;
        let seed = b.stat.repo.bytes().fold(7_usize, |s, c| {
            s.wrapping_mul(31).wrapping_add(c.into()) & 0xffff_ffff
        });
        let (unit, width) = (height / LEVELS, b.half / n);
        let ground = b.roof_y + height;
        // The same windows as other buildings have.
        let rows = ((height - 8.0) / 11.0).max(1.0) as usize;
        let at = |a: f64, b_: f64, z: f64| {
            (
                b.x + (a - b_) * width,
                ground + (a + b_) * width / 2.0 - z * unit,
            )
        };

        let share = |c: [f64; 3], share: f64, with| blend(c, share, with);
        let base = share(RGB[b.stat.color].map(f64::from), 1.0 - 0.45 * wear, DUST);
        // The outer and inner walls to the left and right, and the dark windows.
        let [
            left,
            right,
            inner_left,
            inner_right,
            window_left,
            window_right,
        ] = if daylight {
            [0.55, 0.75, 0.3, 0.4, 0.38, 0.52]
        } else {
            [0.24, 0.4, 0.1, 0.17, 0.12, 0.2]
        }
        .map(|s| hex(share(base, s, NIGHT)));
        let roof = hex(share(base, 0.8, LIGHT));
        let broken = hex(share(share(base, 0.45, DUST), 0.85, LIGHT));
        let floor = hex(share(
            share(base, 0.35, DUST),
            if daylight { 0.62 } else { 0.35 },
            NIGHT,
        ));

        let to_right = chance(&[seed, 1]) < 0.5;
        let weak = if to_right {
            (n - 1.0, n * 0.62)
        } else {
            (n * 0.62, n - 1.0)
        };
        let columns = columns(seed, wear, weak);
        let height = |a: usize, b: usize| {
            let column = columns.get(a).and_then(|row| row.get(b));
            column.copied().unwrap_or(0.0)
        };
        let mut pieces = Pieces::default();
        let mut order: Vec<_> = (0..SIDE * SIDE).map(|i| (i / SIDE, i % SIDE)).collect();
        order.sort_by_key(|(a, b)| a + b);
        for (a, b) in order {
            let z = height(a, b);
            let (next_left, next_right) = (height(a, b + 1), height(a + 1, b));
            let (x, y) = (a as f64, b as f64);
            let (left_side, right_side) = (b == SIDE - 1, a == SIDE - 1);
            // Parts of the column's left and right side.
            let on_left = |from: f64, to: f64, low, high| {
                [(from, low), (to, low), (to, high), (from, high)].map(|(x, z)| at(x, y + 1.0, z))
            };
            let on_right = |from: f64, to: f64, low, high| {
                [(from, low), (to, low), (to, high), (from, high)].map(|(y, z)| at(x + 1.0, y, z))
            };
            if z > next_left {
                let fill = if left_side { &left } else { &inner_left };
                pieces.add(fill, false, on_left(x, x + 1.0, next_left, z));
            }
            if z > next_right {
                let fill = if right_side { &right } else { &inner_right };
                pieces.add(fill, false, on_right(y, y + 1.0, next_right, z));
            }
            for row in 0..rows {
                let high = LEVELS - (7.0 + row as f64 * 11.0) / unit;
                let low = high - 5.0 / unit;
                if left_side && a % 3 == 1 && z >= high {
                    pieces.add(&window_left, false, on_left(x - 0.1, x + 1.1, low, high));
                }
                if right_side && b % 3 == 1 && z >= high {
                    pieces.add(&window_right, false, on_right(y - 0.1, y + 1.1, low, high));
                }
            }
            let (fill, top) = if z == LEVELS {
                (&roof, true)
            } else if outside(a, b) {
                (&broken, true)
            } else {
                (&floor, false)
            };
            let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
            pieces.add(fill, top, corners.map(|(i, j)| at(x + i, y + j, z)));
        }

        // Cracks run down from the broken edge.
        let mut cracks = String::new();
        let count = if wear > 0.0 {
            1 + (wear * 3.0) as usize
        } else {
            0
        };
        for i in 0..count {
            let on_right = (i % 2 == 0) == to_right;
            let start =
                n * if i % 2 == 0 { 0.6 } else { 0.7 } + (chance(&[seed, i, 7]) - 0.5) * 4.0;
            let column = (start.round() as usize).clamp(1, SIDE - 1);
            let mut z = if on_right {
                height(SIDE - 1, column)
            } else {
                height(column, SIDE - 1)
            };
            let mut along = column as f64;
            for step in 0..4 + (wear * 3.0) as usize {
                if z <= 0.6 {
                    break;
                }
                let (x, y) = if on_right {
                    at(n, along, z)
                } else {
                    at(along, n, z)
                };
                let _ = write!(cracks, "{}{x:.1},{y:.1}", if step == 0 { 'M' } else { 'L' });
                z -= 0.9 + chance(&[seed, i, step]) * 1.3;
                along += (chance(&[seed, i, step, 5]) - 0.5) * 1.5;
                along = along.clamp(0.3, n - 0.3);
            }
        }

        // What fell off lies in front of the walls.
        let mut rubble: Vec<(f64, f64, f64)> = (0..(wear * wear * 26.0 + wear * 12.0) as usize)
            .map(|i| {
                let chance = |n: usize| chance(&[seed, i, n]);
                let on_right = (chance(11) < 0.68) == to_right;
                let along =
                    if on_right { weak.1 } else { weak.0 } + (chance(12) - 0.5) * (0.5 + wear) * n;
                let along = along.clamp(-0.2, n + 0.4);
                let away = n + 0.3 + chance(13).powf(1.5) * (0.6 + 1.3 * wear);
                let size = 0.3 + chance(14) * (0.35 + 0.5 * wear);
                if on_right {
                    (away, along, size)
                } else {
                    (along, away, size)
                }
            })
            .collect();
        rubble.sort_by(|p, q| (p.0 + p.1).total_cmp(&(q.0 + q.1)));
        for (a, b, size) in rubble {
            let (c, d, top) = (a + size, b + size, size * width / unit);
            pieces.add(
                &left,
                false,
                [at(a, d, 0.0), at(c, d, 0.0), at(c, d, top), at(a, d, top)],
            );
            pieces.add(
                &right,
                false,
                [at(c, b, 0.0), at(c, d, 0.0), at(c, d, top), at(c, b, top)],
            );
            pieces.add(
                &broken,
                true,
                [at(a, b, top), at(c, b, top), at(c, d, top), at(a, d, top)],
            );
        }
        Ruin {
            days,
            pieces: pieces.0,
            cracks,
        }
    }
}

fn hex(color: [f64; 3]) -> String {
    let [r, g, b] = color.map(|v| v.round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_merges_leave_tall_ruins() {
        let heights = [0, 2, 6, 20].map(|merges| height(merges, 20));
        assert!(heights.is_sorted_by(|a, b| a < b), "{heights:?}");
        assert_eq!((heights[0], heights[3]), (18.0, 50.0));
        assert_eq!((height(0, 0), height(5, 5)), (18.0, 50.0));
    }

    #[test]
    fn less_is_left_the_longer_nobody_merges() {
        let left =
            |seed, days| -> f64 { columns(seed, wear(days), (5.0, 3.7)).iter().flatten().sum() };
        for seed in 0..20 {
            let whole = LEVELS * (SIDE * SIDE) as f64;
            assert_eq!(left(seed, 6), whole);
            let stages = [7, 14, 30, 60].map(|days| left(seed, days));
            assert!(stages[0] > whole * 0.8 && stages[3] < whole * 0.4);
            assert!(stages.is_sorted_by(|a, b| a > b), "{stages:?}");
            assert!(stages[3] > 0.0);
        }
    }
}
