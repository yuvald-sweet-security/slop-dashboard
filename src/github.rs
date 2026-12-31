//! Merged PRs from GitHub, through `gh`.

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use crate::forge::{Details, FileStat, Page, PageInfo, Problem, count, parse, run};
use crate::stats::Mr;

pub const HOST: &str = "github.com";
const QUERY: &str = "query($search: String!, $cursor: String) { \
    search(query: $search, type: ISSUE, first: 25, after: $cursor) { \
    pageInfo { hasNextPage endCursor } \
    nodes { ... on PullRequest { number mergedAt headRefName additions deletions repository { id nameWithOwner defaultBranchRef { name } } \
    files(first: 100) { nodes { path additions deletions } } \
    commits(last: 100) { nodes { commit { parents { totalCount } } } }";
const END: &str = " } } } }";

/// The organizations that the user is in.
pub fn groups() -> Result<Vec<String>, Problem> {
    let query = "query={ viewer { organizations(first: 100) { nodes { login } } } }";
    parse_groups(&run(
        "gh",
        &["api", "graphql", "--hostname", HOST, "-f", query],
    )?)
}

fn parse_groups(body: &[u8]) -> Result<Vec<String>, Problem> {
    let data = parse::<Value>(body)?.unwrap_or_default();
    let nodes = data.pointer("/viewer/organizations/nodes");
    let nodes = nodes.and_then(Value::as_array).ok_or(Problem::LoggedOut)?;
    let names = nodes.iter().filter_map(|n| n["login"].as_str());
    Ok(names.map(String::from).collect())
}

pub fn fetch_page(
    group: Option<&str>,
    after: Timestamp,
    before: Timestamp,
    cursor: Option<&str>,
    details: Details,
) -> Result<Page, Problem> {
    let extra = if details.authors {
        " author { login }"
    } else {
        ""
    };
    let query = format!("query={QUERY}{extra}{END}");
    let search = format!(
        "search=is:pr is:merged {} merged:{}..{}",
        whose(group),
        whole_seconds(after),
        whole_seconds(before)
    );
    let cursor = cursor.map(|c| format!("cursor={c}"));
    let mut args = vec!["api", "graphql", "--hostname", HOST];
    args.extend(["-f", &query, "-f", &search]);
    if let Some(cursor) = &cursor {
        args.extend(["-f", cursor]);
    }
    parse_page(&run("gh", &args)?).map_err(|e| format!("GitHub: {e}").into())
}

/// `user:` also covers organizations.
fn whose(group: Option<&str>) -> String {
    match group {
        None => "author:@me".into(),
        Some(repo) if repo.contains('/') => format!("repo:{repo}"),
        Some(owner) => format!("user:{owner}"),
    }
}

fn whole_seconds(t: Timestamp) -> String {
    t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[derive(Deserialize)]
struct Data {
    search: Connection,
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
    number: u64,
    merged_at: Timestamp,
    head_ref_name: String,
    additions: u64,
    deletions: u64,
    repository: Repository,
    files: Option<Files>,
    /// The latest ones.
    commits: Option<Commits>,
    author: Option<Author>,
}
#[derive(Deserialize)]
struct Commits {
    nodes: Vec<CommitNode>,
}
#[derive(Deserialize)]
struct CommitNode {
    commit: Commit,
}
#[derive(Deserialize)]
struct Commit {
    parents: Parents,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Parents {
    total_count: u64,
}
#[derive(Deserialize)]
struct Author {
    login: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    id: String,
    name_with_owner: String,
    default_branch_ref: Option<Branch>,
}
#[derive(Deserialize)]
struct Branch {
    name: String,
}
#[derive(Deserialize)]
struct Files {
    nodes: Vec<FileStat>,
}

fn parse_page(body: &[u8]) -> Result<Page, String> {
    let Connection { page_info, nodes } = parse::<Data>(body)?.ok_or("empty response")?.search;
    Ok(Page {
        mrs: nodes.into_iter().map(to_mr).collect(),
        next: page_info.next(),
    })
}

/// Only the first 100 files are listed. The rest count in full.
pub fn with_unlisted(mut files: Vec<FileStat>, additions: u64, deletions: u64) -> Vec<FileStat> {
    let listed = files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.additions, d + f.deletions));
    files.push(FileStat {
        path: String::new(),
        additions: additions.saturating_sub(listed.0),
        deletions: deletions.saturating_sub(listed.1),
    });
    files
}

