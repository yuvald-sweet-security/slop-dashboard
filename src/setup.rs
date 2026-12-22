//! What to tell the user when `glab` or `gh` isn't ready to use.

use crate::forge::{Forge, Problem};
use crate::platform;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Text(String),
    Command(String),
    /// Text and address.
    Link(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub title: String,
    pub steps: Vec<Step>,
}

impl Guide {
    /// Only for problems the user can fix by setting something up. `host` is the server to log in to, if known.
    pub fn new(problem: &Problem, forge: Forge, host: Option<&str>) -> Option<Self> {
        let cli = forge.cli();
        let text = |s: &str| Step::Text(s.into());
        let mut steps = Vec::new();
        let title = match problem {
            Problem::Other(_) => return None,
            Problem::NoCli => {
                steps.push(Step::Text(format!(
                    "Slop Meter reads your merges through {cli}. Install it and log in:"
                )));
                steps.push(install(forge));
                steps.push(login(forge, None));
                if cfg!(windows) {
                    steps.push(text("Then quit Slop Meter and start it again."));
                }
                format!("{cli} isn't installed")
            }
            Problem::LoggedOut => {
                steps.push(Step::Text(format!(
                    "Slop Meter reads your merges through {cli}. Log in to {}:",
                    host.unwrap_or("your server")
                )));
                steps.push(login(forge, host));
                format!("{cli} isn't logged in")
            }
        };
        if forge == Forge::GitLab {
            steps.push(text("Your GitLab is on another server? Choose it first:"));
            steps.push(Step::Command(
                "glab config set -g host gitlab.example.com".into(),
            ));
            steps.push(Step::Text(format!(
                "You use GitHub? Put this in {} and start Slop Meter again:",
                platform::config_file().display()
            )));
            steps.push(Step::Command("forge = \"github\"".into()));
        }
        Some(Guide { title, steps })
    }
}

fn install(forge: Forge) -> Step {
    let (winget, url) = match forge {
        Forge::GitLab => (
            "GLab.GLab",
            "https://gitlab.com/gitlab-org/cli#installation",
        ),
        Forge::GitHub => ("GitHub.cli", "https://cli.github.com"),
    };
    let cli = forge.cli();
    if cfg!(target_os = "macos") {
        Step::Command(format!("brew install {cli}"))
    } else if cfg!(windows) {
        Step::Command(format!("winget install {winget}"))
    } else {
        Step::Link(format!("How to install {cli}"), url.into())
    }
}

fn login(forge: Forge, host: Option<&str>) -> Step {
    Step::Command(match (forge, host) {
        (Forge::GitLab, Some(host)) => format!("glab auth login --hostname {host}"),
        _ => format!("{} auth login", forge.cli()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(problem: Problem, forge: Forge, host: Option<&str>) -> Vec<String> {
        let steps = Guide::new(&problem, forge, host).unwrap().steps;
        steps
            .into_iter()
            .filter_map(|s| match s {
                Step::Command(c) => Some(c),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_login_command_names_the_server() {
        let commands = commands(Problem::LoggedOut, Forge::GitLab, Some("git.example"));
        assert_eq!(commands[0], "glab auth login --hostname git.example");
    }

    #[test]
    fn github_users_only_see_gh() {
        for problem in [Problem::NoCli, Problem::LoggedOut] {
            let commands = commands(problem, Forge::GitHub, Some("github.com"));
            assert_eq!(commands.last().unwrap(), "gh auth login");
            assert!(commands.iter().all(|c| !c.contains("glab")));
        }
    }

    #[test]
    fn other_problems_need_no_guide() {
        let problem = Problem::Other("timed out".into());
        assert_eq!(Guide::new(&problem, Forge::GitLab, None), None);
    }
}
