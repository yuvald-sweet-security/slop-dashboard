//! Settings from `config.toml`. Command line arguments win over them.

use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use crate::forge::Forge;

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub forge: Forge,
}

impl Config {
    /// A missing file means the defaults.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            text => text.map_err(|e| format!("couldn't read {}: {e}", path.display()))?,
        };
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_picks_the_forge() {
        let parse = |text| toml::from_str::<Config>(text).map(|c| c.forge);
        assert_eq!(parse("forge = \"github\""), Ok(Forge::GitHub));
        assert_eq!(parse("forge = \"gitlab\""), Ok(Forge::GitLab));
        assert_eq!(parse(""), Ok(Forge::GitLab));
        assert!(parse("forge = \"svn\"").is_err());
        assert!(parse("forg = \"github\"").is_err());
    }

    #[test]
    fn no_file_means_gitlab() {
        let config = Config::load(Path::new("/nonexistent/config.toml")).unwrap();
        assert_eq!(config.forge, Forge::GitLab);
    }
}
