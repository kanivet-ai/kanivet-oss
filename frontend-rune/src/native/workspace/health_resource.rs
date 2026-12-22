use super::*;
use crate::inventory::list;

pub(super) fn resource_section(s: &Workspace, p: P) -> Option<El> {
    let target = s.health_target()?;
    if s.health.cluster != s.desk.current().cluster || s.health.resource.as_ref() != Some(&target) {
        return None;
    }
    let slot = s.health.slots.get("resource")?;
    let items = list(&slot.data, "issues");
    let active = list(&slot.data, "findings")
        .iter()
        .filter(|v| v["ignored"] != true)
        .collect::<Vec<_>>();
    if items.is_empty() && active.is_empty() && slot.error.is_empty() {
        return None;
    }
    let body = col()
        .w_full()
        .child(line(p))
        .child(section(s, "health", "Health", &i::ISSUES, p));
    if !s.section_open("health") {
        return Some(body);
    }
    let mut out = group_for(p).padding(10.).gap(6.);
    if !slot.error.is_empty() {
        out = out
            .child(paragraph(
                "Update failed · showing any previously checked results.",
                p.orange,
            ))
            .child(
                area("resource-health-retry", "Try again", p)
                    .h(24.)
                    .child(label("Try again", 12., 500., p.blue))
                    .on_press(|s: &mut Workspace| s.health_resource(true)),
            );
    }
    for (n, item) in items.iter().enumerate() {
        let id = val(item, "id").to_owned();
        let name = val(item, "title");
        out = out
            .child(
                area(format!("resource-issue-{n}"), name, p)
                    .w_full()
                    .h(28.)
                    .child(label(name, 12., 600., p.blue).help(name.to_owned()))
                    .on_press(move |s: &mut Workspace| {
                        s.open_panel(Page::Issues);
                        if s.panel.page == Page::Issues && !id.is_empty() {
                            s.panel.second = TextEdit::new(format!("id-{id}"));
                        }
                    }),
            )
            .child(paragraph(val(item, "message"), p.sub));
    }
    let checks = list(&slot.data, "checks");
    if !active.is_empty() {
        for entry in active {
            let check = checks.iter().find(|c| c["id"] == entry["checkId"]);
            let name = check
                .map(|c| val(c, "title"))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| val(entry, "checkId"));
            out = out
                .child(
                    label(
                        name,
                        12.,
                        600.,
                        if entry["severity"] == "critical" {
                            p.red
                        } else {
                            p.orange
                        },
                    )
                    .help(name.to_owned()),
                )
                .child(paragraph(val(entry, "message"), p.sub));
            if let Some(check) = check
                && !val(check, "explanation").is_empty()
            {
                out = out.child(paragraph(val(check, "explanation"), p.sub));
            }
        }
        let name = target.name;
        out = out.child(
            area("resource-audit", "Open Audit", p)
                .h(25.)
                .child(label("Open Audit", 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| {
                    s.open_panel(Page::Audit);
                    if s.panel.page == Page::Audit {
                        s.panel.filter = TextEdit::new(&name)
                    }
                }),
        );
    }
    Some(body.child(out))
}
