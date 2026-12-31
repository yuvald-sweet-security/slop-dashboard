//! Turns the merge history into the numbers on screen.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use jiff::civil::Date;
use jiff::{ToSpan, Zoned, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::activity::{self, Activity};
use crate::city::COLORS;
use crate::config::within;
use crate::ruins;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mr {
    /// The forge's ID for the repository, which stays when it moves or is renamed.
    pub repo_id: String,
    /// Its current path.
    pub repo: String,
    pub iid: u64,
    pub merged_at: i64,
    /// Lines that count as slop; see `forge::count`.
    pub added: u64,
    pub deleted: u64,
    /// The login of who opened it, if `Details` asks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Set for a commit that went straight to the default branch. Its lines count, but it is no merge and has no `iid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

impl Mr {
    pub fn is_merge(&self) -> bool {
        self.commit.is_none()
    }
    pub fn lines(&self) -> u64 {
        self.added + self.deleted
    }
    /// Like `repo#123`.
    pub fn name(&self) -> String {
        format!("{}#{}", short(&self.repo), self.iid)
    }
}

fn short(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

/// The color of the groups that don't have their own.
pub const OTHER: usize = 3;

/// The groups with the most merges, and "other" if there are more. Colors are indices into `city::COLORS`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    names: Vec<String>,
    /// Whether some groups have no name here.
    more: bool,
    /// Which part of a repository's path names its group. 0 is the top-level group or owner.
    depth: usize,
    /// The color of every repository, when there are too many groups inside a shared one to name them.
    colors: Option<Arc<HashMap<String, usize>>>,
}

impl Groups {
    fn new(mrs: &[Mr], depth: usize, most: usize) -> Self {
        let ranked = by_merges(mrs, |repo| part(repo, depth));
        Groups {
            names: ranked.iter().take(most).map(|g| g.to_string()).collect(),
            more: ranked.len() > most,
            depth,
            colors: None,
        }
    }

    /// Goes as deep as it takes to tell the repositories apart.
    fn inside_shared(mrs: &[Mr]) -> Self {
        let splits = |depth: usize| {
            let first = mrs.first().map(|m| part(&m.repo, depth));
            mrs.iter().any(|m| {
                Some(part(&m.repo, depth)) != first || m.repo.split('/').nth(depth + 1).is_none()
            })
        };
        let depth = (0..).find(|d| mrs.is_empty() || splits(*d)).unwrap_or(0);
        let mut out = Groups::new(mrs, depth, 5);
        if depth > 0 && out.more {
            out.colors = Some(Arc::new(color_each(&by_merges(mrs, |repo| repo))));
        }
        out
    }

    /// The part of a repository's path that names its group.
    pub fn part_of<'a>(&self, repo: &'a str) -> &'a str {
        part(repo, self.depth)
    }

    /// Whether every repository has a color of its own, which some of them share.
    pub fn is_colorful(&self) -> bool {
        self.colors.is_some()
    }

    pub fn color(&self, repo: &str) -> usize {
        if let Some(colors) = &self.colors {
            return colors.get(repo).copied().unwrap_or(OTHER);
        }
        let group = part(repo, self.depth);
        let named = self.names.iter().position(|name| name == group);
        named.map_or(OTHER, color_of)
    }

    /// What `color` tells apart: the repository or its group.
    pub fn label<'a>(&'a self, repo: &'a str) -> &'a str {
        if self.is_colorful() {
            return short(repo);
        }
        let group = part(repo, self.depth);
        if self.names.iter().any(|name| name == group) {
            group
        } else {
            "other"
        }
    }

    /// The names of the colors, if each has one.
    pub fn legend(&self) -> Vec<(&str, usize)> {
        if self.is_colorful() {
            return Vec::new();
        }
        let named = self.names.iter().enumerate();
        named
            .map(|(i, name)| (name.as_str(), color_of(i)))
            .chain(self.more.then_some(("other", OTHER)))
            .collect()
    }
}

fn color_of(rank: usize) -> usize {
    if rank < OTHER { rank } else { rank + 1 }
}

