//! Derived canvas model. Backend IDs always identify real objects. Group IDs
//! and folded edges stay local to the canvas and never become API targets.
use super::*;
use std::borrow::Cow;
use std::collections::HashSet;

const SATELLITES: [&str; 7] = [
    "ConfigMap",
    "Secret",
    "ServiceAccount",
    "PersistentVolumeClaim",
    "HorizontalPodAutoscaler",
    "PodDisruptionBudget",
    "NetworkPolicy",
];
const HOSTS: [&str; 7] = [
    "Deployment",
    "StatefulSet",
    "DaemonSet",
    "ReplicaSet",
    "Job",
    "CronJob",
    "Pod",
];
const HEALTH: [&str; 4] = ["error", "warning", "unknown", "healthy"];
fn count(n: &Value) -> usize {
    HEALTH
        .iter()
        .position(|&h| h == val(n, "health"))
        .unwrap_or(2)
}
fn severity(c: &[usize; 4]) -> usize {
    c.iter().position(|n| *n > 0).unwrap_or(2)
}
pub(super) fn tone(i: usize, p: P) -> Color {
    [p.red, p.orange, p.dim, p.green][i]
}
pub(super) fn distribution(members: &[&Value]) -> [usize; 4] {
    let mut result = [0; 4];
    for n in members {
        result[count(n)] += 1;
    }
    result
}
fn status(counts: [usize; 4]) -> String {
    [(3, "ready"), (1, "pending"), (0, "failing"), (2, "unknown")]
        .into_iter()
        .filter(|(i, _)| counts[*i] > 0)
        .map(|(i, t)| format!("{} {t}", counts[i]))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[derive(Default)]
pub(super) struct Lane {
    pub label: String,
    pub counts: [usize; 4],
    pub size: usize,
    pub bounds: (f32, f32, f32, f32),
    hosts: Vec<usize>,
    other: bool,
}

pub(super) struct Host<'a> {
    pub node: Cow<'a, Value>,
    pub pods: Vec<&'a Value>,
    pub chips: Vec<&'a Value>,
    pub pos: (f32, f32),
}
impl Host<'_> {
    pub fn shown(&self) -> usize {
        if self.chips.len() > 4 {
            3
        } else {
            self.chips.len()
        }
    }
    fn height(&self) -> f32 {
        60. + if self.chips.is_empty() {
            0.
        } else {
            6. + 32. * self.chips.len().min(4) as f32
        }
    }
}

#[derive(Default)]
pub(super) struct Layout<'a> {
    pub hosts: Vec<Host<'a>>,
    pub lanes: Vec<Lane>,
    pub edges: Vec<(usize, usize)>,
    pub width: f32,
    pub height: f32,
}

/// Bound traversal even for an inconsistent owner cycle during a rollout.
fn top<'a>(mut n: &'a Value, by: &HashMap<&str, &'a Value>) -> &'a Value {
    for _ in 0..8 {
        let Some(&next) = by.get(val(n, "owner")) else {
            break;
        };
        if next["namespace"] != n["namespace"] {
            break;
        }
        n = next;
    }
    n
}

/// Keep the same left-to-right rank spacing as Electron. Work only on
/// edges within a lane. A cyclic component falls back to stable kind ranks.
fn ranks(model: &Layout, frames: &[Lane]) -> Vec<usize> {
    let count = model.hosts.len();
    let mut lane = vec![0; count];
    for (idx, frame) in frames.iter().enumerate() {
        for &id in &frame.hosts {
            lane[id] = idx;
        }
    }
    let mut incoming = vec![0usize; count];
    let mut next = vec![vec![]; count];
    for &(a, b) in &model.edges {
        if lane[a] == lane[b] {
            incoming[b] += 1;
            next[a].push(b);
        }
    }
    let mut roots: Vec<_> = (0..count).filter(|&idx| incoming[idx] == 0).collect();
    let mut ranks = vec![0; count];
    while let Some(idx) = roots.pop() {
        for &child in &next[idx] {
            ranks[child] = ranks[child].max(ranks[idx] + 1);
            incoming[child] -= 1;
            if incoming[child] == 0 {
                roots.push(child);
            }
        }
    }
    for (idx, n) in incoming.into_iter().enumerate() {
        if n > 0 {
            ranks[idx] = layer(val(&model.hosts[idx].node, "kind"));
        }
    }
    ranks
}

