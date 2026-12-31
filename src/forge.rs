//! What GitLab and GitHub have in common. Both are read through their CLIs, which hold the credentials.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::stats::Mr;
use crate::{github, gitlab, platform};

const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Forge {
    #[default]
    GitLab,
    GitHub,
}

/// Why a sync failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Problem {
    /// `glab` or `gh` isn't installed.
    NoCli,
    /// It has no login for the server, or one that the server rejects.
    LoggedOut,
    Other(String),
}

impl From<String> for Problem {
    fn from(message: String) -> Self {
        Problem::Other(message)
    }
}

/// What to fetch about each merge on top of what the city needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    pub authors: bool,
}

#[derive(Debug)]
pub struct Page {
    pub mrs: Vec<Mr>,
    pub next: Option<String>,
}

impl Forge {
    pub fn flag(self) -> &'static str {
        match self {
            Forge::GitLab => "--gitlab",
            Forge::GitHub => "--github",
        }
    }

    pub fn cli(self) -> &'static str {
        match self {
            Forge::GitLab => "glab",
            Forge::GitHub => "gh",
        }
    }

    /// What a merged change is called there.
    pub fn noun(self) -> &'static str {
        match self {
            Forge::GitLab => "MR",
            Forge::GitHub => "PR",
        }
    }

    /// The article before `noun`.
    pub fn article(self) -> &'static str {
        match self {
            Forge::GitLab => "an",
            Forge::GitHub => "a",
        }
    }

    /// Each forge has its own history, and its own running copy of the app.
    pub fn dir(self, base: &Path) -> PathBuf {
        match self {
            Forge::GitLab => base.into(),
            Forge::GitHub => base.join("github"),
        }
    }

    pub fn mr_path(self, repo: &str, iid: u64) -> String {
        match self {
            Forge::GitLab => format!("{repo}/-/merge_requests/{iid}"),
            Forge::GitHub => format!("{repo}/pull/{iid}"),
        }
    }

    /// How much history to ask for at once. GitHub's search stops at 1,000 results.
    pub fn window(self) -> SignedDuration {
        match self {
            Forge::GitLab => SignedDuration::from_hours(30 * 24),
            Forge::GitHub => SignedDuration::from_hours(7 * 24),
        }
    }

    /// The same for the merges of whole groups, which are many more.
    pub fn group_window(self) -> SignedDuration {
        match self {
            Forge::GitLab => SignedDuration::from_hours(5 * 24),
            Forge::GitHub => SignedDuration::from_hours(24),
        }
    }

    pub fn host(self) -> Result<String, Problem> {
        match self {
            Forge::GitLab => gitlab::host(),
            Forge::GitHub => Ok(github::HOST.into()),
        }
    }

    /// The groups or organizations that the user is in.
    pub fn groups(self, host: &str) -> Result<Vec<String>, Problem> {
        match self {
            Forge::GitLab => gitlab::groups(host),
            Forge::GitHub => github::groups(),
        }
    }

    /// Merges by anyone in `group`, or the user's own everywhere.
    pub fn fetch_page(
        self,
        host: &str,
        group: Option<&str>,
        after: Timestamp,
        before: Timestamp,
        cursor: Option<&str>,
        details: Details,
    ) -> Result<Page, Problem> {
        match self {
            Forge::GitLab => gitlab::fetch_page(host, group, after, before, cursor, details),
            Forge::GitHub => github::fetch_page(group, after, before, cursor, details),
        }
    }
}

/// Runs `glab` or `gh` and returns what it printed.
pub fn run(cli: &str, args: &[&str]) -> Result<Vec<u8>, Problem> {
    let mut child = platform::cli(cli)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => Problem::NoCli,
            _ => Problem::Other(format!("couldn't start {cli}: {e}")),
        })?;
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < TIMEOUT => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{cli} timed out").into());
            }
            Err(e) => return Err(format!("couldn't wait for {cli}: {e}").into()),
        }
    };
    let out = stdout.join().unwrap_or_default();
    if status.success() {
        return Ok(out);
    }
    let err = stderr.join().unwrap_or_default();
    Err(failure(cli, &String::from_utf8_lossy(&err)))
}

/// Tells a login problem from the rest by what the CLI wrote to stderr.
fn failure(cli: &str, stderr: &str) -> Problem {
    const LOGIN: &[&str] = &[
        "http 401",
        "401 unauthorized",
        "invalid token",
        "bad credentials",
        "auth login",
        "insufficient_scope",
        "required scopes",
    ];
    // `glab` wraps long messages and puts them under a line that says "ERROR".
    let words: Vec<&str> = stderr
        .split_whitespace()
        .filter(|w| *w != "ERROR")
        .collect();
    let message = words.join(" ");
    let lowercase = message.to_lowercase();
    if LOGIN.iter().any(|sign| lowercase.contains(sign)) {
        return Problem::LoggedOut;
    }
    let message = if message.is_empty() {
        "no error message"
    } else {
        &message
    };
    Problem::Other(format!(
        "{cli} failed: {}",
        message.chars().take(160).collect::<String>()
    ))
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    })
}

