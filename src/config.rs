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
    team: Vec<String>,
    company: Vec<String>,
    pub experiments: Experiments,
}

/// Features to turn on. All of them are off without a setting.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Experiments {
    pub ghost_town: bool,
    pub developer_profiles: bool,
    pub district_wars: bool,
    pub team_management: bool,
    pub company_hq: bool,
    // Older files may have these here. `Config::crowd` takes them.
    #[serde(skip_serializing)]
    pub team: Vec<String>,
    #[serde(skip_serializing)]
    pub company: Vec<String>,
    // Older files may still have these. They do nothing.
    #[serde(skip_serializing)]
    pub achievements: IgnoredAny,
    #[serde(skip_serializing)]
    pub ad_plane: IgnoredAny,
    #[serde(skip_serializing)]
    pub ai_factories: IgnoredAny,
    #[serde(skip_serializing)]
    pub cinema: IgnoredAny,
    #[serde(skip_serializing)]
    pub clickable_periods: IgnoredAny,
    #[serde(skip_serializing)]
    pub day_and_night: IgnoredAny,
    #[serde(skip_serializing)]
    pub demolition_crew: IgnoredAny,
    #[serde(skip_serializing)]
    pub hall_of_fame: IgnoredAny,
    #[serde(skip_serializing)]
    pub league: IgnoredAny,
    #[serde(skip_serializing)]
    pub living_city: IgnoredAny,
}

/// The groups or owners whose merges, by anyone, make up the city of the team and of the company.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Crowd {
    pub team: Vec<String>,
    pub company: Vec<String>,
}

impl Crowd {
    /// Everything to fetch, without groups inside other listed ones. The team's come first.
    pub fn groups(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut all: Vec<&String> = self.team.iter().chain(&self.company).collect();
        all.sort_by_key(|g| g.len());
        for group in all {
            if !within(group, &out) {
                out.push(group.clone());
            }
        }
        out.sort_by_key(|g| !self.team.iter().any(|t| within(t, std::slice::from_ref(g))));
        out
    }

    /// Writes what differs from `before` to the config file at `path`, and leaves the rest of the file as it is.
    pub fn save(&self, before: &Crowd, path: &Path) -> Result<(), String> {
        let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            text => text.map_err(|e| failed(&e))?,
        };
        let mut file: toml_edit::Document = text.parse().map_err(|e| failed(&e))?;
        for (key, old, new) in [
            ("team", &before.team, &self.team),
            ("company", &before.company, &self.company),
        ] {
            if old != new {
                file[key] = toml_edit::value(new.iter().collect::<toml_edit::Array>());
                // Older versions had it there.
                if let Some(old) = file
                    .get_mut("experiments")
                    .and_then(|e| e.as_table_like_mut())
                {
                    old.remove(key);
                }
            }
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| failed(&e))?;
        }
        std::fs::write(path, file.to_string()).map_err(|e| failed(&e))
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
    pub fn crowd(&self) -> Crowd {
        let pick =
            |new: &Vec<String>, old: &Vec<String>| if new.is_empty() { old } else { new }.clone();
        Crowd {
            team: pick(&self.team, &self.experiments.team),
            company: pick(&self.company, &self.experiments.company),
        }
    }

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
    fn settings_from_older_versions_do_nothing() {
        for flag in [true, false] {
            let text = format!(
                "[experiments]\nachievements = {flag}\nad_plane = {flag}\nai_factories = {flag}\ncinema = {flag}\nclickable_periods = {flag}\nday_and_night = {flag}\ndemolition_crew = {flag}\nhall_of_fame = {flag}\nleague = {flag}\nliving_city = {flag}"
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
                (e.ghost_town, "ghost_town"),
                (e.developer_profiles, "developer_profiles"),
                (e.district_wars, "district_wars"),
            ]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect::<Vec<_>>()
        };
        let default = Experiments::default();
        assert!(on(&default).is_empty());
        let enabled = parse("[experiments]\nghost_town = true").unwrap();
        assert_eq!(on(&enabled), ["ghost_town"]);
        let wire = serde_json::to_string(&enabled).unwrap();
        assert_eq!(serde_json::from_str::<Experiments>(&wire).unwrap(), enabled);
        let mixed = parse("[experiments]\nghost_town = false\ndistrict_wars = true").unwrap();
        assert_eq!(on(&mixed), ["district_wars"]);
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
        let crowd = Crowd {
            team: list(&["town/mill", "port"]),
            company: list(&["Town", "port", "townhall"]),
        };
        assert_eq!(crowd.groups(), ["port", "Town", "townhall"]);
        assert!(within("town/mill/a", &list(&["town"])));
        assert!(!within("townhall/a", &list(&["town"])));
    }

    #[test]
    fn the_team_and_company_can_be_where_older_versions_had_them() {
        let crowd = |text| toml::from_str::<Config>(text).unwrap().crowd();
        assert_eq!(crowd(""), Crowd::default());
        let old = crowd("[experiments]\nteam = [\"mill\"]\ncompany = [\"town\"]");
        assert_eq!(
            (&*old.team, &*old.company),
            (&["mill".into()][..], &["town".into()][..])
        );
        let both =
            crowd("team = [\"port\"]\n[experiments]\nteam = [\"mill\"]\ncompany = [\"town\"]");
        assert_eq!(
            (&*both.team, &*both.company),
            (&["port".into()][..], &["town".into()][..])
        );
    }

    #[test]
    fn saving_the_groups_keeps_the_rest_of_the_file() {
        let dir = std::env::temp_dir().join(format!("slop-meter-config-{}", std::process::id()));
        let path = dir.join("new/config.toml");
        let team = |name: &str| Crowd {
            team: vec![name.into()],
            ..Default::default()
        };
        team("mill").save(&Crowd::default(), &path).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "team = [\"mill\"]\n"
        );

        let text = "# Mine\ncity = \"London\" # rainy\n\n[experiments]\n# Fun\nghost_town = true\nteam = [\"mill\"]\ncompany = [\"town\"]\n";
        std::fs::write(&path, text).unwrap();
        let before = Config::load(&path).unwrap().crowd();
        let after = Crowd {
            team: vec!["port".into(), "a/\"b".into()],
            ..before.clone()
        };
        after.save(&before, &path).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!(config.crowd(), after);
        assert!(config.experiments.ghost_town && config.experiments.team.is_empty());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("# Mine\ncity = \"London\" # rainy\nteam = ["),
            "{text}"
        );
        assert!(
            text.contains("# Fun\nghost_town = true\ncompany = [\"town\"]"),
            "{text}"
        );

        std::fs::write(&path, "team = [").unwrap();
        assert!(after.save(&before, &path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "team = [");
        std::fs::remove_dir_all(dir).unwrap();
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
