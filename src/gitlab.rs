//! Merged MRs from GitLab, through `glab`.

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use crate::forge::{Details, FileStat, Page, PageInfo, Problem, count, parse, run};
use crate::stats::Mr;

const MINE: &str = "query($after: Time, $before: Time, $cursor: String) { currentUser { \
    mergeRequests: authoredMergeRequests(state: merged, mergedAfter: $after, mergedBefore: $before, first: 50, after: $cursor, sort: MERGED_AT_DESC) ";
const GROUP: &str = "query($group: ID!, $after: Time, $before: Time, $cursor: String) { group(fullPath: $group) { \
    mergeRequests(state: merged, includeSubgroups: true, mergedAfter: $after, mergedBefore: $before, first: 50, after: $cursor, sort: MERGED_AT_DESC) ";
const FIELDS: &str = "{ pageInfo { hasNextPage endCursor } \
    nodes { iid mergedAt sourceBranch project { id fullPath repository { rootRef } } diffStats { path additions deletions } \
    commits(first: 100) { nodes { sha } } commitsWithoutMergeCommits(first: 100) { nodes { sha } }";
const END: &str = " } } } }";

/// `glab`'s default server, which `GITLAB_HOST` overrides.
pub fn host() -> Result<String, Problem> {
    let out = run("glab", &["config", "get", "host"])?;
    let host = String::from_utf8_lossy(&out).trim().to_string();
    Ok(if host.is_empty() {
        "gitlab.com".into()
    } else {
        host
    })
}

/// The full paths of the groups that the user is in.
pub fn groups(host: &str) -> Result<Vec<String>, Problem> {
    let query = "query={ currentUser { groups(first: 100) { nodes { fullPath } } } }";
    parse_groups(&run(
        "glab",
        &["api", "graphql", "--hostname", host, "-f", query],
    )?)
}

fn parse_groups(body: &[u8]) -> Result<Vec<String>, Problem> {
    let data = parse::<Value>(body)?.unwrap_or_default();
    let nodes = data.pointer("/currentUser/groups/nodes");
    let nodes = nodes.and_then(Value::as_array).ok_or(Problem::LoggedOut)?;
    let names = nodes.iter().filter_map(|n| n["fullPath"].as_str());
    Ok(names.map(String::from).collect())
}