#[derive(Deserialize)]
struct Response<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<ApiError>,
}
#[derive(Deserialize)]
struct ApiError {
    message: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}
#[derive(Deserialize)]
pub struct FileStat {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
}

impl PageInfo {
    pub fn next(self) -> Option<String> {
        self.end_cursor.filter(|_| self.has_next_page)
    }
}

/// The `data` of a GraphQL response.
pub fn parse<T: for<'a> Deserialize<'a>>(body: &[u8]) -> Result<Option<T>, String> {
    let response: Response<T> =
        serde_json::from_slice(body).map_err(|e| format!("unexpected response: {e}"))?;
    match response.errors.into_iter().next() {
        Some(error) => Err(error.message),
        None => Ok(response.data),
    }
}

/// Added and deleted lines that count as slop. A promotion from the default branch or `env/stg` has none,
/// and neither does an MR or PR with a merge commit inside, because that brings in work from elsewhere.
pub fn count(
    source: &str,
    default_branch: &str,
    has_merge: bool,
    files: &[FileStat],
) -> (u64, u64) {
    let promotion = !source.is_empty() && (source == default_branch || source == "env/stg");
    files
        .iter()
        .filter(|f| !promotion && !has_merge && counts(&f.path))
        .fold((0, 0), |(a, d), f| (a + f.additions, d + f.deletions))
}

/// Bump `store::RULES` when this changes, so stored line counts are fetched again.
fn counts(path: &str) -> bool {
    const FILES: &[&str] = &[
        "Cargo.lock",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "go.sum",
        "uv.lock",
        "poetry.lock",
        "configure",
        "ltmain.sh",
        "libtool.m4",
    ];
    const DIRS: &[&str] = &[
        "vendor",
        "node_modules",
        "dist",
        "generated",
        "snapshot",
        "snapshots",
        "fixtures",
        "testdata",
    ];
    const SUFFIXES: &[&str] = &[".snap", ".min.js", ".svg", ".pb.rs"];
    let (dirs, file) = path.rsplit_once('/').unwrap_or(("", path));
    !(FILES.contains(&file)
        || SUFFIXES.iter().any(|s| file.ends_with(s))
        || dirs.split('/').any(|d| DIRS.contains(&d)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> [FileStat; 2] {
        [("src/a.rs", 10, 4), ("Cargo.lock", 900, 800)].map(|(path, additions, deletions)| {
            FileStat {
                path: path.into(),
                additions,
                deletions,
            }
        })
    }

    #[test]
    fn lockfiles_promotions_and_merges_have_no_lines() {
        assert_eq!(count("feat/x", "main", false, &files()), (10, 4));
        assert_eq!(count("build/x", "main", false, &files()), (10, 4));
        assert_eq!(count("env/dev/x", "main", false, &files()), (10, 4));
        assert_eq!(count("main", "main", false, &files()), (0, 0));
        assert_eq!(count("env/stg", "main", false, &files()), (0, 0));
        assert_eq!(count("", "", false, &files()), (10, 4));
        assert_eq!(count("bump", "main", true, &files()), (0, 0));
    }

    #[test]
    fn path_rules() {
        for path in [
            "vendor/x/a.c",
            "a/node_modules/b.js",
            "x/snapshots/y.txt",
            "ui/a.snap",
            "libdb/dist/configure",
            "go.sum",
        ] {
            assert!(!counts(path), "{path}");
        }
        for path in [
            "src/main.rs",
            "src/vendor.rs",
            "docs/distribution.md",
            "configure.ac",
        ] {
            assert!(counts(path), "{path}");
        }
    }

    #[test]
    fn errors_are_reported() {
        let error = parse::<()>(br#"{"errors":[{"message":"boom"}]}"#).unwrap_err();
        assert_eq!(error, "boom");
    }

    #[test]
    fn login_problems_are_told_from_the_rest() {
        for stderr in [
            "glab: Invalid token",
            "gh: Bad credentials (HTTP 401)",
            "To get started with GitHub CLI, please run:  gh auth login",
            "glab: 403 Forbidden\n{error: insufficient_scope}",
        ] {
            assert_eq!(failure("cli", stderr), Problem::LoggedOut, "{stderr}");
        }
        assert_eq!(
            failure("glab", "\n   ERROR  \n\n  no such\n  host\n"),
            Problem::Other("glab failed: no such host".into())
        );
    }

    #[test]
    fn a_missing_cli_is_reported() {
        let result = run("slop-meter-no-such-cli", &[]);
        assert_eq!(result, Err(Problem::NoCli));
    }

    #[test]
    fn links_match_the_forge() {
        assert_eq!(Forge::GitLab.mr_path("a/b", 7), "a/b/-/merge_requests/7");
        assert_eq!(Forge::GitHub.mr_path("a/b", 7), "a/b/pull/7");
    }
}
