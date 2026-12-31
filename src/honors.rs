use crate::{
    config::{Experiments, within},
    league::{Award, League},
    stats::{Dashboard, Period, start_of},
    store::Store,
};
use jiff::{ToSpan, Zoned};
use serde::{Deserialize, Serialize};
use std::path::Path;

const ARCHITECT: &str = "Architect";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Month {
    pub company: bool,
    pub label: String,
    pub winners: Vec<(String, String)>,
    host: Option<String>,
    groups: Vec<String>,
}

/// Each award and what it is for.
pub fn meanings() -> impl Iterator<Item = (&'static str, &'static str)> {
    use Award::*;
    std::iter::once((ARCHITECT, "Merged the most."))
        .chain([Tourist, Diplomat, Janitor, AntiSlopper].map(|a| (a.name(), a.meaning())))
}

pub fn winners(d: &Dashboard) -> Vec<(String, String)> {
    let mut players = League::of(d.mrs(Period::Month), |repo| d.groups.part_of(repo)).players;
    let most = players.first().map_or(0, |p| p.merges);
    let mut out = Vec::new();
    for player in players.drain(..) {
        if player.merges == most {
            out.push((ARCHITECT.into(), player.name.into()));
        }
        for award in player.awards {
            out.push((award.name().into(), player.name.into()));
        }
    }
    out
}

pub fn archive(path: &Path, settings: &Experiments, store: &Store, now: &Zoned) -> Vec<Month> {
    let mut months: Vec<Month> = match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("Could not read award archive: {e}");
                return vec![];
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => {
            eprintln!("Could not open award archive: {e}");
            return vec![];
        }
    };
    let first = now.date().first_of_month();
    let last = first.saturating_sub(1.day());
    let start = start_of(last.first_of_month(), now.time_zone());
    let end = start_of(first, now.time_zone());
    let complete = store.covered_from.is_some_and(|v| v <= start)
        && store.synced_to.is_some_and(|v| v >= end)
        && (store.host.is_none() || (store.details.authors && store.groups == settings.groups()));
    let mut changed = false;
    for (company, groups) in [(false, &settings.team), (true, &settings.company)] {
        if !complete || groups.is_empty() {
            continue;
        }
        let label = last.strftime("%Y-%m").to_string();
        if months.iter().any(|m| {
            m.host == store.host && &m.groups == groups && m.company == company && m.label == label
        }) {
            continue;
        }
        let mrs: Vec<_> = store
            .mrs
            .iter()
            .filter(|m| within(&m.repo, groups))
            .cloned()
            .collect();
        let d = Dashboard::of_team(&mrs, store.covered_from, now, Some(last));
        months.push(Month {
            company,
            label,
            winners: winners(&d),
            host: store.host.clone(),
            groups: groups.clone(),
        });
        changed = true;
    }
    if changed {
        let tmp = path.with_extension("tmp");
        let save = || -> std::io::Result<()> {
            std::fs::write(&tmp, serde_json::to_vec(&months)?)?;
            std::fs::rename(tmp, path)
        };
        if let Err(e) = save() {
            eprintln!("Could not save awards: {e}");
        }
    }
    months.retain(|m| {
        m.host == store.host
            && m.groups
                == if m.company {
                    &settings.company
                } else {
                    &settings.team
                }
                .as_slice()
    });
    months.sort_by(|a, b| b.label.cmp(&a.label));
    months
}

#[test]
fn archive_requires_complete_history_and_survives_expiry() {
    let now: Zoned = "2026-12-02T12:00[UTC]".parse().unwrap();
    let path = std::env::temp_dir().join(format!("slop-awards-{}.json", std::process::id()));
    let settings = Experiments {
        company: vec!["downtown".into()],
        ..Default::default()
    };
    let full = crate::mock::everyone(now.timestamp());
    let mut partial = full.clone();
    partial.covered_from = None;
    assert!(archive(&path, &settings, &partial, &now).is_empty());
    let saved = archive(&path, &settings, &full, &now);
    assert_eq!(saved[0].label, "2026-11");
    assert!(
        saved[0]
            .winners
            .iter()
            .any(|(award, _)| award == "Anti Slopper")
    );
    assert_eq!(archive(&path, &settings, &partial, &now), saved);
    std::fs::remove_file(path).unwrap();
}
