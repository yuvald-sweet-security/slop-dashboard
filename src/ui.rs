//! The dashboard page. It only depends on its props, so it renders the same outside the desktop window.

use std::time::Duration;

use dioxus::prelude::*;

use crate::city::{COLORS, Car, City, H, Tower, W};
use crate::forge::{Forge, Problem};
use crate::setup::{Guide, Step};
use crate::stats::{Dashboard, Groups, Row, Summary, full};
use crate::update;

pub const CSS: &str = include_str!("style.css");
/// Gives the document the class `idle` while nobody uses the window.
pub const IDLE_JS: &str = include_str!("idle.js");

#[derive(Clone, PartialEq)]
struct Tip {
    x: f64,
    y: f64,
    text: String,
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
    forge: Forge,
    onopen: EventHandler<String>,
) -> Element {
    let mut table = use_signal(|| false);
    let d = dashboard.read();
    let guide = problem
        .as_ref()
        .and_then(|p| Guide::new(p, forge, host.as_deref()));
    rsx! {
        if oled {
            div { class: "oled" }
        }
        div { class: "stage",
            div { class: "rain" }
            div { class: "rain far" }
            Scene { dashboard, forge, onopen }
            div { class: "signs",
                div {
                    Ticker { value: d.day.lines() }
                    p { if d.day.lines() == 1 { "line" } else { "lines" } " of slop {d.names.when}" }
                }
                h1 { "Slop city" }
                div {
                    Ticker { value: d.day.mrs as u64 }
                    p { "{merged(forge, d.day.mrs)} {d.names.when}" }
                }
            }
            if let Some(guide) = guide {
                Setup { guide }
            }
        }
        main {
            div { class: "legend",
                for (name , color) in d.groups.0.iter().zip(COLORS) {
                    span { i { style: "background:{color}" } "{name}" }
                }
                if let Some(Problem::Other(message)) = problem {
                    strong { "{message}" }
                }
            }
            div { class: "cards",
                Card { title: d.names.week.clone(), now: d.week.clone(), groups: d.groups.clone(), forge }
                Card { title: d.names.month.clone(), now: d.month.clone(), groups: d.groups.clone(), forge }
            }
        }
        footer {
            if let Some(version) = update {
                a { href: update::PAGE, "Get Slop Meter {version}" }
            }
            button { "aria-label": "Table", onclick: move |_| table.set(true),
                svg { view_box: "0 0 18 18",
                    rect { x: "1.5", y: "2.5", width: "15", height: "13", rx: "2" }
                    path { d: "M1.5 7h15M1.5 11.2h15M7 7v8.5" }
                }
            }
        }
        if table() {
            Numbers { dashboard, forge, onclose: move |_| table.set(false) }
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

#[component]
fn Scene(dashboard: ReadSignal<Dashboard>, forge: Forge, onopen: EventHandler<String>) -> Element {
    let mut tip = use_signal(|| None::<Tip>);
    let city = use_memo(move || City::new(&dashboard.read().day));
    let tower = use_memo(move || Tower::new(dashboard.read().day.mrs));
    let (city, tower) = (city.read(), tower.read());
    let d = dashboard.read();
    let (left, top, width, bottom) = (Tower::X, Tower::TOP, Tower::WIDTH, Tower::BOTTOM);
    rsx! {
        div { class: "scene",
            svg { view_box: "0 0 {W} {H}", "aria-hidden": "true",
                polygon { points: "{city.ground}", fill: "#0d1122" }
                for (i , lot) in city.lots.iter().enumerate() {
                    polygon { key: "{i}", points: "{lot}", fill: "#12172d" }
                }
            }
            for (i , car) in city.cars.iter().enumerate() {
                div { key: "{i}", class: if i % 4 < 2 { "car" } else { "car away" }, style: car_style(car) }
            }
            svg { view_box: "0 0 {W} {H}", role: "img", "aria-label": "Repositories and {merged(forge, 0)} {d.names.when}.",
                onmouseleave: move |_| tip.set(None),
                for b in city.buildings.iter() {
                    g { key: "{b.stat.repo}", class: "building",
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
                        for (n , (fill , points)) in b.faces.iter().enumerate() {
                            polygon { key: "{n}", class: if n == 2 { "roof" }, style: "--fill:{fill}", points: "{points}", fill: "{fill}" }
                        }
                        path { d: "{b.dark_left.1}", fill: "{b.dark_left.0}" }
                        path { d: "{b.dark_right.1}", fill: "{b.dark_right.0}" }
                        path { d: "{b.lit}", fill: "#ffd894" }
                    }
                }
                for b in city.buildings.iter() {
                    if let Some(y) = b.label {
                        text { key: "{b.stat.repo}", class: "name", x: "{b.x:.1}", y: "{y:.1}", {b.stat.name()} }
                    }
                }
                ellipse { cx: "{left + width / 2.0}", cy: "{bottom}", rx: "210", ry: "24", fill: "#0d1122" }
                rect { x: "{left + width / 2.0 - 3.0}", y: "{top - 92.0}", width: "6", height: "36", rx: "2", fill: "#39427a" }
                rect { x: "{left + 74.0}", y: "{top - 58.0}", width: "{width - 148.0}", height: "70", rx: "6", fill: "#1c2347" }
                rect { x: "{left + 34.0}", y: "{top - 26.0}", width: "{width - 68.0}", height: "40", rx: "6", fill: "#232b56" }
                path { d: "M{left},{bottom}V{top + 8.0}q0,-8 8,-8h{width - 16.0}q8,0 8,8V{bottom}z", fill: "#2a3366" }
                path { d: "M{left + width - 14.0},{bottom}V{top}h6q8,0 8,8V{bottom}z", fill: "#202850" }
                path { d: "M{left + width / 2.0 - 20.0},{bottom}v-10a20,20 0 0 1 40,0v10z", fill: "#ffd894" }
                for (i , c) in tower.cells.iter().enumerate() {
                    rect { key: "{i}", x: "{c.x:.1}", y: "{c.y:.1}", width: "{c.w:.1}", height: "{c.h:.1}", rx: "3", fill: "#1a214a" }
                }
                for (c , mr) in tower.cells.iter().zip(&d.day_mrs) {
                    g { key: "{mr.repo}!{mr.iid}", class: "lit",
                        onmouseenter: {
                            let next = Tip { x: c.x + c.w / 2.0, y: c.y, text: mr.name() };
                            move |_| tip.set(Some(next.clone()))
                        },
                        onmouseleave: move |_| tip.set(None),
                        onclick: {
                            let path = forge.mr_path(&mr.repo, mr.iid);
                            move |_| onopen.call(path.clone())
                        },
                        rect { x: "{c.x - 3.0:.1}", y: "{c.y - 3.0:.1}", width: "{c.w + 6.0:.1}", height: "{c.h + 6.0:.1}", rx: "5", fill: COLORS[d.groups.of(&mr.repo)], opacity: "0.22" }
                        rect { class: "pane", style: "--fill:{COLORS[d.groups.of(&mr.repo)]}", x: "{c.x:.1}", y: "{c.y:.1}", width: "{c.w:.1}", height: "{c.h:.1}", rx: "3", fill: COLORS[d.groups.of(&mr.repo)] }
                        rect { x: "{c.x + 2.0:.1}", y: "{c.y + 2.0:.1}", width: "{(c.w - 4.0).max(0.0):.1}", height: "{c.h * 0.3:.1}", rx: "2", fill: "#fff", opacity: "0.25" }
                    }
                }
            }
            div { class: "beacon", style: "left:{(left + width / 2.0) / W * 100.0:.2}%;top:{(top - 94.0) / H * 100.0:.2}%" }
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

/// Each bar splits its number by group.
#[component]
fn Card(title: String, now: Summary, groups: Groups, forge: Forge) -> Element {
    let lines = now.lines();
    let lines_label = if lines == 1 {
        "line changed"
    } else {
        "lines changed"
    };
    rsx! {
        section {
            h2 { "{title}" }
            Bar { value: now.mrs as u64, label: merged(forge, now.mrs), parts: now.group_mrs.map(|n| n as u64), groups: groups.clone() }
            Bar { value: lines, label: lines_label, parts: now.group_lines, groups }
        }
    }
}

#[component]
fn Bar(value: u64, label: String, parts: [u64; 4], groups: Groups) -> Element {
    rsx! {
        p { class: "value", b { {full(value)} } " {label}" }
        div { class: "bar",
            for (i , part) in parts.iter().enumerate().filter(|p| *p.1 > 0) {
                i { key: "{i}", style: "flex-grow:{part};background:{COLORS[i]}", span { "{groups.0[i]} {full(*part)}" } }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Split {
    Day,
    Week,
    Month,
}

#[component]
fn Numbers(dashboard: ReadSignal<Dashboard>, forge: Forge, onclose: EventHandler<()>) -> Element {
    let mut split = use_signal(|| Split::Day);
    let d = dashboard.read();
    let (heading, rows): (_, &[Row]) = match split() {
        Split::Day => ("Day", &d.days),
        Split::Week => ("Week", &d.weeks),
        Split::Month => ("Month", &d.months),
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
                    for (s , name) in [(Split::Day, "By day"), (Split::Week, "By week"), (Split::Month, "By month")] {
                        button { "aria-pressed": if split() == s { "true" } else { "false" }, onclick: move |_| split.set(s), "{name}" }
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
        #[component]
        fn Root(forge: Forge, dashboard: Dashboard, problem: Option<Problem>) -> Element {
            rsx! { Page { dashboard, problem, host: None, update: Some("9.8.7".to_string()), oled: false, forge, onopen: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                forge,
                dashboard,
                problem,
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
        let week = d.week.group_mrs[0] as u64;
        assert!(html.contains(&format!("<span>{} {}</span>", d.groups.0[0], full(week))));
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
