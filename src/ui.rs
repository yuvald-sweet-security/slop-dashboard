//! The dashboard page. It only depends on its props, so it renders the same outside the desktop window.

mod cinema;
mod demolition;
mod ghosts;
mod hall;
mod hq;
mod join;
mod league;
mod news;
mod plane;
mod plans;
mod profiles;
mod sites;
mod wardrobe;
mod wars;

use std::collections::HashMap;
use std::time::Duration;

use dioxus::prelude::*;

use crate::changelog::Release;
use crate::city::{Building, COLORS, Car, City, H, Look, Tower, W};
use crate::config::Crowd;
use crate::forge::{Forge, Problem};
use crate::goals::{Goal, Goals, Skin};
use crate::league::top_authors;
use crate::setup::{Guide, Step};
use crate::sites::{Site, State};
use crate::stats::{Dashboard, Groups, Mr, Period, Row, Slice, Summary, full};
use crate::update;
use crate::wardrobe::{Kind, Outfit, Reward};
use crate::weather::{Daytime, Weather};

pub use cinema::OnGif;
pub use sites::Work;

pub const CSS: &str = include_str!("style.css");
/// Gives the document the class `idle` while nobody uses the window.
pub const IDLE_JS: &str = include_str!("idle.js");

#[derive(Clone, PartialEq)]
struct Tip {
    x: f64,
    y: f64,
    text: String,
}

/// Where each firework bursts, in percent of the stage, its color, and its delay in seconds.
const BURSTS: [(u8, u8, &str, f32); 10] = [
    (84, 30, "#ff6f8f", 0.0),
    (24, 34, "#ffd894", 0.5),
    (92, 18, "#6fb1ff", 1.0),
    (36, 20, "#7be0b4", 1.6),
    (76, 16, "#ffd894", 2.1),
    (14, 22, "#ff8fc0", 2.6),
    (88, 38, "#7be0b4", 3.1),
    (44, 30, "#6fb1ff", 0.9),
    (80, 24, "#ff8fc0", 1.4),
    (30, 14, "#ff6f8f", 2.4),
];

/// How far the new floor of a draft rises above a roof, for each unit of half its width.
const FLOORS: f64 = 17.0 / 34.0;

/// Whose merges to show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    #[default]
    Mine,
    Team,
    Company,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Mine, Scope::Team, Scope::Company];

    pub fn name(self) -> &'static str {
        match self {
            Scope::Mine => "Mine",
            Scope::Team => "Team",
            Scope::Company => "Company",
        }
    }

    pub fn groups(self, crowd: &Crowd) -> &[String] {
        match self {
            Scope::Mine => &[],
            Scope::Team => &crowd.team,
            Scope::Company => &crowd.company,
        }
    }
}

/// What the page can show on top of the merges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    pub honors: Vec<crate::honors::Month>,
    /// The user's open MRs or PRs. Only their own city shows them.
    pub work: Option<Work>,
    pub developer_profiles: bool,
    pub district_wars: bool,
    pub company_hq: bool,
    pub ghost_town: bool,
    /// What the plane advertises, if there is one.
    pub ads: Option<crate::ads::Ads>,
    pub daytime: Daytime,
    /// The ones to choose from. Empty without a choice.
    pub scopes: Vec<Scope>,
    pub scope: Scope,
    /// The merges of the scope are still on their way for the first time.
    pub loading: bool,
    /// The team and the company need setting up while they have no groups.
    pub crowd: Crowd,
    /// The groups that the user is in, once `onlist` asked for them.
    pub known_groups: Option<Vec<String>>,
    pub goals: Goals,
    pub skin: Skin,
    pub outfit: Outfit,
    /// Goals that were just reached.
    pub party: Vec<&'static str>,
}

