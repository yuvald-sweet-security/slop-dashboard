//! Goals that are reached once and for all, and the rewards that they unlock.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;

use crate::forge::Forge;
use crate::goals::Goal;
use crate::stats::{Mr, week_start};
use crate::wardrobe::Reward;

const GOALS: [(&str, Reward, u64); 20] = [
    ("Hat trick", Reward::TopHat, 3),
    ("Hole in one", Reward::GolfFlag, 1),
    ("Warm streak", Reward::Wool, 5),
    ("Sugar rush", Reward::CandyCane, 3),
    ("Saturday night fever", Reward::Disco, 1),
    ("Night owl", Reward::Nightcap, 5),
    ("Snowball effect", Reward::Snowball, 4),
    ("Perfectly balanced", Reward::BowTie, 1),
    ("Taxi!", Reward::Taxi, 10),
    ("Long vehicle", Reward::Limousine, 5_000),
    ("Sticking your neck out", Reward::Giraffe, 10_000),
    ("Viking raid", Reward::Viking, 10),
    ("Spring cleaning", Reward::Flowers, 5_000),
    ("Area 51", Reward::Saucer, 51),
    ("Evergreen", Reward::Trees, 26),
    ("Migration season", Reward::Flamingo, 50),
    ("Sorcerer's apprentice", Reward::Wizard, 40),
    ("Marathon", Reward::Medal, 200),
    ("King of the hill", Reward::Crown, 100_000),
    ("Here be dragons", Reward::Dragon, 1_000_000),
];

fn task(reward: Reward, target: u64, forge: Forge) -> String {
    let (n, a, noun) = (crate::stats::full(target), forge.article(), forge.noun());
    match reward {
        Reward::TopHat => format!("Merge {n} {noun}s in one repository in a day"),
        Reward::GolfFlag => format!("Merge {a} {noun} that changes a single line"),
        Reward::Wool => format!("Merge on {n} days in a row"),
        Reward::CandyCane => format!("Merge {n} {noun}s within 5 minutes"),
        Reward::Disco => "Merge on a Saturday after 20:00".into(),
        Reward::Nightcap => format!("Merge {n} {noun}s between midnight and 5:00"),
        Reward::Snowball => format!("Merge more than the day before, {n} days in a row"),
        Reward::BowTie => {
            format!("Merge {a} {noun} that adds as much as it deletes, at least 100 lines in total")
        }
        Reward::Taxi => format!("Merge {n} {noun}s within an hour"),
        Reward::Limousine => format!("Merge {a} {noun} with {n} lines"),
        Reward::Giraffe => format!("Change {n} lines in one repository in a week"),
        Reward::Viking => format!("Merge in {n} repositories in a day"),
        Reward::Flowers => format!("Delete {n} more lines than you add in a month"),
        Reward::Saucer => format!("Merge {n} {noun}s in a week"),
        Reward::Trees => format!("Merge every week for {n} weeks"),
        Reward::Flamingo => format!("Merge in {n} different repositories"),
        Reward::Wizard => format!("Merge {n} {noun}s in a day"),
        Reward::Medal => format!("Merge on {n} different days"),
        Reward::Crown => format!("Change {n} lines in a month"),
        Reward::Dragon => format!("Change {n} lines"),
    }
}

/// `mrs` are the user's own merges and commits, sorted by time. Commits only count for goals about lines over time.
pub fn goals(mrs: &[Mr], zone: &TimeZone, forge: Forge) -> Vec<Goal> {
    let merges: Vec<Mr> = mrs.iter().filter(|m| m.is_merge()).cloned().collect();
    let (merges, changes) = (History::new(&merges, zone), History::new(mrs, zone));
    GOALS
        .map(|(name, reward, target)| Goal {
            id: name.into(),
            name,
            task: task(reward, target, forge),
            value: match reward {
                Reward::Giraffe | Reward::Flowers | Reward::Crown | Reward::Dragon => {
                    changes.best(reward)
                }
                _ => merges.best(reward),
            },
            target,
            skin: None,
            reward: Some(reward),
        })
        .into()
}

#[derive(Default)]
struct Sum {
    merges: u64,
    added: u64,
    deleted: u64,
}

impl Sum {
    fn add(&mut self, mr: &Mr) {
        self.merges += 1;
        self.added += mr.added;
        self.deleted += mr.deleted;
    }

