//! The merged MR history, kept in one JSON file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::forge::Problem;
use crate::stats::Mr;

/// Version of the counting rules the stored line counts were made with.
const RULES: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    rules: u32,
    /// Sorted by merge time.
    pub mrs: Vec<Mr>,
    /// Every merge from `covered_from` up to `synced_to` is in `mrs` (Unix seconds).
    pub covered_from: Option<i64>,
    pub synced_to: Option<i64>,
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

    pub fn merge(&mut self, mrs: Vec<Mr>) {
        for mr in mrs {
            match self
                .mrs
                .iter_mut()
                .find(|m| m.iid == mr.iid && m.repo == mr.repo)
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
