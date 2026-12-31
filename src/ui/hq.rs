use super::*;
use crate::teams::{EXCLUDED, Office};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Floor {
    Hall,
    Wars,
    Team(usize),
}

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

#[component]
pub(super) fn Building(
    office: Office,
    wars: bool,
    hall: bool,
    onfloor: EventHandler<Floor>,
) -> Element {
    let mut page = use_signal(|| 0usize);
    let r = &office.roster;
    let pages = r.names.len().div_ceil(3).max(1);
    let current = page() % pages;
    let mut floors = Vec::new();
    if wars {
        floors.push((
            Floor::Wars,
            "District Wars",
            "#64edcb",
            "Weekly standings".into(),
        ));
    }
    for (i, (id, name)) in r.names.iter().enumerate().skip(current * 3).take(3) {
        let n = r.members.values().filter(|v| *v == id).count();
        let pending = office
            .people
            .iter()
            .filter(|p| !r.members.contains_key(&p.login) && p.suggestion() == Some(id))
            .count();
        floors.push((
            Floor::Team(i),
            name.as_str(),
            color(i),
            if n > 0 {
                format!("{n} confirmed")
            } else {
                format!("{pending} suggested")
            },
        ));
    }
    if hall {
        floors.push((
            Floor::Hall,
            "Hall of Fame",
            "#ffd37d",
            "Awards lobby".into(),
        ));
    }
    let height = 78 * floors.len();
    let roof = 466 - height;
    let scale = if floors.len() > 4 { 0.85 } else { 1.0 };
    rsx! {
        g{transform:"translate(0 {466.0*(1.0-scale)}) scale(1 {scale})",
            path{d:"M880 466l158-79 260 130-158 79Z",fill:"#0a1023",stroke:"#263658",stroke_width:"5"}
            path{d:"M968 483l98 49-34 17-98-49Z",fill:"#435575"}
            for n in 0..4{path{d:"M{963-n*7} {488+n*3}l94 47",stroke:"#8c9cb7",stroke_width:"2"}}
            for (index,&(target,name,c,ref caption)) in floors.iter().enumerate(){
                g{class:"hq-floor",transform:"translate(934 {roof+78*(index+1)})",role:"button",tabindex:"0","aria-label":"{name}",
                    onclick:move |_|onfloor.call(target),onkeydown:move |e|if e.key()==Key::Enter || e.key()==Key::Character(" ".into()){onfloor.call(target)},
                    title{"{name} · {caption}"}
                    path{d:"M-164-30h110l13-13h32",stroke:c,fill:"none"}
                    circle{cx:"-10",cy:"-43",r:"3",fill:c}
                    text{x:"-164",y:"-38",fill:c,font_size:"16",font_weight:"700",if name.chars().count()>14{"{name.chars().take(13).collect::<String>()}…"}else{"{name}"}}
                    text{x:"-164",y:"-13",fill:"#cbd6ee",font_size:"13","{caption}"}
                    g{transform:"skewY(26.565)",
                        path{d:"M0 0V-78H214V0Z",fill:"#131d39"}
                        path{d:"M7-7V-68H207V-7Z",fill:"#293959"}
                        path{d:"M7-7V-68H207V-7Z",fill:c,opacity:".11"}
                        match target{
                            Floor::Hall=>rsx!{
                                path{d:"M75-6V-61H140V-6M107-6V-61",fill:"#ffdc95",stroke:"#825a54",stroke_width:"4"}
                                for x in [16,168]{g{transform:"translate({x} -8)",
                                        path{d:"M4-41H22L19-25 15-21V-15H22V-11H4V-15H11V-21L7-25Z",fill:c}
                                        path{d:"M6-37H0Q0-25 9-26M20-37H26Q26-25 18-26",fill:"none",stroke:c,stroke_width:"3"}
                                        path{d:"M0-10H26V0H0Z",fill:"#556086"}
                                }}
                            },
                            Floor::Wars=>rsx!{
                                rect{x:"49",y:"-64",width:"108",height:"49",fill:"#0b162c"}
                                for j in 0..9{for k in 0..3{
                                        path{transform:"translate({59+j*11} {-56+k*13+j%2*5})",d:"M-6 0L-3-5H3L6 0 3 5H-3Z",fill:color(usize::from(j<4+k%2))}
                                }}
                                for x in [28,180]{g{transform:"translate({x} -8)",{league::avatar(&x.to_string())}}}
                            },
                            Floor::Team(i)=>rsx!{
                                for j in 0..4{
                                    g{transform:"translate({10+j*50} 0)",
                                        path{d:"M0-59H44V-24H0Z",fill:"#132342"}
                                        path{d:"M2-56H42M20-37H37M20-33H30",stroke:c,stroke_width:"2"}
                                        path{d:"M1-16H45V-9H1Z",fill:"#dbb48c"}
                                        path{d:"M15-41H41V-23H15ZM28-23V-16",fill:"none",stroke:"#5579a0",stroke_width:"2"}
                                        g{transform:"translate(10 -7) scale(.88)",{league::avatar(&format!("{i}-{j}"))}}
                                    }
                                }
                            }
                        }
                        path{d:"M0-5H214M0-74H214",stroke:c,stroke_width:"3"}
                    }
                    g{transform:"translate(214 107) skewY(-26.565)",
                        path{d:"M0 0V-78H116V0Z",fill:"#101934"}
                        for j in 0..6{
                            rect{x:"{7+j*17}",y:"-63",width:"13",height:"47",fill:if j%3==0{c}else{"#33476f"},opacity:".62"}
                            rect{x:"{7+j*17}",y:"-63",width:"13",height:"10",fill:c,opacity:".25"}
                        }
                        path{d:"M0-5H116",stroke:c,stroke_width:"3"}
                    }
                }
            }
            g{transform:"translate(934 {roof})",
                path{d:"M0 0l116-58 214 107-116 58Z",fill:"#304167",stroke:"#617298",stroke_width:"4"}
                path{d:"M131 32l47-23 47 23-47 23Z",fill:"#394e74",stroke:"#9eb2d4",stroke_width:"2"}
                path{d:"M159 32l18-9M178 42l19-10M169 28l19 9",stroke:"#bfd2ef",stroke_width:"4"}
                path{d:"M94-9l15-78 15 78-26-24 18-14-14-9",stroke:"#adc4ea",fill:"none",stroke_width:"3"}
                circle{class:"hq-light",cx:"109",cy:"-87",r:"5",fill:"#ff657f"}
                g{transform:"skewY(26.565)",rect{x:"10",y:"-31",width:"88",height:"31",fill:"#101932"}text{x:"20",y:"-10",fill:"#a4ebff",font_size:"16",font_weight:"bold","HQ / 0{current+1}"}}
                g{transform:"translate(256 88) skewY(-26.565)",rect{width:"24",height:"{height}",fill:"#0c1224",stroke:"#576a92",stroke_width:"3"}
                    rect{class:"lift",x:"3",y:"{height.saturating_sub(50)}",width:"18",height:"46",fill:"#94e6ff",style:"--travel:-{height.saturating_sub(54)}px"}}
            }
            if pages>1{g{class:"hq-floor",onclick:move |_|page.set((current+1)%pages),text{x:"1110",y:"595",fill:"#fff","Next floors · {current+1}/{pages} →"}}}
        }
    }
}
