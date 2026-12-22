#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use jiff::{Zoned, civil::Date};
use slop_meter::{agent, agent::Mode, config::Config, forge::Forge, platform, window};

const USAGE: &str =
    "usage: slop-meter [--gitlab | --github] [--date YYYY-MM-DD] [--mock | --background]";

fn main() -> ExitCode {
    let (mut forge, mut mode, mut date) = (None, Mode::Open, None);
    let mut window = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            window::FLAG => window = true,
            "--gitlab" => forge = Some(Forge::GitLab),
            "--github" => forge = Some(Forge::GitHub),
            agent::BACKGROUND_FLAG => mode = Mode::Background,
            "--mock" => mode = Mode::Mock,
            "--date" => match args.next().and_then(|d| d.parse::<Date>().ok()) {
                Some(d) if d <= Zoned::now().date() => date = Some(d),
                _ => {
                    eprintln!("--date needs a day up to today, like 2026-12-21");
                    return ExitCode::from(2);
                }
            },
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("unknown argument: {arg}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let forge = match forge.map_or_else(
        || Config::load(&platform::config_file()).map(|config| config.forge),
        Ok,
    ) {
        Ok(forge) => forge,
        Err(e) => {
            platform::alert(&format!("Slop Meter can't use its config file. {e}"));
            return ExitCode::from(2);
        }
    };
    if window {
        return window::run(forge);
    }
    agent::run(forge, mode, date)
}
