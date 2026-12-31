//! The dialog that says what an update brought.

use dioxus::prelude::*;

use crate::changelog::Release;

#[component]
pub fn News(releases: Vec<Release>, onclose: EventHandler<()>) -> Element {
    rsx! {
        div { class: "backdrop", onclick: move |_| onclose.call(()),
            div { class: "dialog news", role: "dialog", "aria-modal": "true", "aria-label": "What's new", tabindex: "-1",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| if e.key() == Key::Escape { onclose.call(()) },
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                div { class: "top",
                    h2 { "What's new" }
                    button { onclick: move |_| onclose.call(()), "Close" }
                }
                for release in releases {
                    section { key: "{release.version}",
                        h3 { "{release.version} " small { {release.date.strftime("%B %-d, %Y").to_string()} } }
                        ul {
                            for (i , change) in release.changes.into_iter().enumerate() {
                                li { key: "{i}", {rich(change)} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Markdown's bold text and code.
fn rich(text: &str) -> Element {
    let bold = text.split("**").enumerate().map(|(i, part)| {
        let code = part.split('`').enumerate().map(|(i, part)| {
            if i % 2 == 1 {
                rsx! { code { "{part}" } }
            } else {
                rsx! { "{part}" }
            }
        });
        if i % 2 == 1 {
            rsx! { b { {code} } }
        } else {
            rsx! { {code} }
        }
    });
    rsx! { {bold} }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_text_and_code_are_marked_up() {
        #[component]
        fn Root() -> Element {
            rsx! { {rich("**New:** set `a_b` & go")} }
        }
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<b>New:</b> set <code>a_b</code> "), "{html}");
    }
}
