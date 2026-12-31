//! The part of the agent that needs no screen: it fetches, remembers, and tells the window and the server what is new.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use jiff::{Timestamp, Zoned};

use crate::config::{Config, Crowd, Experiments};
use crate::forge::{Details, Forge};
use crate::stats::Dashboard;
use crate::store::Store;
use crate::sync::Plan;
use crate::weather::{self, Place, Point, Report, Weather};
use crate::{feed, mock, platform, sync};

/// Who shows the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Client {
    Window,
    Server,
}

pub enum Msg {
    Data {
        json: Arc<str>,
        lines: u64,
        mrs: usize,
    },
    /// Everyone's merges, as a line.
    Everyone(Arc<str>),
    /// What to remember, as JSON.
    Progress(Client, String),
    /// The user chose other groups.
    Crowd(Client, Crowd),
    Weather(Report),
}

impl Msg {
    /// What a client said.
    pub fn read(from: Client, line: &str) -> Option<Self> {
        if let Some(json) = feed::read_progress(line) {
            return Some(Msg::Progress(from, json.into()));
        }
        feed::read_crowd(line).map(|crowd| Msg::Crowd(from, crowd))
    }
}

/// Takes messages from the threads, which have to reach `Engine::handle`.
pub trait Post: Fn(Msg) + Clone + Send + 'static {}
impl<T: Fn(Msg) + Clone + Send + 'static> Post for T {}

/// Where to keep the files of `forge`.
pub fn dir(forge: Forge, made_up: bool) -> PathBuf {
    forge.dir(&if made_up {
        std::env::temp_dir().join("slop-meter-mock")
    } else {
        platform::data_dir()
    })
}

/// Creates `dir` and makes sure that only one agent uses it. The lock lasts as long as the file, which is `None` if
/// another one has it.
pub fn lock(dir: &Path) -> Result<Option<File>, String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Slop Meter couldn't create {}: {e}", dir.display()))?;
    let lock = File::create(dir.join("lock"))
        .map_err(|e| format!("Slop Meter couldn't write to {}: {e}", dir.display()))?;
    Ok(lock.try_lock().is_ok().then_some(lock))
}

/// The file that turns the weather at the computer's location on. It has the last known one.
pub fn location_file(dir: &Path) -> PathBuf {
    dir.join("location")
}

pub struct Engine<P> {
    forge: Forge,
    made_up: bool,
    dir: PathBuf,
    post: P,
    experiments: Experiments,
    crowd: Crowd,
    weather: Weather,
    data: Option<Arc<str>>,
    everyone: Option<Arc<str>>,
    clients: Vec<(Client, Sender<Arc<str>>)>,
    refresh: Sender<()>,
    group_sync: Option<GroupSync>,
    places: Sender<Option<Place>>,
}

impl<P: Post> Engine<P> {
    pub fn start(forge: Forge, made_up: bool, dir: PathBuf, config: &Config, post: P) -> Self {
        let mut crowd = config.crowd();
        if made_up {
            mock::rename_groups(&mut crowd);
        }
        let (refresh, refreshes) = channel();
        std::thread::spawn({
            let post = post.clone();
            let history = dir.join("history.json");
            move || {
                let publish = |store: &Store| publish(store, &post);
                if made_up {
                    mock::run(refreshes, publish)
                } else {
                    let plan = Plan::mine(forge, Details::default());
                    sync::run(plan, history, refreshes, publish)
                }
            }
        });
        let (places, placed) = channel();
        std::thread::spawn({
            let post = post.clone();
            move || {
                let report = |report| post(Msg::Weather(report));
                if made_up {
                    mock::weather(placed, report)
                } else {
                    weather::watch(placed, report)
                }
            }
        });
        let place = match &config.city {
            Some(city) => Some(Place::City(city.clone())),
            None => std::fs::read_to_string(location_file(&dir))
                .ok()
                .and_then(|text| Point::parse(&text))
                .map(Place::Point),
        };
        if place.is_some() {
            let _ = places.send(place);
        }
        let group_sync = GroupSync::start(forge, made_up, &dir, &crowd, &post, None);
        Engine {
            forge,
            made_up,
            dir,
            post,
            experiments: config.experiments.clone(),
            crowd,
            weather: Weather::default(),
            data: None,
            everyone: None,
            clients: Vec::new(),
            refresh,
            group_sync,
            places,
        }
    }

    fn progress_file(&self) -> PathBuf {
        self.dir.join("progress.json")
    }

    /// Sends everything that is known to `lines`, and then what changes. Replaces an earlier one.
    pub fn connect(&mut self, client: Client, lines: Sender<Arc<str>>) {
        self.disconnect(client);
        let progress = std::fs::read_to_string(self.progress_file()).unwrap_or_default();
        let known = [
            Some(feed::experiments_line(&self.experiments).into()),
            Some(feed::crowd_line(&self.crowd).into()),
            Some(feed::progress_line(progress.trim()).into()),
            self.data.clone(),
            self.everyone.clone(),
            Some(feed::weather_line(self.weather).into()),
        ];
        for line in known.into_iter().flatten() {
            let _ = lines.send(line);
        }
        self.clients.push((client, lines));
    }

