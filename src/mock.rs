//! Made-up history for `--mock`, which runs the app without a network or stored data.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use jiff::Timestamp;

use crate::activity::{self, Activity};
use crate::config::Crowd;
use crate::names::Names;
use crate::sites::{Site, State};
use crate::stats::Mr;
use crate::store::Store;
use crate::weather::{Place, Report, Weather};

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

/// Repositories where the user has no recent merges, with the days since the last one.
const IDLE: [(&str, i64); 4] = [
    ("harbor/cannery", 39),
    ("downtown/disco", 33),
    ("suburbs/mall", 10),
    ("uptown/kiosk", 20),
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
            author: Some(format!("builder{}", iid % 9)),
            commit: None,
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
    mrs.extend(idle(now));
    let mut store = Store::default();
    store.merge(mrs);
    store.covered_from = Some(now - DAYS * 86_400);
    store.synced_to = Some(now);
    store
}

fn idle(now: i64) -> impl Iterator<Item = Mr> {
    IDLE.iter()
        .zip([40, 20, 6, 2])
        .flat_map(move |((repo, days), merges)| {
            (0..merges).map(move |i| Mr {
                repo_id: (*repo).into(),
                repo: (*repo).into(),
                iid: i + 1,
                merged_at: now - days * 86_400 - i as i64 * 60,
                added: 40,
                deleted: 9,
                author: Some("builder1".into()),
                commit: None,
            })
        })
}

/// Stands in for `activity::fetch`. Someone else still works on the first idle one.
pub fn activity(store: &Store) -> Activity {
    let now = Timestamp::now().as_second();
    let mut activity = Activity::default();
    for known in activity::popular(&store.mrs) {
        let busy = known.id == IDLE[0].0;
        let last = if busy { now } else { known.last };
        let id = known.id.to_string();
        activity.learn(
            std::slice::from_ref(&id),
            &HashMap::from([(id.clone(), last)]),
            now,
        );
    }
    activity
}

/// Replaces the groups of the config file with made-up ones, if it has any.
pub fn rename_groups(crowd: &mut Crowd) {
    if !crowd.team.is_empty() {
        crowd.team = vec!["downtown".into()];
    }
    if !crowd.company.is_empty() {
        crowd.company = groups();
    }
}

/// The groups to choose from.
pub fn groups() -> Vec<String> {
    ["downtown", "harbor", "uptown", "suburbs"]
        .map(String::from)
        .into()
}

/// Open work in every state.
pub fn sites() -> Vec<Site> {
    [
        ("downtown/neon", State::Failed, 0),
        ("harbor/reactor", State::Running, 640),
        ("downtown/sprawl", State::Fixed, 0),
        ("downtown/ramen", State::Draft, 0),
        ("uptown/crane", State::Open, 0),
    ]
    .into_iter()
    .zip(9_001..)
    .map(|((repo, state, net_deleted), id)| Site {
        repo: repo.into(),
        id,
        state,
        net_deleted,
    })
    .collect()
}

/// Stands in for `names::fetch`.
pub fn names() -> Names {
    [
        "Ada Mortar",
        "Bob Girder",
        "Cleo Crane",
        "Dan Drywall",
        "Eve Escalator",
        "Finn Rebar",
        "Gus Gravel",
        "Hana Skylight",
        "Ivo Plumb",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| (format!("builder{i}"), Some(name.into())))
    .collect()
}

/// Everyone's merges, for the team and the company.
pub fn everyone(now: Timestamp) -> Store {
    const DAYS: i64 = 40;
    let mut dice = Dice(99);
    let now = now.as_second();
    let mrs = (0..DAYS * 90)
        .map(|i| dice.mr(i as u64 + 1, now - i * 960))
        .chain(idle(now))
        .collect();
    let mut store = Store::default();
    store.merge(mrs);
    store.covered_from = Some(now - DAYS * 86_400);
    store.synced_to = Some(now);
    store
}

/// Stands in for `weather::watch`: goes through every kind of weather.
pub fn weather(places: Receiver<Option<Place>>, report: impl Fn(Report)) {
    for weather in Weather::ALL.into_iter().cycle() {
        report(Report::Weather(weather));
        if places.recv_timeout(Duration::from_secs(10)) == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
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
