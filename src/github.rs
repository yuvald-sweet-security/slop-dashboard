//! Merged PRs from GitHub, through `gh`.

use jiff::Timestamp;
use serde::Deserialize;

use crate::forge::{FileStat, Page, PageInfo, Problem, count, parse, run};
use crate::stats::Mr;

pub const HOST: &str = "github.com";
const QUERY: &str = "query($search: String!, $cursor: String) { \
    search(query: $search, type: ISSUE, first: 25, after: $cursor) { \
    pageInfo { hasNextPage endCursor } \
    nodes { ... on PullRequest { number mergedAt headRefName baseRefName additions deletions repository { id nameWithOwner } \
    files(first: 100) { nodes { path additions deletions } } } } } }";

pub fn fetch_page(
    after: Timestamp,
    before: Timestamp,
    cursor: Option<&str>,
) -> Result<Page, Problem> {
    let query = format!("query={QUERY}");
    let search = format!(
        "search=is:pr is:merged author:@me merged:{}..{}",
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
    base_ref_name: String,
    additions: u64,
    deletions: u64,
    repository: Repository,
    files: Option<Files>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    id: String,
    name_with_owner: String,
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

fn to_mr(node: Node) -> Mr {
    let mut files = node.files.map(|f| f.nodes).unwrap_or_default();
    // Only the first 100 files are listed. The rest count in full.
    let listed = files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.additions, d + f.deletions));
    files.push(FileStat {
        path: String::new(),
        additions: node.additions.saturating_sub(listed.0),
        deletions: node.deletions.saturating_sub(listed.1),
    });
    let (added, deleted) = count(&node.head_ref_name, &node.base_ref_name, &files);
    Mr {
        repo_id: node.repository.id,
        repo: node.repository.name_with_owner,
        iid: node.number,
        merged_at: node.merged_at.as_second(),
        added,
        deleted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_page_and_counts_unlisted_files() {
        let body = br#"{"data":{"search":{"pageInfo":{"hasNextPage":false,"endCursor":"abc"},"nodes":[
            {"number":7,"mergedAt":"2026-12-22T07:50:22Z","headRefName":"feat/x","baseRefName":"main","additions":915,"deletions":804,
            "repository":{"id":"R_3","nameWithOwner":"town/hall"},"files":{"nodes":[{"path":"src/a.rs","additions":10,"deletions":4},{"path":"Cargo.lock","additions":900,"deletions":800}]}}]}}}"#;
        let page = parse_page(body).unwrap();
        assert_eq!(page.next, None);
        assert_eq!(page.mrs[0].name(), "hall#7");
        assert_eq!(page.mrs[0].repo_id, "R_3");
        assert_eq!((page.mrs[0].added, page.mrs[0].deleted), (15, 4));
    }

    #[test]
    fn search_dates_have_no_fractions() {
        let t = "2026-12-22T07:50:22.123456Z".parse().unwrap();
        assert_eq!(whole_seconds(t), "2026-12-22T07:50:22Z");
    }
}
