//! The dialog that asks which groups make up the team or the company.

use super::*;
use crate::config::Crowd;

/// `known` are the groups that the user is in, once they are loaded. Empty if there are none, or if that failed.
#[component]
pub(super) fn Join(
    scope: Scope,
    current: Vec<String>,
    known: Option<Vec<String>>,
    forge: Forge,
    onclose: EventHandler<()>,
    onsave: EventHandler<Vec<String>>,
) -> Element {
    // Until the user picks something, what is there or suggested counts.
    let mut picked = use_signal(|| None::<Vec<String>>);
    let mut typed = use_signal(String::new);
    let loaded = known.as_deref().unwrap_or_default();
    let chosen = picked().unwrap_or_else(|| suggestion(scope, &current, loaded));
    let extra = current.iter().filter(|g| !loaded.contains(g));
    let choices: Vec<String> = loaded.iter().chain(extra).cloned().collect();
    let answer = answer(&chosen, &typed());
    let empty = answer.is_empty();
    let save = move || {
        if !answer.is_empty() {
            onsave.call(answer.clone());
        }
    };
    let (groups, example) = match forge {
        Forge::GitLab => ("groups", "group/subgroup"),
        Forge::GitHub => ("organizations", "owner or owner/repository"),
    };
    let question = match scope {
        Scope::Company => format!("Which {groups} belong to your company?"),
        _ => "Which team are you in?".into(),
    };
    rsx! {
        div { class: "backdrop", onclick: move |_| onclose.call(()),
            form { class: "dialog join", role: "dialog", "aria-modal": "true", "aria-label": "{question}", tabindex: "-1",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| if e.key() == Key::Escape { onclose.call(()) },
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                onsubmit: move |e| { e.prevent_default(); save(); },
                div { class: "top",
                    h2 { "{question}" }
                    button { r#type: "button", onclick: move |_| onclose.call(()), "Close" }
                }
                if known.is_none() {
                    p { "Looking for your {groups}…" }
                } else if loaded.is_empty() {
                    p { "Couldn't find your {groups}. Type them below." }
                }
                div { class: "choices",
                    for group in choices {
                        button { key: "{group}", r#type: "button", "aria-pressed": pressed(chosen.contains(&group)),
                            onclick: {
                                let (group, chosen) = (group.clone(), chosen.clone());
                                move |_| picked.set(Some(toggled(&chosen, &group)))
                            },
                            "{group}"
                        }
                    }
                }
                label { "Something else"
                    input { value: "{typed}", placeholder: "{example}", autocomplete: "off", spellcheck: "false",
                        oninput: move |e| typed.set(e.value()) }
                }
                div { class: "done",
                    p { "To change this later, click {scope.name()} again." }
                    button { r#type: "submit", disabled: empty, "Save" }
                }
            }
        }
    }
}

/// A company starts with all groups that aren't inside another one.
fn suggestion(scope: Scope, current: &[String], known: &[String]) -> Vec<String> {
    if !current.is_empty() || scope != Scope::Company {
        return current.into();
    }
    let all = Crowd {
        team: Vec::new(),
        company: known.into(),
    };
    all.groups()
}

fn toggled(chosen: &[String], group: &String) -> Vec<String> {
    let mut chosen = chosen.to_vec();
    match chosen.iter().position(|g| g == group) {
        Some(i) => drop(chosen.remove(i)),
        None => chosen.push(group.clone()),
    }
    chosen
}

/// What was picked and typed, once each.
fn answer(chosen: &[String], typed: &str) -> Vec<String> {
    let typed = typed
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|g| g.trim_matches('/').to_string());
    let mut out: Vec<String> = Vec::new();
    for group in chosen.iter().cloned().chain(typed) {
        if !group.is_empty() && !out.iter().any(|g| g.eq_ignore_ascii_case(&group)) {
            out.push(group);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_company_starts_with_every_outer_group() {
        let known = list(&["mill", "mill/saw", "port"]);
        assert_eq!(
            suggestion(Scope::Company, &[], &known),
            list(&["mill", "port"])
        );
        assert!(suggestion(Scope::Team, &[], &known).is_empty());
        let current = list(&["port"]);
        assert_eq!(suggestion(Scope::Company, &current, &known), current);
    }

    #[test]
    fn typed_groups_join_the_picked_ones() {
        let chosen = toggled(&list(&["mill"]), &"port".into());
        assert_eq!(
            answer(&chosen, " /town/hall/, PORT,"),
            list(&["mill", "port", "town/hall"])
        );
        assert_eq!(toggled(&chosen, &"mill".into()), list(&["port"]));
        assert!(answer(&[], " , ").is_empty());
    }
}
