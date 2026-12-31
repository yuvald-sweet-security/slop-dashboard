//! What the agent tells a page, one line for each change. A window reads them from its stdin.

use std::sync::Arc;

use jiff::civil::Date;
use tokio::sync::watch::{self, Receiver, Sender};

use crate::changelog::{self, Release};
use crate::config::{Crowd, Experiments};
use crate::forge::Forge;
use crate::goals::Progress;
use crate::store::Store;
use crate::weather::Weather;

const SHOW: &str = "show ";
const UPDATE: &str = "update ";
const OLED: &str = "oled ";
const WEATHER: &str = "weather ";
const EXPERIMENTS: &str = "experiments ";
const EVERYONE: &str = "everyone ";
const PROGRESS: &str = "progress ";
const NEWS: &str = "news ";
const CROWD: &str = "crowd ";

/// The line that brings the window to the front with `date`, or today, in the main view.
pub fn show_line(date: Option<Date>) -> String {
    let date = date.map(|d| d.to_string()).unwrap_or_default();
    format!("{SHOW}{date}")
}

/// The line that offers a newer version.
pub fn update_line(version: &str) -> String {
    format!("{UPDATE}{version}")
}

/// The line that turns the protection against burn-in on or off.
pub fn oled_line(on: bool) -> String {
    format!("{OLED}{on}")
}

/// The line that changes the weather.
pub fn weather_line(weather: Weather) -> String {
    format!("{WEATHER}{}", weather.name())
}

/// The line that says which experiments are on.
pub fn experiments_line(experiments: &Experiments) -> String {
    let json = serde_json::to_string(experiments).unwrap_or_default();
    format!("{EXPERIMENTS}{json}")
}

/// The line with the groups of the team and the company. The window prints the same line when the user chooses.
pub fn crowd_line(crowd: &Crowd) -> String {
    let json = serde_json::to_string(crowd).unwrap_or_default();
    format!("{CROWD}{json}")
}

/// The groups from a `crowd_line`.
pub fn read_crowd(line: &str) -> Option<Crowd> {
    serde_json::from_str(line.strip_prefix(CROWD)?).ok()
}

/// The line with everyone's merges, as JSON.
pub fn everyone_line(json: &str) -> String {
    format!("{EVERYONE}{json}")
}

/// The line with the skin and what was celebrated, as JSON. The window prints the same line when that changes.
pub fn progress_line(json: &str) -> String {
    format!("{PROGRESS}{json}")
}

/// The line that says what is new since the version `seen`, which is empty if it isn't known.
pub fn news_line(seen: &str) -> String {
    format!("{NEWS}{seen}")
}

/// The JSON from a `progress_line`.
pub fn read_progress(line: &str) -> Option<&str> {
    line.strip_prefix(PROGRESS)
}

/// The latest values.
pub struct Input {
    pub forge: Forge,
    pub store: Receiver<Arc<Store>>,
    pub everyone: Receiver<Arc<Store>>,
    pub show: Receiver<Option<Date>>,
    pub update: Receiver<Option<String>>,
    pub oled: Receiver<bool>,
    pub weather: Receiver<Weather>,
    pub experiments: Receiver<Experiments>,
    pub crowd: Receiver<Crowd>,
    pub progress: Receiver<Option<Progress>>,
    pub news: Receiver<Vec<Release>>,
}

/// Fills an `Input` from lines.
pub struct Reader {
    store: Sender<Arc<Store>>,
    everyone: Sender<Arc<Store>>,
    show: Sender<Option<Date>>,
    update: Sender<Option<String>>,
    oled: Sender<bool>,
    weather: Sender<Weather>,
    experiments: Sender<Experiments>,
    crowd: Sender<Crowd>,
    progress: Sender<Option<Progress>>,
    news: Sender<Vec<Release>>,
}

pub fn feed(forge: Forge) -> (Reader, Input) {
    let (store_tx, store) = watch::channel(Arc::default());
    let (everyone_tx, everyone) = watch::channel(Arc::default());
    let (show_tx, show) = watch::channel(None);
    let (update_tx, update) = watch::channel(None);
    let (oled_tx, oled) = watch::channel(false);
    let (weather_tx, weather) = watch::channel(Weather::default());
    let (experiments_tx, experiments) = watch::channel(Experiments::default());
    let (crowd_tx, crowd) = watch::channel(Crowd::default());
    let (progress_tx, progress) = watch::channel(None);
    let (news_tx, news) = watch::channel(Vec::new());
    let reader = Reader {
        store: store_tx,
        everyone: everyone_tx,
        show: show_tx,
        update: update_tx,
        oled: oled_tx,
        weather: weather_tx,
        experiments: experiments_tx,
        crowd: crowd_tx,
        progress: progress_tx,
        news: news_tx,
    };
    let input = Input {
        forge,
        store,
        everyone,
        show,
        update,
        oled,
        weather,
        experiments,
        crowd,
        progress,
        news,
    };
    (reader, input)
}

impl Reader {
    pub fn read(&self, line: &str) {
        if let Some(date) = line.strip_prefix(SHOW) {
            let _ = self.show.send(date.parse().ok());
        } else if let Some(version) = line.strip_prefix(UPDATE) {
            let _ = self.update.send(Some(version.into()));
        } else if let Some(on) = line.strip_prefix(OLED) {
            let _ = self.oled.send(on == "true");
        } else if let Some(name) = line.strip_prefix(WEATHER) {
            let _ = self
                .weather
                .send(Weather::from_name(name).unwrap_or_default());
        } else if let Some(crowd) = read_crowd(line) {
            let _ = self.crowd.send(crowd);
        } else if let Some(seen) = line.strip_prefix(NEWS) {
            let _ = self.news.send(changelog::since(seen));
        } else if let Some(json) = line.strip_prefix(EXPERIMENTS) {
            let _ = self
                .experiments
                .send(serde_json::from_str(json).unwrap_or_default());
        } else if let Some(json) = line.strip_prefix(EVERYONE) {
            if let Ok(store) = serde_json::from_str(json) {
                let _ = self.everyone.send(Arc::new(store));
            }
        } else if let Some(json) = read_progress(line) {
            let _ = self
                .progress
                .send(Some(serde_json::from_str(json).unwrap_or_default()));
        } else if let Ok(store) = serde_json::from_str(line) {
            let _ = self.store.send(Arc::new(store));
        }
    }
}
