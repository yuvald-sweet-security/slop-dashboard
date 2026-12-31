//! The merged MR history, kept in one JSON file.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::within;
use crate::forge::{Details, Problem};
use crate::stats::Mr;

/// Version of what is stored: the fields of `Mr` and the counting rules. Other versions are fetched again.
const RULES: u32 = 4;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    rules: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub honors: Vec<crate::honors::Month>,
    /// Sorted by merge time.
    pub mrs: Vec<Mr>,
    /// Every merge from `covered_from` up to `synced_to` is in `mrs` (Unix seconds).
    pub covered_from: Option<i64>,
    pub synced_to: Option<i64>,
    /// Every commit that went straight to a default branch up to here is in `mrs`, if the forge tells.
    #[serde(default)]
    pub commits_synced_to: Option<i64>,
    /// When the last month was last read again to find repositories that moved.
    #[serde(default)]
    pub moves_checked: Option<i64>,
    /// The server the history came from.
    #[serde(default)]
    pub host: Option<String>,
    /// The groups that the history is of. Empty for the user's own merges.
    #[serde(default)]
    pub groups: Vec<String>,
    /// What the merges have on top of the basics.
    #[serde(default)]
    pub details: Details,
    /// Why the last sync failed, if it did.
    pub problem: Option<Problem>,
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let stored = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Store>(&b).ok());
        stored.filter(|s| s.rules == RULES).unwrap_or(Store {
            rules: RULES,
            ..Default::default()
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, path)
    }

    /// Starts over if the history came from another server. With other groups, it keeps what they share.
    /// It has to be fetched again if a group is new, or if it lacks some of the `details`.
    /// Drops the details that aren't wanted anymore.
    pub fn set_source(&mut self, host: &str, groups: &[String], details: Details) {
        let elsewhere = self.host.as_deref().is_some_and(|h| h != host)
            || self.groups.is_empty() != groups.is_empty();
        let lacking = details.authors && !self.details.authors;
        if elsewhere {
            *self = Store {
                rules: RULES,
                ..Default::default()
            };
        }
        if !groups.is_empty() && self.groups != groups {
            self.mrs.retain(|m| within(&m.repo, groups));
        }
        if lacking || !groups.iter().all(|g| within(g, &self.groups)) {
            self.covered_from = None;
            self.synced_to = None;
        }
        self.host = Some(host.into());
        self.groups = groups.into();
        self.details = details;
        if !details.authors {
            self.mrs.iter_mut().for_each(|m| m.author = None);
        }
    }

    pub fn has_commit(&self, sha: &str) -> bool {
        self.mrs.iter().any(|m| m.commit.as_deref() == Some(sha))
    }

    /// Drops commits since `time` that aren't in `listed`, because a rebase replaced them or a PR has them now.
    pub fn keep_commits(&mut self, time: i64, listed: &HashSet<&str>) {
        self.mrs.retain(|m| {
            let commit = m.commit.as_deref();
            m.merged_at < time || commit.is_none_or(|sha| listed.contains(sha))
        });
    }

    /// Drops merges from before `time`.
    pub fn forget_before(&mut self, time: i64) {
        self.mrs.retain(|m| m.merged_at >= time);
        self.covered_from = self.covered_from.map(|c| c.max(time));
    }

    /// Adds merges. Older ones follow a repository that has a new path.
    pub fn merge(&mut self, mrs: Vec<Mr>) {
        for mr in mrs {
            for known in &mut self.mrs {
                if known.repo_id == mr.repo_id && known.repo != mr.repo {
                    known.repo.clone_from(&mr.repo);
                }
            }
            match self
                .mrs
                .iter_mut()
                .find(|m| m.iid == mr.iid && m.repo_id == mr.repo_id && m.commit == mr.commit)
            {
                Some(known) => *known = mr,
                None => self.mrs.push(mr),
            }
        }
        self.mrs.sort_by_key(|m| m.merged_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_groups_keep_what_they_share() {
        let groups = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let mr = |repo: &str| Mr {
            repo_id: repo.into(),
            repo: repo.into(),
            ..Default::default()
        };
        let mut store = Store::default();
        let source = |store: &mut Store, names: &[&str]| {
            store.set_source("a.example", &groups(names), Details::default());
            let repos: Vec<_> = store.mrs.iter().map(|m| m.repo.clone()).collect();
            (repos.join(" "), store.synced_to.is_some())
        };
        source(&mut store, &["mill", "port"]);
        store.merge(vec![mr("mill/saw"), mr("mill/axe"), mr("port/pier")]);
        store.covered_from = Some(1);
        store.synced_to = Some(2);
        let all = store
            .mrs
            .iter()
            .map(|m| m.repo.clone())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(source(&mut store, &["port", "mill"]), (all, true));
        assert_eq!(
            source(&mut store, &["mill/saw", "port"])
                .0
                .matches('/')
                .count(),
            2
        );
        assert!(store.synced_to.is_some());
        assert_eq!(
            source(&mut store, &["port", "town"]),
            ("port/pier".into(), false)
        );
        assert_eq!(store.covered_from, None);
    }

    fn mr(iid: u64, merged_at: i64, added: u64) -> Mr {
        Mr {
            repo_id: "1".into(),
            repo: "a/b".into(),
            iid,
            merged_at,
            added,
            ..Default::default()
        }
    }

    #[test]
    fn another_source_starts_a_new_history() {
        let mut store = Store::default();
        store.merge(vec![mr(1, 10, 1)]);
        store.set_source("a.example", &[], Details::default());
        assert_eq!(store.mrs.len(), 1);
        store.set_source("b.example", &[], Details::default());
        assert!(store.mrs.is_empty());
        store.merge(vec![mr(1, 10, 1)]);
        store.set_source("b.example", &["mill".into()], Details::default());
        assert!(store.mrs.is_empty());
    }

    #[test]
    fn old_history_drops_attribution_but_keeps_authors() {
        let mut value = serde_json::to_value(mr(1, 10, 1)).unwrap();
        value["tool"] = "Codex".into();
        value["author"] = "sam".into();
        let saved: Mr = serde_json::from_value(value).unwrap();
        assert_eq!(saved.author.as_deref(), Some("sam"));
        assert!(serde_json::to_value(saved).unwrap().get("tool").is_none());
    }

    #[test]
    fn details_are_fetched_when_wanted_and_dropped_when_not() {
        let mut store = Store::default();
        let with = Details { authors: true };
        store.set_source("a.example", &[], Details::default());
        store.merge(vec![mr(1, 10, 1)]);
        store.synced_to = Some(20);
        store.set_source("a.example", &[], with);
        assert_eq!((store.mrs.len(), store.synced_to), (1, None));
        let credited = Mr {
            author: Some("sam".into()),
            ..mr(1, 10, 1)
        };
        store.merge(vec![credited.clone()]);
        store.set_source("a.example", &[], with);
        assert_eq!(store.mrs, [credited]);
        store.set_source("a.example", &[], Details::default());
        assert_eq!(store.mrs, [mr(1, 10, 1)]);
    }

    #[test]
    fn a_moved_repository_takes_its_merges_along() {
        let mut store = Store::default();
        let other = Mr {
            repo_id: "2".into(),
            ..mr(1, 5, 1)
        };
        store.merge(vec![mr(1, 10, 1), mr(2, 20, 1), other]);
        let moved = Mr {
            repo: "c/b".into(),
            ..mr(2, 20, 1)
        };
        store.merge(vec![moved]);
        let repos: Vec<_> = store.mrs.iter().map(|m| (&*m.repo, m.iid)).collect();
        assert_eq!(repos, [("a/b", 1), ("c/b", 1), ("c/b", 2)]);
    }

    #[test]
    fn overlapping_syncs_do_not_duplicate() {
        let mut store = Store::default();
        store.merge(vec![mr(2, 20, 1), mr(1, 10, 1)]);
        store.merge(vec![mr(2, 20, 5), mr(3, 15, 1)]);
        assert_eq!(
            store.mrs.iter().map(|m| m.iid).collect::<Vec<_>>(),
            [1, 3, 2]
        );
        assert_eq!(store.mrs[2].added, 5);
    }
}
