//! Made-up history for `--mock`, which runs the app without a network or stored data.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use jiff::Timestamp;

use crate::stats::Mr;
use crate::store::Store;

const DAYS: i64 = 200;
const REPOS: [&str; 16] = [
    "downtown/sprawl",
    "downtown/neon",
    "downtown/overgrowth",
    "downtown/ramen",
    "downtown/monorail",
    "downtown/arcade",
    "downtown/rooftop",
    "harbor/reactor",
    "harbor/sewer",
    "harbor/tollbooth",
    "harbor/powerplant",
    "uptown/crane",
    "uptown/scaffold",
    "suburbs/billboard",
    "suburbs/zoning",
    "suburbs/streetlight",
];

/// Small, repeatable pseudo-random numbers.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }

    fn mr(&mut self, iid: u64, merged_at: i64) -> Mr {
        let repo = self.roll(16).min(self.roll(16)) as usize;
        let size = 1 << self.roll(10);
        Mr {
            repo_id: REPOS[repo].into(),
            repo: REPOS[repo].into(),
            iid,
            merged_at,
            added: self.roll(size * 2) + 1,
            deleted: self.roll(size),
        }
    }
}

pub fn store(now: Timestamp) -> Store {
    let mut dice = Dice(42);
    let now = now.as_second();
    let mut mrs = Vec::new();
    for day in 0..DAYS {
        for _ in 0..4 + dice.roll(18) {
            let merged_at = now - day * 86_400 - dice.roll(43_200) as i64;
            mrs.push(dice.mr(mrs.len() as u64 + 1, merged_at));
        }
    }
    let mut store = Store::default();
    store.merge(mrs);
    store.covered_from = Some(now - DAYS * 86_400);
    store.synced_to = Some(now);
    store
}

/// Stands in for `sync::run`: something merges every 10 seconds, or when `refresh` asks.
pub fn run(refresh: Receiver<()>, publish: impl Fn(&Store)) {
    let mut store = store(Timestamp::now());
    let mut dice = Dice(7);
    loop {
        publish(&store);
        if refresh.recv_timeout(Duration::from_secs(10)) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        let now = Timestamp::now().as_second();
        store.merge(vec![dice.mr(store.mrs.len() as u64 + 1, now)]);
        store.synced_to = Some(now);
    }
}