pub(super) fn layout<'a>(
    f: &'a Panel,
    visible: &[&'a Value],
    width: f32,
    height: f32,
) -> Layout<'a> {
    let app = f.target.is_null();
    let mut model = Layout::default();
    let by: HashMap<_, _> = visible.iter().map(|&n| (val(n, "id"), n)).collect();
    let mut pods: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    let mut replicas: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut satellites = HashMap::new();
    for &n in visible {
        let id = val(n, "id");
        let kind = val(n, "kind");
        if app && SATELLITES.contains(&kind) {
            satellites.insert(id, n);
        }
        let owner = val(n, "owner");
        let Some(&parent) = by.get(owner) else {
            continue;
        };
        if owner.is_empty() || parent["namespace"] != n["namespace"] {
            continue;
        }
        if kind == "Pod"
            && (app || id != f.focus)
            && !f.graph.each_pod
            && !f.graph.ungrouped.contains(owner)
        {
            pods.entry(owner).or_default().push(n);
        }
        if app && kind == "ReplicaSet" && parent["kind"] == "Deployment" {
            replicas.entry(owner).or_default().push(id);
        }
    }
    pods.retain(|_, members| members.len() >= 2);
    let folded: HashMap<_, _> = replicas
        .into_iter()
        .filter(|(_, r)| r.len() == 1)
        .map(|(owner, r)| (r[0], owner))
        .collect();
    let mut represented = HashMap::new();
    let mut lanes: Vec<Option<(String, String)>> = vec![];
    let mut candidates: HashMap<&str, (usize, &str)> = HashMap::new();
    let edges = list(&f.data, "edges");
    if app {
        for edge in edges {
            let (mut host, mut sat) = (val(edge, "source"), val(edge, "target"));
            if matches!(val(edge, "relation"), "scales" | "protects" | "applies-to") {
                std::mem::swap(&mut host, &mut sat);
            }
            let Some(&host) = by.get(host) else { continue };
            if !satellites.contains_key(sat) || !HOSTS.contains(&val(host, "kind")) {
                continue;
            }
            let n = top(host, &by);
            let host = if HOSTS.contains(&val(n, "kind")) {
                n
            } else {
                host
            };
            let rank = match val(host, "kind") {
                "Pod" => 2,
                "ReplicaSet" => 1,
                _ => 0,
            };
            let pair = (rank, val(host, "id"));
            candidates
                .entry(sat)
                .and_modify(|n| *n = (*n).min(pair))
                .or_insert(pair);
        }
    }
    for &n in visible {
        let id = val(n, "id");
        if represented.contains_key(id) || folded.contains_key(id) || candidates.contains_key(id) {
            continue;
        }
        let owner = val(n, "owner");
        let members = if n["kind"] == "Pod" && (app || id != f.focus) {
            pods.remove(owner).unwrap_or_default()
        } else {
            vec![]
        };
        let index = model.hosts.len();
        represented.insert(id, index);
        let (node, basis) = if members.is_empty() {
            (Cow::Borrowed(n), n)
        } else {
            for m in &members {
                represented.insert(val(m, "id"), index);
            }
            let counts = distribution(&members);
            (
                Cow::Owned(
                    serde_json::json!({"id":format!("group:{owner}"),"kind":"Pod","name":format!("{} pods",members.len()),"owner":owner,"namespace":val(n,"namespace"),"health":HEALTH[severity(&counts)],"status":status(counts)}),
                ),
                by[owner],
            )
        };
        let parent = top(basis, &by);
        let name = if !val(basis, "app").is_empty() {
            val(basis, "app")
        } else {
            val(parent, "app")
        };
        lanes.push(if !name.is_empty() {
            Some((format!("app:{name}"), name.to_owned()))
        } else if HOSTS.contains(&val(basis, "kind")) {
            Some((
                format!("owner:{}", val(parent, "id")),
                val(parent, "name").to_owned(),
            ))
        } else {
            None
        });
        model.hosts.push(Host {
            node,
            pods: members,
            chips: vec![],
            pos: (0., 0.),
        });
    }
    for (rs, owner) in folded {
        if let Some(&idx) = represented.get(owner) {
            represented.insert(rs, idx);
        }
    }
    for (sat, (_, host)) in candidates {
        if let Some(&idx) = represented.get(host) {
            model.hosts[idx].chips.push(satellites[sat]);
        }
    }
    for host in &mut model.hosts {
        host.chips.sort_by_key(|n| {
            (
                SATELLITES.iter().position(|&k| k == val(n, "kind")),
                val(n, "name"),
            )
        });
    }

    let mut drawn = HashSet::new();
    let mut links = vec![];
    for e in edges {
        let (Some(&a), Some(&b)) = (
            represented.get(val(e, "source")),
            represented.get(val(e, "target")),
        ) else {
            continue;
        };
        if a != b && drawn.insert((a, b, val(e, "relation"))) {
            links.push((a, b, val(e, "relation")));
        }
    }
    // A selected Pod already reached through an exposed workload should
    // not draw a second parallel route from the same Service.
    let exposed: HashSet<_> = links
        .iter()
        .filter(|(_, _, r)| *r == "exposes")
        .map(|&(source, target, _)| (source, target))
        .collect();
    if !exposed.is_empty() {
        links.retain(|&(source, target, relation)| {
            if relation != "selects" {
                return true;
            }
            let mut cursor = model.hosts[target].node.as_ref();
            for _ in 0..8 {
                if represented
                    .get(val(cursor, "id"))
                    .is_some_and(|&id| exposed.contains(&(source, id)))
                {
                    return false;
                }
                let Some(&next) = by.get(val(cursor, "owner")) else {
                    break;
                };
                cursor = next;
            }
            true
        });
    }
    if app {
        // Service -> workload, route -> Service, Gateway -> route.
        for _ in 0..3 {
            for &(a, b, r) in &links {
                if r != "runs-on" && lanes[a].is_none() {
                    lanes[a] = lanes[b].clone();
                }
            }
        }
        for &(a, b, _) in &links {
            if lanes[b].is_none() {
                lanes[b] = lanes[a].clone();
            }
        }
    }
    let mut grouped: BTreeMap<String, Lane> = BTreeMap::new();
    for (i, key) in lanes.into_iter().enumerate() {
        let (key, label) = if app {
            key.unwrap_or_else(|| ("other".into(), "Other resources".into()))
        } else {
            ("focus".into(), String::new())
        };
        let lane = grouped.entry(key.clone()).or_insert_with(|| Lane {
            label,
            other: key == "other",
            ..Default::default()
        });
        let host = &model.hosts[i];
        lane.hosts.push(i);
        lane.size += 1 + host.chips.len();
        if host.pods.is_empty() {
            if host.node["missing"] != true {
                lane.counts[count(&host.node)] += 1;
            }
        } else {
            for pod in &host.pods {
                lane.counts[count(pod)] += 1;
            }
        }
    }
    model.edges = links.into_iter().map(|(a, b, _)| (a, b)).collect();
    let mut frames: Vec<_> = grouped.into_values().collect();
    frames.sort_by(|a, b| {
        (a.other, severity(&a.counts).min(2), &a.label).cmp(&(
            b.other,
            severity(&b.counts).min(2),
            &b.label,
        ))
    });
    let ranks = ranks(&model, &frames);
    let mut boxes = vec![];
    let pad = if app { 20. } else { 0. };
    let header = if app { 34. } else { 0. };
    let mut area = 0.;
    for lane in &frames {
        let mut columns: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &idx in &lane.hosts {
            columns.entry(ranks[idx]).or_default().push(idx);
        }
        let heights: Vec<_> = columns
            .values()
            .map(|ids| {
                ids.iter()
                    .map(|&i| model.hosts[i].height() + 20.)
                    .sum::<f32>()
                    - 20.
            })
            .collect();
        let tallest = heights.iter().copied().fold(0., f32::max);
        for (c, (ids, ch)) in columns.values().zip(heights).enumerate() {
            let mut y = header + pad + (tallest - ch) / 2.;
            for &idx in ids {
                let host = &mut model.hosts[idx];
                host.pos = (pad + c as f32 * 312., y);
                y += host.height() + 20.;
            }
        }
        let size = (
            columns.len() as f32 * 312. - 76. + pad * 2.,
            tallest + header + pad * 2.,
        );
        area += (size.0 + 28.) * (size.1 + 28.);
        boxes.push(size);
    }
    let widest = boxes.iter().map(|b| b.0).fold(0., f32::max);
    let limit = if width > 0. && height > 0. {
        ((area * width / height).sqrt() * 1.08)
            .min(width / 0.6)
            .max(widest)
    } else {
        2200f32.max(widest)
    };
    let (mut x, mut y, mut row_height) = (0., 0., 0f32);
    for (lane, (w, h)) in frames.iter_mut().zip(boxes) {
        if x > 0. && x + w > limit {
            x = 0.;
            y += row_height + 28.;
            row_height = 0.;
        }
        lane.bounds = (x, y, w, h);
        for &idx in &lane.hosts {
            let pt = &mut model.hosts[idx].pos;
            pt.0 += x;
            pt.1 += y;
        }
        model.width = model.width.max(x + w);
        model.height = model.height.max(y + h);
        x += w + 28.;
        row_height = row_height.max(h);
    }
    if app {
        model.lanes = frames;
    }
    model
}

