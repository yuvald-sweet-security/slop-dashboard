//! The window process. It reads the history from stdin, one JSON document per line.

use std::io::Write;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::{Config, WindowBuilder, use_window};
use dioxus::prelude::*;
use jiff::{Zoned, civil::Date};
use tokio::sync::watch;

use crate::changelog::{self, Release};
use crate::config::{Crowd, Experiments, within};
use crate::forge::Forge;
use crate::goals::{Goals, Progress};
use crate::stats::Dashboard;
use crate::store::Store;
use crate::ui::{CSS, Extras, IDLE_JS, Page, Scope, Work};
use crate::weather::{Daytime, Weather};
use crate::{mock, sites};

pub const FLAG: &str = "--window";
const SHOW: &str = "show ";
const UPDATE: &str = "update ";
const OLED: &str = "oled ";
const WEATHER: &str = "weather ";
const EXPERIMENTS: &str = "experiments ";
const EVERYONE: &str = "everyone ";
const PROGRESS: &str = "progress ";
const NEWS: &str = "news ";
const CROWD: &str = "crowd ";
/// How often to look at the open MRs or PRs.
const WORK_INTERVAL: Duration = Duration::from_secs(2 * 60);
/// How long the fireworks take.
const PARTY: Duration = Duration::from_secs(12);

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

struct Input {
    forge: Forge,
    store: watch::Receiver<Arc<Store>>,
    everyone: watch::Receiver<Arc<Store>>,
    show: watch::Receiver<Option<Date>>,
    update: watch::Receiver<Option<String>>,
    oled: watch::Receiver<bool>,
    weather: watch::Receiver<Weather>,
    experiments: watch::Receiver<Experiments>,
    crowd: watch::Receiver<Crowd>,
    progress: watch::Receiver<Option<Progress>>,
    news: watch::Receiver<Vec<Release>>,
}
static INPUT: OnceLock<Input> = OnceLock::new();

pub fn run(forge: Forge) -> ExitCode {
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
    let _ = INPUT.set(Input {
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
    });
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if let Some(date) = line.strip_prefix(SHOW) {
                let _ = show_tx.send(date.parse().ok());
            } else if let Some(version) = line.strip_prefix(UPDATE) {
                let _ = update_tx.send(Some(version.into()));
            } else if let Some(on) = line.strip_prefix(OLED) {
                let _ = oled_tx.send(on == "true");
            } else if let Some(name) = line.strip_prefix(WEATHER) {
                let _ = weather_tx.send(Weather::from_name(name).unwrap_or_default());
            } else if let Some(crowd) = read_crowd(&line) {
                let _ = crowd_tx.send(crowd);
            } else if let Some(seen) = line.strip_prefix(NEWS) {
                let _ = news_tx.send(changelog::since(seen));
            } else if let Some(json) = line.strip_prefix(EXPERIMENTS) {
                let _ = experiments_tx.send(serde_json::from_str(json).unwrap_or_default());
            } else if let Some(json) = line.strip_prefix(EVERYONE) {
                if let Ok(store) = serde_json::from_str(json) {
                    let _ = everyone_tx.send(Arc::new(store));
                }
            } else if let Some(json) = read_progress(&line) {
                let _ = progress_tx.send(Some(serde_json::from_str(json).unwrap_or_default()));
            } else if let Ok(store) = serde_json::from_str(&line) {
                let _ = store_tx.send(Arc::new(store));
            }
        }
        std::process::exit(0);
    });
    let window = WindowBuilder::new()
        .with_title("Slop Meter")
        .with_inner_size(LogicalSize::new(1280.0, 850.0))
        .with_min_inner_size(LogicalSize::new(860.0, 600.0));
    let mut config = Config::new()
        .with_window(window)
        .with_background_color((10, 13, 28, 255))
        .with_custom_head(format!("<style>{CSS}</style><script>{IDLE_JS}</script>"))
        .with_disable_context_menu(true);
    // Only macOS keeps the menu outside the window.
    if !cfg!(target_os = "macos") {
        config = config.with_menu(None);
    }
    LaunchBuilder::desktop().with_cfg(config).launch(App);
    ExitCode::SUCCESS
}

