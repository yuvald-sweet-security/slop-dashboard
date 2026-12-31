use super::*;

/// The most urgent open MR or PR with a large net deletion, per repository.
pub(super) fn sites(open: &[Site]) -> HashMap<&str, &Site> {
    let mut sites = HashMap::new();
    for site in open.iter().filter(|s| s.net_deleted >= 250) {
        sites.entry(site.repo.as_str()).or_insert(site);
    }
    sites
}

pub(super) fn rig(ball: Option<crate::wardrobe::Reward>) -> Element {
    rsx! {
        path { d:"M0-35H49V37H0Z",fill:"transparent" }
        path { d:"M0 6h7M0 21h7",stroke:"#b2783b",stroke_width:"3" }
        path { d:"M5 26V-9h6V26M5 26l6-7-6-7 6-7-6-7 6-7M7-10L37-34 14-10ZM15-16h5v-4h6v-4h4",fill:"none",stroke:"#ffbd50",stroke_width:"1.6" }
        path { d:"M-5-10L5-30 37-34M5-30l7 20",fill:"none",stroke:"#cb8744",stroke_width:"1.3" }
        path { d:"M-9-9H17",stroke:"#ffbf52",stroke_width:"3" }
        path { d:"M-8-8h9v6h-9Z",fill:"#827e99" }
        path { d:"M3-17h8v6H3Z",fill:"#ff9151" }
        path { d:"M5-16h5v3H5Z",fill:"#e9faff" }
        circle { cx:"37",cy:"-34",r:"2",fill:"#ffd676" }
        g {transform:"translate(37 -34)",
            g {class:"pendulum",
                path {d:"M0 0v48",stroke:"#c0cbe6",stroke_width:"1.4"}
                if let Some(ball) = ball { {wardrobe::ball(ball)} } else {
                circle {cy:"47",r:"2",stroke:"#a7b0c3",fill:"none"}
                circle {cy:"56",r:"8.5",fill:"#27334f",stroke:"#090e24"}
                circle {cx:"2",cy:"54",r:"5",fill:"#4e6288"}
                path {d:"M6 55q-1-5-6-5",fill:"none",stroke:"#ccd9eb",stroke_width:"1.2"}
                }
            }
        }
        g {transform:"translate(0 12)",
            for (i,(x,y)) in [(13,-8),(20,4),(18,17),(6,24),(12,31),(25,21),(-4,19)].into_iter().enumerate(){
                rect {class:"chip",style:"--dx:{x}px;--dy:{y}px",width:"{1+i%3}",height:"2",fill:["#ffce78","#7485b7","#a8b4ce"][i%3]}
            }
        }
    }
}

#[test]
fn only_large_net_deletions() {
    let open = [249, 250, 300].map(|net_deleted| Site {
        repo: "a/b".into(),
        id: net_deleted,
        state: crate::sites::State::Open,
        net_deleted,
    });
    assert_eq!(sites(&open)["a/b"].id, 250);
    assert!(sites(&open[..1]).is_empty());
}