pub(super) fn health_bar(pods: &[&Value], index: usize, z: f32, p: P) -> El {
    let c = distribution(pods);
    let mut bar = row()
        .key(format!("pod-health-{index}"))
        .help(status(c))
        .size(54. * z, 5. * z)
        .gap(1.5 * z)
        .clip_rounded(3. * z)
        .fill(p.ctrl);
    for (i, n) in c.into_iter().enumerate() {
        if n > 0 {
            bar = bar.child(
                el().key(format!("pod-health-{index}-{}", HEALTH[i]))
                    .min_w(3. * z)
                    .w(0.)
                    .grow(n as f32 / pods.len() as f32)
                    .h_full()
                    .fill(tone(i, p)),
            );
        }
    }
    bar
}
pub(super) fn frame(lane: &Lane, index: usize, x: f32, y: f32, z: f32, p: P) -> El {
    let (_, _, w, h) = lane.bounds;
    let c = lane.counts;
    let level = severity(&c);
    let color = tone(level, p);
    let mut text = format!(
        "{} resource{}",
        lane.size,
        if lane.size == 1 { "" } else { "s" }
    );
    if c[0] > 0 {
        text.push_str(&format!(" · {} failing", c[0]));
    }
    if c[1] > 0 {
        text.push_str(&format!(" · {} degraded", c[1]));
    }
    if c[0] + c[1] == 0 && c[3] > 0 {
        text.push_str(" · healthy");
    }
    col()
        .key(format!("app-lane-{index}"))
        .absolute(x, y)
        .size(w * z, h * z)
        .radius(14. * z)
        .fill(if level == 0 {
            p.red.alpha(0.04)
        } else {
            p.win.alpha(0.55)
        })
        .border(z, if level < 2 { color.alpha(0.3) } else { p.line })
        .child(
            row()
                .w_full()
                .h(38. * z)
                .px(16. * z)
                .gap(7. * z)
                .center_y()
                .child(dot(7. * z, color))
                .child(label(&lane.label, 13. * z, 600., p.fg).help(lane.label.clone()))
                .child(label(&text, 11.5 * z, 400., p.sub).help(text)),
        )
}