/// The latest value that came in.
fn use_latest<T: Clone + 'static>(input: &'static watch::Receiver<T>) -> Signal<T> {
    let mut latest = use_signal(|| input.borrow().clone());
    use_future(move || async move {
        let mut input = input.clone();
        loop {
            let value = input.borrow_and_update().clone();
            latest.set(value);
            if input.changed().await.is_err() {
                return;
            }
        }
    });
    latest
}

/// The open work on `host`, as long as there is one. Without a host in it, `Some` stands for made-up work.
fn use_work(forge: Forge, host: Memo<Option<Option<String>>>) -> Signal<Option<Work>> {
    let mut work = use_signal(|| None);
    use_resource(move || async move {
        let host = match host() {
            None => return work.set(None),
            Some(None) => {
                let sites = mock::sites();
                return work.set(Some(Work { sites, note: None }));
            }
            Some(Some(host)) => host,
        };
        let mut latest = Work {
            sites: Vec::new(),
            note: Some("Checking open work…"),
        };
        loop {
            work.set(Some(latest.clone()));
            let (server, known) = (host.clone(), latest.sites.clone());
            let fetch = move || sites::fetch(forge, &server, &known);
            match tokio::task::spawn_blocking(fetch).await {
                Ok(Ok(sites)) => {
                    let note = sites.is_empty().then_some("No open work");
                    latest = Work { sites, note };
                }
                _ => latest.note = Some("Couldn't refresh open work"),
            }
            work.set(Some(latest.clone()));
            tokio::time::sleep(WORK_INTERVAL).await;
        }
    });
    work
}

/// Gives the agent the progress to save.
fn save(progress: &Progress) {
    if let Ok(json) = serde_json::to_string(progress) {
        tell(&progress_line(&json));
    }
}

