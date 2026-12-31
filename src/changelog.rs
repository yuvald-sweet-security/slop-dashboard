//! What changed in each release, from CHANGELOG.md.

use std::path::Path;

use jiff::civil::Date;

use crate::update::{CURRENT, parse};

const TEXT: &str = include_str!("../CHANGELOG.md");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: &'static str,
    pub date: Date,
    /// In Markdown, with only bold text and code in it.
    pub changes: Vec<&'static str>,
}

/// The released versions, newest first.
fn releases(text: &'static str) -> Vec<Release> {
    text.split("\n## ")
        .skip(1)
        .filter_map(|section| {
            let mut lines = section.lines();
            let (version, date) = lines.next()?.split_once(" - ")?;
            Some(Release {
                version,
                date: date.parse().ok()?,
                changes: lines.filter_map(|l| l.strip_prefix("- ")).collect(),
            })
        })
        .collect()
}

/// What this version brings to someone who last used `seen`. Without a known version, only its own changes.
pub fn since(seen: &str) -> Vec<Release> {
    news(releases(TEXT), seen, CURRENT)
}

fn news(releases: Vec<Release>, seen: &str, current: &str) -> Vec<Release> {
    let (seen, current) = (parse(seen), parse(current));
    let is_new = |r: &Release| {
        let version = parse(r.version);
        version == current && seen.is_none() || seen.is_some() && version > seen
    };
    releases
        .into_iter()
        .filter(|r| parse(r.version) <= current && is_new(r))
        .collect()
}

/// Remembers in `file` that this version ran. Returns the version before it, if this is the first time after an
/// update. That is empty for versions that didn't leave a file. `used` says whether the app ran before.
pub fn updated_from(file: &Path, used: bool) -> Option<String> {
    let seen = std::fs::read_to_string(file).ok();
    let seen = seen.as_deref().map(str::trim);
    if seen == Some(CURRENT) {
        return None;
    }
    if let Err(e) = std::fs::write(file, CURRENT) {
        // It would show up at every start.
        eprintln!("couldn't save the version: {e}");
        return None;
    }
    match seen {
        Some(seen) => Some(seen.into()),
        None => used.then(String::new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog\n\n## Unreleased\n\n- Soon\n\n## 0.10.0 - 2026-12-30\n\n- **New:** `a`\n- B\n\n## 0.9.0 - 2026-12-29\n\n- C\n\n## 0.8.0 - 2026-12-28\n\n- D\n";

    fn versions(seen: &str, current: &str) -> Vec<&'static str> {
        let news = news(releases(SAMPLE), seen, current);
        news.iter().map(|r| r.version).collect()
    }

    #[test]
    fn releases_have_a_version_a_date_and_changes() {
        let releases = releases(SAMPLE);
        assert_eq!(releases.len(), 3);
        assert_eq!(releases[0].date.to_string(), "2026-12-30");
        assert_eq!(releases[0].changes, ["**New:** `a`", "B"]);
    }

    #[test]
    fn news_covers_every_skipped_version() {
        assert_eq!(versions("0.8.0", "0.10.0"), ["0.10.0", "0.9.0"]);
        assert_eq!(versions("0.8.0", "0.9.0"), ["0.9.0"]);
        assert_eq!(versions("", "0.9.0"), ["0.9.0"]);
        assert!(versions("0.10.0", "0.9.0").is_empty());
    }

    /// The window and the GitHub release show these.
    #[test]
    fn the_changelog_is_complete_and_has_nothing_the_window_cannot_show() {
        let releases = releases(TEXT);
        assert!(
            releases.iter().any(|r| r.version == CURRENT),
            "CHANGELOG.md needs a section like \"## {CURRENT} - 2026-12-31\""
        );
        assert!(releases.iter().all(|r| !r.changes.is_empty()));
        assert!(releases.is_sorted_by(|a, b| parse(a.version) > parse(b.version)));
        let headings = TEXT.lines().filter(|l| l.starts_with("## "));
        let unreleased = TEXT.matches("\n## Unreleased\n").count();
        assert_eq!(headings.count(), releases.len() + unreleased);
        for line in TEXT.lines().skip(1).filter(|l| !l.is_empty()) {
            assert!(line.starts_with("## ") || line.starts_with("- "), "{line}");
        }
    }

    #[test]
    fn an_update_is_noticed_once() {
        let dir = std::env::temp_dir().join(format!("slop-meter-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("version");
        assert_eq!(updated_from(&file, false), None);
        assert_eq!(updated_from(&file, true), None);
        std::fs::write(&file, "0.0.1\n").unwrap();
        assert_eq!(updated_from(&file, true).as_deref(), Some("0.0.1"));
        assert_eq!(updated_from(&file, true), None);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(updated_from(&file, true).as_deref(), Some(""));
        assert_eq!(updated_from(&file, true), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