    fn lines(&self) -> u64 {
        self.added + self.deleted
    }
}

struct History<'a> {
    mrs: &'a [Mr],
    /// The number of merges by the hour, and by whether it was a Saturday.
    hours: BTreeMap<(bool, i8), u64>,
    days: BTreeMap<Date, Sum>,
    /// By their first day.
    weeks: BTreeMap<Date, Sum>,
    months: BTreeMap<Date, Sum>,
    repo_days: BTreeMap<(Date, &'a str), Sum>,
    repo_weeks: BTreeMap<(Date, &'a str), Sum>,
}

impl<'a> History<'a> {
    fn new(mrs: &'a [Mr], zone: &TimeZone) -> Self {
        let mut out = History {
            mrs,
            hours: BTreeMap::new(),
            days: BTreeMap::new(),
            weeks: BTreeMap::new(),
            months: BTreeMap::new(),
            repo_days: BTreeMap::new(),
            repo_weeks: BTreeMap::new(),
        };
        for mr in mrs {
            let Ok(time) = jiff::Timestamp::from_second(mr.merged_at) else {
                continue;
            };
            let time = time.to_zoned(zone.clone());
            let (day, repo) = (time.date(), mr.repo_id.as_str());
            let saturday = day.weekday() == Weekday::Saturday;
            *out.hours.entry((saturday, time.hour())).or_default() += 1;
            out.days.entry(day).or_default().add(mr);
            out.weeks.entry(week_start(day)).or_default().add(mr);
            out.months.entry(day.first_of_month()).or_default().add(mr);
            out.repo_days.entry((day, repo)).or_default().add(mr);
            let week = (week_start(day), repo);
            out.repo_weeks.entry(week).or_default().add(mr);
        }
        out
    }

    /// The most that counts towards the goal with this reward so far.
    fn best(&self, reward: Reward) -> u64 {
        match reward {
            Reward::TopHat => most(self.repo_days.values().map(|s| s.merges)),
            Reward::GolfFlag => most(self.mrs.iter().map(|m| (m.lines() == 1).into())),
            Reward::Wool => streak(self.days.keys().copied(), 1),
            Reward::CandyCane => self.within(5 * 60),
            Reward::Disco => self.hours(|saturday, hour| saturday && hour >= 20),
            Reward::Nightcap => self.hours(|_, hour| hour < 5),
            Reward::Snowball => {
                let merges = |day: Date| self.days.get(&day).map_or(0, |s| s.merges);
                let more = |day: &Date| merges(*day) > merges(day.saturating_sub(1.day()));
                streak(self.days.keys().copied().filter(more), 1)
            }
            Reward::BowTie => {
                let balanced = |m: &Mr| m.added == m.deleted && m.lines() >= 100;
                most(self.mrs.iter().map(|m| balanced(m).into()))
            }
            Reward::Taxi => self.within(60 * 60),
            Reward::Limousine => most(self.mrs.iter().map(Mr::lines)),
            Reward::Giraffe => most(self.repo_weeks.values().map(Sum::lines)),
            Reward::Viking => {
                let mut repos: BTreeMap<Date, u64> = BTreeMap::new();
                for (day, _) in self.repo_days.keys() {
                    *repos.entry(*day).or_default() += 1;
                }
                most(repos.into_values())
            }
            Reward::Flowers => most(
                self.months
                    .values()
                    .map(|s| s.deleted.saturating_sub(s.added)),
            ),
            Reward::Saucer => most(self.weeks.values().map(|s| s.merges)),
            Reward::Trees => streak(self.weeks.keys().copied(), 7),
            Reward::Flamingo => {
                let repos: HashSet<_> = self.mrs.iter().map(|m| &m.repo_id).collect();
                repos.len() as u64
            }
            Reward::Wizard => most(self.days.values().map(|s| s.merges)),
            Reward::Medal => self.days.len() as u64,
            Reward::Crown => most(self.months.values().map(Sum::lines)),
            Reward::Dragon => self.mrs.iter().map(Mr::lines).sum(),
        }
    }

    fn hours(&self, counts: impl Fn(bool, i8) -> bool) -> u64 {
        let hours = self.hours.iter();
        hours
            .filter(|((saturday, hour), _)| counts(*saturday, *hour))
            .map(|(_, merges)| merges)
            .sum()
    }

    /// The most merges in so many seconds.
    fn within(&self, seconds: i64) -> u64 {
        let mut first = 0;
        most(self.mrs.iter().enumerate().map(|(i, mr)| {
            while mr.merged_at - self.mrs[first].merged_at > seconds {
                first += 1;
            }
            (i - first + 1) as u64
        }))
    }
}

fn most(values: impl Iterator<Item = u64>) -> u64 {
    values.max().unwrap_or(0)
}

/// The most dates in a row that are `days` apart.
fn streak(dates: impl Iterator<Item = Date>, days: i64) -> u64 {
    let dates: BTreeSet<Date> = dates.collect();
    let (mut longest, mut current, mut last) = (0, 0, None);
    for date in dates {
        let follows = last == Some(date.saturating_sub(days.days()));
        current = if follows { current + 1 } else { 1 };
        longest = longest.max(current);
        last = Some(date);
    }
    longest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::Kind;

    /// Merges in one time zone, as repository, time, added and deleted lines.
    fn best(reward: Reward, merges: &[(&str, &str, u64, u64)]) -> u64 {
        let zone = TimeZone::get("Asia/Jerusalem").unwrap();
        let mrs: Vec<Mr> = merges
            .iter()
            .enumerate()
            .map(|(i, (repo, when, added, deleted))| Mr {
                repo_id: repo.to_string(),
                repo: repo.to_string(),
                iid: i as u64,
                merged_at: when
                    .parse::<jiff::civil::DateTime>()
                    .unwrap()
                    .to_zoned(zone.clone())
                    .unwrap()
                    .timestamp()
                    .as_second(),
                added: *added,
                deleted: *deleted,
                ..Default::default()
            })
            .collect();
        assert!(mrs.is_sorted_by_key(|m| m.merged_at));
        let goals = goals(&mrs, &zone, Forge::GitLab);
        goals
            .iter()
            .find(|g| g.reward == Some(reward))
            .unwrap()
            .value
    }

    fn at<'a>(times: &[&'a str]) -> Vec<(&'a str, &'a str, u64, u64)> {
        times.iter().map(|t| ("a/b", *t, 1, 0)).collect()
    }

    #[test]
    fn every_reward_has_one_goal() {
        assert_eq!(GOALS.len(), Reward::ALL.len());
        for reward in Reward::ALL {
            assert_eq!(GOALS.iter().filter(|g| g.1 == reward).count(), 1);
        }
        for kind in Kind::ALL {
            assert!(Reward::ALL.iter().any(|r| r.kind() == kind));
        }
    }

    #[test]
    fn nothing_is_reached_without_merges() {
        let goals = goals(&[], &TimeZone::UTC, Forge::GitHub);
        assert!(goals.iter().all(|g| g.value == 0 && !g.reached()));
        assert!(goals.iter().all(|g| !g.task.contains("MR")));
    }

    #[test]
    fn single_merges() {
        let merge = |added, deleted| [("a/b", "2026-12-22T10:00", added, deleted)];
        assert_eq!(best(Reward::GolfFlag, &merge(0, 1)), 1);
        assert_eq!(best(Reward::GolfFlag, &merge(1, 1)), 0);
        assert_eq!(best(Reward::GolfFlag, &merge(0, 0)), 0);
        assert_eq!(best(Reward::BowTie, &merge(50, 50)), 1);
        assert_eq!(best(Reward::BowTie, &merge(49, 49)), 0);
        assert_eq!(best(Reward::BowTie, &merge(100, 99)), 0);
        assert_eq!(best(Reward::Limousine, &merge(4_000, 1_000)), 5_000);
        assert_eq!(best(Reward::Dragon, &merge(4_000, 1_000)), 5_000);
    }

    #[test]
    fn repositories_in_a_day() {
        let merges = [
            ("a/b", "2026-12-21T09:00", 1, 0),
            ("a/b", "2026-12-21T23:59", 1, 0),
            ("a/b", "2026-12-22T00:00", 1, 0),
            ("a/c", "2026-12-22T09:00", 1, 0),
            ("a/d", "2026-12-22T10:00", 1, 0),
        ];
        assert_eq!(best(Reward::TopHat, &merges), 2);
        assert_eq!(best(Reward::Viking, &merges), 3);
        assert_eq!(best(Reward::Wizard, &merges), 3);
        assert_eq!(best(Reward::Flamingo, &merges), 3);
        assert_eq!(best(Reward::Medal, &merges), 2);
        assert_eq!(best(Reward::Saucer, &merges), 5);
    }

    #[test]
    fn local_hours() {
        // The first one is a Friday, the second and third are on Saturday.
        let times = [
            "2026-12-18T21:00",
            "2026-12-19T04:59",
            "2026-12-19T20:00",
            "2026-12-20T05:00",
        ];
        assert_eq!(best(Reward::Disco, &at(&times)), 1);
        assert_eq!(best(Reward::Disco, &at(&times[..2])), 0);
        assert_eq!(best(Reward::Nightcap, &at(&times)), 1);
    }

    #[test]
    fn many_merges_in_a_short_time() {
        let times = [
            "2026-12-22T10:00:00",
            "2026-12-22T10:04:00",
            "2026-12-22T10:05:01",
            "2026-12-22T10:09:00",
            "2026-12-22T11:04:30",
        ];
        assert_eq!(best(Reward::CandyCane, &at(&times)), 3);
        assert_eq!(best(Reward::CandyCane, &at(&times[..3])), 2);
        assert_eq!(best(Reward::Taxi, &at(&times)), 4);
    }

    #[test]
    fn days_and_weeks_in_a_row() {
        let days = [
            "2026-11-29T10:00",
            "2026-11-30T10:00",
            "2026-11-30T11:00",
            "2026-12-01T10:00",
            "2026-12-03T10:00",
            "2026-12-04T10:00",
        ];
        assert_eq!(best(Reward::Wool, &at(&days)), 3);
        // Weeks start on Sunday, and the clocks change in between.
        let weeks = [
            "2026-10-17T10:00",
            "2026-10-18T10:00",
            "2026-10-31T10:00",
            "2026-11-15T10:00",
        ];
        assert_eq!(best(Reward::Trees, &at(&weeks)), 3);
    }

    #[test]
    fn a_snowball_grows_every_day() {
        let days = |counts: &[usize]| {
            let merges = counts.iter().enumerate();
            let times: Vec<String> = merges
                .flat_map(|(day, n)| {
                    (0..*n).map(move |i| format!("2026-12-{:02}T10:{i:02}", day + 10))
                })
                .collect();
            let times: Vec<&str> = times.iter().map(String::as_str).collect();
            best(Reward::Snowball, &at(&times))
        };
        assert_eq!(days(&[1, 2, 3, 4]), 4);
        assert_eq!(days(&[1, 2, 2, 3]), 2);
        assert_eq!(days(&[1, 2, 0, 3]), 2);
        assert_eq!(days(&[3, 2, 1]), 1);
    }

    #[test]
    fn lines_by_week_and_month() {
        let merges = [
            ("a/b", "2026-11-30T10:00", 100, 900),
            ("a/b", "2026-12-01T10:00", 10, 400),
            ("a/c", "2026-12-02T10:00", 5, 0),
            ("a/b", "2026-12-06T10:00", 50, 0),
        ];
        // The first three are in the same week, the last three in the same month.
        assert_eq!(best(Reward::Giraffe, &merges), 1_410);
        assert_eq!(best(Reward::Flowers, &merges), 800);
        assert_eq!(best(Reward::Flowers, &merges[2..]), 0);
        assert_eq!(best(Reward::Crown, &merges), 1_000);
    }

    #[test]
    fn commits_only_count_for_lines_over_time() {
        let commit = |i: i64| Mr {
            repo_id: i.to_string(),
            merged_at: i,
            added: 6_000,
            commit: Some(i.to_string()),
            ..Default::default()
        };
        let goals = goals(&[commit(0), commit(1)], &TimeZone::UTC, Forge::GitHub);
        let counted: Vec<_> = goals
            .iter()
            .filter(|g| g.value > 0)
            .map(|g| (g.reward.unwrap(), g.value))
            .collect();
        let expected = [
            (Reward::Giraffe, 6_000),
            (Reward::Crown, 12_000),
            (Reward::Dragon, 12_000),
        ];
        assert_eq!(counted, expected);
    }
}
