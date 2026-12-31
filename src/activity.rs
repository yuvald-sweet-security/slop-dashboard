//! When anyone last changed the repositories that the user worked on, so that only abandoned ones crumble.

use std::cmp::Reverse;
use std::collections::HashMap;

use jiff::Timestamp;
use serde_json::Value;

use crate::forge::{Forge, Problem, parse, run};
use crate::ruins;
use crate::stats::Mr;

/// How many repositories to ask about at once, and at most.
pub const BATCH: usize = 20;
const MOST: usize = 40;
const REFRESH_SECS: i64 = 6 * 60 * 60;
const DAY_SECS: i64 = 86_400;

const GITLAB: &str = "nodes { id repository { tree { lastCommit { committedDate } } } \
    mergeRequests(state: merged, sort: MERGED_AT_DESC, first: 1) { nodes { mergedAt } } }";
const GITHUB: &str = "... on Repository { id defaultBranchRef { target { ... on Commit { committedDate } } } \
    pullRequests(states: MERGED, first: 1, orderBy: { field: UPDATED_AT, direction: DESC }) { nodes { mergedAt } } }";

/// A repository in the user's history.
#[derive(Debug, PartialEq)]
pub struct Known<'a> {
    pub id: &'a str,
    pub repo: &'a str,
    pub merges: usize,
    /// When the user last merged something there.
    pub last: i64,
}

/// The ones with the most merges first.
pub fn popular(mine: &[Mr]) -> Vec<Known<'_>> {
    let mut repos: HashMap<&str, Known> = HashMap::new();
    for m in mine.iter().filter(|m| m.is_merge()) {
        let known = repos.entry(&m.repo_id).or_insert(Known {
            id: &m.repo_id,
            repo: &m.repo,
            merges: 0,
            last: m.merged_at,
        });
        known.merges += 1;
        known.last = known.last.max(m.merged_at);
    }
    let mut repos: Vec<_> = repos.into_values().collect();
    repos.sort_unstable_by_key(|k| (Reverse((k.merges, k.last)), k.id));
    repos
}

/// The IDs of repositories that may be abandoned: the user merged nothing there lately.
pub fn candidates(mine: &[Mr], now: i64) -> Vec<String> {
    let quiet = |last: i64| now - last >= (*ruins::AGES.start() as i64 - 1) * DAY_SECS;
    let quiet = popular(mine).into_iter().filter(|k| quiet(k.last));
    quiet.take(MOST).map(|k| k.id.to_string()).collect()
}

/// What the forge said about each repository, by ID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Activity(HashMap<String, Answer>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Answer {
    /// Nothing if the forge doesn't show the repository or it is empty.
    last: Option<i64>,
    asked: i64,
}

impl Activity {
    /// When anyone last changed it.
    pub fn last(&self, id: &str) -> Option<i64> {
        self.0.get(id)?.last
    }

    /// Those that nobody asked about lately.
    pub fn due(&self, ids: &[String], now: i64) -> Vec<String> {
        let known = |id: &&String| {
            let answer = self.0.get(*id);
            answer.is_none_or(|a| now - a.asked >= REFRESH_SECS)
        };
        ids.iter().filter(known).cloned().collect()
    }

    /// Remembers the answer to a question about `ids`.
    pub fn learn(&mut self, ids: &[String], found: &HashMap<String, i64>, now: i64) {
        for id in ids {
            let answer = Answer {
                last: found.get(id).copied(),
                asked: now,
            };
            self.0.insert(id.clone(), answer);
        }
    }
}

