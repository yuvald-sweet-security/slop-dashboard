use super::*;
use crate::ruins::Ruin;
use crate::stats::RepoStat;

/// Repositories without a merge in the period get a small building if they have open work, or a ruin if they are dormant.
pub(super) fn city(d: &Dashboard, p: Period, open: &[Site], look: Look) -> City {
    let mut view = d.summary(p).clone();
    let stat = |repo: &str| RepoStat {
        repo: repo.into(),
        color: d.groups.color(repo),
        mrs: 0,
        lines: 0,
    };
    for site in open {
        if view.repo(&site.repo).is_none() {
            view.repos.push(stat(&site.repo));
        }
    }
    let idle = d.dormant.iter().filter(|(r, _)| view.repo(r).is_none());
    let idle: Vec<_> = idle.map(|(repo, days)| (stat(repo), *days)).collect();
    City::with_ruins(&view, &idle, look)
}

pub(super) fn ruin(repo: &str, ruin: &Ruin) -> Element {
    rsx! {
        title { "{repo} · {ruin.days} days since the last merge" }
        for (i , piece) in ruin.pieces.iter().enumerate() {
            path { key: "{i}", class: if piece.top { "roof" }, style: "--fill:{piece.fill}", d: "{piece.path}", fill: "{piece.fill}" }
        }
        path { class: "crack", d: "{ruin.cracks}", fill: "none", stroke: "#0b0f20", stroke_opacity: "0.75" }
    }
}

#[test]
fn stale_lots_leave_totals_alone() {
    let now: jiff::Zoned = "2026-12-30T12:00[UTC]".parse().unwrap();
    let history = [Mr {
        repo: "a/b".into(),
        merged_at: now.timestamp().as_second() - 864000,
        ..Default::default()
    }];
    let d = Dashboard::new(&history, None, &now, None).with_dormant(&history, true);
    assert_eq!(d.dormant[0].1, 10);
    let look = Look::default();
    assert_eq!(city(&d, Period::Day, &[], look).buildings.len(), 1);
    // Two open MRs in one repository, and one in the dormant one.
    let open = ["a/new", "a/new", "a/b"].map(|repo| Site {
        repo: repo.into(),
        id: 1,
        state: crate::sites::State::Open,
        net_deleted: 0,
    });
    let buildings = city(&d, Period::Day, &open, look).buildings;
    let mut repos: Vec<_> = buildings.iter().map(|b| b.stat.repo.as_str()).collect();
    repos.sort();
    assert_eq!(repos, ["a/b", "a/new"]);
    assert!(d.day.repos.is_empty());
}

#[test]
fn only_the_five_with_the_most_merges_crumble() {
    let now: jiff::Zoned = "2026-12-30T12:00[UTC]".parse().unwrap();
    let mut history = Vec::new();
    // Merges and days since the last one.
    for (repo, merges, days) in [
        ("a/busy", 50, 1),
        ("a/gone", 40, 120),
        ("a/much", 9, 60),
        ("a/more", 7, 8),
        ("a/some", 5, 45),
        ("a/few", 4, 70),
        ("a/two", 2, 50),
        ("a/once", 1, 10),
    ] {
        history.extend((0..merges).map(|i| Mr {
            repo: repo.into(),
            merged_at: now.timestamp().as_second() - (days + i) * 86_400,
            ..Default::default()
        }));
    }
    history.sort_by_key(|m| m.merged_at);
    let d = Dashboard::new(&history, None, &now, None).with_dormant(&history, true);
    let expected = [
        ("a/much", 60),
        ("a/more", 8),
        ("a/some", 45),
        ("a/few", 70),
        ("a/two", 50),
    ];
    assert_eq!(d.dormant, expected.map(|(r, days)| (r.to_string(), days)));
    let ruins = |p| {
        let city = city(&d, p, &[], Look::default());
        city.buildings.iter().filter(|b| b.ruin.is_some()).count()
    };
    // One of them has merges in the month.
    assert_eq!((ruins(Period::Day), ruins(Period::Month)), (5, 4));
}
