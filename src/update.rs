//! Looks for a newer release on GitHub. Installing it is left to the user.

use std::time::Duration;

use crate::forge::run;

pub const PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);
const RETRY: Duration = Duration::from_secs(30 * 60);

/// Calls `found` with each newer version, until it returns false.
pub fn watch(found: impl Fn(String) -> bool) {
    let mut known = env!("CARGO_PKG_VERSION").to_string();
    loop {
        let wait = match latest() {
            Some(version) => {
                if parse(&version) > parse(&known) {
                    known = version.clone();
                    if !found(version) {
                        return;
                    }
                }
                INTERVAL
            }
            None => RETRY,
        };
        std::thread::sleep(wait);
    }
}

/// `curl` comes with macOS and Windows, and with nearly every Linux distribution.
fn latest() -> Option<String> {
    let args = ["--silent", "--show-error", "--fail", "--head", PAGE];
    let headers = run("curl", &args)
        .map_err(|e| eprintln!("couldn't look for updates: {e:?}"))
        .ok()?;
    version(&String::from_utf8_lossy(&headers))
}

/// The latest release's page redirects to the page of its tag.
fn version(headers: &str) -> Option<String> {
    let tag = headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let (_, tag) = value.trim().rsplit_once("/releases/tag/v")?;
        name.eq_ignore_ascii_case("location").then_some(tag)
    })?;
    parse(tag).map(|_| tag.to_string())
}

fn parse(version: &str) -> Option<[u64; 3]> {
    let parts: Option<Vec<u64>> = version.split('.').map(|p| p.parse().ok()).collect();
    parts?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_the_redirect() {
        let headers =
            "HTTP/2 302\r\nserver: x\r\nLocation: https://a.example/b/releases/tag/v1.20.3\r\n\r\n";
        assert_eq!(version(headers).as_deref(), Some("1.20.3"));
        assert_eq!(version("HTTP/2 200\r\n"), None);
        assert_eq!(version("location: https://a.example/releases\r\n"), None);
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(parse("0.10.0") > parse("0.9.9"));
        assert_eq!(parse(env!("CARGO_PKG_VERSION")).map(|v| v.len()), Some(3));
        assert_eq!(parse("1.0.0-rc.1"), None);
    }
}