fn select(s: &mut Workspace, id: &str) {
    s.panel.graph.menu = false;
    if s.panel.target.is_null() {
        s.panel.focus = id.to_owned();
    }
    s.panel.graph.selected = id.to_owned();
}
pub(super) fn dependencies(
    mut graph: El,
    f: &Panel,
    host: &Host,
    index: usize,
    x: f32,
    y: f32,
    z: f32,
    p: P,
) -> El {
    let shown = host.shown();
    if shown == 0 {
        return graph;
    }
    let rows = host.chips.len().min(4);
    graph = graph.child(
        el().absolute(x + 8. * z, y + 60. * z)
            .size(z, (19. + 32. * (rows - 1) as f32) * z)
            .fill(p.line),
    );
    for n in 0..rows {
        let sy = y + (66. + n as f32 * 32.) * z;
        graph = graph.child(
            el().absolute(x + 8. * z, sy + 13. * z)
                .size(10. * z, z)
                .fill(p.line),
        );
        let base = |key: String, title: &str| {
            area(key, title, p)
                .absolute(x + 18. * z, sy)
                .size(168. * z, 26. * z)
                .px(8. * z)
                .gap(6. * z)
                .radius(6. * z)
                .fill(p.card)
        };
        let chip = if n == shown {
            let id = val(&host.node, "id").to_owned();
            let text = format!("+{} more", host.chips.len() - shown);
            base(format!("satellite-more-{index}"), &text)
                .child(label(text, 11.5 * z, 500., p.sub))
                .on_press(move |s: &mut Workspace| select(s, &id))
        } else {
            let sat = host.chips[n];
            let missing = sat["missing"] == true;
            let name = val(sat, "name");
            let kind = val(sat, "kind");
            let title = format!("{kind} {name}{}", if missing { " (not found)" } else { "" });
            let id = val(sat, "id").to_owned();
            let selected = id == f.graph.selected;
            let mut item = base(format!("satellite-{index}-{n}"), &title)
                .help(title)
                .border(
                    if selected { 1.5 * z } else { 0.5 * z },
                    if selected {
                        p.blue
                    } else if missing {
                        p.orange
                    } else {
                        p.line
                    },
                )
                .child(pic(kind_icon(kind), 12. * z, p.dim))
                .child(label(name, 11.5 * z, 400., p.sub).grow(1.))
                .on_press(move |s: &mut Workspace| select(s, &id));
            if missing {
                item = item.child(label("missing", 10. * z, 500., p.orange));
            } else {
                let target = sat.clone();
                item = item.on_double_press(move |s: &mut Workspace| inspect(&target, s));
            }
            item
        };
        graph = graph.child(chip);
    }
    graph
}