/// The names that `name` gives to the repositories, by how often they were changed.
fn by_merges<'a>(mrs: &'a [Mr], name: impl Fn(&'a str) -> &'a str) -> Vec<&'a str> {
    let mut merges: HashMap<&str, usize> = HashMap::new();
    for mr in mrs {
        *merges.entry(name(&mr.repo)).or_default() += 1;
    }
    let mut merges: Vec<_> = merges.into_iter().collect();
    merges.sort_by(|a, b| (b.1, a.0).cmp(&(a.1, b.0)));
    merges.into_iter().map(|m| m.0).collect()
}

/// Uses every color once before any repeats. Colors come from the names where possible, so that a new rank rarely changes them.
fn color_each(ranked: &[&str]) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for round in ranked.chunks(COLORS.len()) {
        let mut free: Vec<usize> = (0..COLORS.len()).collect();
        for repo in round {
            let hash = repo
                .bytes()
                .fold(7_usize, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
            let wanted = hash % COLORS.len();
            let i = free.iter().position(|c| *c >= wanted).unwrap_or(0);
            out.insert(repo.to_string(), free.remove(i));
        }
    }
    out
}

fn part(repo: &str, depth: usize) -> &str {
    repo.split('/').nth(depth).unwrap_or(short(repo))
}

#[derive(Clone, Debug, PartialEq)]
pub struct RepoStat {
    pub repo: String,
    /// See `Groups::color`.
    pub color: usize,
    pub mrs: usize,
    pub lines: u64,
}

impl RepoStat {
    pub fn name(&self) -> &str {
        short(&self.repo)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub mrs: usize,
    pub added: u64,
    pub deleted: u64,
    /// Most lines first.
    pub repos: Vec<RepoStat>,
}

impl Summary {
    pub(crate) fn new(mrs: &[Mr], groups: &Groups) -> Self {
        let mut out = Summary::default();
        let mut repos: HashMap<&str, RepoStat> = HashMap::new();
        for mr in mrs {
            out.added += mr.added;
            out.deleted += mr.deleted;
            let repo = repos.entry(&mr.repo).or_insert_with(|| RepoStat {
                repo: mr.repo.clone(),
                color: groups.color(&mr.repo),
                mrs: 0,
                lines: 0,
            });
            let merges = usize::from(mr.is_merge());
            out.mrs += merges;
            repo.mrs += merges;
            repo.lines += mr.lines();
        }
        out.repos = repos.into_values().collect();
        out.repos
            .sort_by(|a, b| (b.lines, b.mrs, &a.repo).cmp(&(a.lines, a.mrs, &b.repo)));
        out
    }

    pub fn lines(&self) -> u64 {
        self.added + self.deleted
    }
    pub fn repo(&self, name: &str) -> Option<&RepoStat> {
        self.repos.iter().find(|r| r.repo == name)
    }

    /// Splits a number by what the colors stand for.
    pub fn slices(&self, groups: &Groups, value: impl Fn(&RepoStat) -> u64) -> Vec<Slice> {
        if !groups.is_colorful() {
            let slice = |(label, color): (&str, usize)| Slice {
                label: label.into(),
                color: Some(color),
                value: self
                    .repos
                    .iter()
                    .filter(|r| r.color == color)
                    .map(&value)
                    .sum(),
            };
            let all = groups.legend().into_iter().map(slice);
            return all.filter(|s| s.value > 0).collect();
        }
        let mut all: Vec<Slice> = self
            .repos
            .iter()
            .map(|r| Slice {
                label: r.name().into(),
                color: Some(r.color),
                value: value(r),
            })
            .filter(|s| s.value > 0)
            .collect();
        all.sort_by_key(|s| Reverse(s.value));
        let total: u64 = all.iter().map(|s| s.value).sum();
        let wide = all.partition_point(|s| s.value * 100 >= total);
        let rest = all.split_off(wide);
        for i in 1..all.len() {
            let differs = |j: &usize| all[*j].color != all[i - 1].color;
            if let Some(j) = (i..all.len()).find(differs) {
                all[i..=j].rotate_right(1);
            }
        }
        if !rest.is_empty() {
            all.push(Slice {
                label: format!("{} more", rest.len()),
                color: None,
                value: rest.iter().map(|s| s.value).sum(),
            });
        }
        all
    }
}

/// A part of a bar. Without a color, it stands for everything below one percent.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub label: String,
    pub color: Option<usize>,
    pub value: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub summary: Summary,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Period {
    #[default]
    Day,
    Week,
    Month,
}

impl Period {
    pub const ALL: [Period; 3] = [Period::Day, Period::Week, Period::Month];

