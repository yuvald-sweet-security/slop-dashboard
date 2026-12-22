//! What GitLab and GitHub have in common. Both are read through their CLIs, which hold the credentials.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;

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

    /// What a merged change is called there.
    pub fn noun(self) -> &'static str {
        match self {
            Forge::GitLab => "MR",
            Forge::GitHub => "PR",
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

    pub fn host(self) -> Result<String, String> {
        match self {
            Forge::GitLab => gitlab::host(),
            Forge::GitHub => Ok(github::HOST.into()),
        }
    }

    pub fn fetch_page(
        self,
        host: &str,
        after: Timestamp,
        before: Timestamp,
        cursor: Option<&str>,
    ) -> Result<Page, String> {
        match self {
            Forge::GitLab => gitlab::fetch_page(host, after, before, cursor),
            Forge::GitHub => github::fetch_page(after, before, cursor),
        }
    }
}

/// Runs `glab` or `gh` and returns what it printed.
pub fn run(cli: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut child = platform::cli(cli)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start {cli}: {e}"))?;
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
                return Err(format!("{cli} timed out"));
            }
            Err(e) => return Err(format!("couldn't wait for {cli}: {e}")),
        }
    };
    let out = stdout.join().unwrap_or_default();
    if status.success() {
        return Ok(out);
    }
    let err = String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned();
    let line = err
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && *l != "ERROR")
        .unwrap_or("no error message");
    Err(format!(
        "{cli} failed: {}",
        line.chars().take(160).collect::<String>()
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

/// Added and deleted lines that count as slop. A promotion between `env/*` or `build/*` branches has none.
pub fn count(source: &str, target: &str, files: &[FileStat]) -> (u64, u64) {
    let promotion = is_env_branch(source) && is_env_branch(target);
    files
        .iter()
        .filter(|f| !promotion && counts(&f.path))
        .fold((0, 0), |(a, d), f| (a + f.additions, d + f.deletions))
}

fn is_env_branch(branch: &str) -> bool {
    branch.starts_with("env/") || branch.starts_with("build/")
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
    fn lockfiles_and_promotions_have_no_lines() {
        assert_eq!(count("feat/x", "env/stg", &files()), (10, 4));
        assert_eq!(count("env/dev", "env/stg", &files()), (0, 0));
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
    fn links_match_the_forge() {
        assert_eq!(Forge::GitLab.mr_path("a/b", 7), "a/b/-/merge_requests/7");
        assert_eq!(Forge::GitHub.mr_path("a/b", 7), "a/b/pull/7");
    }
}