/// `onopen` gets the path of the repository or merge that was clicked.
#[component]
pub fn Page(
    dashboard: ReadSignal<Dashboard>,
    problem: Option<Problem>,
    host: Option<String>,
    /// A newer version that is out.
    update: Option<String>,
    /// Move and dim the page, so that it doesn't burn in.
    oled: bool,
    weather: Weather,
    forge: Forge,
    #[props(default)] extras: Extras,
    /// What the last update brought, until `onnews`.
    #[props(default)]
    news: Vec<Release>,
    #[props(default)] onnews: EventHandler<()>,
    onopen: EventHandler<String>,
    #[props(default)] onteams: EventHandler<()>,
    #[props(default)] onscope: EventHandler<Scope>,
    #[props(default)] onlist: EventHandler<()>,
    /// Gets the groups that the user chose for the team or the company.
    #[props(default)]
    onjoin: EventHandler<(Scope, Vec<String>)>,
    #[props(default)] onskin: EventHandler<Skin>,
    /// Without a reward, that kind comes off.
    #[props(default)]
    onwear: EventHandler<(Kind, Option<Reward>)>,
    /// The period to show first.
    #[props(default)]
    start: Period,
    /// Gets the period whenever another one is shown.
    #[props(default)]
    onperiod: EventHandler<Period>,
    #[props(default)] ongif: OnGif,
) -> Element {
    let mut table = use_signal(|| false);
    let mut joining = use_signal(|| None::<Scope>);
    // With the name of who was clicked, if any.
    let mut standings = use_signal(|| None::<Option<String>>);
    let profiles = extras.developer_profiles && extras.scope != Scope::Mine;
    let mut editing = use_signal(|| None::<Option<usize>>);
    let mut hall_open = use_signal(|| false);
    let hall = extras.scope != Scope::Mine;
    let mut war_open = use_signal(|| false);
    let wars = extras.district_wars && extras.scope == Scope::Company;
    let mut cinema_open = use_signal(|| false);
    let mut goals_open = use_signal(|| false);
    let mut period = use_signal(|| start);
    use_effect(move || onperiod.call(period()));
    let d = dashboard.read();
    let shown = d.summary(period());
    let when = d.names.when(period());
    let mut toggle = move |p| period.set(if period() == p { Period::Day } else { p });
    let work = extras.work.filter(|_| extras.scope == Scope::Mine);
    let standings_enabled = extras.scope != Scope::Mine;
    let league = standings_enabled || profiles;
    // Nothing has arrived yet, so an empty city would be wrong.
    let waiting = extras.loading && shown.mrs == 0;
    let guide = problem
        .as_ref()
        .and_then(|p| Guide::new(p, forge, host.as_deref()));
    rsx! {
        if oled {
            div { class: "oled" }
        }
        div { class: "stage", "data-weather": weather.name(),
            "data-daytime": extras.daytime.name(),
            "data-waiting": waiting.then_some("true"),
            "data-skin": (extras.skin != Skin::Plain).then(|| extras.skin.name()),
            Sky { weather, daytime: extras.daytime }
            if let Some(ads) = extras.ads {
                plane::Plane { ads }
            }
            if !extras.party.is_empty() {
                for (i , (x , y , color , delay)) in BURSTS.iter().enumerate() {
                    div { key: "{i}", class: "burst", style: "left:{x}%;top:{y}%;color:{color};animation-delay:{delay}s" }
                }
            }
            Scene { outfit: extras.outfit.clone(), dashboard, period, waiting, show_hq:extras.company_hq,wars,hall,onfloor:move |f|match f{
                    hq::Floor::Wars=>war_open.set(true),hq::Floor::Hall=>hall_open.set(true),hq::Floor::Team(i)=>editing.set(Some(Some(i)))}, league, onperson: move |name| standings.set(Some(Some(name))), sites: work.as_ref().map(|w| w.sites.clone()).unwrap_or_default(), daylight: extras.daytime == Daytime::Day, crowd: extras.scope != Scope::Mine, forge, onopen }
            if weather == Weather::Fog {
                div { class: "mist" }
                div { class: "mist far" }
            }
            div { class: "signs",
                div {
                    Ticker { value: shown.lines() }
                    p { if shown.lines() == 1 { "line" } else { "lines" } " of slop {when}" }
                }
                hgroup {
                    h1 { "Slop city" }
                    if !extras.scopes.is_empty() {
                        nav {
                            for scope in extras.scopes.iter().copied() {
                                {
                                    let unset = scope != Scope::Mine && scope.groups(&extras.crowd).is_empty();
                                    let ask = unset || scope != Scope::Mine && scope == extras.scope;
                                    rsx! {
                                        button { key: "{scope.name()}", "aria-pressed": pressed(scope == extras.scope),
                                            onclick: move |_| if ask {
                                                joining.set(Some(scope));
                                                onlist.call(());
                                            } else {
                                                onscope.call(scope);
                                            },
                                            {scope.name()}
                                            if unset { small { "Set up" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if waiting {
                        p { class: "loading first", role: "status", "Building your city…"
                            small { "Fetching merges for the first time takes a few minutes." }
                        }
                    } else if extras.loading {
                        p { class: "loading", role: "status", "Fetching more merges…" }
                    }
                    if period() != Period::Day {
                        button { class: "back", onclick: move |_| period.set(Period::Day), {back(&d.names.day)} }
                    }
                    if !extras.party.is_empty() {
                        p { class: "party", role: "status", {announce(&extras.party)} }
                    }
                }
                div {
                    Ticker { value: shown.mrs as u64 }
                    p { "{merged(forge, shown.mrs)} {when}" }
                }
            }
            if let Some(guide) = guide {
                Setup { guide }
            }
        }
        main {
            div { class: "legend",
                for (name , color) in d.groups.legend() {
                    span { i { style: "background:{COLORS[color]}" } "{name}" }
                }
                if let Some(Problem::Other(message)) = problem {
                    strong { "{message}" }
                }
            }
            div { class: "cards",
                Card { title: d.names.week.clone(), now: d.week.clone(), groups: d.groups.clone(), forge,
                    pressed: period() == Period::Week, onclick: move |_| toggle(Period::Week) }
                Card { title: d.names.month.clone(), now: d.month.clone(), groups: d.groups.clone(), forge,
                    pressed: period() == Period::Month, onclick: move |_| toggle(Period::Month) }
            }
        }
        if let (Some(focus),Some(office))=(editing(),&d.office){
            hq::Manager{office:office.clone(),focus,onclose:move |_|editing.set(None),onsaved:move |_|{editing.set(None);onteams.call(());}}
        }
        footer {
            if d.office.is_some(){button{onclick:move |_|editing.set(Some(None)),"Teams"}}
            if profiles {button {onclick:move |_|standings.set(Some(Some(String::new()))), "Profiles"}}
            if hall {button {onclick:move |_|hall_open.set(true), "Hall of Fame"}}
            if wars {button {onclick:move |_|war_open.set(true), "District Wars"}}
            if let Some(work) = work {
                sites::SiteList { work, forge, onopen }
            }
            if let Some(version) = update {
                a { href: update::PAGE, "Get Slop Meter {version}" }
            }
            if standings_enabled {
                button { "aria-label": "League", onclick: move |_| standings.set(Some(None)),
                    svg { view_box: "0 0 18 18",
                        path { d: "M1.5 15.5v-5h5v-7h5v5h5v7zM6.5 10.5v5M11.5 8.5v7" }
                    }
                }
            }
            button { "aria-label": "Cinema", onclick: move |_| cinema_open.set(true),
                svg { view_box: "0 0 18 18",
                    rect { x: "1.5", y: "3", width: "15", height: "12", rx: "2" }
                    path { d: "M7.3 6.2v5.6l4.6-2.8z" }
                }
            }
            button { "aria-label": "Goals", onclick: move |_| goals_open.set(true),
                svg { view_box: "0 0 18 18",
                    path { d: "M5.5 2.5h7v5a3.5 3.5 0 0 1-7 0zM5.5 4h-3c0 2.6 1 4 3.2 4.2M12.5 4h3c0 2.6-1 4-3.2 4.2M9 11v3.5M5.8 15.5h6.4" }
                }
            }
            button { "aria-label": "Table", onclick: move |_| table.set(true),
                svg { view_box: "0 0 18 18",
                    rect { x: "1.5", y: "2.5", width: "15", height: "13", rx: "2" }
                    path { d: "M1.5 7h15M1.5 11.2h15M7 7v8.5" }
                }
            }
        }
        if let Some(selected) = standings().filter(|_| league) {
            if profiles && selected.is_some() {profiles::Profiles{dashboard,name:selected.unwrap_or_default(),onclose:move |_|standings.set(None)}} else { league::Standings { dashboard, selected, onclose: move |_| standings.set(None) } }
        }
        if cinema_open() {
            cinema::Cinema { dashboard, initial: period(), ongif, onclose: move |_| cinema_open.set(false) }
        }
        if hall && hall_open(){hall::Gallery{dashboard,archive:extras.honors,onclose:move |_|hall_open.set(false)}}
        if wars && war_open(){wars::Map{dashboard,onclose:move |_|war_open.set(false)}}
        if table() {
            Numbers { dashboard, forge, onclose: move |_| table.set(false) }
        }
        if goals_open() {
            GoalList { goals: extras.goals, skin: extras.skin, onskin, outfit: extras.outfit, onwear, onclose: move |_| goals_open.set(false) }
        }
        if let Some(scope) = joining() {
            join::Join { key: "{scope.name()}", scope, current: scope.groups(&extras.crowd).to_vec(), known: extras.known_groups, forge,
                onclose: move |_| joining.set(None),
                onsave: move |groups| {
                    joining.set(None);
                    onjoin.call((scope, groups));
                }
            }
        }
        if !news.is_empty() {
            news::News { releases: news, onclose: onnews }
        }
    }
}

fn pressed(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

fn announce(goals: &[&str]) -> String {
    match goals {
        [_, _, _, ..] => format!("{} goals reached", goals.len()),
        _ => goals.join(", "),
    }
}

fn back(day: &str) -> String {
    let day = if day == "Today" { "today" } else { day };
    format!("Back to {day}")
}

/// What is behind the city.
#[component]
fn Sky(weather: Weather, daytime: Daytime) -> Element {
    use Weather::*;
    let night = daytime == Daytime::Night;
    rsx! {
        if matches!(weather, Clear | Fair) && !night {
            div { class: "sun" }
        }
        if matches!(weather, Clear | Fair) && night {
            div { class: "stars" }
            div { class: "stars far" }
            div { class: "moon" }
        }
        if matches!(weather, Fair | Cloudy | Storm) {
            div { class: "clouds" }
        }
        if matches!(weather, Cloudy | Storm) {
            div { class: "clouds far" }
        }
        if weather == Storm {
            div { class: "flash" }
        }
        if matches!(weather, Rain | Downpour | Storm) {
            div { class: "rain" }
        }
        if matches!(weather, Drizzle | Rain | Downpour | Storm) {
            div { class: "rain far" }
        }
        if weather == Snow {
            div { class: "snow" }
            div { class: "snow far" }
        }
    }
}

#[component]
fn Setup(guide: Guide) -> Element {
    rsx! {
        div { class: "setup", role: "alert",
            h2 { "{guide.title}" }
            for (i , step) in guide.steps.iter().enumerate() {
                match step {
                    Step::Text(text) => rsx! { p { key: "{i}", "{text}" } },
                    Step::Command(command) => rsx! { code { key: "{i}", "{command}" } },
                    Step::Link(text, url) => rsx! { p { key: "{i}", a { href: "{url}", "{text}" } } },
                }
            }
        }
    }
}

/// Like "MRs merged".
fn merged(forge: Forge, count: usize) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{}{plural} merged", forge.noun())
}

/// Counts from the old value to the new one.
#[component]
fn Ticker(value: ReadSignal<u64>) -> Element {
    let mut shown = use_signal(|| *value.peek());
    let mut running = use_signal(|| None::<dioxus::core::Task>);
    use_effect(move || {
        let (from, to) = (*shown.peek() as f64, value() as f64);
        if let Some(task) = running.write().take() {
            task.cancel();
        }
        if from == to {
            return;
        }
        running.set(Some(spawn(async move {
            const FRAMES: i32 = 24;
            for frame in 1..=FRAMES {
                tokio::time::sleep(Duration::from_millis(30)).await;
                let left = 1.0 - f64::from(frame) / f64::from(FRAMES);
                shown.set((from + (to - from) * (1.0 - left.powi(4))).round() as u64);
            }
        })));
    });
    rsx! { b { {full(shown())} } }
}

/// A lit window of the tower.
struct Lit {
    key: String,
    color: usize,
    tip: String,
    /// The path of its merge, if it stands for a single one.
    path: Option<String>,
}

/// One window for each merge, or for several when there are too many to draw.
fn lit_windows(mrs: &[Mr], groups: &Groups, forge: Forge) -> Vec<Lit> {
    const MOST: usize = 600;
    if mrs.len() <= MOST {
        let single = |mr: &Mr| Lit {
            key: format!("{}!{}", mr.repo, mr.iid),
            color: groups.color(&mr.repo),
            tip: mr.name(),
            path: Some(forge.mr_path(&mr.repo, mr.iid)),
        };
        return mrs.iter().map(single).collect();
    }
    let each = mrs.len().div_ceil(MOST);
    let mut counts: Vec<(&str, usize, usize)> = Vec::new();
    for mr in mrs {
        let label = groups.label(&mr.repo);
        match counts.iter_mut().find(|c| c.0 == label) {
            Some(count) => count.2 += 1,
            None => counts.push((label, groups.color(&mr.repo), 1)),
        }
    }
    counts.sort_by_key(|c| (std::cmp::Reverse(c.2), c.0));
    let mut out = Vec::new();
    for (label, color, count) in counts {
        for start in (0..count).step_by(each) {
            let n = each.min(count - start);
            let plural = if n == 1 { "" } else { "s" };
            out.push(Lit {
                key: format!("{label} {start}"),
                color,
                tip: format!("{n} {}{plural} in {label}", forge.noun()),
                path: None,
            });
        }
    }
    out
}

/// An open MR or PR in the city. `at` is where its pop-up points.
#[component]
fn Marker(
    site: Site,
    forge: Forge,
    at: (f64, f64),
    tip: Signal<Option<Tip>>,
    onopen: EventHandler<String>,
    children: Element,
) -> Element {
    let text = format!("{} · {}", site.name(), site.state.label());
    rsx! {
        g { class: "site",
            onmouseenter: move |_| tip.set(Some(Tip { x: at.0, y: at.1, text: text.clone() })),
            onmouseleave: move |_| tip.set(None),
            onclick: move |_| onopen.call(site.path(forge)),
            {children}
        }
    }
}

/// `crowd` means that it shows the merges of more than one person.
#[component]
fn Scene(
    outfit: Outfit,
    dashboard: ReadSignal<Dashboard>,
    period: ReadSignal<Period>,
    waiting: bool,
    daylight: ReadSignal<bool>,
    crowd: ReadSignal<bool>,
    sites: ReadSignal<Vec<Site>>,
    show_hq: bool,
    wars: bool,
    hall: bool,
    onfloor: EventHandler<hq::Floor>,
    league: bool,
    onperson: EventHandler<String>,
    forge: Forge,
    onopen: EventHandler<String>,
) -> Element {
    let mut tip = use_signal(|| None::<Tip>);
    let city = use_memo(move || {
        let d = dashboard.read();
        let look = Look {
            crowded: crowd() || period() != Period::Day,
            mixed: d.is_one_group(),
            varied: d.groups.is_colorful(),
            daylight: daylight(),
        };
        ghosts::city(&d, period(), &sites.read(), look)
    });
    let city = city.read();
    let plans = (waiting && city.buildings.is_empty()).then(|| plans::city(daylight()));
    let land = plans.as_ref().unwrap_or(&city);
    let d = dashboard.read();
    let sites = sites.read();
    let lit = lit_windows(d.mrs(period()), &d.groups, forge);
    let tower = Tower::new(lit.len());
    let rigs = demolition::sites(&sites);
    let when = d.names.when(period());
    // The first one is the most urgent.
    let site_of = |repo: &str| sites.iter().find(|s| s.repo == repo);
    let people = if league {
        top_authors(d.mrs(period()))
    } else {
        Default::default()
    };
    let hat = outfit.worn(Kind::Hat);
    // How far up names move, to stay clear of what is on the roof.
    let rise = |b: &Building| match (
        site_of(&b.stat.repo),
        people.contains_key(b.stat.repo.as_str()),
    ) {
        (Some(site), _) if site.state == State::Draft => b.half * FLOORS,
        (Some(site), _) if site.state.has_crane() => 24.0,
        (Some(_), _) => 32.0,
        (None, true) => 18.0,
        (None, false) => hat
            .filter(|_| b.ruin.is_none())
            .map_or(0.0, |hat| b.half * wardrobe::hat_rise(hat)),
    };
    let (left, top, width, bottom) = (Tower::X, Tower::TOP, Tower::WIDTH, Tower::BOTTOM);
    rsx! {
        div { class: "scene",
            svg { view_box: "0 0 {W} {H}", "aria-hidden": "true",
                polygon { class: "ground", points: "{land.ground}", fill: "#0d1122" }
                for (i , lot) in land.lots.iter().enumerate() {
                    polygon { key: "{i}", class: "lot", points: "{lot}", fill: "#12172d" }
                }
            }
            for (i , car) in land.cars.iter().enumerate() {
                if let Some(ride) = outfit.worn(Kind::Car) {
                    div { key: "{i}", class: "car ride", style: "{car_style(car)};{wardrobe::parked(car)}",
                        svg { view_box: "-30 -30 60 60", {wardrobe::car(ride, i, land.tile)} }
                    }
                } else {
                    div { key: "{i}", class: if i % 4 < 2 { "car" } else { "car away" }, style: car_style(car) }
                }
            }
            svg { view_box: "0 0 {W} {H}", role: "img", "aria-label": "Repositories and {merged(forge, 0)} {when}.",
                onmouseleave: move |_| tip.set(None),
                if let Some(garden) = outfit.worn(Kind::Lot) {
                    {wardrobe::garden(garden, &land.yards, land.tile)}
                }
                if let Some(plans) = &plans {
                    for (i , b) in plans.buildings.iter().enumerate() {
                        {plans::building(i, b)}
                    }
                    g { transform: "translate(442 350)", {plans::warning()} }
                }
                for b in city.buildings.iter() {
                    // Buildings in front cover what is on this one too.
                    g { key: "{b.stat.repo}",
                        g { class: "building", style: "--color:{COLORS[b.stat.color]}",
                            onmouseenter: {
                                let unnamed = b.label.is_none();
                                let next = unnamed.then(|| Tip { x: b.x, y: b.roof_y, text: b.stat.name().into() });
                                move |_| tip.set(next.clone())
                            },
                            onmouseleave: move |_| tip.set(None),
                            onclick: {
                                let path = b.stat.repo.clone();
                                move |_| onopen.call(path.clone())
                            },
                            if let Some(ruin) = &b.ruin {
                                {ghosts::ruin(&b.stat.repo, ruin)}
                            } else {
                                for (n , (fill , points)) in b.faces.iter().enumerate() {
                                    polygon { key: "{n}", class: if n == 2 { "roof" } else { "wall" }, style: "--fill:{fill}", points: "{points}", fill: "{fill}" }
                                }
                                path { d: "{b.dark_left.1}", fill: "{b.dark_left.0}" }
                                path { d: "{b.dark_right.1}", fill: "{b.dark_right.0}" }
                                path { d: "{b.lit}", fill: "#ffd894" }
                            }
                        }
                        if let Some(scarf) = outfit.worn(Kind::Scarf).filter(|_| b.ruin.is_none()) {
                            g { class: "worn", transform: "translate({b.x:.1} {b.roof_y + b.half / 2.0:.1}) scale({b.half / 34.0:.3})", {wardrobe::scarf(scarf)} }
                        }
                        // Whatever happens on the roof needs the room.
                        if let Some(hat) = hat.filter(|_| b.ruin.is_none() && site_of(&b.stat.repo).is_none() && !people.contains_key(b.stat.repo.as_str())) {
                            g { class: "worn", transform: "translate({b.x:.1} {b.roof_y + b.half / 2.0:.1}) scale({b.half / 34.0:.3})", {wardrobe::hat(hat)} }
                        }
                        if let Some(site) = rigs.get(b.stat.repo.as_str()) {
                            g { transform:"translate({b.x - b.half} {b.roof_y + b.half / 2.0}) scale(-1 1)", class:"rig", onclick:{let path=site.path(forge);move |_|onopen.call(path.clone())},
                                title {"{site.name()} · {site.net_deleted} net deletions"}
                                {demolition::rig(outfit.worn(Kind::Ball))}
                            }
                        }
                        if let Some(site) = site_of(&b.stat.repo).filter(|s| s.state == State::Draft) {
                            g { transform: "translate({b.x:.1} {b.roof_y + b.half / 2.0:.1}) scale({b.half / 34.0:.3})",
                                Marker { site: site.clone(), forge, at: (b.x, b.roof_y - b.half * FLOORS), tip, onopen, {sites::floors()} }
                            }
                        }
                        if let Some(site) = site_of(&b.stat.repo).filter(|s| s.state.has_crane()) {
                            g { transform: "translate({b.x + b.half:.1} {b.roof_y + b.half / 2.0:.1})",
                                Marker { site: site.clone(), forge, at: (b.x + b.half - 10.0, b.roof_y + b.half / 2.0 - 42.0), tip, onopen, if let Some(animal) = outfit.worn(Kind::Crane) { {wardrobe::crane(animal, site.state)} } else { {sites::crane(site.state)} } }
                            }
                        }
                        if let Some(site) = site_of(&b.stat.repo).filter(|s| matches!(s.state, State::Failed | State::Fixed)) {
                            g { transform: "translate({b.x + 18.0:.1} {b.roof_y + 12.0:.1})",
                                Marker { site: site.clone(), forge, at: (b.x + 18.0, b.roof_y - 30.0), tip, onopen, {sites::icon(site.state)} }
                            }
                        }
                        if let Some(name) = people.get(b.stat.repo.as_str()).map(|name| name.to_string()) {
                            g { class: "person", transform: "translate({b.x:.1} {b.roof_y + 14.0:.1})",
                                onmouseenter: {
                                    let next = Tip { x: b.x, y: b.roof_y - 16.0, text: name.clone() };
                                    move |_| tip.set(Some(next.clone()))
                                },
                                onmouseleave: move |_| tip.set(None),
                                onclick: {
                                    let name = name.clone();
                                    move |_| onperson.call(name.clone())
                                },
                                {league::avatar(&name)}
                            }
                        }
                    }
                }
                for b in city.buildings.iter() {
                    if let Some(y) = b.label {
                        text { key: "{b.stat.repo}", class: "name", x: "{b.x:.1}", y: "{y - rise(b):.1}", {b.stat.name()} }
                    }
                }
                g { class: "tower",
                if let Some(o)=d.office.as_ref().filter(|_|show_hq){hq::Building{office:o.clone(),wars,hall,onfloor}}else{
                ellipse { cx: "{left + width / 2.0}", cy: "{bottom}", rx: "210", ry: "24", class: "ground", fill: "#0d1122" }
                rect { x: "{left + width / 2.0 - 3.0}", y: "{top - 92.0}", width: "6", height: "36", rx: "2", class: "top3", fill: "#39427a" }
                rect { x: "{left + 74.0}", y: "{top - 58.0}", width: "{width - 148.0}", height: "70", rx: "6", class: "top2", fill: "#1c2347" }
                rect { x: "{left + 34.0}", y: "{top - 26.0}", width: "{width - 68.0}", height: "40", rx: "6", class: "top1", fill: "#232b56" }
                if let Some(reward) = outfit.worn(Kind::Tower) {
                    g { class: "worn", transform: "translate({left + width / 2.0} {top - 57.0})", {wardrobe::tower(reward)} }
                }
                path { d: "M{left},{bottom}V{top + 8.0}q0,-8 8,-8h{width - 16.0}q8,0 8,8V{bottom}z", class: "front", fill: "#2a3366" }
                path { d: "M{left + width - 14.0},{bottom}V{top}h6q8,0 8,8V{bottom}z", class: "side", fill: "#202850" }
                path { d: "M{left + width / 2.0 - 20.0},{bottom}v-10a20,20 0 0 1 40,0v10z", fill: "#ffd894" }
                for (i , c) in tower.cells.iter().enumerate() {
                    rect { key: "{i}", x: "{c.x:.1}", y: "{c.y:.1}", width: "{c.w:.1}", height: "{c.h:.1}", rx: "3", class: "empty", style: "--i:{i * 7 % 11}", fill: "#1a214a" }
                }
                for (c , w) in tower.cells.iter().zip(&lit) {
                    g { key: "{w.key}", class: if w.path.is_some() { "lit" } else { "lit many" },
                        onmouseenter: {
                            let next = Tip { x: c.x + c.w / 2.0, y: c.y, text: w.tip.clone() };
                            move |_| tip.set(Some(next.clone()))
                        },
                        onmouseleave: move |_| tip.set(None),
                        onclick: {
                            let path = w.path.clone();
                            move |_| if let Some(path) = &path { onopen.call(path.clone()) }
                        },
                        rect { x: "{c.x - 3.0:.1}", y: "{c.y - 3.0:.1}", width: "{c.w + 6.0:.1}", height: "{c.h + 6.0:.1}", rx: "5", fill: COLORS[w.color], opacity: "0.22" }
                        rect { class: "pane", style: "--fill:{COLORS[w.color]}", x: "{c.x:.1}", y: "{c.y:.1}", width: "{c.w:.1}", height: "{c.h:.1}", rx: "3", fill: COLORS[w.color] }
                        rect { x: "{c.x + 2.0:.1}", y: "{c.y + 2.0:.1}", width: "{(c.w - 4.0).max(0.0):.1}", height: "{c.h * 0.3:.1}", rx: "2", fill: "#fff", opacity: "0.25" }
                    }
                }
            }
            }
            }
            if (!show_hq || d.office.is_none()) && outfit.worn(Kind::Tower) != Some(Reward::Dragon) {div { class: "beacon", style: "left:{(left + width / 2.0) / W * 100.0:.2}%;top:{(top - 94.0) / H * 100.0:.2}%" }
            }
            if let Some(Tip { x, y, text }) = tip() {
                p { class: "tip", style: "left:{x / W * 100.0:.2}%;top:{y / H * 100.0:.2}%", "{text}" }
            }
        }
    }
}

/// Lengths are in `cqw`, hundredths of the stage's width.
fn car_style(car: &Car) -> String {
    let c = |v: f64| v / W * 100.0;
    let angle = (car.to.1 - car.from.1)
        .atan2(car.to.0 - car.from.0)
        .to_degrees();
    format!(
        "--x0:{:.2}cqw;--y0:{:.2}cqw;--x1:{:.2}cqw;--y1:{:.2}cqw;--a:{angle:.1}deg;animation-duration:{:.1}s;animation-delay:-{:.1}s",
        c(car.from.0),
        c(car.from.1),
        c(car.to.0),
        c(car.to.1),
        car.seconds,
        car.delay
    )
}

/// The color of what is too small for its own slice of a bar.
const REST: &str = "#6c7596";

/// Each bar splits its number by what the colors stand for. `pressed` means that the city shows this period.
#[component]
fn Card(
    title: String,
    now: Summary,
    groups: Groups,
    forge: Forge,
    pressed: bool,
    onclick: EventHandler<()>,
) -> Element {
    let lines = now.lines();
    let lines_label = if lines == 1 {
        "line changed"
    } else {
        "lines changed"
    };
    rsx! {
        section { onclick: move |_| onclick.call(()),
            h2 { button { "aria-pressed": self::pressed(pressed), "{title}" } }
            Bar { value: now.mrs as u64, label: merged(forge, now.mrs), slices: now.slices(&groups, |r| r.mrs as u64) }
            Bar { value: lines, label: lines_label, slices: now.slices(&groups, |r| r.lines) }
        }
    }
}

#[component]
fn Bar(value: u64, label: String, slices: Vec<Slice>) -> Element {
    rsx! {
        p { class: "value", b { {full(value)} } " {label}" }
        div { class: "bar",
            for (i , s) in slices.iter().enumerate() {
                i { key: "{i}", style: "flex-grow:{s.value};background:{s.color.map_or(REST, |c| COLORS[c])}", span { "{s.label} {full(s.value)}" } }
            }
        }
    }
}

/// The goals of the day and the month, and the skins to choose from.
#[component]
fn GoalList(
    goals: Goals,
    skin: Skin,
    onskin: EventHandler<Skin>,
    outfit: Outfit,
    onwear: EventHandler<(Kind, Option<Reward>)>,
    onclose: EventHandler<()>,
) -> Element {
    let row = |goal: &Goal| {
        let share = (goal.value as f64 / goal.target as f64).min(1.0) * 100.0;
        let unlocks = goal.skin.map(Skin::name).or(goal.reward.map(Reward::name));
        rsx! {
            tr { key: "{goal.id}", class: if goal.reached() { "reached" },
                td { "{goal.name}" }
                td { "{goal.task}" }
                td { class: "b", i { style: "width:{share:.1}%" } }
                td { "{full(goal.value.min(goal.target))} / {full(goal.target)}" }
                if let Some(skin) = unlocks { td { "{skin}" } }
            }
        }
    };
    let skins = std::iter::once((Skin::Plain, true)).chain(
        goals
            .month
            .iter()
            .filter_map(|g| Some((g.skin?, goals.unlocked.contains(&g.skin?)))),
    );
    rsx! {
        div { class: "backdrop", onclick: move |_| onclose.call(()),
            div { class: "dialog goals", role: "dialog", "aria-modal": "true", "aria-label": "Goals", tabindex: "-1",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| if e.key() == Key::Escape { onclose.call(()) },
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                div { class: "top",
                    h2 { "Today" }
                    button { onclick: move |_| onclose.call(()), "Close" }
                }
                table { tbody { {goals.day.iter().map(row)} } }
                h2 { class: "next", "This month" }
                table { tbody { {goals.month.iter().map(row)} } }
                h2 { class: "next", "Once and for all" }
                table { tbody { {goals.career.iter().map(row)} } }
                h2 { class: "next", "Building skin" }
                div { class: "tabs",
                    for (s , unlocked) in skins {
                        button { key: "{s.name()}", disabled: !unlocked, "aria-pressed": pressed(s == skin), onclick: move |_| onskin.call(s), {s.name()} }
                    }
                }
                wardrobe::Picker { career: goals.career, outfit, onwear }
            }
        }
    }
}

#[component]
fn Numbers(dashboard: ReadSignal<Dashboard>, forge: Forge, onclose: EventHandler<()>) -> Element {
    let mut split = use_signal(|| Period::Day);
    let d = dashboard.read();
    let (heading, rows): (_, &[Row]) = match split() {
        Period::Day => ("Day", &d.days),
        Period::Week => ("Week", &d.weeks),
        Period::Month => ("Month", &d.months),
    };
    let most_mrs = rows.iter().map(|r| r.summary.mrs).max().unwrap_or(0).max(1) as f64;
    let most_lines = rows
        .iter()
        .map(|r| r.summary.lines())
        .max()
        .unwrap_or(0)
        .max(1) as f64;
    let periods = [
        (&d.names.day, &d.day),
        (&d.names.week, &d.week),
        (&d.names.month, &d.month),
    ];
    // The first days of a month are in a week that began before it.
    let mut repos: Vec<&str> = d.month.repos.iter().map(|r| r.repo.as_str()).collect();
    for repo in &d.week.repos {
        if !repos.contains(&repo.repo.as_str()) {
            repos.push(&repo.repo);
        }
    }
    rsx! {
        div { class: "backdrop", onclick: move |_| onclose.call(()),
            div { class: "dialog", role: "dialog", "aria-modal": "true", "aria-label": "The numbers", tabindex: "-1",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| if e.key() == Key::Escape { onclose.call(()) },
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                div { class: "top",
                    h2 { "The numbers" }
                    button { onclick: move |_| onclose.call(()), "Close" }
                }
                div { class: "tabs",
                    for (s , name) in [(Period::Day, "By day"), (Period::Week, "By week"), (Period::Month, "By month")] {
                        button { "aria-pressed": pressed(split() == s), onclick: move |_| split.set(s), "{name}" }
                    }
                }
                table { class: "when",
                    thead { tr { th { "{heading}" } th { colspan: "2", "{forge.noun()}s merged" } th { colspan: "2", "Lines changed" } th { "Added" } th { "Deleted" } } }
                    tbody {
                        for r in rows {
                            tr { key: "{r.label}",
                                td { "{r.label}" }
                                td { class: "b", i { style: "width:{r.summary.mrs as f64 / most_mrs * 100.0:.1}%" } }
                                td { {full(r.summary.mrs as u64)} }
                                td { class: "b", i { style: "width:{r.summary.lines() as f64 / most_lines * 100.0:.1}%" } }
                                td { {full(r.summary.lines())} }
                                td { {full(r.summary.added)} }
                                td { {full(r.summary.deleted)} }
                            }
                        }
                    }
                }
                h2 { class: "next", "By repository" }
                table {
                    thead {
                        tr { th {} for (name , _) in periods { th { colspan: "2", "{name}" } } }
                        tr { th { "Repository" } for _ in periods { th { "{forge.noun()}s" } th { "Lines" } } }
                    }
                    tbody {
                        for repo in repos {
                            tr { key: "{repo}",
                                td { "{repo}" }
                                for (_ , p) in periods {
                                    if let Some(r) = p.repo(repo) {
                                        td { {full(r.mrs as u64)} }
                                        td { {full(r.lines)} }
                                    } else {
                                        td {}
                                        td {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock;
    use jiff::Zoned;

    fn render(dashboard: Dashboard, problem: Option<Problem>) -> String {
        render_for(Forge::GitLab, dashboard, problem)
    }

    fn render_for(forge: Forge, dashboard: Dashboard, problem: Option<Problem>) -> String {
        render_with(forge, dashboard, problem, Extras::default())
    }

    fn render_with(
        forge: Forge,
        dashboard: Dashboard,
        problem: Option<Problem>,
        extras: Extras,
    ) -> String {
        #[component]
        fn Root(
            forge: Forge,
            dashboard: Dashboard,
            problem: Option<Problem>,
            extras: Extras,
        ) -> Element {
            rsx! { Page { dashboard, problem, host: None, update: Some("9.8.7".to_string()), oled: false, weather: Weather::default(), forge, extras, onopen: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                forge,
                dashboard,
                problem,
                extras,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn page_shows_todays_numbers_and_one_window_per_mr() {
        let now: Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let store = mock::store(now.timestamp());
        let d = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let html = render(d.clone(), None);
        assert!(html.contains(&format!("<b>{}</b>", full(d.day.lines()))));
        assert!(html.contains(&format!("<b>{}</b>", d.day.mrs)));
        assert_eq!(html.matches("class=\"lit\"").count(), d.day.mrs);
        assert_eq!(
            html.matches("class=\"building\"").count(),
            d.day.repos.len()
        );
        let week = d.week.slices(&d.groups, |r| r.mrs as u64)[0].value;
        assert!(html.contains(&format!(
            "<span>{} {}</span>",
            d.groups.legend()[0].0,
            full(week)
        )));
    }

    #[test]
    fn extras_only_show_when_they_are_given() {
        let now: Zoned = "2026-12-22T12:00[UTC]".parse().unwrap();
        let store = mock::store(now.timestamp());
        let d = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let signs = [
            "data-daytime=\"day\"",
            "data-skin=\"Gold\"",
            "class=\"burst\"",
            ">Company<",
            ">Set up<",
            "Fetching more merges",
            "class=\"sites\"",
            "class=\"site\"",
            "class=\"floors\"",
        ];
        let off = render(d.clone(), None);
        assert!(signs.iter().all(|sign| !off.contains(sign)));
        let extras = Extras {
            work: Some(Work {
                sites: mock::sites(),
                note: None,
            }),
            developer_profiles: false,
            district_wars: false,
            company_hq: false,
            honors: Vec::new(),
            ghost_town: false,
            ads: None,
            daytime: Daytime::Day,
            scopes: vec![Scope::Mine, Scope::Company],
            scope: Scope::Mine,
            loading: true,
            crowd: Crowd::default(),
            known_groups: None,
            goals: Goals::new(&d, now.date(), Forge::GitLab),
            skin: Skin::Gold,
            outfit: Outfit::default(),
            party: vec!["Slop cannon"],
        };
        let on = render_with(Forge::GitLab, d, None, extras);
        for sign in signs {
            assert!(on.contains(sign), "{sign}");
        }
    }

    #[test]
    fn plans_stand_in_until_the_first_merges_arrive() {
        let now: Zoned = "2026-12-22T12:00[UTC]".parse().unwrap();
        let page = |mrs: &[Mr], loading| {
            let extras = Extras {
                loading,
                ..Default::default()
            };
            let d = Dashboard::new(mrs, None, &now, None);
            let html = render_with(Forge::GitLab, d, None, extras);
            (
                html.contains("class=\"plan\""),
                html.contains("Building your city"),
            )
        };
        assert_eq!(page(&[], true), (true, true));
        assert_eq!(page(&[], false), (false, false));
        let mrs = mock::store(now.timestamp()).mrs;
        assert_eq!(page(&mrs, true), (false, false));
    }

    #[test]
    fn wrecking_balls_need_an_open_mr() {
        let now: Zoned = "2026-12-22T12:00[UTC]".parse().unwrap();
        let mut store = mock::store(now.timestamp());
        // A large net deletion that is merged isn't enough.
        store.mrs.iter_mut().for_each(|m| m.deleted = m.added + 500);
        let d = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let shows = |sites| {
            let extras = Extras {
                work: Some(Work { sites, note: None }),
                ..Default::default()
            };
            render_with(Forge::GitLab, d.clone(), None, extras).contains("class=\"rig\"")
        };
        assert!(!shows(Vec::new()));
        assert!(shows(mock::sites()));
    }

    #[test]
    fn names_of_people_never_show_in_ones_own_city() {
        let now: Zoned = "2026-12-22T12:00[UTC]".parse().unwrap();
        let store = mock::everyone(now.timestamp());
        let d = Dashboard::of_team(&store.mrs, store.covered_from, &now, None);
        let shows = |scope| {
            let extras = Extras {
                scope,
                ..Default::default()
            };
            let html = render_with(Forge::GitLab, d.clone(), None, extras);
            html.contains("aria-label=\"League\"") || html.contains("class=\"person\"")
        };
        assert!(shows(Scope::Company));
        assert!(!shows(Scope::Mine));
    }

    #[test]
    fn a_window_stands_for_several_merges_when_there_are_too_many() {
        let now: Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let store = mock::store(now.timestamp());
        let d = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let count = |n| lit_windows(&store.mrs[..n], &d.groups, Forge::GitLab);
        assert!(count(600).iter().all(|w| w.path.is_some()));
        let many = count(1_500);
        assert!((500..=604).contains(&many.len()), "{}", many.len());
        let merges = |w: &Lit| w.tip.split(' ').next().unwrap().parse::<usize>().unwrap();
        assert_eq!(many.iter().map(merges).sum::<usize>(), 1_500);
    }

    #[test]
    fn page_works_without_history_and_shows_why() {
        let now: Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let problem = Some(Problem::Other("glab timed out".into()));
        let html = render(Dashboard::new(&[], None, &now, None), problem);
        assert!(html.contains("glab timed out"));
        assert!(!html.contains("NaN") && !html.contains("inf"));
        assert!(!html.contains("class=\"setup\""));
        assert!(html.contains("Get Slop Meter 9.8.7"));
    }

    #[test]
    fn github_has_prs() {
        let now: Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let store = mock::store(now.timestamp());
        let d = Dashboard::new(&store.mrs, store.covered_from, &now, None);
        let html = render_for(Forge::GitHub, d, None);
        assert!(html.contains("PRs merged"));
        assert!(!html.contains("MR"));
    }

    #[test]
    fn page_explains_what_to_set_up() {
        let now: Zoned = "2026-12-22T20:00[UTC]".parse().unwrap();
        let dashboard = Dashboard::new(&[], None, &now, None);
        let html = render(dashboard, Some(Problem::LoggedOut));
        assert!(html.contains("class=\"setup\""));
        assert!(html.contains("glab auth login"));
    }
}
