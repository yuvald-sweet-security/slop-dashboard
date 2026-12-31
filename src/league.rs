//! Who merged what in a team or company.

use std::collections::{BTreeMap, BTreeSet};

use crate::stats::{Dashboard, Mr, Period};

/// An honorary title. Everyone who ties for one gets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Award {
    /// Most repositories.
    Tourist,
    /// Most districts.
    Diplomat,
    /// Most lines deleted on balance.
    Janitor,
    AntiSlopper,
}

impl Award {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tourist => "Tourist",
            Self::Diplomat => "Diplomat",
            Self::Janitor => "Janitor",
            Self::AntiSlopper => "Anti Slopper",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Self::Tourist => "Merged in the most repositories, at least two.",
            Self::Diplomat => {
                "Merged in the most districts, at least two. A district is a group of repositories."
            }
            Self::Janitor => "Deleted the most lines, after subtracting the added ones.",
            Self::AntiSlopper => "Changed the fewest lines, with at least one merge.",
        }
    }
}

#[derive(Debug)]
pub struct Player<'a> {
    pub name: &'a str,
    pub merges: usize,
    pub repos: usize,
    pub districts: usize,
    /// Lines deleted minus lines added.
    pub removed: i64,
    pub lines: u64,
    pub awards: Vec<Award>,
}

/// The groups that the city has colors for, or smaller ones that didn't get any.
#[derive(Debug)]
pub struct District<'a> {
    pub name: &'a str,
    pub authors: usize,
    /// Merges per author.
    pub score: f64,
}

#[derive(Debug)]
pub struct League<'a> {
    /// Best first.
    pub districts: Vec<District<'a>>,
    /// Most merges first.
    pub players: Vec<Player<'a>>,
}

#[derive(Default)]
struct Tally<'a> {
    merges: usize,
    repos: BTreeSet<&'a str>,
    districts: BTreeSet<&'a str>,
    removed: i64,
    lines: u64,
}

impl<'a> League<'a> {
    /// The league of the week. Merges without an author don't count.
    pub fn new(d: &'a Dashboard) -> Self {
        Self::rank(
            d.mrs(Period::Week),
            |repo| d.groups.part_of(repo),
            d.office.as_ref().map(|o| &o.roster),
        )
    }

    pub(crate) fn of(mrs: &'a [Mr], district: impl Fn(&'a str) -> &'a str) -> Self {
        Self::rank(mrs, district, None)
    }
    fn rank(
        mrs: &'a [Mr],
        district: impl Fn(&'a str) -> &'a str,
        roster: Option<&'a crate::teams::Roster>,
    ) -> Self {
        let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
        let mut districts: BTreeMap<&str, (usize, BTreeSet<&str>)> = BTreeMap::new();
        for mr in mrs {
            let Some(name) = mr.author.as_deref() else {
                continue;
            };
            let place = district(&mr.repo);
            let tally = tallies.entry(name).or_default();
            tally.merges += 1;
            tally.lines += mr.lines();
            tally.repos.insert(&mr.repo);
            tally.districts.insert(place);
            tally.removed += mr.deleted as i64 - mr.added as i64;
            let place = if let Some(r) = roster {
                let Some(team) = r
                    .members
                    .get(&name.to_lowercase())
                    .and_then(|id| r.names.get(id))
                else {
                    continue;
                };
                team.as_str()
            } else {
                place
            };
            let (merges, authors) = districts.entry(place).or_default();
            *merges += 1;
            authors.insert(name);
        }
        let mut players: Vec<Player> = tallies
            .into_iter()
            .map(|(name, t)| Player {
                name,
                merges: t.merges,
                repos: t.repos.len(),
                districts: t.districts.len(),
                removed: t.removed,
                lines: t.lines,
                awards: Vec::new(),
            })
            .collect();
        award(&mut players, Award::Tourist, 2, |p| p.repos as i64);
        award(&mut players, Award::Diplomat, 2, |p| p.districts as i64);
        award(&mut players, Award::Janitor, 1, |p| p.removed);
        if let Some(least) = players.iter().map(|p| p.lines).min() {
            for player in players.iter_mut().filter(|p| p.lines == least) {
                player.awards.push(Award::AntiSlopper);
            }
        }
        players.sort_by_key(|p| std::cmp::Reverse(p.merges));
        let mut districts: Vec<District> = districts
            .into_iter()
            .map(|(name, (merges, authors))| District {
                name,
                authors: authors.len(),
                score: merges as f64 / authors.len() as f64,
            })
            .collect();
        districts.sort_by(|a, b| b.score.total_cmp(&a.score));
        League { districts, players }
    }
}

/// Goes to those with the most, if that is at least `least`.
fn award(players: &mut [Player], award: Award, least: i64, value: impl Fn(&Player) -> i64) {
    let most = players.iter().map(&value).max().unwrap_or(0);
    if most >= least {
        for player in players.iter_mut().filter(|p| value(p) == most) {
            player.awards.push(award);
        }
    }
}

