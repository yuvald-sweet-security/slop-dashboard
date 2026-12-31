//! The user's commits that went straight to a default branch on GitHub, without a PR.

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::Value;

use crate::forge::{FileStat, Problem, count, parse, run};
use crate::github::{HOST, with_unlisted};
use crate::stats::Mr;

/// How many repositories to ask about at once.
const BATCH: usize = 5;
/// GitHub doesn't look at more than a year at once.
const YEAR: SignedDuration = SignedDuration::from_hours(365 * 24);

const REPOS: &str = "query($from: DateTime!, $to: DateTime!) { viewer { id contributionsCollection(from: $from, to: $to) { \
    commitContributionsByRepository(maxRepositories: 100) { repository { id } } } } }";
const HISTORY: &str = "query($me: ID!, $from: GitTimestamp!, $to: GitTimestamp!, $cursor: String) { nodes(ids: IDS) { ... on Repository { \
    id nameWithOwner defaultBranchRef { target { ... on Commit { history(first: 100, author: { id: $me }, since: $from, until: $to, after: $cursor) { \
    pageInfo { hasNextPage endCursor } \
    nodes { oid committedDate parents { totalCount } associatedPullRequests(first: 5) { nodes { state } } } } } } } } } }";

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub repo_id: String,
    pub repo: String,
    pub sha: String,
    pub time: i64,
}

fn ask(query: &str, variables: &[String]) -> Result<Value, Problem> {
    let query = format!("query={query}");
    let mut args = vec!["api", "graphql", "--hostname", HOST, "-f", &query];
    for variable in variables {
        args.extend(["-f", variable]);
    }
    let data = run("gh", &args).and_then(|body| Ok(parse::<Value>(&body)?));
    let data = data.map_err(|e| match e {
        Problem::Other(e) => format!("GitHub: {e}").into(),
        e => e,
    });
    Ok(data?.unwrap_or_default())
}

/// The commits between two times, without merge commits.
pub fn list(from: Timestamp, to: Timestamp, pause: &dyn Fn()) -> Result<Vec<Commit>, Problem> {
    let mut me = String::new();
    let mut repos: Vec<String> = Vec::new();
    let mut start = from;
    while start < to {
        let end = to.min(start + YEAR);
        let data = ask(REPOS, &[format!("from={start}"), format!("to={end}")])?;
        let viewer = data.get("viewer").filter(|v| !v.is_null());
        let viewer = viewer.ok_or(Problem::LoggedOut)?;
        me = viewer["id"].as_str().unwrap_or_default().into();
        let found = viewer.pointer("/contributionsCollection/commitContributionsByRepository");
        for repo in found.and_then(Value::as_array).into_iter().flatten() {
            if let Some(id) = repo.pointer("/repository/id").and_then(Value::as_str)
                && !repos.iter().any(|known| known == id)
            {
                repos.push(id.into());
            }
        }
        start = end;
    }

    let mut commits = Vec::new();
    // Repositories, and where to go on. Only a single one can have a cursor.
    let mut todo: Vec<(Vec<String>, Option<String>)> =
        repos.chunks(BATCH).map(|b| (b.to_vec(), None)).collect();
    while let Some((ids, cursor)) = todo.pop() {
        let ids = serde_json::to_string(&ids).map_err(|e| e.to_string())?;
        let mut variables = vec![
            format!("me={me}"),
            format!("from={from}"),
            format!("to={to}"),
        ];
        variables.extend(cursor.map(|c| format!("cursor={c}")));
        let data = ask(&HISTORY.replace("IDS", &ids), &variables)?;
        let (found, more) = direct(&data);
        commits.extend(found);
        todo.extend(more.into_iter().map(|(id, next)| (vec![id], Some(next))));
        if !todo.is_empty() {
            pause();
        }
    }
    Ok(commits)
}

/// The commits without a PR, and the repositories with more pages and their cursors.
fn direct(data: &Value) -> (Vec<Commit>, Vec<(String, String)>) {
    let (mut commits, mut more) = (Vec::new(), Vec::new());
    for repo in data["nodes"].as_array().into_iter().flatten() {
        let (Some(id), Some(name)) = (repo["id"].as_str(), repo["nameWithOwner"].as_str()) else {
            continue;
        };
        // Empty repositories have none.
        let Some(history) = repo.pointer("/defaultBranchRef/target/history") else {
            continue;
        };
        for commit in history["nodes"].as_array().into_iter().flatten() {
            let prs = commit.pointer("/associatedPullRequests/nodes");
            let prs = prs.and_then(Value::as_array).into_iter().flatten();
            let merged = prs.into_iter().any(|pr| pr["state"] == "MERGED");
            let parents = commit.pointer("/parents/totalCount");
            let is_merge = parents.and_then(Value::as_u64).is_some_and(|n| n > 1);
            let time = commit["committedDate"].as_str();
            let time = time.and_then(|t| t.parse::<Timestamp>().ok());
            if let (Some(sha), Some(time), false) =
                (commit["oid"].as_str(), time, merged || is_merge)
            {
                commits.push(Commit {
                    repo_id: id.into(),
                    repo: name.into(),
                    sha: sha.into(),
                    time: time.as_second(),
                });
            }
        }
        if history["pageInfo"]["hasNextPage"] == true
            && let Some(cursor) = history["pageInfo"]["endCursor"].as_str()
        {
            more.push((id.into(), cursor.into()));
        }
    }
    (commits, more)
}