    pub fn name(self) -> &'static str {
        match self {
            Period::Day => "Day",
            Period::Week => "Week",
            Period::Month => "Month",
        }
    }
}

/// What the periods are called.
#[derive(Clone, Debug, PartialEq)]
pub struct Names {
    /// The day, as it follows "MRs merged".
    pub when: String,
    pub day: String,
    pub week: String,
    pub month: String,
}

impl Names {
    fn new(date: Date, today: Date) -> Self {
        let (when, day) = if date == today {
            ("today".into(), "Today".into())
        } else {
            let name = date.strftime("%a %-d %b").to_string();
            (format!("on {name}"), name)
        };
        let week = if week_start(date) == week_start(today) {
            "This week"
        } else {
            "Week to date"
        };
        let month = if date.first_of_month() == today.first_of_month() {
            "This month"
        } else {
            "Month to date"
        };
        Names {
            when,
            day,
            week: week.into(),
            month: month.into(),
        }
    }
}

impl Names {
    /// Follows "MRs merged".
    pub fn when(&self, period: Period) -> String {
        match period {
            Period::Day => self.when.clone(),
            Period::Week => self.week.to_lowercase(),
            Period::Month => self.month.to_lowercase(),
        }
    }
}

pub fn week_start(date: Date) -> Date {
    date.saturating_sub(i64::from(date.weekday().to_sunday_zero_offset()).days())
}

/// One day and the periods around it, as they stood at the end of that day.
#[derive(Clone, Debug, PartialEq)]
pub struct Dashboard {
    pub office: Option<crate::teams::Office>,
    /// Repositories that crumble, how often the user merged there, and the days since anyone changed them.
    pub dormant: Vec<(String, usize, u64)>,
    pub names: Names,
    pub groups: Groups,
    /// Every merge of the week and the month.
    mrs: Arc<[Mr]>,
    /// The same with the commits in between.
    changes: Arc<[Mr]>,
    /// When the day, week and month start.
    starts: [i64; 3],
    pub day: Summary,
    pub week: Summary,
    pub month: Summary,
    pub days: Vec<Row>,
    pub weeks: Vec<Row>,
    pub months: Vec<Row>,
}

impl Dashboard {
    /// `mrs` must be sorted by merge time and complete from `covered_from` on.
    /// Without a `date`, it shows today.
    pub fn new(mrs: &[Mr], covered_from: Option<i64>, now: &Zoned, date: Option<Date>) -> Self {
        Self::build(mrs, Groups::new(mrs, 0, 3), covered_from, now, date)
    }

    /// Like `new`, for merges that may all be inside one group. Its repositories or subgroups get the colors then.
    pub fn of_team(mrs: &[Mr], covered_from: Option<i64>, now: &Zoned, date: Option<Date>) -> Self {
        Self::build(mrs, Groups::inside_shared(mrs), covered_from, now, date)
    }

    /// Finds the repositories where the user merged the most, among those that nobody changed lately.
    /// `groups` limits them to some groups.
    pub fn with_dormant(
        mut self,
        mine: &[Mr],
        groups: Option<&[String]>,
        activity: &Activity,
    ) -> Self {
        const MOST: usize = 5;
        let zone = TimeZone::system();
        let as_date = |seconds| {
            let time = jiff::Timestamp::from_second(seconds).ok()?;
            Some(time.to_zoned(zone.clone()).date())
        };
        let Some(day) = as_date(self.starts[0]) else {
            return self;
        };
        let known = activity::popular(mine).into_iter();
        let idle = known
            .filter(|k| groups.is_none_or(|groups| within(k.repo, groups)))
            .filter_map(|k| {
                let last = activity.last(k.id)?.max(k.last);
                let days = day.since(as_date(last)?).ok()?.get_days().try_into().ok()?;
                ruins::AGES
                    .contains(&days)
                    .then(|| (k.repo.to_string(), k.merges, days))
            });
        self.dormant = idle.take(MOST).collect();
        self
    }

    /// Whether the groups are parts of one group.
    pub fn is_one_group(&self) -> bool {
        self.groups.depth > 0
    }

    pub fn summary(&self, period: Period) -> &Summary {
        match period {
            Period::Day => &self.day,
            Period::Week => &self.week,
            Period::Month => &self.month,
        }
    }

    pub fn mrs(&self, period: Period) -> &[Mr] {
        self.since(period, &self.mrs)
    }

