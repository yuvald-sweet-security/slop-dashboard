//! The merged MR history, kept in one JSON file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::forge::Problem;
use crate::stats::Mr;

/// Version of what is stored: the fields of `Mr` and the counting rules. Other versions are fetched again.
const RULES: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    rules: u32,
    /// Sorted by merge time.
    pub mrs: Vec<Mr>,
    /// Every merge from `covered_from` up to `synced_to` is in `mrs` (Unix seconds).
    pub covered_from: Option<i64>,
    pub synced_to: Option<i64>,
    /// When the last month was last read again to find repositories that moved.
    #[serde(default)]
    pub moves_checked: Option<i64>,
    /// The server the history came from.
    #[serde(default)]
    pub host: Option<String>,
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

    /// Starts over if the history came from another server.
    pub fn set_host(&mut self, host: &str) {
        if self.host.as_deref().is_some_and(|h| h != host) {
            *self = Store {
                rules: RULES,
                ..Default::default()
            };
        }
        self.host = Some(host.into());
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
                .find(|m| m.iid == mr.iid && m.repo_id == mr.repo_id)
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

    fn mr(iid: u64, merged_at: i64, added: u64) -> Mr {
        Mr {
            repo_id: "1".into(),
            repo: "a/b".into(),
            iid,
            merged_at,
            added,
            deleted: 0,
        }
    }

    #[test]
    fn another_server_starts_a_new_history() {
        let mut store = Store::default();
        store.merge(vec![mr(1, 10, 1)]);
        store.set_host("a.example");
        assert_eq!(store.mrs.len(), 1);
        store.set_host("b.example");
        assert!(store.mrs.is_empty());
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
