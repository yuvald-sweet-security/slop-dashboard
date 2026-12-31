//! Settings from `config.toml`. Command line arguments win over them.

use std::io::ErrorKind;
use std::path::Path;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::forge::Forge;

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub forge: Forge,
    /// Where to take the weather from.
    pub city: Option<String>,
    pub experiments: Experiments,
}

/// Features to turn on. All of them are off without a setting.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Experiments {
    pub demolition_crew: bool,
    pub ghost_town: bool,
    /// Shows who merged what in the team and the company.
    pub league: bool,
    pub developer_profiles: bool,
    pub hall_of_fame: bool,
    pub district_wars: bool,
    pub team_management: bool,
    pub company_hq: bool,
    /// Groups or owners whose merges, by anyone, make up the team's city.
    pub team: Vec<String>,
    /// The same for the company.
    pub company: Vec<String>,
    // Older files may still have these. They do nothing.
    #[serde(skip_serializing)]
    pub achievements: IgnoredAny,
    #[serde(skip_serializing)]
    pub ai_factories: IgnoredAny,
    #[serde(skip_serializing)]
    pub cinema: IgnoredAny,
    #[serde(skip_serializing)]
    pub clickable_periods: IgnoredAny,
    #[serde(skip_serializing)]
    pub day_and_night: IgnoredAny,
    #[serde(skip_serializing)]
    pub living_city: IgnoredAny,
}

impl Experiments {
    /// Everything to fetch for the team and the company, without groups inside other listed ones.
    pub fn groups(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut all: Vec<&String> = self.team.iter().chain(&self.company).collect();
        all.sort_by_key(|g| g.len());
        for group in all {
            if !within(group, &out) {
                out.push(group.clone());
            }
        }
        out
    }
}

/// Whether `path` is one of `groups` or inside one.
pub fn within(path: &str, groups: &[String]) -> bool {
    groups.iter().any(|group| {
        path.get(..group.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(group))
            && matches!(path.as_bytes().get(group.len()), None | Some(b'/'))
    })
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
    fn demolition_crew_is_opt_in() {
        assert!(!Experiments::default().demolition_crew);
        let cfg: Config = toml::from_str("[experiments]\ndemolition_crew = true").unwrap();
        let wire = serde_json::to_string(&cfg.experiments).unwrap();
        assert!(
            serde_json::from_str::<Experiments>(&wire)
                .unwrap()
                .demolition_crew
        );
    }

    #[test]
    fn settings_from_older_versions_do_nothing() {
        for flag in [true, false] {
            let text = format!(
                "[experiments]\nachievements = {flag}\nai_factories = {flag}\ncinema = {flag}\nclickable_periods = {flag}\nday_and_night = {flag}\nliving_city = {flag}"
            );
            let config: Config = toml::from_str(&text).unwrap();
            assert_eq!(config, Config::default());
            let wire = serde_json::to_string(&config.experiments).unwrap();
            assert!(!wire.contains("living_city"));
            assert_eq!(
                serde_json::from_str::<Experiments>(&wire).unwrap(),
                config.experiments
            );
        }
    }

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
    fn ghost_town_is_opt_in() {
        assert!(!Experiments::default().ghost_town);
        let cfg: Config = toml::from_str("[experiments]\nghost_town = true").unwrap();
        let wire = serde_json::to_string(&cfg.experiments).unwrap();
        assert!(
            serde_json::from_str::<Experiments>(&wire)
                .unwrap()
                .ghost_town
        );
    }

    #[test]
    fn the_file_can_name_a_city() {
        let config: Config = toml::from_str("city = \"Springfield\"").unwrap();
        assert_eq!(config.city.as_deref(), Some("Springfield"));
        assert_eq!(Config::default().city, None);
    }

    #[test]
    fn the_file_turns_experiments_on() {
        let parse = |text: &str| toml::from_str::<Config>(text).map(|c| c.experiments);
        assert_eq!(parse(""), Ok(Experiments::default()));
        assert_eq!(parse("[experiments]"), Ok(Experiments::default()));
        let on = |e: &Experiments| {
            [
                (e.demolition_crew, "demolition_crew"),
                (e.ghost_town, "ghost_town"),
                (e.league, "league"),
                (e.developer_profiles, "developer_profiles"),
                (e.hall_of_fame, "hall_of_fame"),
                (e.district_wars, "district_wars"),
            ]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect::<Vec<_>>()
        };
        let default = Experiments::default();
        assert!(on(&default).is_empty());
        assert!(default.groups().is_empty());
        let enabled = parse("[experiments]\nhall_of_fame = true").unwrap();
        assert_eq!(on(&enabled), ["hall_of_fame"]);
        let wire = serde_json::to_string(&enabled).unwrap();
        assert_eq!(serde_json::from_str::<Experiments>(&wire).unwrap(), enabled);
        let mixed =
            parse("[experiments]\nghost_town = false\nleague = true\nteam = [\"mill\"]").unwrap();
        assert_eq!(on(&mixed), ["league"]);
        assert_eq!(mixed.groups(), ["mill"]);
        assert!(parse("[experiments]\nfireworks = true").is_err());
    }

    #[test]
    fn developer_profiles_is_opt_in() {
        assert!(!Experiments::default().developer_profiles);
        let cfg: Config = toml::from_str("[experiments]\ndeveloper_profiles = true").unwrap();
        let wire = serde_json::to_string(&cfg.experiments).unwrap();
        assert!(
            serde_json::from_str::<Experiments>(&wire)
                .unwrap()
                .developer_profiles
        );
    }

    #[test]
    fn nested_groups_are_fetched_once() {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let experiments = Experiments {
            team: list(&["town/mill", "port"]),
            company: list(&["Town", "port", "townhall"]),
            ..Default::default()
        };
        assert_eq!(experiments.groups(), ["port", "Town", "townhall"]);
        assert!(within("town/mill/a", &list(&["town"])));
        assert!(!within("townhall/a", &list(&["town"])));
    }

    #[test]
    fn district_wars_is_opt_in() {
        assert!(!Experiments::default().district_wars);
        let cfg: Config = toml::from_str("[experiments]\ndistrict_wars = true").unwrap();
        let wire = serde_json::to_string(&cfg.experiments).unwrap();
        assert!(
            serde_json::from_str::<Experiments>(&wire)
                .unwrap()
                .district_wars
        );
    }

    #[test]
    fn no_file_means_gitlab() {
        let config = Config::load(Path::new("/nonexistent/config.toml")).unwrap();
        assert_eq!(config.forge, Forge::GitLab);
    }
}