    pub fn disconnect(&mut self, client: Client) {
        self.clients.retain(|(c, _)| *c != client);
    }

    /// Whether the first merges arrived.
    pub fn is_ready(&self) -> bool {
        self.data.is_some()
    }

    /// Sends a line to a client, if it is connected.
    pub fn tell(&self, client: Client, line: String) {
        if let Some((_, lines)) = self.clients.iter().find(|(c, _)| *c == client) {
            let _ = lines.send(line.into());
        }
    }

    /// Everyone but `from` hears about it.
    fn broadcast(&self, line: Arc<str>, from: Option<Client>) {
        for (client, lines) in &self.clients {
            if Some(*client) != from {
                let _ = lines.send(line.clone());
            }
        }
    }

    pub fn sync_now(&self) {
        let _ = self.refresh.send(());
        if let Some(groups) = &self.group_sync {
            let _ = groups.refresh.send(());
        }
    }

    /// Takes the weather from another place.
    pub fn locate(&self, place: Option<Place>) {
        let _ = self.places.send(place);
    }

    /// Fails with something that the user should know.
    pub fn handle(&mut self, msg: Msg) -> Result<(), String> {
        match msg {
            Msg::Data { json, .. } => {
                self.broadcast(json.clone(), None);
                self.data = Some(json);
            }
            Msg::Everyone(line) => {
                self.broadcast(line.clone(), None);
                self.everyone = Some(line);
            }
            Msg::Progress(from, json) => {
                self.broadcast(feed::progress_line(&json).into(), Some(from));
                if let Err(e) = std::fs::write(self.progress_file(), json) {
                    eprintln!("couldn't save the progress: {e}");
                }
            }
            Msg::Crowd(from, chosen) => {
                self.broadcast(feed::crowd_line(&chosen).into(), Some(from));
                let saved = if self.made_up {
                    Ok(())
                } else {
                    chosen.save(&self.crowd, &platform::config_file())
                };
                self.crowd = chosen;
                let old = self.group_sync.take();
                self.group_sync = GroupSync::start(
                    self.forge,
                    self.made_up,
                    &self.dir,
                    &self.crowd,
                    &self.post,
                    old,
                );
                saved.map_err(|e| format!("Slop Meter couldn't save your choice. {e}"))?;
            }
            Msg::Weather(Report::Weather(latest)) => {
                self.weather = latest;
                self.broadcast(feed::weather_line(latest).into(), None);
            }
            Msg::Weather(Report::UnknownCity(city)) => {
                return Err(format!(
                    "Slop Meter can't find the city \"{city}\" to get its weather. Try another spelling or a bigger city nearby in {}.",
                    platform::config_file().display()
                ));
            }
        }
        Ok(())
    }
}

/// The thread that fetches everyone's merges.
struct GroupSync {
    refresh: Sender<()>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl GroupSync {
    /// Takes over from `old`, which may be in the middle of a sync. Does nothing without groups.
    fn start(
        forge: Forge,
        made_up: bool,
        dir: &Path,
        crowd: &Crowd,
        post: &impl Post,
        old: Option<GroupSync>,
    ) -> Option<Self> {
        // Its thread only ends once nobody can ask it to refresh.
        let old = old.map(|GroupSync { stop, thread, .. }| {
            stop.store(true, Relaxed);
            thread
        });
        let groups = crowd.groups();
        if groups.is_empty() {
            return None;
        }
        let (refresh, refreshes) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let history = dir.join("everyone.json");
        let (awards, crowd) = (dir.join("hall-of-fame.json"), crowd.clone());
        let plan = Plan::groups(forge, groups, stop.clone());
        let post = post.clone();
        let thread = std::thread::spawn(move || {
            // Both write to the same file.
            if let Some(old) = old {
                let _ = old.join();
            }
            let publish = |store: &Store| {
                let mut store = store.clone();
                store.honors = crate::honors::archive(&awards, &crowd, &store, &Zoned::now());
                match serde_json::to_string(&store) {
                    Ok(json) => {
                        let line = feed::everyone_line(&json).into();
                        post(Msg::Everyone(line));
                    }
                    Err(e) => eprintln!("couldn't encode everyone's history: {e}"),
                }
            };
            if made_up {
                publish(&mock::everyone(Timestamp::now()))
            } else {
                sync::run(plan, history, refreshes, publish)
            }
        });
        Some(GroupSync {
            refresh,
            stop,
            thread,
        })
    }
}

fn publish(store: &Store, post: &impl Post) {
    let today = Dashboard::new(&store.mrs, store.covered_from, &Zoned::now(), None).day;
    match serde_json::to_string(store) {
        Ok(json) => post(Msg::Data {
            json: json.into(),
            lines: today.lines(),
            mrs: today.mrs,
        }),
        Err(e) => eprintln!("couldn't encode the history: {e}"),
    }
}
