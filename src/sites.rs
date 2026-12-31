//! The user's open MRs or PRs and how their checks are doing.

use serde_json::Value;

use crate::forge::{Forge, Problem, count, parse, run};
use crate::github::with_unlisted;

const GITLAB: &str = "query { currentUser { authoredMergeRequests(state: opened, first: 30, sort: UPDATED_DESC) { \
    nodes { iid draft sourceBranch project { fullPath repository { rootRef } } diffStats { path additions deletions } headPipeline { status } } } } }";
const GITHUB: &str = "query { viewer { pullRequests(states: OPEN, first: 30, orderBy: { field: UPDATED_AT, direction: DESC }) { \
    nodes { number isDraft headRefName additions deletions repository { nameWithOwner defaultBranchRef { name } } \
    files(first: 100) { nodes { path additions deletions } } commits(last: 1) { nodes { commit { statusCheckRollup { state } } } } } } } }";

/// One open MR or PR.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub repo: String,
    pub id: u64,
    pub state: State,
    /// Deleted minus added lines, of those that count as slop.
    pub net_deleted: u64,
}

/// The most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Failed,
    /// Running again after a failure.
    Retrying,
    Running,
    /// Passed after a failure.
    Fixed,
    Draft,
    Open,
}

impl State {
    /// Whether it is under construction, with nothing wrong.
    pub fn has_crane(self) -> bool {
        matches!(self, State::Open | State::Running | State::Retrying)
    }

    pub fn label(self) -> &'static str {
        match self {
            State::Failed => "Checks failed",
            State::Retrying | State::Running => "Checks running",
            State::Fixed => "Checks recovered",
            State::Draft => "Draft",
            State::Open => "Open",
        }
    }
}

impl Site {
    /// Like `repo#123`.
    pub fn name(&self) -> String {
        let repo = self.repo.rsplit('/').next().unwrap_or(&self.repo);
        format!("{repo}#{}", self.id)
    }

    pub fn path(&self, forge: Forge) -> String {
        forge.mr_path(&self.repo, self.id)
    }
}

/// The most recently updated ones. `previous` tells which had failed.
pub fn fetch(forge: Forge, host: &str, previous: &[Site]) -> Result<Vec<Site>, Problem> {
    let query = match forge {
        Forge::GitLab => GITLAB,
        Forge::GitHub => GITHUB,
    };
    let query = format!("query={query}");
    let args = ["api", "graphql", "--hostname", host, "-f", &query];
    decode(&run(forge.cli(), &args)?, forge, previous)
}

fn decode(body: &[u8], forge: Forge, previous: &[Site]) -> Result<Vec<Site>, Problem> {
    let data = parse::<Value>(body)?.unwrap_or_default();
    let list = match forge {
        Forge::GitLab => "/currentUser/authoredMergeRequests/nodes",
        Forge::GitHub => "/viewer/pullRequests/nodes",
    };
    let nodes = data.pointer(list).and_then(Value::as_array);
    let nodes = nodes.ok_or(Problem::LoggedOut)?;
    let mut sites: Vec<Site> = nodes
        .iter()
        .filter_map(|node| site(node, forge, previous))
        .collect();
    sites.sort_by_key(|s| s.state);
    Ok(sites)
}

fn site(node: &Value, forge: Forge, previous: &[Site]) -> Option<Site> {
    let (repo, id, draft, status) = match forge {
        Forge::GitLab => (
            node["project"]["fullPath"].as_str()?,
            node["iid"].as_str()?.parse().ok()?,
            node["draft"].as_bool()?,
            &node["headPipeline"]["status"],
        ),
        Forge::GitHub => (
            node["repository"]["nameWithOwner"].as_str()?,
            node["number"].as_u64()?,
            node["isDraft"].as_bool()?,
            &node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"],
        ),
    };
    let had_failed = previous.iter().any(|s| {
        s.repo == repo && s.id == id && matches!(s.state, State::Failed | State::Retrying)
    });
    let state = match status.as_str() {
        Some("FAILED" | "FAILURE" | "ERROR") => State::Failed,
        Some(
            "RUNNING" | "PENDING" | "CREATED" | "EXPECTED" | "PREPARING" | "WAITING_FOR_RESOURCE",
        ) => {
            if had_failed {
                State::Retrying
            } else {
                State::Running
            }
        }
        Some("SUCCESS") if had_failed => State::Fixed,
        _ if draft => State::Draft,
        _ => State::Open,
    };
    Some(Site {
        repo: repo.into(),
        id,
        state,
        net_deleted: net_deleted(node, forge),
    })
}

