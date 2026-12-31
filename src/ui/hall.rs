use super::*;
use crate::honors::{Month, meanings, winners};

fn statue(award: &str) -> Element {
    rsx! {
        svg {view_box:"0 0 160 160","aria-hidden":"true",
            ellipse {cx:"80",cy:"135",rx:"65",ry:"16",fill:"#0c1022"}
            path {d:"M26 118L80 100 134 118V133L80 152 26 133Z",fill:"#45445b"}
            path {d:"M26 118L80 100 134 118 80 137Z",fill:"#848399"}
            path {d:"M42 100L80 87 118 100V119L80 132 42 119Z",fill:"#91643a"}
            path {d:"M42 100L80 87 118 100 80 114Z",fill:"#ffdc84"}
            path {d:"M80 114L118 100V119L80 132Z",fill:"#c78747"}
            g {stroke:"#754423",stroke_width:"2",stroke_linejoin:"round",
                path {d:"M59 104V68H98V104H83V81H75V104Z",fill:"#b97839"}
                path {d:"M51 71V49L63 42H94L109 55V73H97V79H60V71Z",fill:"#e6a54c"}
                path {d:"M61 54H92V76H61Z",fill:"#ffce68"}
                path {d:"M61 21H97V46L90 52H68L61 45Z",fill:"#ffd986"}
                path {d:"M53 28H104V22H97L93 10H65L60 22H53Z",fill:"#e3a243"}
                path {d:"M68 33V39M87 33V39M72 44H84",stroke_width:"3"}
                match award{
                    "Architect"=>rsx!{ path {d:"M100 65V23H111V13H121V39H131V65Z",fill:"#ffdf91"}path{d:"M106 30V53M115 24V53M124 44V53"} },
                    "Anti Slopper"=>rsx!{
                        path {d:"M111 71V37",stroke_width:"5"}
                        circle {cx:"111",cy:"32",r:"19",fill:"#ffdb78"}
                        circle {cx:"111",cy:"32",r:"15",fill:"#a35d2a"}
                        path {d:"M101 29H121V35H101Z",fill:"#fff0ba",stroke:"none"}
                    },
                    "Janitor"=>rsx!{path {d:"M110 22L121 90",stroke_width:"5"}path {d:"M112 84H128L137 104H108Z",fill:"#ffc870"} },
                    "Diplomat"=>rsx!{path {d:"M111 80V13L146 24 111 35Z",fill:"#ffcb54"} },
                    _=>rsx!{circle {cx:"111",cy:"54",r:"18",fill:"#ffe8ad"}path{d:"M101 66L108 49 122 41 115 58Z",fill:"#ae703c"}}
                }
            }
        }
    }
}

#[component]
pub(super) fn Gallery(
    dashboard: ReadSignal<Dashboard>,
    archive: Vec<Month>,
    onclose: EventHandler<()>,
) -> Element {
    let mut chosen = use_signal(String::new);
    let mut help = use_signal(|| false);
    let current = chosen();
    let live = winners(&dashboard.read());
    let entries = archive
        .iter()
        .find(|m| m.label == current)
        .map_or(&live, |m| &m.winners);
    rsx! {
        div {class:"backdrop",onclick:move |_|onclose.call(()),
            div {class:"dialog gallery",role:"dialog","aria-modal":"true","aria-label":"Hall of Fame",tabindex:"-1",
                onclick:move |e|e.stop_propagation(),
                onkeydown:move |e|if e.key()==Key::Escape{onclose.call(())},
                onmounted:move |e|async move{let _=e.set_focus(true).await;},
                div {class:"top",h2 {"Hall of Fame"}button {onclick:move |_|onclose.call(()),"Close"}}
                select {"aria-label":"Award month",onchange:move |e|chosen.set(e.value()),
                    option {value:"","{dashboard.read().names.month} · provisional"}
                    for m in &archive {option {value:"{m.label}","{m.label}"}}
                }
                if entries.is_empty(){p {"No qualifying merges yet."}}
                div {class:"plaza",
                    for (award,name) in entries {
                        figure {{statue(award)} figcaption {strong {"{name}"}p {"{award}"}}}
                    }
                }
                div { class: "help",
                    if help() {
                        dl { id: "awards",
                            for (award , meaning) in meanings() {
                                div { key: "{award}", dt { "{award}" } dd { "{meaning}" } }
                            }
                            p { "Everyone who ties for an award gets it." }
                        }
                    }
                    button { "aria-label": "What the awards mean", "aria-expanded": pressed(help()), "aria-controls": "awards",
                        onclick: move |_| help.toggle(), "?" }
                }
            }
        }
    }
}
