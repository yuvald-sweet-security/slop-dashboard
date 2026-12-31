use super::*;
use crate::league::League;

fn territories(scores: &[f64]) -> Vec<(i32, i32, usize, bool)> {
    let mut cells = Vec::new();
    if scores.is_empty() {
        return Vec::new();
    }
    let mut counts = vec![0usize; scores.len()];
    for col in 0..15 {
        for row in 0..7 {
            let n = cells.len();
            let owner = if n < scores.len() {
                n
            } else {
                (0..scores.len())
                    .max_by(|&a, &b| {
                        let priority = |i: usize| scores[i] / (counts[i] + 1) as f64;
                        priority(a).total_cmp(&priority(b)).then(b.cmp(&a))
                    })
                    .unwrap()
            };
            counts[owner] += 1;
            cells.push((col, row));
        }
    }
    let mut remaining = counts
        .into_iter()
        .enumerate()
        .flat_map(|(i, n)| (0..n).map(move |j| (i, j == n / 2)));
    cells
        .into_iter()
        .map(|(col, row)| {
            let (owner, hq) = remaining.next().unwrap();
            (34 + col * 45, 34 + row * 52 + col % 2 * 26, owner, hq)
        })
        .collect()
}

#[component]
pub(super) fn Map(dashboard: ReadSignal<Dashboard>, onclose: EventHandler<()>) -> Element {
    let d = dashboard.read();
    let league = League::new(&d);
    let teams = &league.districts;
    let colors: Vec<_> = teams
        .iter()
        .enumerate()
        .map(|(i, t)| {
            d.office
                .as_ref()
                .and_then(|o| o.roster.names.values().position(|n| n == t.name))
                .map(hq::color)
                .unwrap_or(COLORS[i % COLORS.len()])
        })
        .collect();
    let scores: Vec<_> = teams.iter().map(|t| t.score).collect();
    let cells = territories(&scores);
    let mut selected = use_signal(|| 0usize);
    let current = selected().min(teams.len().saturating_sub(1));
    rsx! {
        div {class:"backdrop",onclick:move |_|onclose.call(()),
            div {class:"dialog war-map",role:"dialog","aria-modal":"true","aria-label":"District wars",tabindex:"-1",
                onclick:move |e|e.stop_propagation(),
                onkeydown:move |e|if e.key()==Key::Escape{onclose.call(())},
                onmounted:move |e|async move{let _=e.set_focus(true).await;},
                div {class:"top",h2 {"District Wars · {d.names.week}"}button {onclick:move |_|onclose.call(()),"Close"}}
                if teams.len()<2 && d.office.is_some(){p {"Open Teams and confirm contributors in two teams with merges this week."}}else if teams.len()<2{p {"Two districts with credited merges are needed this week."}}
                else{
                    if let Some(t)=teams.get(current){
                        p {"{t.name} · {t.score:.2} merges per person · {t.authors} active"}
                    }
                    svg {view_box:"0 0 700 408",role:"img","aria-label":"Territory by weekly merges per active author",
                        for &(x,y,i,hq) in &cells{
                            g {transform:"translate({x} {y})",onclick:move |_|selected.set(i),
                                title {"{teams[i].name}"}
                                path {d:"M-29 0L-14-25H14L29 0 14 25H-14Z",fill:colors[i],opacity:if current==i{"1"}else{"0.52"}}
                                if hq{
                                    path {d:"M-16 11V-3H-7V-12H7V-3H16V11Z",fill:"#141c35",stroke:"#fff2be",stroke_width:"2"}
                                    path {d:"M0-12V-23l14 4-14 4",fill:"#ffd887",stroke:"#fff2be"}
                                    path {d:"M-4 11V3H4V11",fill:"#ffd887"}
                                }
                            }
                        }
                    }
                    div {class:"war-legend",
                        for (i,t) in teams.iter().enumerate(){
                            button {style:"border-color:{colors[i]}",onclick:move |_|selected.set(i),
                                "{t.name} · " {cells.iter().filter(|c|c.2==i).count().to_string()} " tiles"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn map_conserves_tiles_and_marks_capitals() {
    let map = territories(&[5., 2., 1.]);
    assert_eq!(map.len(), 105);
    for i in 0..3 {
        assert_eq!(map.iter().filter(|t| t.2 == i && t.3).count(), 1);
    }
    assert!(map.iter().filter(|t| t.2 == 0).count() > 60);
    assert!(territories(&[]).is_empty());
}