/// The time of the last merge or commit of each repository in `ids`.
pub fn fetch(forge: Forge, host: &str, ids: &[String]) -> Result<HashMap<String, i64>, Problem> {
    let list = serde_json::to_string(ids).map_err(|e| e.to_string())?;
    let query = match forge {
        Forge::GitLab => {
            format!("query={{ projects(ids: {list}, first: {BATCH}) {{ {GITLAB} }} }}")
        }
        Forge::GitHub => format!("query={{ nodes(ids: {list}) {{ {GITHUB} }} }}"),
    };
    let args = ["api", "graphql", "--hostname", host, "-f", &query];
    match run(forge.cli(), &args).and_then(|body| decode(&body, forge)) {
        // GitHub refuses the whole question if one of them is gone.
        Err(Problem::Other(e)) if e.contains("Could not resolve") => {
            let mut found = HashMap::new();
            if ids.len() > 1 {
                let (a, b) = ids.split_at(ids.len() / 2);
                found.extend(fetch(forge, host, a)?);
                found.extend(fetch(forge, host, b)?);
            }
            Ok(found)
        }
        result => result,
    }
}

fn decode(body: &[u8], forge: Forge) -> Result<HashMap<String, i64>, Problem> {
    let data = parse::<Value>(body)?.unwrap_or_default();
    let (list, commit, merge) = match forge {
        Forge::GitLab => (
            "/projects/nodes",
            "/repository/tree/lastCommit/committedDate",
            "/mergeRequests/nodes/0/mergedAt",
        ),
        Forge::GitHub => (
            "/nodes",
            "/defaultBranchRef/target/committedDate",
            "/pullRequests/nodes/0/mergedAt",
        ),
    };
    let nodes = data.pointer(list).and_then(Value::as_array);
    let nodes = nodes.ok_or_else(|| "unexpected response".to_string())?;
    let last = |node: &Value| {
        let time = |path| node.pointer(path)?.as_str()?.parse::<Timestamp>().ok();
        let last = time(commit).max(time(merge))?.as_second();
        Some((node["id"].as_str()?.to_string(), last))
    };
    Ok(nodes.iter().filter_map(last).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mr(id: &str, days: i64) -> Mr {
        Mr {
            repo_id: id.into(),
            repo: format!("a/{id}"),
            merged_at: -days * DAY_SECS,
            ..Default::default()
        }
    }

    #[test]
    fn asks_about_quiet_repositories_with_many_merges_first() {
        let mine = [
            mr("once", 90),
            mr("twice", 30),
            mr("twice", 40),
            mr("busy", 1),
        ];
        let ids = candidates(&mine, 0);
        assert_eq!(ids, ["twice", "once"]);

        let mut activity = Activity::default();
        activity.learn(&ids[..1], &HashMap::from([("twice".into(), 5)]), 100);
        assert_eq!(activity.last("twice"), Some(5));
        assert_eq!(activity.due(&ids, 101), ["once"]);
        activity.learn(&ids[1..], &HashMap::new(), 101);
        assert_eq!(activity.last("once"), None);
        assert!(activity.due(&ids, 102).is_empty());
        assert_eq!(activity.due(&ids, 100 + REFRESH_SECS), ["twice"]);
    }

    #[test]
    fn the_later_of_merge_and_commit_counts() {
        let seconds = |t: &str| t.parse::<Timestamp>().unwrap().as_second();
        let (early, late) = ("2026-12-01T10:00:00Z", "2026-12-22T10:00:00Z");
        let gitlab = |commit: &str, merge: &str| {
            let body = format!(
                r#"{{"data":{{"projects":{{"nodes":[
                {{"id":"1","repository":{{"tree":{{"lastCommit":{{"committedDate":"{commit}"}}}}}},"mergeRequests":{{"nodes":[{{"mergedAt":"{merge}"}}]}}}},
                {{"id":"2","repository":{{"tree":null}},"mergeRequests":{{"nodes":[]}}}}]}}}}}}"#
            );
            decode(body.as_bytes(), Forge::GitLab).unwrap()
        };
        let expected = HashMap::from([("1".to_string(), seconds(late))]);
        assert_eq!(gitlab(early, late), expected);
        assert_eq!(gitlab(late, early), expected);
        let github = format!(
            r#"{{"data":{{"nodes":[{{"id":"1","defaultBranchRef":{{"target":{{"committedDate":"{late}"}}}},"pullRequests":{{"nodes":[]}}}}]}}}}"#
        );
        assert_eq!(decode(github.as_bytes(), Forge::GitHub).unwrap(), expected);
    }
}