pub(super) fn split(s: &mut Workspace, owner: &str) {
    s.panel.graph.ungrouped.insert(owner.to_owned());
    s.panel.graph.selected.clear();
    s.panel.reset_viewport(false);
}

pub(super) fn group_summary(f: &Panel, host: &Host, w: f32, h: f32, p: P) -> El {
    let owner = val(&host.node, "owner").to_owned();
    let resource = list(&f.data, "nodes").iter().find(|x| x["id"] == owner);
    let mut lines = col()
        .w_full()
        .gap(7.)
        .padding(12.)
        .child(
            row()
                .w_full()
                .center_y()
                .child(label(val(&host.node, "name"), 14., 600., p.fg).grow(1.))
                .child(
                    tool("close-summary", "Close summary", &i::X, p)
                        .size(22., 22.)
                        .on_press(|s: &mut Workspace| s.panel.graph.selected.clear()),
                ),
        )
        .child(label(val(&host.node, "status"), 12., 400., p.sub));
    if let Some(target) = resource {
        lines = lines.child(label(
            format!("Pods of {}", val(target, "name")),
            12.,
            500.,
            p.sub,
        ));
        if target["missing"] != true && !val(target, "uid").is_empty() {
            let dest = target.clone();
            lines = lines.child(
                button(
                    "pod-open-owner",
                    &format!("Open {}", val(target, "kind")),
                    p,
                )
                .on_press(move |s: &mut Workspace| inspect(&dest, s)),
            );
        }
    }
    lines = lines
        .child(
            button("pod-ungroup", "Show each pod", p)
                .on_press(move |s: &mut Workspace| split(s, &owner)),
        )
        .child(hline(p));
    for (i, &pod) in host.pods.iter().take(50).enumerate() {
        let target = pod.clone();
        let name = val(pod, "name");
        lines = lines.child(
            area(format!("pod-member-{i}"), name, p)
                .w_full()
                .h(27.)
                .gap(6.)
                .child(dot(7., health(pod, p)))
                .child(label(name, 12., 500., p.fg).grow(1.).help(name.to_owned()))
                .child(label(val(pod, "status"), 11., 400., p.sub))
                .on_press(move |s: &mut Workspace| inspect(&target, s)),
        );
    }
    if host.pods.len() > 50 {
        lines = lines.child(label(
            format!("and {} more", host.pods.len() - 50),
            11.,
            400.,
            p.sub,
        ));
    }
    let width = (w - 20.).clamp(170., 270.);
    col()
        .absolute((w - width - 10.).max(0.), 10.)
        .size(width, (h - 20.).clamp(100., 390.))
        .fill(p.card)
        .border(1., p.line)
        .radius(10.)
        .box_shadow(tab_shadow(true, p))
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use serde_json::json;

    fn fixture() -> rune::Runtime<Workspace> {
        let mut rt = setup("detail");
        click(&mut rt, "topology");
        rt.update(|s,_|{
            let f=&mut s.panel;
            f.namespace="shop".into();
            f.target=Value::Null;
            f.focus.clear();
            f.graph.selected.clear();
            f.data=json!({
                "nodes":[
                    {"id":"d","name":"orders","kind":"Deployment","group":"apps","namespace":"shop","health":"healthy","uid":"d1","app":"Store"},
                    {"id":"r","name":"orders-rs","kind":"ReplicaSet","group":"apps","namespace":"shop","health":"healthy","owner":"d"},
                    {"id":"p1","name":"alpha","kind":"Pod","namespace":"shop","health":"error","owner":"r","uid":"p1"},
                    {"id":"p2","name":"beta","kind":"Pod","namespace":"shop","health":"warning","owner":"r","uid":"p2"},
                    {"id":"p3","name":"gamma","kind":"Pod","namespace":"shop","health":"healthy","owner":"r","uid":"p3"},
                    {"id":"cm","name":"config","kind":"ConfigMap","namespace":"shop","health":"error","app":"chart","uid":"cfg"},
                    {"id":"s","name":"token","kind":"Secret","namespace":"shop","missing":true},
                    {"id":"sa","name":"reader","kind":"ServiceAccount","namespace":"shop"},
                    {"id":"hpa","name":"autoscale","kind":"HorizontalPodAutoscaler","namespace":"shop"},
                    {"id":"pdb","name":"budget","kind":"PodDisruptionBudget","namespace":"shop"}
                ],
                "edges":[
                    {"source":"d","target":"r","relation":"owns"},
                    {"source":"r","target":"p1","relation":"owns"},
                    {"source":"r","target":"p2","relation":"owns"},
                    {"source":"r","target":"p3","relation":"owns"},
                    {"source":"p1","target":"cm","relation":"mounts"},
                    {"source":"p3","target":"s","relation":"mounts"},
                    {"source":"p2","target":"sa","relation":"uses"},
                    {"source":"hpa","target":"d","relation":"scales"},
                    {"source":"pdb","target":"p2","relation":"protects"}
                ]
            });
        });
        settle(&mut rt);
        rt
    }
    #[test]
    fn application_model_folds_one_revision_and_aggregates_visible_pods() {
        let rt = fixture();
        let f = &rt.state.panel;
        let model = layout(f, &visible_nodes(f), 1100., 720.);
        assert_eq!(model.lanes.len(), 1);
        assert_eq!(model.lanes[0].label, "Store");
        assert_eq!(model.lanes[0].counts, [1, 1, 0, 2]);
        assert_eq!(model.lanes[0].size, 7);
        assert_eq!(model.edges, [(0, 1)]);
        assert_eq!(model.hosts[1].node["id"], "group:r");
        assert_eq!(
            model.hosts[1].node["status"],
            "1 ready · 1 pending · 1 failing"
        );
        assert_eq!(model.hosts[0].chips.len(), 5);
        assert_eq!(model.hosts[0].shown(), 3);
        assert_eq!(model.hosts[0].chips[0]["id"], "cm");
        assert!(rt.find("app-lane-0").is_some());
        for h in ["error", "warning", "healthy"] {
            assert!(rt.find(&format!("pod-health-1-{h}")).is_some());
        }
        assert!(rt.find("pod-health-1-unknown").is_none());
    }
    #[test]
    fn satellite_selection_missing_guard_and_overflow_open_real_summary() {
        let mut rt = fixture();
        click(&mut rt, "satellite-0-0");
        assert_eq!(rt.state.panel.graph.selected, "cm");
        assert!(rt.find("open-node").is_some());
        click(&mut rt, "close-summary");
        click(&mut rt, "satellite-0-1");
        assert_eq!(rt.state.panel.graph.selected, "s");
        assert!(rt.find("open-node").is_none());
        assert!(rt.find("focus-node").is_none());
        click(&mut rt, "close-summary");
        click(&mut rt, "satellite-more-0");
        assert_eq!(rt.state.panel.graph.selected, "d");
        assert!(rt.find("open-node").is_some());
        assert!(rt.find("satellite-0-3").is_none());
        click(&mut rt, "overflow-resource-1");
        assert_eq!(rt.state.panel.graph.selected, "pdb");
    }
    #[test]
    fn group_selection_and_show_each_pod_do_not_use_a_synthetic_target() {
        let mut rt = fixture();
        click(&mut rt, "node-1");
        assert_eq!(rt.state.panel.graph.selected, "group:r");
        assert!(rt.find("pod-member-2").is_some());
        assert!(rt.find("open-node").is_none());
        assert!(rt.find("focus-node").is_none());
        click(&mut rt, "pod-ungroup");
        assert!(rt.state.panel.graph.ungrouped.contains("r"));
        assert!(rt.find("pod-health-1").is_none());
        assert!(rt.find("node-3").is_some());
        click(&mut rt, "graph-filter");
        click(&mut rt, "graph-check-Show each pod");
        assert!(rt.state.panel.graph.each_pod);
        click(&mut rt, "graph-check-Show each pod");
        assert!(!rt.state.panel.graph.each_pod);
        click(&mut rt, "graph-filter");
        assert!(rt.find("pod-health-1").is_some());
        assert!(rt.state.panel.target.is_null());
    }

    #[test]
    fn focused_pod_remains_a_card_and_focus_does_not_create_lanes() {
        let mut rt = fixture();
        rt.update(|s, _| {
            s.panel.target = json!({"name":"alpha","kind":"Pod","namespace":"shop"});
            s.panel.focus = "p1".into();
            s.panel.expand_neighbors = true;
        });
        let f = &rt.state.panel;
        let model = layout(f, &visible_nodes(f), 900., 700.);
        assert!(model.lanes.is_empty());
        assert!(
            model
                .hosts
                .iter()
                .any(|h| h.node["id"] == "p1" && h.pods.is_empty())
        );
        assert!(
            model
                .hosts
                .iter()
                .any(|h| h.node["id"] == "group:r" && h.pods.len() == 2)
        );
        assert!(model.hosts.iter().all(|h| h.chips.is_empty()));
    }

    #[test]
    fn member_selection_opens_the_real_pod_with_its_uid() {
        let mut rt = fixture();
        let row = rt.state.desk.item().unwrap();
        let name = row.name.clone();
        let uid = row.uid.clone();
        rt.update(|s, _| {
            let pod = &mut s.panel.data["nodes"][2];
            pod["name"] = json!(name);
            pod["uid"] = json!(uid);
        });
        settle(&mut rt);
        click(&mut rt, "node-1");
        // "beta" sorts before checkout, "gamma" sorts after it.
        click(&mut rt, "pod-member-1");
        assert!(rt.state.grid.topology.is_some());
        assert_eq!(rt.state.desk.item().unwrap().uid, uid);
    }

    #[test]
    fn lane_order_and_service_edges_use_the_owner_chain() {
        let mut rt = fixture();
        rt.update(|s,_|{
            let f=&mut s.panel;
            f.data["nodes"].as_array_mut().unwrap().extend([
                json!({"id":"svc","name":"orders","kind":"Service","namespace":"shop"}),
                json!({"id":"d2","name":"alpha","kind":"Deployment","namespace":"shop","health":"healthy","app":"Alpha"}),
                json!({"id":"other","name":"unknown","kind":"Widget","namespace":"shop","health":"error"}),
            ]);
            f.data["edges"].as_array_mut().unwrap().extend([
                json!({"source":"svc","target":"d","relation":"exposes"}),
                json!({"source":"svc","target":"p1","relation":"selects"}),
            ]);
        });
        let f = &rt.state.panel;
        let model = layout(f, &visible_nodes(f), 1100., 720.);
        assert_eq!(
            model
                .lanes
                .iter()
                .map(|lane| lane.label.as_str())
                .collect::<Vec<_>>(),
            ["Store", "Alpha", "Other resources"]
        );
        assert_eq!(model.edges.len(), 2);
        let x = |id: &str| {
            model
                .hosts
                .iter()
                .find(|h| h.node["id"] == id)
                .unwrap()
                .pos
                .0
        };
        assert!(x("svc") < x("d") && x("d") < x("group:r"));
        for lane in &model.lanes {
            let (x, y, w, h) = lane.bounds;
            assert!(x + w <= model.width && y + h <= model.height);
        }
    }

    #[test]
    fn overview_header_resolves_provider_without_replacing_context() {
        let mut rt = setup("pods");
        rt.update(|s, _| s.open_panel(Page::Overview));
        for (cluster, key) in [
            ("arn:aws:eks:eu-west-1:123:cluster/example", "aws"),
            ("gke_project_region_example", "gcp"),
            ("aks-example", "azure"),
            ("plain", "other"),
        ] {
            rt.update(|s, _| s.panel.cluster = cluster.into());
            settle(&mut rt);
            assert!(
                rt.find(&format!("overview-provider-{key}")).is_some(),
                "missing {key}"
            );
            assert_eq!(rt.state.panel.cluster, cluster);
        }
    }
}