    /// The merges, and the commits that went straight to a default branch.
    pub fn changes(&self, period: Period) -> &[Mr] {
        self.since(period, &self.changes)
    }

    fn since<'a>(&self, period: Period, mrs: &'a [Mr]) -> &'a [Mr] {
        let start = self.starts[period as usize];
        &mrs[mrs.partition_point(|m| m.merged_at < start)..]
    }

    fn build(
        mrs: &[Mr],
        groups: Groups,
        covered_from: Option<i64>,
        now: &Zoned,
        date: Option<Date>,
    ) -> Self {
        let tz = now.time_zone().clone();
        let start = |date: Date| start_of(date, &tz);
        let date = date.unwrap_or(now.date());
        let names = Names::new(date, now.date());
        let end = start(date.saturating_add(1.day()));
        let mrs = &mrs[..mrs.partition_point(|m| m.merged_at < end)];
        let slice = |from: Date, to: Date| {
            let (from, to) = (start(from), start(to));
            &mrs[mrs.partition_point(|m| m.merged_at < from)
                ..mrs.partition_point(|m| m.merged_at < to)]
        };
        let sum = |from: Date, to: Date| Summary::new(slice(from, to), &groups);
        let covered = |from: Date| covered_from.is_some_and(|c| start(from) >= c);

        let day = |back: i64| date.saturating_sub(back.days());
        let week = |back: i64| week_start(date).saturating_sub(back.weeks());
        let month = |back: i64| date.first_of_month().saturating_sub(back.months());

        let rows = |count: i64,
                    begin: &dyn Fn(i64) -> Date,
                    label: &dyn Fn(i64, Date) -> String|
         -> Vec<Row> {
            (0..count)
                .take_while(|i| *i == 0 || covered(begin(*i)))
                .map(|i| Row {
                    label: label(i, begin(i)),
                    summary: sum(begin(i), begin(i - 1)),
                })
                .collect()
        };

        let changes = slice(week(0).min(month(0)), day(-1));
        Dashboard {
            dormant: Vec::new(),
            office: None,
            mrs: changes.iter().filter(|m| m.is_merge()).cloned().collect(),
            changes: changes.into(),
            starts: [day(0), week(0), month(0)].map(start),
            day: sum(day(0), day(-1)),
            week: sum(week(0), week(-1)),
            month: sum(month(0), month(-1)),
            days: rows(14, &day, &|i, d| match i {
                0 => names.day.clone(),
                _ => d.strftime("%a %-d %b").to_string(),
            }),
            weeks: rows(12, &week, &|i, d| match i {
                0 => names.week.clone(),
                1 if week_start(date) == week_start(now.date()) => "Last week".into(),
                _ => format!(
                    "{} – {}",
                    d.strftime("%-d %b"),
                    d.saturating_add(6.days()).strftime("%-d %b")
                ),
            }),
            months: rows(12, &month, &|i, d| {
                if i == 0 {
                    names.month.clone()
                } else {
                    d.strftime("%B %Y").to_string()
                }
            }),
            names,
            groups,
        }
    }
}

pub fn start_of(date: Date, tz: &TimeZone) -> i64 {
    date.to_zoned(tz.clone())
        .map_or(i64::MAX, |z| z.timestamp().as_second())
}

/// 1,234 below ten thousand, then 12.3K and 1.2M.
pub fn compact(n: u64) -> String {
    match n {
        0..10_000 => full(n),
        10_000..1_000_000 => format!("{:.1}K", n as f64 / 1e3).replace(".0K", "K"),
        _ => format!("{:.1}M", n as f64 / 1e6).replace(".0M", "M"),
    }
}