/// Who merged the most in each repository. Ties go to more lines, then to the latest merge.
/// `mrs` must be sorted by merge time.
pub fn top_authors(mrs: &[Mr]) -> BTreeMap<&str, &str> {
    // Merges, lines and the position of the last merge.
    let mut tallies: BTreeMap<(&str, &str), (usize, u64, usize)> = BTreeMap::new();
    for (i, mr) in mrs.iter().enumerate() {
        if let Some(name) = mr.author.as_deref() {
            let tally = tallies.entry((&mr.repo, name)).or_default();
            *tally = (tally.0 + 1, tally.1 + mr.lines(), i);
        }
    }
    let mut ranked: Vec<_> = tallies.into_iter().collect();
    ranked.sort_by_key(|t| t.1);
    ranked.into_iter().map(|(who, _)| who).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_confirmed_people_score_for_their_team_across_repos() {
        let mut roster = crate::teams::Roster::default();
        roster.names.insert("a".into(), "Platform".into());
        roster.members.insert("ada".into(), "a".into());
        roster
            .members
            .insert("bot".into(), crate::teams::EXCLUDED.into());
        let mrs =
            [("ada", "a"), ("ada", "b"), ("bot", "a"), ("other", "a")].map(|(name, repo)| Mr {
                author: Some(name.into()),
                repo: repo.into(),
                ..Default::default()
            });
        let l = League::rank(&mrs, |repo| repo, Some(&roster));
        assert_eq!(l.players.len(), 3);
        assert_eq!(l.districts.len(), 1);
        assert_eq!(l.districts[0].name, "Platform");
        assert_eq!(l.districts[0].score, 2.0);
    }
    #[test]
    fn anti_slopper_compares_total_lines_and_shares_ties() {
        let merge = |name: &str, added, deleted| Mr {
            author: Some(name.into()),
            added,
            deleted,
            ..Default::default()
        };
        let mrs = [
            merge("a", 1, 0),
            merge("a", 1, 3),
            merge("b", 0, 4),
            merge("c", 4, 0),
            Mr::default(),
        ];
        let league = League::of(&mrs, |_| "town");
        let winners: Vec<_> = league
            .players
            .iter()
            .filter(|p| p.awards.contains(&Award::AntiSlopper))
            .map(|p| (p.name, p.lines))
            .collect();
        assert_eq!(winners, [("b", 4), ("c", 4)]);
    }

    #[test]
    fn zero_counted_lines_still_require_a_credited_merge() {
        let mrs = [
            Mr::default(),
            Mr {
                author: Some("sam".into()),
                ..Default::default()
            },
        ];
        assert!(League::of(&mrs[..1], |_| "town").players.is_empty());
        let league = League::of(&mrs, |_| "town");
        assert_eq!(league.players[0].awards, [Award::AntiSlopper]);
    }

    #[test]
    fn ranks_people_and_districts() {
        let merge = |repo: &str, author: Option<&str>| Mr {
            repo_id: repo.into(),
            repo: repo.into(),
            added: 1,
            deleted: 4,
            author: author.map(String::from),
            ..Default::default()
        };
        let mrs = [
            merge("a/x", Some("sam")),
            merge("a/y", Some("sam")),
            merge("a/x", Some("lee")),
            merge("b/z", Some("lee")),
            merge("b/z", Some("lee")),
            merge("b/z", None),
        ];
        let league = League::of(&mrs, |repo| repo.split('/').next().unwrap());
        let [lee, sam] = &league.players[..] else {
            panic!("{league:?}")
        };
        assert_eq!((lee.name, lee.merges, lee.removed), ("lee", 3, 9));
        assert_eq!(
            lee.awards,
            [Award::Tourist, Award::Diplomat, Award::Janitor]
        );
        assert_eq!(sam.awards, [Award::Tourist, Award::AntiSlopper]);
        let districts: Vec<_> = league.districts.iter().map(|d| (d.name, d.score)).collect();
        assert_eq!(districts, [("b", 2.0), ("a", 1.5)]);
    }

    #[test]
    fn the_top_author_has_the_most_merges_then_lines_then_the_latest() {
        let top = |merges: &[(&str, u64)]| {
            let mrs: Vec<_> = merges
                .iter()
                .map(|(name, added)| Mr {
                    repo: "a/x".into(),
                    added: *added,
                    author: Some(name.to_string()),
                    ..Default::default()
                })
                .collect();
            top_authors(&mrs)["a/x"].to_string()
        };
        assert_eq!(top(&[("sam", 1), ("sam", 1), ("lee", 90)]), "sam");
        assert_eq!(top(&[("sam", 5), ("lee", 2)]), "sam");
        assert_eq!(top(&[("sam", 5), ("lee", 5)]), "lee");
        assert_eq!(top(&[("lee", 5), ("sam", 5)]), "sam");
        assert!(top_authors(&[Mr::default()]).is_empty());
    }
}
