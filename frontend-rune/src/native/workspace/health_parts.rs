//! Health report components. Keep issue choices local to the current disclosure.
use super::*;
use crate::inspection::Link;
use serde_json::json;

pub(in crate::view::panels::reports) fn score_ring(
    key: &str,
    name: &str,
    value: &Value,
    size: f32,
    p: P,
) -> El {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let Some(score) = value.as_f64() else {
        return label("–", 14., 500., p.sub).key(key).w(size);
    };
    let tint = if score >= 85. {
        p.green
    } else if score >= 60. {
        p.orange
    } else {
        p.red
    };
    let width = (size / 11.).round().max(4.);
    let arc = |fraction: f32| {
        rune::Path::arc(
            [size / 2.; 2],
            (size - width) / 2.,
            -FRAC_PI_2,
            TAU * fraction - FRAC_PI_2,
        )
    };
    let shape = rune::Shape::new()
        .stroke_path(&arc(1.), width, rune::LineCap::Round, p.sub.alpha(0.18))
        .stroke_path(
            &arc((score as f32).clamp(0., 100.) / 100.),
            width,
            rune::LineCap::Round,
            tint,
        );
    rune::canvas(shape)
        .key(key)
        .label(format!("{name} {score} of 100"))
        .size(size, size)
        .center()
        .child(label(score.to_string(), (size / 3.4).round(), 600., p.fg))
}

pub(in crate::view::panels::reports) fn empty(
    key: &str,
    title: &str,
    detail: &str,
    action: Option<El>,
    p: P,
) -> El {
    let mut body = col()
        .key(key)
        .role("status")
        .w_full()
        .center()
        .padding(24.)
        .gap(8.)
        .child(label(title, 14., 600., p.fg));
    if !detail.is_empty() {
        body = body.child(label(detail, 12.5, 400., p.sub).wrap())
    }
    if let Some(action) = action {
        body = body.child(action)
    }
    body
}

fn valid_link(resource: &Value, cluster: &str) -> Option<Link> {
    if !resource.is_object()
        || cluster.is_empty()
        || resource["cluster"]
            .as_str()
            .is_some_and(|c| !c.is_empty() && c != cluster)
    {
        return None;
    }
    let l = resource_link(resource)?;
    (!l.namespace.is_empty()
        || matches!(
            l.kind.as_str(),
            "Node" | "Namespace" | "ClusterRole" | "ClusterRoleBinding"
        ))
    .then_some(l)
}

pub(in crate::view::panels::reports) fn reference(
    key: &str,
    resource: &Value,
    cluster: &str,
    p: P,
) -> El {
    let target = valid_link(resource, cluster);
    let name = title(resource);
    let Some(link) = target else {
        return label(name, 12., 400., p.sub);
    };
    let cluster = cluster.to_owned();
    area(key, &name, p)
        .gap(5.)
        .h(21.)
        .px(4.)
        .min_w(0.)
        .help(name)
        .child(label(&link.kind, 11.5, 500., p.sub))
        .child(label(&link.name, 12., 500., p.blue))
        .child(label(&link.namespace, 12., 400., p.sub))
        .on_press(move |s: &mut Workspace| {
            if matches!(s.panel.page, Issues | Audit)
                && s.panel.cluster == cluster
                && s.desk.current().cluster == cluster
                && s.panel.pending.is_none()
            {
                s.panel_close();
                s.follow_link(link.clone(), false)
            }
        })
}

fn log_kind(l: &Link) -> Option<Kind> {
    KINDS
        .iter()
        .copied()
        .find(|k| k.3 == l.kind && k.api_version() == l.api && Desk::log_resource(*k).is_some())
}

fn selected<'a>(s: &Workspace, issue: &'a Value) -> Option<&'a Value> {
    let affected = list(issue, "affected");
    if affected.is_empty() {
        Some(&issue["resource"])
    } else {
        affected.iter().find(|v| **v == s.health.choice.target)
    }
}

