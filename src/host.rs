//! Keeps the page up to date, in the window or for a browser.

use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use dioxus::prelude::*;
use jiff::{Timestamp, Zoned, civil::Date};
use tokio::sync::watch;

use crate::activity::{self, Activity};
use crate::ads::Ads;
use crate::config::within;
use crate::feed::{Input, crowd_line, progress_line};
use crate::forge::Forge;
use crate::goals::{Goals, Progress};
use crate::names::{self, Names};
use crate::stats::{Dashboard, Period};
use crate::ui::{Extras, OnGif, Page, Scope, Work};
use crate::wardrobe::{Kind, Reward};
use crate::weather::Daytime;
use crate::{mock, sites};

/// How often to look at the open MRs or PRs.
const WORK_INTERVAL: Duration = Duration::from_secs(2 * 60);
/// How often to look whether it is time to ask about repositories again.
const ACTIVITY_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Pause between questions about repositories.
const ACTIVITY_PAUSE: Duration = Duration::from_secs(3);
/// How long the fireworks take.
const PARTY: Duration = Duration::from_secs(12);

/// What the forge answered, so that a browser that connects again doesn't cause the same questions.
static ACTIVITY: LazyLock<Mutex<Activity>> = LazyLock::new(Mutex::default);
static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);

fn recall<T: Clone>(answers: &Mutex<T>) -> T {
    let answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
    answers.clone()
}

fn remember<T: Clone>(answers: &Mutex<T>, latest: &T) {
    *answers.lock().unwrap_or_else(PoisonError::into_inner) = latest.clone();
}