fn net_deleted(node: &Value, forge: Forge) -> u64 {
    let files = |list: &Value| serde_json::from_value(list.clone()).unwrap_or_default();
    let (source, default_branch, files) = match forge {
        Forge::GitLab => (
            &node["sourceBranch"],
            &node["project"]["repository"]["rootRef"],
            files(&node["diffStats"]),
        ),
        Forge::GitHub => {
            let total = |key: &str| node[key].as_u64().unwrap_or_default();
            let listed = files(&node["files"]["nodes"]);
            (
                &node["headRefName"],
                &node["repository"]["defaultBranchRef"]["name"],
                with_unlisted(listed, total("additions"), total("deletions")),
            )
        }
    };
    let name = |branch: &Value| branch.as_str().unwrap_or_default().to_string();
    let (added, deleted) = count(&name(source), &name(default_branch), false, &files);
    deleted.saturating_sub(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_come_first_and_recoveries_show_once() {
        let body = r#"{"data":{"currentUser":{"authoredMergeRequests":{"nodes":[{"iid":"1","draft":true,"project":{"fullPath":"a/b"}},{"iid":"2","draft":false,"project":{"fullPath":"a/b"},"headPipeline":{"status":"FAILED"}}]}}}}"#;
        let read = |status: &str, previous: &[Site]| {
            let body = body.replace("FAILED", status);
            decode(body.as_bytes(), Forge::GitLab, previous).unwrap()
        };
        let failed = read("FAILED", &[]);
        assert_eq!(failed[0].state, State::Failed);
        assert_eq!(failed[1].state, State::Draft);
        let running = read("RUNNING", &failed);
        assert_eq!(running[0].state, State::Retrying);
        let fixed = read("SUCCESS", &running);
        assert_eq!(fixed[0].state, State::Fixed);
        assert_eq!(read("SUCCESS", &fixed)[1].state, State::Open);
    }

    #[test]
    fn reads_the_checks_of_github() {
        let body = br#"{"data":{"viewer":{"pullRequests":{"nodes":[{"number":3,"isDraft":false,"repository":{"nameWithOwner":"org/repo"},"commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"PENDING"}}}]}}]}}}}"#;
        let sites = decode(body, Forge::GitHub, &[]).unwrap();
        assert_eq!(sites[0].state, State::Running);
        assert_eq!(sites[0].name(), "repo#3");
        assert_eq!(sites[0].path(Forge::GitHub), "org/repo/pull/3");
    }

    #[test]
    fn net_deletions_leave_out_lockfiles() {
        let body = br#"{"data":{"currentUser":{"authoredMergeRequests":{"nodes":[{"iid":"1","draft":false,"project":{"fullPath":"a/b"},"diffStats":[{"path":"a.rs","additions":10,"deletions":300},{"path":"Cargo.lock","additions":0,"deletions":900}]}]}}}}"#;
        assert_eq!(
            decode(body, Forge::GitLab, &[]).unwrap()[0].net_deleted,
            290
        );
        let body = br#"{"data":{"viewer":{"pullRequests":{"nodes":[{"number":3,"isDraft":false,"additions":15,"deletions":1200,"repository":{"nameWithOwner":"org/repo"},"files":{"nodes":[{"path":"a.rs","additions":10,"deletions":290},{"path":"Cargo.lock","additions":0,"deletions":900}]}}]}}}}"#;
        assert_eq!(
            decode(body, Forge::GitHub, &[]).unwrap()[0].net_deleted,
            285
        );
    }

    #[test]
    fn no_user_means_logged_out() {
        let body = br#"{"data":{"currentUser":null}}"#;
        assert_eq!(decode(body, Forge::GitLab, &[]), Err(Problem::LoggedOut));
    }
}
