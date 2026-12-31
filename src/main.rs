#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use jiff::{Zoned, civil::Date};
use slop_meter::server::{self, Url};
#[cfg(feature = "desktop")]
use slop_meter::{agent, agent::Mode, window};
use slop_meter::{config::Config, forge::Forge, platform};

const USAGE: &str = "usage: slop-meter [--gitlab | --github] [--date YYYY-MM-DD] [--mock | --background]
       slop-meter --serve [--headless] [--lan] [--port PORT] [--url URL] [--gitlab | --github] [--mock]";

#[derive(Default)]
struct Args {
    forge: Option<Forge>,
    date: Option<Date>,
    mock: bool,
    background: bool,
    window: bool,
    serve: bool,
    headless: bool,
    options: server::Options,
}

/// `None` asks for help.
fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut out = Args::default();
    // The first one that only makes sense with `--serve`.
    let mut serving = None;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "--headless" | "--lan" | "--port" | "--url") {
            serving.get_or_insert(arg.clone());
        }
        match arg.as_str() {
            "--window" => out.window = true,
            "--gitlab" => out.forge = Some(Forge::GitLab),
            "--github" => out.forge = Some(Forge::GitHub),
            "--background" => out.background = true,
            "--mock" => out.mock = true,
            "--date" => match args.next().and_then(|d| d.parse::<Date>().ok()) {
                Some(d) if d <= Zoned::now().date() => out.date = Some(d),
                _ => return Err("--date needs a day up to today, like 2026-12-21".into()),
            },
            "--serve" => out.serve = true,
            "--headless" => out.headless = true,
            "--lan" => out.options.lan = true,
            "--port" => match args.next().and_then(|p| p.parse().ok()) {
                Some(port) if port != 0 => out.options.port = Some(port),
                _ => return Err("--port needs a number, like 7567".into()),
            },
            "--url" => match args.next().as_deref().and_then(Url::parse) {
                Some(url) => out.options.url = Some(url),
                None => {
                    return Err(
                        "--url needs an address without a path, like https://slop.example.com"
                            .into(),
                    );
                }
            },
            "--help" | "-h" => return Ok(None),
            _ => return Err(format!("unknown argument: {arg}\n{USAGE}")),
        }
    }
    match serving {
        Some(arg) if !out.serve => Err(format!("{arg} needs --serve")),
        _ => Ok(Some(out)),
    }
}

fn main() -> ExitCode {
    let args = match parse(std::env::args().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    #[cfg(feature = "desktop")]
    if args.window {
        return window::run(args.forge.unwrap_or_default());
    }
    if args.serve {
        platform::use_terminal();
    }
    let config = match Config::load(&platform::config_file()) {
        Ok(config) => config,
        Err(e) => {
            let message = format!("Slop Meter can't use its config file. {e}");
            if args.headless {
                eprintln!("{message}");
            } else {
                platform::alert(&message);
            }
            return ExitCode::from(2);
        }
    };
    let forge = args.forge.unwrap_or(config.forge);
    if args.headless {
        return server::run(forge, args.mock, &config, args.options);
    }
    #[cfg(feature = "desktop")]
    {
        let mode = match args {
            Args { mock: true, .. } => Mode::Mock,
            Args {
                background: true, ..
            } => Mode::Background,
            _ => Mode::Open,
        };
        agent::run(
            forge,
            mode,
            args.date,
            config,
            args.serve.then_some(args.options),
        )
    }
    #[cfg(not(feature = "desktop"))]
    {
        eprintln!("This build only has the server. Start it with --serve --headless.");
        ExitCode::from(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Option<Args>, String> {
        parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn nothing_is_served_without_being_asked() {
        assert!(!args("").unwrap().unwrap().serve);
        let local = args("--serve").unwrap().unwrap();
        assert!(local.serve && !local.options.lan && !local.headless);
        assert!(
            args("--serve --lan --headless")
                .unwrap()
                .unwrap()
                .options
                .lan
        );
        for line in ["--lan", "--headless", "--port 80", "--url http://a.example"] {
            assert!(args(line).is_err(), "{line}");
        }
        for line in [
            "--serve --port 0",
            "--serve --port x",
            "--serve --url a.example",
        ] {
            assert!(args(line).is_err(), "{line}");
        }
    }
}
