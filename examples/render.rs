//! Writes the page as static HTML: `cargo run --example render -- page.html [history.json] [date]`

use dioxus::prelude::*;
use jiff::Zoned;
use slop_meter::forge::{Forge, Problem};
use slop_meter::stats::Dashboard;
use slop_meter::store::Store;
use slop_meter::ui::{CSS, Page};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let now = Zoned::now();
    let store = args.get(2).map_or_else(
        || slop_meter::mock::store(now.timestamp()),
        |path| Store::load(path.as_ref()),
    );
    let date = args.get(3).map(|date| date.parse().expect("a date"));
    let dashboard = Dashboard::new(&store.mrs, store.covered_from, &now, date);
    let (problem, host) = (store.problem, store.host);
    let mut dom = VirtualDom::new_with_props(
        Root,
        RootProps {
            dashboard,
            problem,
            host,
        },
    );
    dom.rebuild_in_place();
    let body = dioxus_ssr::render(&dom);
    std::fs::write(
        &args[1],
        format!("<!doctype html><meta charset=utf-8><style>{CSS}</style><div id=main>{body}</div>"),
    )
    .expect("writable output");
}

#[component]
fn Root(dashboard: Dashboard, problem: Option<Problem>, host: Option<String>) -> Element {
    rsx! { Page { dashboard, problem, host, update: None, oled: false, forge: Forge::GitLab, onopen: |_| {} } }
}
