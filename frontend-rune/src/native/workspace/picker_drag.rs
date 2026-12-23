//! In-process cluster moves. A context name alone cannot identify its window,
//! the mounted picker, or the assignment that was dragged.
use super::*;
use rune::DragPayload;
use std::sync::Arc;

struct Member {
    context: String,
    from: u64,
    session: Arc<()>,
}

impl Member {
    fn current(&self, s: &Workspace) -> bool {
        let m = &s.manager;
        s.desk.picker == Some(Picker::Cluster)
            && s.picker_page == 1
            && Arc::ptr_eq(&self.session, &m.group_drag.session)
            && s.desk.clusters.contains(&self.context)
            && m.group(&self.context) == self.from
            && m.edit.is_none()
            && m.alias.is_none()
            && !m.busy()
            && !m.context_busy(&self.context)
            && !m.pending.values().any(|t| {
                matches!(
                    t,
                    Task::Groups | Task::Assignments | Task::Contexts | Task::Metadata
                )
            })
    }

    fn accepts(&self, s: &Workspace, to: u64) -> bool {
        self.from != to
            && self.current(s)
            && (to == 0 || s.manager.groups.iter().any(|group| group["id"] == to))
    }
}

pub(super) fn source(item: El, m: &manager::Manager, name: &str) -> El {
    let member = Member {
        context: name.to_owned(),
        from: m.group(name),
        session: m.group_drag.session.clone(),
    };
    item.drag_threshold(5.)
        .drag_preview_label(m.member_name(name))
        .on_drag_payload(move |s: &Workspace| {
            member.current(s).then(|| {
                DragPayload::new(Member {
                    context: member.context.clone(),
                    from: member.from,
                    session: member.session.clone(),
                })
            })
        })
        .on_payload_drag_start(|s: &mut Workspace, payload, _| {
            if let Some(member) = payload.downcast_ref::<Member>() {
                s.cancel_cluster_click();
                s.manager.group_drag.source = Some(member.context.clone());
            }
        })
        .on_payload_drag_end(|s: &mut Workspace, _, _| {
            s.manager.group_drag.source = None;
            s.manager.group_drag.target = None;
        })
}

pub(super) fn target(mut item: El, m: &manager::Manager, id: u64, p: P) -> El {
    if m.group_drag.target == Some(id) {
        item = item.box_shadow(rune::Shadow {
            spread: 3.,
            color: p.blue.alpha(0.35),
            ..Default::default()
        });
    }
    item.accepts_payload(move |s: &Workspace, payload| {
        payload
            .downcast_ref::<Member>()
            .is_some_and(|member| member.accepts(s, id))
    })
    .on_payload_hover(move |s: &mut Workspace, event, _| {
        let target = &mut s.manager.group_drag.target;
        if !event.left() {
            *target = Some(id);
        } else if *target == Some(id) {
            *target = None;
        }
    })
    .on_payload_drop_as(move |s: &mut Workspace, member: &Member, _, _| {
        if member.accepts(s, id) {
            s.assign_group(&member.context, id);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    use rune::KeyEvent;

    #[test]
    fn member_drag_hover_and_escape_never_activate_a_context_or_send_a_move() {
        let mut rt = setup("picker");
        rt.update(|s, _| s.manager.groups = vec![json!({"id":7,"name":"West"})]);
        click(&mut rt, "picker-tab-1");
        let (x, y) = rt.find("group-7").unwrap();
        for key in [
            "cluster-name-demo-west",
            "open-demo-west",
            "assign-demo-west",
        ] {
            let (mut sx, sy) = rt.find(key).unwrap();
            if key == "open-demo-west" {
                sx = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(key))
                    .unwrap()
                    .rect[0]
                    + 12.;
            }
            rt.pointer_down(sx, sy);
            rt.pointer_move(x, y);
            settle(&mut rt);
            assert!(rt.active_app_drag().is_some(), "{key}");
            assert_eq!(rt.state.manager.group_drag.target, Some(7), "{key}");
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.active_app_drag().is_none());
            assert!(rt.state.manager.group_drag.target.is_none());
            rt.pointer_up(sx, sy);
            settle(&mut rt);
            assert!(rt.state.manager.assign.is_none());
            assert!(rt.state.manager.pending.is_empty() && rt.state.manager.error.is_empty());
            assert!(rt.state.desk.current().cluster.is_empty() && rt.state.desk.tx.is_none());
            assert_eq!(rt.state.manager.group("demo-west"), 0);
        }
    }

    #[test]
    fn drops_reject_stale_assignments_targets_and_foreign_pickers() {
        let make = || {
            let mut s = Workspace::default();
            fixture::open(&mut s, "picker", true);
            s.manager.groups = vec![json!({"id":7,"name":"West"})];
            s.picker_tab(1);
            s
        };
        let mut s = make();
        let member = Member {
            context: "demo-west".to_owned(),
            from: 0,
            session: s.manager.group_drag.session.clone(),
        };
        assert!(member.accepts(&s, 7));
        assert!(!member.accepts(&s, 8));
        assert!(!member.accepts(&s, 0));
        assert!(!member.accepts(&make(), 7));
        s.manager.assigned = json!({"demo-west":7});
        assert!(!member.accepts(&s, 7));
        s.manager.assigned = Value::Null;
        s.picker_tab(0);
        s.picker_tab(1);
        assert!(!member.accepts(&s, 7));
    }
}
