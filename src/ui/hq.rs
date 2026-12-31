use super::*;
use crate::teams::{EXCLUDED, Office};

#[component]
pub(super) fn Manager(
    office: Office,
    focus: Option<usize>,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let source = use_hook(|| office);
    let mut draft = use_signal(|| source.roster.clone());
    let mut search = use_signal(String::new);
    let mut filter = use_signal(|| {
        focus
            .and_then(|i| source.roster.names.keys().nth(i).cloned())
            .unwrap_or_default()
    });
    let mut error = use_signal(|| source.error.clone());
    let r = draft();
    let people = &source.people;
    let confirmed = r
        .members
        .values()
        .filter(|id| r.names.contains_key(*id))
        .count();
    let visible = people.iter().filter(|p| {
        let assigned = r.members.get(&p.login);
        let suggested = p.suggestion();
        p.login.contains(&search().to_lowercase())
            && match filter().as_str() {
                "" => true,
                "?" => assigned.is_none() && suggested.is_none(),
                "+" => assigned.is_none() && suggested.is_some(),
                "=" => assigned.is_some_and(|id| r.names.contains_key(id)),
                id => assigned.map(String::as_str).or(suggested) == Some(id),
            }
    });
    let bulk = people.clone();
    let save = source.clone();
    rsx! {
        div {class:"backdrop",
            div {class:"dialog teams",role:"dialog","aria-modal":"true","aria-label":"Team management",tabindex:"-1",
                onmounted:move |e|async move{let _=e.set_focus(true).await;},
                onkeydown:move |e|if e.key()==Key::Escape{onclose.call(())},
                div {class:"top",h2{"Team management"}button{onclick:move |_|onclose.call(()),"Cancel"}}
                p{"Local to this computer · {confirmed} confirmed · Only saved assignments count for team scoring."}
                div {class:"team-names",
                    for (id,name) in &r.names{
                        label {key:"{id}",if id.starts_with(':'){"Local team"}else{"{id}"}
                            input{value:"{name}",maxlength:"32",oninput:{let id=id.clone();move |e|{draft.write().names.insert(id.clone(),e.value());}}}
                            if r.names.len()>1 && !r.members.values().any(|v|v==id){
                                button{onclick:{let id=id.clone();move |_|{draft.write().names.remove(&id);filter.set(String::new());}},"Remove"}
                            }
                        }
                    }
                    button{onclick:move |_|draft.write().add(),"+ Add team"}
                }
                p{"Suggestions require at least 5 cached merges with 80% in one group. Choose a team to override."}
                div {class:"team-tools",
                    input{placeholder:"Search contributors",value:"{search}",oninput:move |e|search.set(e.value())}
                    select{value:"{filter}",onchange:move |e|filter.set(e.value()),
                        option{value:"","All contributors"}option{value:"?","Needs review"}option{value:"+","Suggested"}option{value:"=","Confirmed"}option{value:EXCLUDED,"Excluded"}
                        for (id,name) in &r.names{option{value:"{id}",selected:filter()==*id,"{name}"}}
                    }
                    if people.iter().any(|p|p.suggestion().is_some() && !r.members.contains_key(&p.login)){button{onclick:move |_|draft.write().confirm(&bulk),"Confirm all suggestions"}}
                }
                div {class:"roster",
                    for p in visible{
                        div {class:"person",key:"{p.login}",
                            strong{"{p.login}"}
                            div {for (id,n) in &p.counts{span{"{id} · {n} "}}if p.total()==0{"No recent merges"}}
                            if r.members.contains_key(&p.login){if r.members[&p.login]==EXCLUDED{"Excluded"}else{"Confirmed"}}
                            else if let Some(id)=p.suggestion(){b{"Suggested · {r.names[id]}"}}else{"Needs review"}
                            select{"aria-label":"Team for {p.login}",value:r.members.get(&p.login).cloned().unwrap_or_default(),
                                onchange:{let login=p.login.clone();move |e|{let mut d=draft.write();if e.value().is_empty(){d.members.remove(&login);}else{d.members.insert(login.clone(),e.value());}}},
                                option{value:"",selected:!r.members.contains_key(&p.login),"Unassigned"}
                                for (id,name) in &r.names{option{value:"{id}",selected:r.members.get(&p.login)==Some(id),"{name}"}}
                                option{value:EXCLUDED,selected:r.members.get(&p.login).is_some_and(|id|id==EXCLUDED),"Excluded"}
                            }
                        }
                    }
                }
                div{class:"team-tools",
                    if let Some(msg)=error(){strong{role:"alert","{msg}"}}
                    button{class:"save",disabled:source.error.is_some(),onclick:move |_|match save.save(draft()){Ok(())=>onsaved.call(()),Err(e)=>error.set(Some(e.to_string()))},"Save teams"}
                }
            }
        }
    }
}

pub(super) fn color(i: usize) -> &'static str {
    [
        "#b498ff", "#55ccff", "#ff9888", "#81eed0", "#ffc55a", "#ff89cb", "#aceb75", "#7b9fff",
    ][i % 8]
}
