use super::*;
use crate::ruins::Ruin;
use crate::stats::RepoStat;

/// Repositories without a merge in the period get a small building if they have open work, or a ruin if they are dormant.
pub(super) fn city(d: &Dashboard, p: Period, open: &[Site], look: Look) -> City {
    let mut view = d.summary(p).clone();
    let stat = |repo: &str, mrs| RepoStat {
        repo: repo.into(),
        color: d.groups.color(repo),
        mrs,
        lines: 0,
    };
    for site in open {
        if view.repo(&site.repo).is_none() {
            view.repos.push(stat(&site.repo, 0));
        }
    }
    let idle = d.dormant.iter().filter(|(r, ..)| view.repo(r).is_none());
    let idle: Vec<_> = idle
        .map(|(repo, merges, days)| (stat(repo, *merges), *days))
        .collect();
    City::with_ruins(&view, &idle, look)
}

pub(super) fn ruin(repo: &str, ruin: &Ruin) -> Element {
    rsx! {
        title { "{repo} · {ruin.days} days since the last change" }
        for (i , piece) in ruin.pieces.iter().enumerate() {
            path { key: "{i}", class: if piece.top { "roof" }, style: "--fill:{piece.fill}", d: "{piece.path}", fill: "{piece.fill}" }
        }
        path { class: "crack", d: "{ruin.cracks}", fill: "none", stroke: "#0b0f20", stroke_opacity: "0.75" }
    }
}

/// As if nobody else changed anything.
#[cfg(test)]
fn changed(history: &[Mr]) -> crate::activity::Activity {
    let known = crate::activity::popular(history);
    let last: HashMap<_, _> = known.iter().map(|k| (k.id.to_string(), k.last)).collect();
    let ids: Vec<_> = last.keys().cloned().collect();
    let mut activity = crate::activity::Activity::default();
    activity.learn(&ids, &last, 0);
    activity
}

#[test]
fn stale_lots_leave_totals_alone() {
    let now: jiff::Zoned = "2026-12-30T12:00[UTC]".parse().unwrap();
    let history = [Mr {
        repo_id: "a/b".into(),
        repo: "a/b".into(),
        merged_at: now.timestamp().as_second() - 864000,
        ..Default::default()
    }];
    let d =
        Dashboard::new(&history, None, &now, None).with_dormant(&history, None, &changed(&history));
    assert_eq!(d.dormant[0].2, 10);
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
            repo_id: repo.into(),
            repo: repo.into(),
            merged_at: now.timestamp().as_second() - (days + i) * 86_400,
            ..Default::default()
        }));
    }
    history.sort_by_key(|m| m.merged_at);
    let d =
        Dashboard::new(&history, None, &now, None).with_dormant(&history, None, &changed(&history));
    let expected = [
        ("a/much", 9, 60),
        ("a/more", 7, 8),
        ("a/some", 5, 45),
        ("a/few", 4, 70),
        ("a/two", 2, 50),
    ];
    assert_eq!(
        d.dormant,
        expected.map(|(r, merges, days)| (r.to_string(), merges, days))
    );
    let ruins = |p| {
        let city = city(&d, p, &[], Look::default());
        city.buildings.iter().filter(|b| b.ruin.is_some()).count()
    };
    // One of them has merges in the month.
    assert_eq!((ruins(Period::Day), ruins(Period::Month)), (5, 4));

    // Somebody else changed one of them today, and the forge doesn't say anything about another.
    let mut activity = changed(&history);
    let now_s = now.timestamp().as_second();
    let ids = ["a/much", "a/some"].map(String::from);
    activity.learn(&ids, &HashMap::from([("a/much".into(), now_s)]), 0);
    let dormant = |groups| {
        let d = Dashboard::new(&history, None, &now, None);
        let d = d.with_dormant(&history, groups, &activity);
        d.dormant.into_iter().map(|(r, ..)| r).collect::<Vec<_>>()
    };
    assert_eq!(dormant(None), ["a/more", "a/few", "a/two", "a/once"]);
    assert!(dormant(Some(&["b".to_string()])).is_empty());
}