/// Sends a line to the agent.
fn tell(line: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

#[component]
fn App() -> Element {
    let input = INPUT.get().expect("set before launch");
    let store = use_latest(&input.store);
    let everyone = use_latest(&input.everyone);
    let update = use_latest(&input.update);
    let oled = use_latest(&input.oled);
    let weather = use_latest(&input.weather);
    let experiments = use_latest(&input.experiments);
    let mut news = use_latest(&input.news);
    let mut crowd = use_latest(&input.crowd);
    let mut known_groups = use_signal(|| None::<Vec<String>>);
    let mut progress = use_latest(&input.progress);
    let mut date = use_signal(|| *input.show.borrow());
    let mut now = use_signal(Zoned::now);
    let mut scope = use_signal(Scope::default);
    let mut party = use_signal(Vec::new);
    let window = use_window();

    use_future(move || {
        let window = window.clone();
        async move {
            let mut requests = input.show.clone();
            while requests.changed().await.is_ok() {
                let requested = *requests.borrow_and_update();
                date.set(requested);
                window.set_minimized(false);
                window.set_focus();
            }
        }
    });
    // A new day starts even when nothing is merged.
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let current = Zoned::now();
            let light = |time: &Zoned| Daytime::at(time.hour());
            let changed = {
                let known = now.peek();
                current.date() != known.date() || light(&current) != light(&known)
            };
            if changed {
                now.set(current);
            }
        }
    });

    let mut revision = use_signal(|| 0u64);
    let dashboard = use_memo(move || {
        let experiments = experiments.read();
        let crowd = crowd.read();
        let groups = match scope() {
            Scope::Mine => {
                let store = store.read();
                return Dashboard::new(&store.mrs, store.covered_from, &now.read(), date())
                    .with_dormant(&store.mrs, experiments.ghost_town);
            }
            Scope::Team => &crowd.team,
            Scope::Company => &crowd.company,
        };
        let store = everyone.read();
        let mrs = store.mrs.iter().filter(|m| within(&m.repo, groups));
        let mrs: Vec<_> = mrs.cloned().collect();
        let mut dashboard = Dashboard::of_team(&mrs, store.covered_from, &now.read(), date())
            .with_dormant(&mrs, experiments.ghost_town);
        if (experiments.team_management || experiments.company_hq)
            && scope() == Scope::Company
            && store.synced_to.is_some()
        {
            let _ = revision();
            dashboard.office = Some(crate::teams::Office::load(
                input.forge.dir(&crate::platform::data_dir()),
                store.host.as_deref(),
                groups,
                &mrs,
            ));
        }
        dashboard
    });
    let goals = use_memo(move || {
        let (store, now) = (store.read(), now.read());
        let mine = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        Goals::new(&mine, now.date(), input.forge)
    });
    use_effect(move || {
        let (goals, Some(mut latest)) = (goals.read(), progress()) else {
            return;
        };
        let new = latest.celebrate(&goals);
        if new.is_empty() {
            return;
        }
        save(&latest);
        progress.set(Some(latest));
        party.set(new);
        spawn(async move {
            tokio::time::sleep(PARTY).await;
            party.set(Vec::new());
        });
    });
    let problem = use_memo(move || match scope() {
        Scope::Mine => store.read().problem.clone(),
        _ => everyone.read().problem.clone(),
    });
    let host = use_memo(move || store.read().host.clone());
    let work = use_work(
        input.forge,
        use_memo(move || {
            let store = store.read();
            // Made-up history has no host.
            let known = store.host.is_some() || store.synced_to.is_some();
            (date().is_none() && known).then(|| store.host.clone())
        }),
    );
    let extras = use_memo(move || {
        let experiments = experiments.read();
        Extras {
            work: work(),
            developer_profiles: experiments.developer_profiles,
            district_wars: experiments.district_wars,
            company_hq: experiments.company_hq,
            honors: everyone
                .read()
                .honors
                .iter()
                .filter(|m| m.company == (scope() == Scope::Company))
                .cloned()
                .collect(),
            ghost_town: experiments.ghost_town,
            daytime: Daytime::at(now.read().hour()),
            scopes: vec![Scope::Mine, Scope::Team, Scope::Company],
            loading: {
                let store = if scope() == Scope::Mine {
                    store
                } else {
                    everyone
                };
                let store = store.read();
                store.synced_to.is_none() && store.problem.is_none()
            },
            crowd: crowd(),
            known_groups: known_groups(),
            scope: scope(),
            goals: goals(),
            skin: progress.read().as_ref().map(|p| p.skin).unwrap_or_default(),
            party: party(),
        }
    });
    rsx! {
        Page { dashboard: dashboard(), problem: problem(), host: host(), update: update(), oled: oled(), weather: weather(), forge: input.forge, extras: extras(), news: news(),
            onnews: move |_| news.set(Vec::new()),
            onteams:move |_|revision+=1,
            onscope: move |chosen| scope.set(chosen),
            onlist: move |_| {
                let (host, made_up) = {
                    let store = store.peek();
                    // Before the first sync there is no host either.
                    (store.host.clone(), store.host.is_none() && store.synced_to.is_some())
                };
                async move {
                    let list = move || {
                        if made_up {
                            return mock::groups();
                        }
                        let host = host.map_or_else(|| input.forge.host(), Ok);
                        host.and_then(|host| input.forge.groups(&host))
                            .unwrap_or_else(|e| {
                                eprintln!("couldn't list the groups: {e:?}");
                                Vec::new()
                            })
                    };
                    let found = tokio::task::spawn_blocking(list).await;
                    known_groups.set(Some(found.unwrap_or_default()));
                }
            },
            onjoin: move |(chosen, groups): (Scope, Vec<String>)| {
                let mut latest = crowd();
                match chosen {
                    Scope::Mine => return,
                    Scope::Team => latest.team = groups,
                    Scope::Company => latest.company = groups,
                }
                tell(&crowd_line(&latest));
                crowd.set(latest);
                scope.set(chosen);
            },
            onskin: move |skin| {
                let mut latest = progress().unwrap_or_default();
                latest.skin = skin;
                save(&latest);
                progress.set(Some(latest));
            },
            onopen: move |path| {
                if let Some(host) = &store.peek().host {
                    let _ = webbrowser::open(&format!("https://{host}/{path}"));
                }
            }
        }
    }
}