/// What differs between the window and a browser.
pub struct Shell {
    pub input: &'static Input,
    /// The day to show, or today.
    pub date: Signal<Option<Date>>,
    /// What to show first.
    pub start: (Scope, Period),
    /// Gets what is shown whenever that changes.
    pub onview: fn(Scope, Period),
    /// Opens an address.
    pub open: fn(&str),
    /// Sends a line to the agent.
    pub tell: fn(&str),
    /// Gets a finished GIF. Without it, GIFs go to the home folder.
    pub ongif: OnGif,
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

/// When anyone last changed the repositories in `wanted`, which has the host and their IDs.
fn use_activity(forge: Forge, wanted: Memo<Option<(String, Vec<String>)>>) -> Signal<Activity> {
    let mut activity = use_signal(|| recall(&ACTIVITY));
    use_resource(move || async move {
        let Some((host, ids)) = wanted() else { return };
        loop {
            let due = activity.peek().due(&ids, Timestamp::now().as_second());
            for batch in due.chunks(activity::BATCH) {
                let (server, asked) = (host.clone(), batch.to_vec());
                let fetch = move || activity::fetch(forge, &server, &asked);
                match tokio::task::spawn_blocking(fetch).await {
                    Ok(Ok(found)) => {
                        let now = Timestamp::now().as_second();
                        activity.write().learn(batch, &found, now);
                        remember(&ACTIVITY, &activity.peek());
                    }
                    Ok(Err(e)) => eprintln!("couldn't look for idle repositories: {e:?}"),
                    Err(e) => eprintln!("couldn't look for idle repositories: {e}"),
                }
                tokio::time::sleep(ACTIVITY_PAUSE).await;
            }
            tokio::time::sleep(ACTIVITY_INTERVAL).await;
        }
    });
    activity
}

/// The full names of the people in `wanted`, which has the host and their logins.
fn use_names(forge: Forge, wanted: Memo<Option<(String, BTreeSet<String>)>>) -> Signal<Names> {
    let mut names = use_signal(|| recall(&NAMES));
    use_resource(move || async move {
        let Some((host, logins)) = wanted() else {
            return;
        };
        loop {
            let unknown: Vec<_> = {
                let names = names.peek();
                let unknown = logins.iter().filter(|l| !names.contains_key(*l));
                unknown.cloned().collect()
            };
            if unknown.is_empty() {
                return;
            }
            for batch in unknown.chunks(names::BATCH) {
                let (server, asked) = (host.clone(), batch.to_vec());
                let fetch = move || names::fetch(forge, &server, &asked);
                match tokio::task::spawn_blocking(fetch).await {
                    Ok(Ok(found)) => {
                        names.write().extend(found);
                        remember(&NAMES, &names.peek());
                    }
                    Ok(Err(e)) => eprintln!("couldn't look up names: {e:?}"),
                    Err(e) => eprintln!("couldn't look up names: {e}"),
                }
                tokio::time::sleep(ACTIVITY_PAUSE).await;
            }
            tokio::time::sleep(ACTIVITY_INTERVAL).await;
        }
    });
    names
}

/// Gives the agent the progress to save.
fn save(progress: &Progress, tell: fn(&str)) {
    if let Ok(json) = serde_json::to_string(progress) {
        tell(&progress_line(&json));
    }
}

/// Uses hooks, so call it once from a component.
pub fn page(shell: Shell) -> Element {
    let Shell {
        input,
        date,
        start,
        onview,
        open,
        tell,
        ongif,
    } = shell;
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
    let mut now = use_signal(Zoned::now);
    let mut scope = use_signal(|| start.0);
    let mut period = use_signal(|| start.1);
    let mut party = use_signal(Vec::new);
    use_effect(move || onview(scope(), period()));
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

    let activity = use_activity(
        input.forge,
        use_memo(move || {
            let store = store.read();
            let host = store
                .host
                .clone()
                .filter(|_| experiments.read().ghost_town)?;
            let now = now.read().timestamp().as_second();
            Some((host, activity::candidates(&store.mrs, now)))
        }),
    );
    // Made-up history has no host.
    let activity = use_memo(move || {
        let store = store.read();
        if !experiments.read().ghost_town {
            Activity::default()
        } else if store.host.is_none() {
            mock::activity(&store)
        } else {
            activity()
        }
    });

    let names = use_names(
        input.forge,
        use_memo(move || {
            let store = everyone.read();
            let host = store.host.clone().filter(|_| experiments.read().ad_plane)?;
            let logins = store.mrs.iter().filter_map(|m| m.author.clone());
            Some((host, logins.collect()))
        }),
    );
    let ads = use_memo(move || {
        if !experiments.read().ad_plane {
            return None;
        }
        let (store, crowd) = (everyone.read(), crowd.read());
        let mrs = store.mrs.iter().filter(|m| match scope() {
            Scope::Mine => true,
            scope => within(&m.repo, scope.groups(&crowd)),
        });
        let now = now.read().timestamp().as_second();
        Some(if store.host.is_none() {
            Ads::new(mrs, &mock::names(), now)
        } else {
            Ads::new(mrs, &names.read(), now)
        })
    });

    let mut revision = use_signal(|| 0u64);
    let dashboard = use_memo(move || {
        let experiments = experiments.read();
        let crowd = crowd.read();
        let activity = activity.read();
        let mine = store.read();
        let groups = match scope() {
            Scope::Mine => {
                return Dashboard::new(&mine.mrs, mine.covered_from, &now.read(), date())
                    .with_dormant(&mine.mrs, None, &activity);
            }
            Scope::Team => &crowd.team,
            Scope::Company => &crowd.company,
        };
        let store = everyone.read();
        let mrs = store.mrs.iter().filter(|m| within(&m.repo, groups));
        let mrs: Vec<_> = mrs.cloned().collect();
        let mut dashboard = Dashboard::of_team(&mrs, store.covered_from, &now.read(), date())
            .with_dormant(&mine.mrs, Some(groups), &activity);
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
        Goals::new(&mine, now.date(), input.forge).with_career(
            &store.mrs,
            now.time_zone(),
            input.forge,
        )
    });
    use_effect(move || {
        let (goals, Some(mut latest)) = (goals.read(), progress()) else {
            return;
        };
        let new = latest.celebrate(&goals);
        if new.is_empty() {
            return;
        }
        save(&latest, tell);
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
            ads: ads(),
            daytime: Daytime::at(now.read().hour()),
            scopes: Scope::ALL.to_vec(),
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
            goals: match &*progress.read() {
                Some(progress) => goals().remembering(progress),
                None => goals(),
            },
            skin: progress.read().as_ref().map(|p| p.skin).unwrap_or_default(),
            outfit: progress
                .read()
                .as_ref()
                .map(|p| p.outfit.clone())
                .unwrap_or_default(),
            party: party(),
        }
    });
    rsx! {
        Page { dashboard: dashboard(), problem: problem(), host: host(), update: update(), oled: oled(), weather: weather(), forge: input.forge, extras: extras(), news: news(), ongif, start: start.1,
            onperiod: move |shown| period.set(shown),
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
                save(&latest, tell);
                progress.set(Some(latest));
            },
            onwear: move |(kind, reward): (Kind, Option<Reward>)| {
                let mut latest = progress().unwrap_or_default();
                match reward {
                    Some(reward) => latest.outfit.wear(reward),
                    None => latest.outfit.take_off(kind),
                }
                save(&latest, tell);
                progress.set(Some(latest));
            },
            onopen: move |path| {
                if let Some(host) = &store.peek().host {
                    open(&format!("https://{host}/{path}"));
                }
            }
        }
    }
}
