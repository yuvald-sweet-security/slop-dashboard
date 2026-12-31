//! Replays the merges of a period as pixel art, on the page and as a GIF.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

use font8x8::{BASIC_FONTS, UnicodeFonts};
use jiff::{Timestamp, tz::TimeZone};

use crate::city::RGB;
use crate::stats::{Dashboard, Period};
use crate::weather::Daytime;

pub const WIDTH: usize = 600;
pub const HEIGHT: usize = 260;
/// The colors below, then those of the city.
pub const PALETTE: [[u8; 3]; CITY + RGB.len()] = {
    let mut out = [[0; 3]; CITY + RGB.len()];
    out[NIGHT] = [10, 13, 28];
    out[HILLS] = [48, 51, 99];
    out[DAY] = [50, 128, 177];
    out[DUSK] = [149, 77, 109];
    out[LAMP] = [255, 216, 148];
    out[WHITE] = [236, 234, 246];
    out[WALL] = [25, 32, 61];
    out[PROGRESS] = [122, 213, 200];
    let mut i = 0;
    while i < RGB.len() {
        out[CITY + i] = RGB[i];
        i += 1;
    }
    out
};
const NIGHT: usize = 0;
const HILLS: usize = 1;
const DAY: usize = 2;
const DUSK: usize = 3;
const LAMP: usize = 4;
const WHITE: usize = 5;
const WALL: usize = 6;
const PROGRESS: usize = 7;
const CITY: usize = 8;

const GROUND: usize = 220;
/// Repositories that get a building.
const LOTS: usize = 16;
/// Characters are 16 pixels wide.
const LINE: usize = 36;
const MOST_STEPS: usize = 100;

/// A filled rectangle. The color is an index into `PALETTE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub color: usize,
}

fn block(x: usize, y: usize, w: usize, h: usize, color: usize) -> Block {
    Block { x, y, w, h, color }
}

/// The city after the first `count` changes of the period, back to front.
pub fn frame(d: &Dashboard, period: Period, count: usize) -> Vec<Block> {
    let all = d.changes(period);
    let mrs = &all[..count.min(all.len())];
    let total = d.summary(period);
    let last = mrs
        .last()
        .and_then(|m| Timestamp::from_second(m.merged_at).ok())
        .map(|t| t.to_zoned(TimeZone::system()));
    let mut out = Vec::new();
    sky(&mut out, last.as_ref().map_or(0, |t| t.hour()));

    let mut lines: HashMap<&str, u64> = HashMap::new();
    let (mut added, mut deleted) = (0, 0);
    for mr in mrs {
        *lines.entry(&mr.repo).or_default() += mr.lines();
        added += mr.added;
        deleted += mr.deleted;
    }
    let most = total.repos.first().map_or(1, |r| r.lines.max(1)) as f64;
    for (i, repo) in total.repos.iter().take(LOTS).enumerate() {
        if let Some(lines) = lines.get(repo.repo.as_str()) {
            let height = 14 + (142.0 * (*lines as f64).ln_1p() / most.ln_1p()) as usize;
            building(&mut out, i, height, CITY + repo.color);
        }
    }

    out.push(block(0, GROUND, WIDTH, HEIGHT - GROUND, NIGHT));
    let done = WIDTH * mrs.len() / all.len().max(1);
    out.push(block(0, GROUND, done, 2, PROGRESS));
    let date = last.map_or_else(
        || "Opening".into(),
        |t| t.strftime("%b %d %H:%M").to_string(),
    );
    text(&mut out, 16, &format!("SLOP CITY   {date}"));
    let merges = mrs.iter().filter(|m| m.is_merge()).count();
    let sums = format!("{merges} merges  +{added}  -{deleted}");
    text(&mut out, 235, &sums);
    out
}

fn sky(out: &mut Vec<Block>, hour: i8) {
    let color = match Daytime::at(hour) {
        Daytime::Night => NIGHT,
        Daytime::Dawn => HILLS,
        Daytime::Day => DAY,
        Daytime::Dusk => DUSK,
    };
    out.push(block(0, 0, WIDTH, HEIGHT, color));
    if color == NIGHT {
        out.extend((0..45).map(|i| block(i * 139 % 596, 45 + i * 67 % 110, 2, 2, WHITE)));
    }
    let light = if color == DAY { LAMP } else { WHITE };
    out.push(block(482, 58, 25, 25, light));
    for i in 0..30 {
        let height = 20 + i * 29 % 57;
        out.push(block(i * 20, GROUND - height, 19, height, HILLS));
    }
}