fn member<'a>(issue: &'a Value, target: &Value) -> Option<&'a Value> {
    if target["kind"] != "Pod" {
        return None;
    }
    let mut matches = list(issue, "members").iter().filter(|v| {
        v["name"] == target["name"]
            && (val(v, "namespace").is_empty() || v["namespace"] == target["namespace"])
            && (val(v, "uid").is_empty()
                || val(target, "uid").is_empty()
                || v["uid"] == target["uid"])
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn subject(s: &Workspace, issue: &Value, target: &Value) -> Option<(Link, String)> {
    let mut link = valid_link(target, &s.panel.cluster)?;
    let Some(m) = member(issue, target) else {
        return Some((link, String::new()));
    };
    if !val(m, "uid").is_empty() {
        link.uid = val(m, "uid").to_owned()
    }
    if !link.valid() {
        return None;
    }
    let containers = list(m, "containers");
    let picked = &s.health.choice.container;
    let container = containers
        .iter()
        .find(|v| v.as_str() == Some(picked))
        .or_else(|| containers.first())
        .and_then(Value::as_str)
        .unwrap_or_default();
    if container.len() > 63
        || !container
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return None;
    }
    Some((link, container.to_owned()))
}

impl Workspace {
    fn issue_logs(&mut self, link: Link, container: String) {
        let Some(kind) = log_kind(&link) else { return };
        if self.demo {
            let mut list = self.desk.secondary(0, kind);
            list.tx = None;
            list.watch();
            fixture::populate_list(&mut list);
            let key = format!("{}/{}", link.namespace, link.name);
            let Some(item) = list
                .inventory
                .rows
                .get(&key)
                .filter(|i| link.uid.is_empty() || i.uid == link.uid)
            else {
                self.notice = Some("This resource has no logs in the offline demo.".into());
                return;
            };
            self.health_stream(kind, item.clone(), &container);
        } else {
            self.operation_id += 1;
            let path = link.path(&self.panel.cluster);
            self.health.choice.logs = Some((self.operation_id, link, container));
            self.desk
                .send(engine::Request::Operation(self.operation_id, path, None));
        }
    }

    pub(crate) fn health_logs_result(
        &mut self,
        link: Link,
        container: &str,
        res: &engine::Response,
    ) {
        if self.panel.page != Issues || !scope(self) || self.panel.pending.is_some() {
            return;
        }
        let Some(kind) = log_kind(&link) else { return };
        let same_target = list(&self.panel.data, "issues")
            .iter()
            .enumerate()
            .any(|(n, v)| {
                let key = if val(v, "id").is_empty() {
                    format!("row-{n}")
                } else {
                    format!("id-{}", val(v, "id"))
                };
                key == self.panel.second.text
                    && selected(self, v)
                        .and_then(|r| subject(self, v, r))
                        .is_some_and(|(l, c)| l == link && c == container)
            });
        if !same_target {
            return;
        }
        match res {
            Ok(v) if link.identifies(v) => {
                self.health_stream(kind, Item::from(&v["metadata"], kind), container)
            }
            Ok(_) => {
                self.notice = Some("Resource changed or was replaced. Open the issue again.".into())
            }
            Err(e) => self.notice = Some(e.clone()),
        }
    }

    fn health_stream(&mut self, kind: Kind, item: Item, container: &str) {
        self.panel_close();
        let (key, uid) = (item.key.clone(), item.uid.clone());
        self.stream_item(kind, item);
        if container.is_empty() {
            return;
        }
        let desk = self.list_mut(self.grid.logs);
        if desk.current().parked().is_some() {
            desk.tab()
                .restore_reference(key, uid, Some(container.to_owned()))
        } else if desk.tail.container != container
            && desk.item().is_some_and(|i| i.uid == uid && i.key == key)
        {
            desk.tail.container = container.into();
            desk.start_logs();
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Logs,
    Inspect,
    Remember,
    Review,
    Fix,
    Group,
}

fn act(s: &mut Workspace, n: usize, cluster: &str, expected: &(Link, String), action: Action) {
    if s.panel.page != Issues
        || s.panel.pending.is_some()
        || s.panel.cluster != cluster
        || s.desk.current().cluster != cluster
    {
        return;
    }
    let Some(issue) = list(&s.panel.data, "issues").get(n) else {
        return;
    };
    let key = if val(issue, "id").is_empty() {
        format!("row-{n}")
    } else {
        format!("id-{}", val(issue, "id"))
    };
    if key != s.panel.second.text {
        return;
    }
    let target = if matches!(action, Action::Group) {
        if selected(s, issue).is_some() {
            return;
        }
        &issue["resource"]
    } else if let Some(r) = selected(s, issue) {
        r
    } else {
        return;
    };
    let Some((link, container)) = subject(s, issue, target).filter(|x| x == expected) else {
        return;
    };
    match action {
        Action::Logs => s.issue_logs(link, container),
        Action::Inspect => {
            s.panel_close();
            s.follow_link(link, false)
        }
        Action::Remember => {
            let (item, t) = (issue.clone(), target.clone());
            s.health_case(&item, &t);
            if let Some(case) = s.health.active_mut() {
                case.container = container
            }
        }
        Action::Fix | Action::Group | Action::Review => {
            let fix = matches!(action, Action::Fix);
            if fix && (!list(issue, "affected").is_empty() || issue["count"] != 1) {
                return;
            }
            let mut draft = if fix {
                format!(
                    "Find the root cause of this issue on {} and prepare a fix.",
                    title(target)
                )
            } else {
                format!(
                    "Investigate this issue on {}. Separate observations from hypotheses, cite timestamped evidence and identify missing checks. Shared ownership alone does not establish a common cause. Do not make changes.",
                    title(target)
                )
            };
            if let Some(count) = issue["count"].as_u64() {
                draft.push_str(&format!(" Affected objects: {count}."))
            }
            if !container.is_empty() {
                draft.push_str(&format!(" Unready container: {container}."))
            }
            if let Some(m) = member(issue, target)
                && let Some(n) = m["restarts"].as_u64()
            {
                draft.push_str(&format!(" {n} cumulative restarts across all containers."))
            }
            let affected = list(issue, "affected");
            if !affected.is_empty() && valid_link(&issue["resource"], cluster).is_some() {
                draft.push_str(&format!(" Host grouping: {}.", title(&issue["resource"])));
                // A selected member is already the first subject. Bound the group context
                // and exclude unsupported references and raw event text.
                let mut included = 0;
                for r in affected
                    .iter()
                    .filter(|r| *r != target && valid_link(r, cluster).is_some())
                    .take(20)
                {
                    draft.push_str(&format!("\nAffected: {}", title(r)));
                    included += 1;
                }
                let omitted = affected
                    .len()
                    .saturating_sub(included + usize::from(affected.contains(target)));
                if omitted > 0 {
                    draft.push_str(&format!("\nOmitted {omitted} more objects."))
                }
            }
            if let Some(reason) = issue["reason"].as_str().filter(|r| {
                !r.is_empty()
                    && r.len() <= 100
                    && r.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            }) {
                draft.push_str(&format!(" Reason: {reason}."))
            }
            let t = json!({"name":link.name,"namespace":link.namespace,"kind":link.kind,"apiVersion":link.api,"uid":link.uid});
            s.open_target(Chat, t);
            if s.panel.page == Chat {
                s.panel.first = TextEdit::new(draft);
                if fix {
                    s.panel.fix_mode = Some(actions::FixMode::Code)
                }
            }
        }
    }
}

pub(in crate::view::panels::reports) fn issue_actions(
    s: &Workspace,
    n: usize,
    issue: &Value,
    p: P,
) -> El {
    let mut out = col().w_full().gap(4.).px(10.);
    let affected = list(issue, "affected");
    let owner = &issue["resource"];
    let chosen = selected(s, issue);
    let choice = &s.health.choice;
    let control = |key: String, text: &str, action: Action, r: &Value| {
        let cluster = s.panel.cluster.clone();
        let expected = subject(s, issue, r);
        let id = val(issue, "id").to_owned();
        button(&key, text, p)
            .disabled(expected.is_none())
            .on_press(move |s: &mut Workspace| {
                if let Some(expected) = &expected
                    && list(&s.panel.data, "issues")
                        .get(n)
                        .is_some_and(|v| val(v, "id") == id)
                {
                    act(s, n, &cluster, expected, action)
                }
            })
    };
    if !affected.is_empty() {
        if val(issue, "virtualOwner").is_empty() && owner["kind"] == "Service" {
            out = out.child(para(
                "Shared host Service. These pods may belong to different virtual workloads.",
                p.sub,
            ))
        }
        let caption = chosen
            .map(title)
            .unwrap_or_else(|| format!("Choose one of {} affected objects…", affected.len()));
        let mut picker = bar().child(
            button(&format!("issue-affected-{n}"), &caption, p)
                .label("Affected object")
                .on_press(|s: &mut Workspace| {
                    s.health.choice.choosing = !s.health.choice.choosing;
                    s.health.choice.containers = false;
                }),
        );
        if chosen.is_none() {
            picker = picker.child(control(
                format!("issue-group-review-{n}"),
                "Review group evidence",
                Action::Group,
                owner,
            ))
        }
        out = out.child(picker);
        if choice.choosing {
            let mut menu = col().w_full().gap(3.).child(
                button("issue-affected-clear", "Clear selection", p)
                    .on_press(|s: &mut Workspace| s.health.choice = Default::default()),
            );
            for (i, r) in affected.iter().enumerate() {
                let t = r.clone();
                menu = menu.child(
                    button(&format!("issue-affected-{n}-{i}"), &title(r), p)
                        .disabled(valid_link(r, &s.panel.cluster).is_none())
                        .on_press(move |s: &mut Workspace| {
                            s.health.choice = Default::default();
                            s.health.choice.target = t.clone();
                        }),
                );
            }
            return out.child(menu);
        }
    }
    let Some(target) = chosen else { return out };
    let Some((link, container)) = subject(s, issue, target) else {
        return out.child(para("This resource is unavailable for inspection.", p.sub));
    };
    if let Some(m) = member(issue, target) {
        let compare = format!(
            "Compare restarts · {} across all containers",
            inventory::num(m, "restarts")
        );
        out = out.child(
            area(format!("issue-restarts-{n}"), &compare, p)
                .h(27.)
                .w_full()
                .gap(6.)
                .child(pic(
                    if choice.compare { &i::DOWN } else { &i::RIGHT },
                    12.,
                    p.sub,
                ))
                .child(label(compare, 12., 500., p.fg))
                .on_press(|s: &mut Workspace| s.health.choice.compare = !s.health.choice.compare),
        );
        if choice.compare {
            let peer = &m["readyPeer"];
            if !val(peer, "name").is_empty()
                && peer["name"] != target["name"]
                && (val(peer, "namespace").is_empty() || peer["namespace"] == link.namespace)
                && (val(peer, "cluster").is_empty() || peer["cluster"] == s.panel.cluster)
            {
                let r = json!({"name":peer["name"],"namespace":link.namespace,"kind":link.kind,"apiVersion":link.api,"uid":peer["uid"]});
                out = out
                    .child(
                        bar()
                            .child(label("Same controller UID ·", 12., 400., p.sub))
                            .child(reference(
                                &format!("issue-peer-{n}"),
                                &r,
                                &s.panel.cluster,
                                p,
                            )),
                    )
                    .child(para(
                        format!(
                            "Ready with {} cumulative restarts. Pod ages may differ.",
                            inventory::num(peer, "restarts")
                        ),
                        p.sub,
                    ))
            } else {
                out = out.child(para(
                    "No unambiguous Ready sibling in this snapshot.",
                    p.sub,
                ))
            }
        }
        if !container.is_empty() {
            out = out.child(
                bar()
                    .child(label("Unready container", 12., 500., p.sub))
                    .child(
                        button(
                            &format!("issue-container-{n}"),
                            &format!("{container}  ⌄"),
                            p,
                        )
                        .label("Unready container")
                        .on_press(|s: &mut Workspace| {
                            s.health.choice.containers = !s.health.choice.containers
                        }),
                    ),
            );
            if choice.containers {
                for (i, c) in list(m, "containers")
                    .iter()
                    .filter_map(Value::as_str)
                    .enumerate()
                {
                    let name = c.to_owned();
                    out = out.child(button(&format!("issue-container-{n}-{i}"), c, p).on_press(
                        move |s: &mut Workspace| {
                            s.health.choice.container = name.clone();
                            s.health.choice.containers = false;
                            s.health.choice.logs = None;
                        },
                    ))
                }
            }
        }
    }
    let mut buttons = bar();
    if log_kind(&link).is_some() {
        buttons = buttons.child(
            control(
                format!("issue-logs-{n}"),
                if choice.logs.is_some() {
                    "Checking…"
                } else {
                    "Logs"
                },
                Action::Logs,
                target,
            )
            .disabled(choice.logs.is_some()),
        )
    }
    let idx = affected
        .iter()
        .position(|v| v == target)
        .map_or(0, |i| i + 1);
    let save = if idx == 0 {
        format!("investigate-{n}")
    } else {
        format!("investigate-{n}-{idx}")
    };
    buttons = buttons
        .child(control(
            format!("issue-target-{n}-{idx}"),
            "Inspect",
            Action::Inspect,
            target,
        ))
        .child(
            control(save, "Save investigation", Action::Remember, target)
                .help("Save identifiers and counts for this session"),
        );
    let mut review = bar().child(control(
        format!("issue-review-{n}"),
        "Review AI context",
        Action::Review,
        target,
    ));
    if affected.is_empty() && issue["count"] == 1 {
        review = review.child(control(
            format!("issue-fix-{n}"),
            "Prepare fix",
            Action::Fix,
            target,
        ));
    }
    out.child(buttons).child(review)
}
#[cfg(test)]
#[path = "health_parts_tests.rs"]
mod tests;