pub fn full(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn at(s: &str) -> Zoned {
        format!("{s}[Asia/Jerusalem]").parse().unwrap()
    }
    fn mr(repo: &str, when: &str, lines: u64) -> Mr {
        Mr {
            repo_id: repo.into(),
            repo: repo.into(),
            iid: 1,
            merged_at: at(when).timestamp().as_second(),
            added: lines,
            ..Default::default()
        }
    }
    fn build(mrs: &[Mr], from: &str) -> Dashboard {
        Dashboard::new(
            mrs,
            Some(at(from).timestamp().as_second()),
            &at("2026-12-22T10:44"),
            None,
        )
    }

    #[test]
    fn periods_split_at_local_midnight_and_sunday() {
        let mrs = [
            mr("mill/a", "2026-11-30T23:59", 1),
            mr("mill/a", "2026-12-01T00:00", 10),
            mr("mill/a", "2026-12-19T23:59", 100),
            mr("port/b", "2026-12-20T00:00", 1_000),
            mr("port/b", "2026-12-21T23:59", 10_000),
            mr("park/c", "2026-12-22T00:00", 100_000),
        ];
        let d = build(&mrs, "2026-10-01T00:00");
        assert_eq!(d.day.lines(), 100_000);
        assert_eq!(d.week.lines(), 111_000);
        assert_eq!(d.month.lines(), 111_110);
        let week: Vec<_> = d
            .week
            .slices(&d.groups, |r| r.mrs as u64)
            .into_iter()
            .map(|s| (s.label, s.value))
            .collect();
        assert_eq!(week, [("port".into(), 2), ("park".into(), 1)]);
        assert_eq!(d.months[1].summary.lines(), 1);
    }

    #[test]
    fn another_date_looks_like_the_end_of_that_day() {
        let mrs = [
            mr("a/a", "2026-12-13T12:00", 1),
            mr("a/a", "2026-12-16T12:00", 10),
            mr("a/a", "2026-12-17T12:00", 100),
            mr("a/a", "2026-12-18T12:00", 1_000),
            mr("a/a", "2026-12-22T09:00", 10_000),
        ];
        let from = at("2026-10-01T00:00").timestamp().as_second();
        let date = Some("2026-12-17".parse().unwrap());
        let d = Dashboard::new(&mrs, Some(from), &at("2026-12-22T10:44"), date);
        assert_eq!(d.day.lines(), 100);
        assert_eq!(d.week.lines(), 111);
        assert_eq!(d.month.lines(), 111);
        assert_eq!(d.names.when, "on Thu 17 Dec");
        assert_eq!(d.days[0].label, "Thu 17 Dec");
    }

    #[test]
    fn weeks_and_months_are_named_after_today() {
        let names = |date: &str| {
            let names = Names::new(date.parse().unwrap(), "2026-12-22".parse().unwrap());
            [names.when, names.week, names.month]
        };
        assert_eq!(names("2026-12-22"), ["today", "This week", "This month"]);
        assert_eq!(
            names("2026-12-20"),
            ["on Sun 20 Dec", "This week", "This month"]
        );
        assert_eq!(
            names("2026-12-19"),
            ["on Sat 19 Dec", "Week to date", "This month"]
        );
        assert_eq!(
            names("2025-12-22"),
            ["on Mon 22 Dec", "Week to date", "Month to date"]
        );
    }

    #[test]
    fn table_only_lists_periods_with_complete_history() {
        let d = build(&[], "2026-12-06T00:00");
        assert_eq!((d.days.len(), d.weeks.len(), d.months.len()), (14, 3, 1));
        let d = build(&[], "2026-12-06T00:01");
        assert_eq!(d.weeks.len(), 2);
    }

    #[test]
    fn the_busiest_groups_get_their_own_colors() {
        let day = "2026-12-22T01:00";
        let mrs = ["a/x", "b/x", "b/y", "c/x", "c/x/y", "d/x"].map(|repo| mr(repo, day, 1));
        let groups = Groups::new(&mrs, 0, 3);
        assert_eq!(
            groups.legend(),
            [("b", 0), ("c", 1), ("a", 2), ("other", OTHER)]
        );
        assert_eq!([groups.color("c/z"), groups.color("d/x")], [1, OTHER]);
        assert_eq!(groups.label("d/x"), "other");
        let more = Groups::new(&mrs, 0, 5);
        assert_eq!(more.legend(), [("b", 0), ("c", 1), ("a", 2), ("d", 4)]);
        assert_eq!(more.color("d/x"), 4);
        assert_eq!(Groups::new(&mrs[..3], 0, 3).names, ["b", "a"]);
    }

    #[test]
    fn one_shared_group_is_split_by_what_is_in_it() {
        let groups = |repos: &[&str]| {
            let mrs: Vec<_> = repos.iter().map(|r| mr(r, "2026-12-22T01:00", 1)).collect();
            Groups::inside_shared(&mrs)
        };
        let inside = groups(&["a/x", "a/x", "a/y"]);
        assert_eq!(inside.names, ["x", "y"]);
        assert_eq!([inside.color("a/y"), inside.color("a/z")], [1, OTHER]);
        assert_eq!(groups(&["a/x", "b/x"]).names, ["a", "b"]);
        assert_eq!(groups(&["a/s/x", "a/s/y"]).names, ["x", "y"]);
        assert_eq!(groups(&["a/x"]).names, ["x"]);
        assert!(groups(&[]).names.is_empty());
        let few = ["a/1", "a/2", "a/3", "a/4", "a/5"];
        assert!(!groups(&few).is_colorful());
        assert!(!groups(&["a/x", "b/x", "c/x", "d/x", "e/x", "f/x"]).is_colorful());
    }

    #[test]
    fn many_repositories_in_one_group_all_get_a_color() {
        // The first repositories have the most merges.
        let mrs: Vec<Mr> = (0..24)
            .flat_map(|i| (i..24).map(move |_| format!("mill/r{i}")))
            .map(|repo| mr(&repo, "2026-12-22T01:00", 1))
            .collect();
        let d = Dashboard::of_team(&mrs, None, &at("2026-12-22T10:44"), None);
        assert!(d.groups.is_colorful() && d.groups.legend().is_empty());
        for round in [0..10, 10..20] {
            let colors: HashSet<_> = round
                .map(|i| d.groups.color(&format!("mill/r{i}")))
                .collect();
            assert_eq!(colors.len(), COLORS.len());
        }
        // The last two have 2 and 1 of the 300 merges.
        let slices = d.day.slices(&d.groups, |r| r.mrs as u64);
        assert_eq!((slices.len(), slices[0].label.as_str()), (23, "r0"));
        assert_eq!(
            (slices[22].label.as_str(), slices[22].color),
            ("2 more", None)
        );
        assert!(slices.windows(2).all(|s| s[0].color != s[1].color));
        assert_eq!(slices.iter().map(|s| s.value).sum::<u64>(), 300);
    }

    #[test]
    fn a_period_has_its_own_merges_even_across_months() {
        let mrs = [
            mr("a/a", "2026-11-29T12:00", 1),
            mr("a/b", "2026-12-01T12:00", 1),
            mr("a/c", "2026-12-02T12:00", 1),
        ];
        let now = at("2026-12-02T13:00");
        let d = Dashboard::new(&mrs, Some(0), &now, None);
        let counts =
            [Period::Day, Period::Week, Period::Month].map(|p| (d.mrs(p).len(), d.summary(p).mrs));
        assert_eq!(counts, [(1, 1), (3, 3), (2, 2)]);
        assert_eq!(d.names.when(Period::Week), "this week");
    }

    #[test]
    fn repos_rank_by_lines() {
        let mrs = [
            mr("a/x", "2026-12-22T01:00", 5),
            mr("a/y", "2026-12-22T02:00", 9),
            mr("a/x", "2026-12-22T03:00", 1),
        ];
        let d = build(&mrs, "2026-12-01T00:00");
        assert_eq!(
            d.day
                .repos
                .iter()
                .map(|r| (r.name(), r.mrs, r.lines))
                .collect::<Vec<_>>(),
            [("y", 1, 9), ("x", 2, 6)]
        );
    }

    #[test]
    fn number_formats() {
        assert_eq!(
            [full(0), full(1_789), full(237_916)],
            ["0", "1,789", "237,916"]
        );
        assert_eq!(
            [compact(9_999), compact(33_851), compact(20_000)],
            ["9,999", "33.9K", "20K"]
        );
    }

    #[test]
    fn commits_add_lines_but_no_merges() {
        let merge = mr("town/hall", "2026-12-22T09:00", 10);
        let commit = Mr {
            commit: Some("abc".into()),
            ..mr("town/shed", "2026-12-22T10:00", 700)
        };
        let now = "2026-12-22T12:00[UTC]".parse().unwrap();
        let d = Dashboard::new(&[merge.clone(), commit.clone()], None, &now, None);
        assert_eq!((d.day.mrs, d.day.lines()), (1, 710));
        let shed = d.day.repo("town/shed").unwrap();
        assert_eq!((shed.mrs, shed.lines), (0, 700));
        assert_eq!(d.mrs(Period::Day), std::slice::from_ref(&merge));
        assert_eq!(d.changes(Period::Month), [merge, commit]);
    }
}
