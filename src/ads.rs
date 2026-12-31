//! What the plane over the city advertises.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::names::Names;
use crate::stats::Mr;

/// How many people may get a "MEGA SLOP" banner, and the lines that they need in `RECENT_SECS`.
const STARS: usize = 3;
const MEGA_LINES: u64 = 500;
const RECENT_SECS: i64 = 7 * 86_400;

const STOCK: [&str; 8] = [
    "Rent ad space here!",
    "Lost: one semicolon. Reward!",
    "We buy ugly code",
    "Slop: now with 20% more slop",
    "Tired of tests? Try hope!",
    "Works on my machine™ Insurance",
    "LGTM School of Code Review",
    "Free bugs with every feature",
];

/// The people to advertise, by full name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ads {
    candidates: Vec<String>,
    /// Those who merged the most lines lately.
    stars: Vec<String>,
}

impl Ads {
    pub fn new<'a>(mrs: impl IntoIterator<Item = &'a Mr>, names: &Names, now: i64) -> Self {
        let mut lines: BTreeMap<&str, u64> = BTreeMap::new();
        for mr in mrs {
            let author = mr.author.as_deref().and_then(|a| names.get(a)?.as_deref());
            if let Some(name) = author {
                let recent = now - mr.merged_at < RECENT_SECS;
                *lines.entry(name).or_default() += if recent { mr.lines() } else { 0 };
            }
        }
        let mut stars: Vec<_> = lines.iter().filter(|(_, n)| **n >= MEGA_LINES).collect();
        stars.sort_by_key(|(_, n)| Reverse(**n));
        Self {
            stars: stars
                .iter()
                .take(STARS)
                .map(|(name, _)| name.to_string())
                .collect(),
            candidates: lines.keys().map(|name| name.to_string()).collect(),
        }
    }

    /// An ad for a random number, other than the `last` one.
    pub fn pick(&self, random: u64, last: &str) -> String {
        let stock = STOCK.iter().map(|ad| ad.to_string()).collect();
        let vote = |name| format!("Vote {name} for president!");
        let mega = |name| format!("Check out {name}'s MEGA SLOP");
        let mut kinds: Vec<Vec<String>> = vec![
            stock,
            self.candidates.iter().map(vote).collect(),
            self.stars.iter().map(mega).collect(),
        ];
        for ads in &mut kinds {
            ads.retain(|ad| ad != last);
        }
        kinds.retain(|ads| !ads.is_empty());
        let count = kinds.len() as u64;
        let ads = &mut kinds[(random % count) as usize];
        ads.swap_remove((random / count % ads.len() as u64) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn mr(author: &str, days: i64, added: u64) -> Mr {
        Mr {
            author: Some(author.into()),
            merged_at: -days * 86_400,
            added,
            ..Default::default()
        }
    }

    #[test]
    fn ads_name_people_in_full_and_never_by_login() {
        let mrs = [
            mr("ada1", 1, 9_000),
            mr("grace2", 1, 20),
            mr("old3", 20, 9_000),
            mr("nameless4", 1, 9_000),
            mr("unknown5", 1, 9_000),
        ];
        let named = |login: &str, name: &str| (login.to_string(), Some(name.to_string()));
        let mut names = Names::from([
            named("ada1", "Ada Lovelace"),
            named("grace2", "Grace Hopper"),
            named("old3", "Old Timer"),
        ]);
        names.insert("nameless4".into(), None);
        let ads = Ads::new(&mrs, &names, 0);
        assert_eq!(ads.stars, ["Ada Lovelace"]);

        let all: BTreeSet<_> = (0..500).map(|random| ads.pick(random, "")).collect();
        let expected = [
            "Check out Ada Lovelace's MEGA SLOP",
            "Vote Ada Lovelace for president!",
            "Vote Grace Hopper for president!",
            "Vote Old Timer for president!",
        ];
        let expected = STOCK.into_iter().chain(expected).map(String::from);
        assert_eq!(all, expected.collect());
    }

    #[test]
    fn no_ad_flies_twice_in_a_row() {
        let ads = Ads::default();
        let mut last = String::new();
        for random in 0..100 {
            let next = ads.pick(random, &last);
            assert_ne!(next, last);
            last = next;
        }
    }
}
