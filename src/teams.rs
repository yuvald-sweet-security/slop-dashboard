use crate::{config::within, stats::Mr};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::PathBuf,
};

pub const EXCLUDED: &str = ":excluded";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Roster {
    pub names: BTreeMap<String, String>,
    pub members: BTreeMap<String, String>,
    /// Groups that already became a team, so that a removed one doesn't come back.
    #[serde(default)]
    pub seen: BTreeSet<String>,
}

impl Roster {
    pub fn validate(&self) -> Result<(), String> {
        let mut used = BTreeSet::new();
        for name in self.names.values() {
            if name.trim().is_empty()
                || name.chars().count() > 32
                || !used.insert(name.trim().to_lowercase())
            {
                return Err("Use unique team names between 1 and 32 characters.".into());
            }
        }
        if self
            .members
            .values()
            .any(|id| id != EXCLUDED && !self.names.contains_key(id))
        {
            return Err("Unknown team in saved assignments.".into());
        }
        Ok(())
    }
    pub fn add(&mut self) {
        let mut n = 1;
        while self.names.contains_key(&format!(":{n}")) {
            n += 1
        }
        self.names.insert(format!(":{n}"), format!("Team {n}"));
    }
    pub fn confirm(&mut self, people: &[Person]) {
        for p in people {
            if let Some(id) = p.suggestion() {
                self.members
                    .entry(p.login.clone())
                    .or_insert_with(|| id.to_owned());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub login: String,
    pub counts: BTreeMap<String, usize>,
    suggestion: Option<String>,
}
impl Person {
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }
    pub fn suggestion(&self) -> Option<&str> {
        self.suggestion.as_deref()
    }
    fn new(login: String, counts: BTreeMap<String, usize>, roster: &Roster) -> Self {
        let total: usize = counts.values().sum();
        let suggestion = counts
            .iter()
            .find(|(id, n)| roster.names.contains_key(*id) && total >= 5 && **n * 5 >= total * 4)
            .map(|(id, _)| id.clone());
        Self {
            login,
            counts,
            suggestion,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Office {
    pub roster: Roster,
    pub people: Vec<Person>,
    pub error: Option<String>,
    path: PathBuf,
    original: Option<Vec<u8>>,
}
impl Office {
    pub fn load(dir: PathBuf, host: Option<&str>, groups: &[String], mrs: &[Mr]) -> Self {
        let key = host
            .map(|h| h.bytes().map(|b| format!("{b:02x}")).collect::<String>())
            .unwrap_or_else(|| "mock".into());
        let path = dir.join(format!("teams-{key}.json"));
        let mut original = None;
        let read = (|| -> io::Result<Roster> {
            match fs::read(&path) {
                Ok(bytes) => {
                    let r = serde_json::from_slice::<Roster>(&bytes)?;
                    r.validate().map_err(io::Error::other)?;
                    original = Some(bytes);
                    Ok(r)
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Roster::default()),
                Err(e) => Err(e),
            }
        })();
        let error = read
            .as_ref()
            .err()
            .map(|e| format!("Cannot read local teams: {e}"));
        let mut roster = read.unwrap_or_default();
        // Groups that are new since the last save get a team too.
        if error.is_none() {
            for group in groups {
                let id = group.to_lowercase();
                if !roster.seen.insert(id.clone()) || roster.names.contains_key(&id) {
                    continue;
                }
                let leaf = group.rsplit('/').next().unwrap_or(group);
                let mut chars = leaf.chars();
                let mut name = chars
                    .next()
                    .map(|c| c.to_uppercase().to_string() + chars.as_str())
                    .unwrap_or_default();
                while roster.names.values().any(|n| n.eq_ignore_ascii_case(&name)) {
                    name.push_str(" 2")
                }
                roster.names.insert(id, name);
            }
        }
        let mut counts: BTreeMap<String, BTreeMap<String, usize>> = roster
            .members
            .keys()
            .map(|login| (login.clone(), BTreeMap::new()))
            .collect();
        for mr in mrs {
            if let (Some(login), Some(g)) = (
                &mr.author,
                groups
                    .iter()
                    .filter(|g| within(&mr.repo, std::slice::from_ref(*g)))
                    .max_by_key(|g| g.len()),
            ) {
                *counts
                    .entry(login.to_lowercase())
                    .or_default()
                    .entry(g.to_lowercase())
                    .or_default() += 1;
            }
        }
        let mut people: Vec<_> = counts
            .into_iter()
            .map(|(login, counts)| Person::new(login, counts, &roster))
            .collect();
        people.sort_by_key(|p| {
            (
                roster.members.contains_key(&p.login),
                p.suggestion().is_some(),
                std::cmp::Reverse(p.total()),
            )
        });
        Self {
            roster,
            people,
            error,
            path,
            original,
        }
    }
    pub fn save(&self, mut roster: Roster) -> io::Result<()> {
        if let Some(e) = &self.error {
            return Err(io::Error::other(e.clone()));
        }
        for name in roster.names.values_mut() {
            *name = name.trim().to_owned()
        }
        roster.validate().map_err(io::Error::other)?;
        fs::create_dir_all(self.path.parent().unwrap())?;
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&tmp)?;
        let result = (|| {
            match fs::read(&self.path) {
                Ok(bytes) if Some(&bytes) == self.original.as_ref() => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound && self.original.is_none() => {}
                _ => {
                    return Err(io::Error::other(
                        "Teams changed on disk. Reopen the app before editing.",
                    ));
                }
            }
            file.write_all(&serde_json::to_vec_pretty(&roster)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_groups_join_saved_teams_and_removed_ones_stay_away() {
        let dir = std::env::temp_dir().join(format!("slop-new-groups-{}", std::process::id()));
        let load = |groups: &[&str]| {
            let groups: Vec<String> = groups.iter().map(|g| g.to_string()).collect();
            Office::load(dir.clone(), Some("one"), &groups, &[])
        };
        let office = load(&["Mill", "port"]);
        let mut roster = office.roster.clone();
        roster.names.remove("port");
        roster.names.insert("mill".into(), "Town".into());
        office.save(roster).unwrap();

        let names = load(&["Mill", "port", "town"]).roster.names;
        let expected = [("mill", "Town"), ("town", "Town 2")];
        assert_eq!(names, expected.map(|(a, b)| (a.into(), b.into())).into());

        // Files from before groups were remembered.
        let old = r#"{"names":{"mill":"Saw"},"members":{"ada":"mill"}}"#;
        fs::write(&office.path, old).unwrap();
        let roster = load(&["mill", "port"]).roster;
        assert_eq!(
            (&*roster.names["mill"], &*roster.names["port"]),
            ("Saw", "Port")
        );
        assert_eq!(roster.members["ada"], "mill");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn manual_assignments_survive_renaming_and_new_evidence() {
        let dir = std::env::temp_dir().join(format!(
            "slop-roster-{}-{}",
            std::process::id(),
            jiff::Timestamp::now().as_nanosecond()
        ));
        let groups = ["org".into(), "org/api".into()];
        let mr = |repo: &str| Mr {
            repo: repo.into(),
            author: Some("Ada".into()),
            ..Default::default()
        };
        let mut history = vec![mr("ORG/api/tool"); 4];
        let load = |mrs: &[Mr]| Office::load(dir.clone(), Some("one"), &groups, mrs);
        assert_eq!(load(&history).people[0].suggestion(), None);
        history.push(mr("org/tool"));
        let office = load(&history);
        assert_eq!(office.people[0].suggestion(), Some("org/api"));
        let mut r = office.roster.clone();
        r.members.insert("ada".into(), "org".into());
        r.names.insert("org".into(), "Platform".into());
        r.confirm(&office.people);
        office.save(r.clone()).unwrap();
        assert!(office.save(r.clone()).is_err());
        let reloaded = load(&[mr("org/api/other"); 1]);
        assert_eq!(reloaded.roster, r);
        assert_eq!(r.members["ada"], "org");
        assert!(
            Office::load(dir.clone(), Some("two"), &groups, &history)
                .roster
                .members
                .is_empty()
        );
        r.names.insert("org/api".into(), " platform ".into());
        assert!(reloaded.save(r).is_err());
        let mut custom = Roster {
            seen: reloaded.roster.seen.clone(),
            ..Default::default()
        };
        custom.add();
        reloaded.save(custom.clone()).unwrap();
        let loaded = load(&history);
        assert_eq!(loaded.roster, custom);
        assert_eq!(loaded.people[0].suggestion(), None);
        fs::write(&office.path, "{").unwrap();
        let broken = load(&history);
        assert!(broken.save(Roster::default()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
