//! Looks for a newer release on GitHub. Installing it is left to the user.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::forge::run;

pub const PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
/// The version of this app.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);
const RETRY: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, PartialEq)]
pub enum Report {
    /// `asked` means that the user is waiting for the answer.
    Newer { version: String, asked: bool },
    /// Only reported when the user asked.
    UpToDate,
    /// Only reported when the user asked.
    Failed,
}

/// Looks now, twice a day, and on each message, until `asks` disconnects.
/// `latest` gets the version of the latest release.
pub fn watch(asks: Receiver<()>, latest: impl Fn() -> Option<String>, report: impl Fn(Report)) {
    let current = parse(CURRENT);
    let mut known = None;
    let mut asked = false;
    loop {
        let version = latest();
        let wait = if version.is_some() { INTERVAL } else { RETRY };
        match version {
            Some(version) if parse(&version) > current => {
                if asked || known.as_ref() != Some(&version) {
                    known = Some(version.clone());
                    report(Report::Newer { version, asked });
                }
            }
            Some(_) if asked => report(Report::UpToDate),
            None if asked => report(Report::Failed),
            _ => {}
        }
        asked = match asks.recv_timeout(wait) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}

/// `curl` comes with macOS and Windows, and with nearly every Linux distribution.
pub fn latest() -> Option<String> {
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

pub fn parse(version: &str) -> Option<[u64; 3]> {
    let parts: Option<Vec<u64>> = version.split('.').map(|p| p.parse().ok()).collect();
    parts?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::mpsc::channel;

    #[test]
    fn reads_the_version_from_the_redirect() {
        let headers =
            "HTTP/2 302\r\nserver: x\r\nLocation: https://a.example/b/releases/tag/v1.20.3\r\n\r\n";
        assert_eq!(version(headers).as_deref(), Some("1.20.3"));
        assert_eq!(version("HTTP/2 200\r\n"), None);
        assert_eq!(version("location: https://a.example/releases\r\n"), None);
    }

    /// What is reported when the user asks `asks` times, and each look finds the next of `found`.
    fn reports(asks: usize, found: &[Option<&str>]) -> Vec<Report> {
        let (tx, rx) = channel();
        (0..asks).for_each(|_| tx.send(()).unwrap());
        drop(tx);
        let found = RefCell::new(found.iter());
        let out = RefCell::new(Vec::new());
        watch(
            rx,
            || found.borrow_mut().next().unwrap().map(String::from),
            |report| out.borrow_mut().push(report),
        );
        out.into_inner()
    }

    #[test]
    fn only_a_newer_version_is_reported_unasked() {
        let newer = |asked| Report::Newer {
            version: "999.0.0".into(),
            asked,
        };
        assert_eq!(reports(0, &[Some("0.0.1")]), []);
        assert_eq!(reports(0, &[None]), []);
        assert_eq!(reports(0, &[Some("999.0.0")]), [newer(false)]);
        let twice = [Some("999.0.0"), Some("999.0.0")];
        assert_eq!(reports(1, &twice), [newer(false), newer(true)]);
    }

    #[test]
    fn asking_always_gets_an_answer() {
        let current = Some(env!("CARGO_PKG_VERSION"));
        assert_eq!(
            reports(2, &[current, current, None]),
            [Report::UpToDate, Report::Failed]
        );
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(parse("0.10.0") > parse("0.9.9"));
        assert_eq!(parse(env!("CARGO_PKG_VERSION")).map(|v| v.len()), Some(3));
        assert_eq!(parse("1.0.0-rc.1"), None);
    }
}