#[derive(Deserialize)]
struct Detail {
    stats: Stats,
    #[serde(default)]
    files: Vec<File>,
}
#[derive(Deserialize)]
struct Stats {
    additions: u64,
    deletions: u64,
}
#[derive(Deserialize)]
struct File {
    filename: String,
    additions: u64,
    deletions: u64,
}

/// Counts the lines of a commit. Nothing if it is gone.
pub fn read(commit: &Commit) -> Result<Option<Mr>, Problem> {
    let path = format!("repos/{}/commits/{}", commit.repo, commit.sha);
    match run("gh", &["api", "--hostname", HOST, &path]) {
        Ok(body) => Ok(Some(to_mr(commit, &body)?)),
        Err(Problem::Other(e)) if e.contains("HTTP 404") || e.contains("HTTP 422") => Ok(None),
        Err(Problem::Other(e)) => Err(format!("GitHub: {e}").into()),
        Err(e) => Err(e),
    }
}

fn to_mr(commit: &Commit, body: &[u8]) -> Result<Mr, String> {
    let detail: Detail =
        serde_json::from_slice(body).map_err(|e| format!("unexpected response: {e}"))?;
    let files = detail.files.into_iter().map(|f| FileStat {
        path: f.filename,
        additions: f.additions,
        deletions: f.deletions,
    });
    let Stats {
        additions,
        deletions,
    } = detail.stats;
    let files = with_unlisted(files.collect(), additions, deletions);
    let (added, deleted) = count("", "", false, &files);
    Ok(Mr {
        repo_id: commit.repo_id.clone(),
        repo: commit.repo.clone(),
        merged_at: commit.time,
        added,
        deleted,
        commit: Some(commit.sha.clone()),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_of_prs_and_merges_do_not_count() {
        let node = |sha: &str, parents: u64, state: &str| {
            format!(
                r#"{{"oid":"{sha}","committedDate":"2026-12-22T07:50:22Z","parents":{{"totalCount":{parents}}},"associatedPullRequests":{{"nodes":[{state}]}}}}"#
            )
        };
        let nodes = [
            node("direct", 1, ""),
            node("first", 0, ""),
            node("open", 1, r#"{"state":"OPEN"}"#),
            node("pr", 1, r#"{"state":"CLOSED"},{"state":"MERGED"}"#),
            node("merge", 2, ""),
        ];
        let body = format!(
            r#"{{"nodes":[null,{{"id":"R_1","nameWithOwner":"town/empty","defaultBranchRef":null}},
            {{"id":"R_2","nameWithOwner":"town/hall","defaultBranchRef":{{"target":{{"history":{{"pageInfo":{{"hasNextPage":true,"endCursor":"abc"}},"nodes":[{}]}}}}}}}}]}}"#,
            nodes.join(",")
        );
        let (commits, more) = direct(&serde_json::from_str(&body).unwrap());
        let shas: Vec<_> = commits.iter().map(|c| c.sha.as_str()).collect();
        assert_eq!(shas, ["direct", "first", "open"]);
        assert_eq!(commits[0].repo, "town/hall");
        assert_eq!(more, [("R_2".to_string(), "abc".to_string())]);
    }

    #[test]
    fn lockfiles_in_a_commit_have_no_lines() {
        let commit = Commit {
            repo_id: "R_2".into(),
            repo: "town/hall".into(),
            sha: "abc".into(),
            time: 5,
        };
        let body = br#"{"stats":{"additions":915,"deletions":804},"files":[
            {"filename":"src/a.rs","additions":10,"deletions":4},{"filename":"Cargo.lock","additions":900,"deletions":800}]}"#;
        let mr = to_mr(&commit, body).unwrap();
        assert_eq!((mr.added, mr.deleted, mr.merged_at), (15, 4, 5));
        assert!(!mr.is_merge());
    }
}