pub fn fetch_page(
    host: &str,
    group: Option<&str>,
    after: Timestamp,
    before: Timestamp,
    cursor: Option<&str>,
    details: Details,
) -> Result<Page, Problem> {
    let start = if group.is_some() { GROUP } else { MINE };
    let extra = if details.authors {
        " author { username }"
    } else {
        ""
    };
    let query = format!("query={start}{FIELDS}{extra}{END}");
    let variable = group.map(|g| format!("group={g}"));
    let (after, before) = (format!("after={after}"), format!("before={before}"));
    let cursor = cursor.map(|c| format!("cursor={c}"));
    let mut args = vec!["api", "graphql", "--hostname", host];
    args.extend(["-f", &query, "-f", &after, "-f", &before]);
    for variable in [&variable, &cursor].into_iter().flatten() {
        args.extend(["-f", variable]);
    }
    parse_page(&run("glab", &args)?, group)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    current_user: Option<Merges>,
    group: Option<Merges>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Merges {
    merge_requests: Connection,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Connection {
    page_info: PageInfo,
    nodes: Vec<Node>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    iid: String,
    merged_at: Option<Timestamp>,
    source_branch: String,
    project: Project,
    diff_stats: Option<Vec<FileStat>>,
    /// The latest ones.
    commits: Option<Commits>,
    commits_without_merge_commits: Option<Commits>,
    author: Option<Author>,
}
#[derive(Deserialize, PartialEq)]
struct Commits {
    nodes: Vec<Commit>,
}
#[derive(Deserialize, PartialEq)]
struct Commit {
    sha: String,
}
#[derive(Deserialize)]
struct Author {
    username: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    id: String,
    full_path: String,
    repository: Option<Repository>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    root_ref: Option<String>,
}

fn parse_page(body: &[u8], group: Option<&str>) -> Result<Page, Problem> {
    let data = parse::<Data>(body).map_err(|e| format!("GitLab: {e}"))?;
    let merges = match group {
        None => data
            .and_then(|d| d.current_user)
            .ok_or(Problem::LoggedOut)?,
        Some(group) => data
            .and_then(|d| d.group)
            .ok_or_else(|| format!("GitLab shows you no group \"{group}\""))?,
    };
    let Connection { page_info, nodes } = merges.merge_requests;
    Ok(Page {
        mrs: nodes.into_iter().filter_map(to_mr).collect(),
        next: page_info.next(),
    })
}

fn to_mr(node: Node) -> Option<Mr> {
    let files = node.diff_stats.unwrap_or_default();
    let default_branch = node.project.repository.and_then(|r| r.root_ref);
    let (added, deleted) = count(
        &node.source_branch,
        default_branch.as_deref().unwrap_or_default(),
        node.commits != node.commits_without_merge_commits,
        &files,
    );
    Some(Mr {
        repo_id: node.project.id,
        repo: node.project.full_path,
        iid: node.iid.parse().ok()?,
        merged_at: node.merged_at?.as_second(),
        added,
        deleted,
        author: node.author.map(|a| a.username),
        commit: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_groups_of_the_user() {
        let body = br#"{"data":{"currentUser":{"groups":{"nodes":[{"fullPath":"mill"},{"fullPath":"mill/saw"}]}}}}"#;
        assert_eq!(parse_groups(body).unwrap(), ["mill", "mill/saw"]);
        let nobody = br#"{"data":{"currentUser":null}}"#;
        assert_eq!(parse_groups(nobody), Err(Problem::LoggedOut));
    }

    #[test]
    fn a_merge_commit_inside_means_no_lines() {
        let lines = |with: &str, without: &str| {
            let body = format!(
                r#"{{"data":{{"currentUser":{{"mergeRequests":{{"pageInfo":{{"hasNextPage":false}},"nodes":[
                {{"iid":"7","mergedAt":"2026-12-22T07:50:22Z","sourceBranch":"bump",
                "project":{{"id":"3","fullPath":"town/hall"}},"diffStats":[{{"path":"a.rs","additions":10,"deletions":4}}],
                "commits":{{"nodes":[{with}]}},"commitsWithoutMergeCommits":{{"nodes":[{without}]}}}}]}}}}}}}}"#
            );
            parse_page(body.as_bytes(), None).unwrap().mrs[0].lines()
        };
        let (fix, merge) = (r#"{"sha":"a"}"#, r#"{"sha":"b"}"#);
        assert_eq!(lines(fix, fix), 14);
        assert_eq!(lines(&format!("{fix},{merge}"), fix), 0);
    }

    #[test]
    fn reads_a_page() {
        let body = br#"{"data":{"currentUser":{"mergeRequests":{"pageInfo":{"hasNextPage":true,"endCursor":"abc"},"nodes":[
            {"iid":"7","mergedAt":"2026-12-22T07:50:22Z","sourceBranch":"feat/x","author":{"username":"sam"},
            "project":{"id":"gid://gitlab/Project/3","fullPath":"town/hall","repository":{"rootRef":"main"}},"diffStats":[{"path":"src/a.rs","additions":10,"deletions":4},{"path":"Cargo.lock","additions":900,"deletions":800}]}]}}}}"#;
        let page = parse_page(body, None).unwrap();
        assert_eq!(page.next.as_deref(), Some("abc"));
        assert_eq!(page.mrs[0].name(), "hall#7");
        assert_eq!(page.mrs[0].repo_id, "gid://gitlab/Project/3");
        assert_eq!((page.mrs[0].added, page.mrs[0].deleted), (10, 4));
        assert_eq!(page.mrs[0].author.as_deref(), Some("sam"));
    }

    #[test]
    fn a_missing_login_is_reported() {
        let error = parse_page(br#"{"data":{"currentUser":null}}"#, None).unwrap_err();
        assert_eq!(error, Problem::LoggedOut);
        let error = parse_page(br#"{"data":{"group":null}}"#, Some("mill")).unwrap_err();
        assert_eq!(
            error,
            Problem::Other("GitLab shows you no group \"mill\"".into())
        );
    }
}
