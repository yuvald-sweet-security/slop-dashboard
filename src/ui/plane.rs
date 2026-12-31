use std::hash::{BuildHasher, Hasher, RandomState};

use super::*;
use crate::ads::Ads;

/// Between the starts of two flights, and before the first one.
const EVERY: Duration = Duration::from_secs(120);
const FIRST: Duration = Duration::from_secs(20);

/// A plane that tows an ad over the city every now and then.
#[component]
pub(super) fn Plane(ads: ReadSignal<Ads>) -> Element {
    // With the number of the flight.
    let mut flight = use_signal(|| None::<(usize, String)>);
    use_future(move || async move {
        let (mut number, mut last) = (0, String::new());
        tokio::time::sleep(FIRST).await;
        loop {
            // The page stops the animation while nobody can see it, so the last plane may still be there.
            if flight.peek().is_none() {
                let random = RandomState::new().build_hasher().finish();
                last = ads.peek().pick(random, &last);
                number += 1;
                flight.set(Some((number, last.clone())));
            }
            tokio::time::sleep(EVERY).await;
        }
    });
    rsx! {
        if let Some((number, ad)) = flight() {
            Flight { key: "{number}", ad, onend: move |_| flight.set(None) }
        }
    }
}

#[component]
fn Flight(ad: String, onend: EventHandler<()>) -> Element {
    // Letters that move on their own would mix up text from right to left.
    let waves = ad.chars().all(|c| c < '\u{590}' || c == '™');
    let pieces: Vec<String> = if waves {
        ad.chars().map(String::from).collect()
    } else {
        vec![ad]
    };
    rsx! {
        div { class: "plane", "aria-hidden": "true",
            // Nothing else in here ends.
            onanimationend: move |_| onend.call(()),
            b {
                for (i , piece) in pieces.into_iter().enumerate() {
                    i { key: "{i}", style: "--i:{i}", "{piece}" }
                }
            }
            svg { view_box: "0 0 150 60",
                path { class: "rope", d: "M0 30q20 6 42 0" }
                path { fill: "#a92f5e", d: "M46 30 38 8h11l12 18z" }
                path { fill: "#d55181", d: "M44 27q28-8 56-7 24 1 30 10-4 11-26 12-32 0-60-12z" }
                path { fill: "#bfe3ff", d: "M84 20q4-9 15-9 9 1 12 10z" }
                path { fill: "#ffd894", d: "M52 33q40 5 77-1-5 9-25 10-30 0-52-9z" }
                path { fill: "#8c2450", d: "M76 31h26l-15 17H72z" }
                path { stroke: "#2b2f45", stroke_width: "2.5", d: "M100 41l4 9" }
                circle { cx: "105", cy: "52", r: "4.5", fill: "#2b2f45" }
                circle { class: "lamp", cx: "41", cy: "9", r: "2.5", fill: "#ff5470" }
                path { fill: "#ffd894", d: "M130 26q7 1 7 4t-7 4z" }
                ellipse { class: "propeller", cx: "137", cy: "30", rx: "2", ry: "17", fill: "#eceaf6" }
            }
        }
    }
}