fn to_mr(node: Node) -> Mr {
    let files = node.files.map(|f| f.nodes).unwrap_or_default();
    let files = with_unlisted(files, node.additions, node.deletions);
    let commits = node.commits.map(|c| c.nodes).unwrap_or_default();
    let has_merge = commits.iter().any(|c| c.commit.parents.total_count > 1);
    let default_branch = node.repository.default_branch_ref.map(|b| b.name);
    let default_branch = default_branch.as_deref().unwrap_or_default();
    let (added, deleted) = count(&node.head_ref_name, default_branch, has_merge, &files);
    Mr {
        repo_id: node.repository.id,
        repo: node.repository.name_with_owner,
        iid: node.number,
        merged_at: node.merged_at.as_second(),
        added,
        deleted,
        author: node.author.map(|a| a.login),
        commit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_groups_of_the_user() {
        let body = br#"{"data":{"viewer":{"organizations":{"nodes":[{"login":"mill"},{"login":"port"}]}}}}"#;
        assert_eq!(parse_groups(body).unwrap(), ["mill", "port"]);
        let nobody = br#"{"data":{"viewer":null}}"#;
        assert_eq!(parse_groups(nobody), Err(Problem::LoggedOut));
    }

    #[test]
    fn a_merge_commit_inside_means_no_lines() {
        let lines = |parents: u64| {
            let body = format!(
                r#"{{"data":{{"search":{{"pageInfo":{{"hasNextPage":false}},"nodes":[
                {{"number":7,"mergedAt":"2026-12-22T07:50:22Z","headRefName":"bump","additions":10,"deletions":4,
                "repository":{{"id":"R_3","nameWithOwner":"town/hall"}},
                "commits":{{"nodes":[{{"commit":{{"parents":{{"totalCount":1}}}}}},{{"commit":{{"parents":{{"totalCount":{parents}}}}}}}]}}}}]}}}}}}"#
            );
            parse_page(body.as_bytes()).unwrap().mrs[0].lines()
        };
        assert_eq!(lines(1), 14);
        assert_eq!(lines(2), 0);
    }

    #[test]
    fn reads_a_page_and_counts_unlisted_files() {
        let body = br#"{"data":{"search":{"pageInfo":{"hasNextPage":false,"endCursor":"abc"},"nodes":[
            {"number":7,"mergedAt":"2026-12-22T07:50:22Z","headRefName":"feat/x","additions":915,"deletions":804,
            "repository":{"id":"R_3","nameWithOwner":"town/hall","defaultBranchRef":{"name":"main"}},"files":{"nodes":[{"path":"src/a.rs","additions":10,"deletions":4},{"path":"Cargo.lock","additions":900,"deletions":800}]}}]}}}"#;
        let page = parse_page(body).unwrap();
        assert_eq!(page.next, None);
        assert_eq!(page.mrs[0].name(), "hall#7");
        assert_eq!(page.mrs[0].repo_id, "R_3");
        assert_eq!((page.mrs[0].added, page.mrs[0].deleted), (15, 4));
    }

    #[test]
    fn searches_for_the_user_an_owner_or_a_repository() {
        let searches = [None, Some("town"), Some("town/hall")].map(whose);
        assert_eq!(searches, ["author:@me", "user:town", "repo:town/hall"]);
    }

    #[test]
    fn search_dates_have_no_fractions() {
        let t = "2026-12-22T07:50:22.123456Z".parse().unwrap();
        assert_eq!(whole_seconds(t), "2026-12-22T07:50:22Z");
    }
}