fn building(out: &mut Vec<Block>, lot: usize, height: usize, color: usize) {
    let x = 16 + (lot * 7 % LOTS) * 36;
    let top = GROUND - height;
    out.push(block(x, top, 30, height, WALL));
    out.push(block(x, top, 30, 4, color));
    out.push(block(x + 24, top + 4, 6, height - 4, NIGHT));
    for row in 0..(height - 6) / 10 {
        for column in 0..2 {
            if !(row * 13 + column * 7 + lot).is_multiple_of(5) {
                let color = if column == 0 { LAMP } else { color };
                let (x, y) = (x + 4 + column * 10, GROUND - 10 - row * 10);
                out.push(block(x, y, 6, 5, color));
            }
        }
    }
}

fn text(out: &mut Vec<Block>, y: usize, text: &str) {
    for (i, glyph) in text.chars().take(LINE).enumerate() {
        for (row, bits) in BASIC_FONTS
            .get(glyph)
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            for column in (0..8).filter(|column| bits & (1 << column) != 0) {
                let (x, y) = (14 + i * 16 + column * 2, y + row * 2);
                out.push(block(x, y, 2, 2, WHITE));
            }
        }
    }
}

pub fn gif(d: &Dashboard, period: Period) -> Result<Vec<u8>, gif::EncodingError> {
    let (width, height) = (WIDTH as u16, HEIGHT as u16);
    let mut gif = gif::Encoder::new(Vec::new(), width, height, PALETTE.as_flattened())?;
    gif.set_repeat(gif::Repeat::Infinite)?;
    let changes = d.changes(period).len();
    let steps = changes.clamp(1, MOST_STEPS);
    for step in 0..=steps {
        let mut pixels = vec![0; WIDTH * HEIGHT];
        for b in frame(d, period, step * changes / steps) {
            for row in pixels.chunks_mut(WIDTH).skip(b.y).take(b.h) {
                row[b.x..b.x + b.w].fill(b.color as u8);
            }
        }
        // In hundredths of a second. The last one stays for a while.
        let delay = if step == steps {
            250
        } else {
            (1200 / steps).min(80)
        };
        gif.write_frame(&gif::Frame {
            width,
            height,
            buffer: Cow::Owned(pixels),
            delay: delay as u16,
            ..Default::default()
        })?;
    }
    gif.into_inner()
}

pub fn file_name() -> String {
    format!("slop-city-{}.gif", Timestamp::now().as_second())
}

/// Writes the GIF to the home folder.
pub fn save(gif: &[u8]) -> Result<PathBuf, String> {
    let path = std::env::home_dir()
        .ok_or("There is no home folder")?
        .join(file_name());
    std::fs::File::create_new(&path)
        .and_then(|mut file| file.write_all(gif))
        .map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;
    use crate::stats::Mr;
    use jiff::Zoned;

    fn now() -> Zoned {
        "2026-12-22T20:00[UTC]".parse().unwrap()
    }

    #[test]
    fn the_gif_loops() {
        let store = mock::store(now().timestamp());
        let d = Dashboard::new(&store.mrs, None, &now(), None);
        let bytes = gif(&d, Period::Week).unwrap();
        let mut reader = gif::DecodeOptions::new().read_info(&bytes[..]).unwrap();
        assert_eq!(reader.repeat(), gif::Repeat::Infinite);
        assert!(reader.read_next_frame().unwrap().is_some());
        assert!(reader.read_next_frame().unwrap().is_some());
    }

    #[test]
    fn everything_stays_in_the_picture() {
        let mr = |iid| Mr {
            repo_id: format!("{iid}"),
            repo: format!("town/r{iid}"),
            iid,
            merged_at: now().timestamp().as_second() - 60,
            added: 1_000_000_000_000_000,
            deleted: 1_000_000_000_000_000,
            ..Default::default()
        };
        let many: Vec<_> = (0..20).map(mr).collect();
        for mrs in [&many[..], &[]] {
            let d = Dashboard::new(mrs, None, &now(), None);
            for count in 0..=mrs.len() + 1 {
                let blocks = frame(&d, Period::Day, count);
                assert!(
                    blocks
                        .iter()
                        .all(|b| b.x + b.w <= WIDTH && b.y + b.h <= HEIGHT)
                );
            }
        }
    }
}
