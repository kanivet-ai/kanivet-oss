use super::*;
const STATUSES: [(&str, &str); 5] = [
    ("expired", "Expired"),
    ("critical", "Under 14 days"),
    ("warning", "Under 30 days"),
    ("ok", "Valid"),
    ("invalid", "Invalid"),
];
fn rank(x: &Value) -> usize {
    STATUSES
        .iter()
        .position(|(k, _)| x["status"] == *k)
        .unwrap_or(4)
}
fn label_for(x: &Value) -> &'static str {
    if x["status"] == "invalid" && x["certManager"]["secretMissing"] == true {
        "Not issued"
    } else {
        STATUSES[rank(x)].1
    }
}
fn display_name(x: &Value) -> &str {
    x["commonName"]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| x["sans"][0].as_str())
        .unwrap_or_else(|| val(&x["owner"], "name"))
}
fn issuer(x: &Value) -> String {
    let managed = &x["certManager"]["issuerRef"];
    if !val(managed, "name").is_empty() {
        return format!("{} {}", val(managed, "kind"), val(managed, "name"));
    }
    if x["selfSigned"] == true {
        return "Self-signed".into();
    }
    let value = first(x, &["issuerOrganization", "issuerCommonName", "issuer"]);
    if value.is_empty() {
        "Unknown issuer".into()
    } else {
        value.into()
    }
}
fn expiry(x: &Value) -> i64 {
    let t = inventory::timestamp(val(x, "notAfter"));
    if t == 0 { i64::MAX } else { t }
}
pub(super) fn bin(x: &Value) -> Option<usize> {
    if val(x, "notAfter").is_empty() {
        return None;
    }
    if x["status"] == "expired" {
        return Some(0);
    }
    Some((1 + x["daysLeft"].as_i64().unwrap_or_default().max(0) as usize / 7).min(14))
}
fn days(x: &Value) -> String {
    if val(x, "notAfter").is_empty() {
        return "Not issued".into();
    }
    let days = x["daysLeft"].as_i64().unwrap_or_default();
    if x["status"] == "expired" {
        return if days == -1 {
            "Expired yesterday".into()
        } else {
            format!("Expired {} days ago", days.unsigned_abs())
        };
    }
    match days {
        0 => "Expires today".into(),
        1 => "1 day left".into(),
        _ => format!("{days} days left"),
    }
}
fn id(x: &Value) -> String {
    if !val(x, "id").is_empty() {
        return val(x, "id").into();
    }
    let r = &x["owner"];
    format!(
        "{}/{}/{}/{}",
        val(r, "kind"),
        val(r, "namespace"),
        val(r, "name"),
        val(x, "fingerprintSha256")
    )
}
fn sort_cmp(a: &Value, b: &Value, key: &str) -> std::cmp::Ordering {
    match key {
        "name" => display_name(a).cmp(display_name(b)),
        "namespace" => val(&a["owner"], "namespace").cmp(val(&b["owner"], "namespace")),
        "issuer" => issuer(a).cmp(&issuer(b)),
        "expires" => expiry(a).cmp(&expiry(b)),
        "key" => val(a, "keyAlgorithm")
            .cmp(val(b, "keyAlgorithm"))
            .then_with(|| inventory::num(a, "keySize").cmp(&inventory::num(b, "keySize"))),
        "usedBy" => list(a, "usedBy").len().cmp(&list(b, "usedBy").len()),
        _ => rank(a)
            .cmp(&rank(b))
            .then_with(|| expiry(a).cmp(&expiry(b))),
    }
    .then_with(|| val(a, "id").cmp(val(b, "id")))
}
pub(super) fn visible<'a>(rows: &'a [Value], f: &Panel) -> Vec<(usize, &'a Value)> {
    let state = &f.reports;
    let q = f.filter.text.trim().to_lowercase();
    let mut filtered: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, x)| {
            (state.status.is_empty() || x["status"] == state.status)
                && (state.source.is_empty() || x["source"] == state.source)
                && (state.bin.is_none() || bin(x) == state.bin)
                && (q.is_empty()
                    || [
                        display_name(x),
                        val(&x["owner"], "name"),
                        val(&x["owner"], "namespace"),
                        &issuer(x),
                    ]
                    .into_iter()
                    .chain(list(x, "sans").iter().filter_map(Value::as_str))
                    .any(|s| s.to_lowercase().contains(&q)))
        })
        .collect();
    filtered.sort_by(|(_, a), (_, b)| sort_cmp(a, b, state.sort));
    if state.descending {
        filtered.reverse()
    }
    if f.section == "issuer" {
        let mut worst = std::collections::BTreeMap::<String, usize>::new();
        for (_, v) in &filtered {
            let x = worst.entry(issuer(v)).or_insert(4);
            *x = (*x).min(rank(v))
        }
        filtered.sort_by_cached_key(|(_, x)| {
            let k = issuer(x);
            (worst[&k], k)
        })
    }
    filtered
}
fn stats(rows: &[Value], f: &Panel, p: P) -> El {
    let mut options = strip();
    for (status, title) in STATUSES {
        let n = rows.iter().filter(|x| x["status"] == status).count();
        if n == 0 && status == "invalid" {
            continue;
        }
        let active = f.reports.status == status;
        options = options.child(
            pill(
                &format!("cert-status-{status}"),
                &format!("{n}  {title}"),
                active,
                p,
            )
            .on_press(move |s: &mut Workspace| {
                s.panel.reports.status = if active { "" } else { status }
            }),
        )
    }
    controls(options)
}
fn timeline(rows: &[Value], f: &Panel, p: P) -> El {
    let mut counts = [0; 15];
    let mut single: [Option<&Value>; 15] = [None; 15];
    for x in rows {
        if let Some(i) = bin(x) {
            counts[i] += 1;
            single[i] = Some(x)
        }
    }
    let peak = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
    let mut chart = row().w_full().h(28.).gap(3.);
    for (i, n) in counts.into_iter().enumerate() {
        let ink = match i {
            0..=2 => p.red,
            3..=5 => p.orange,
            _ => p.green,
        };
        let active = f.reports.bin == Some(i);
        let name = match i {
            0 => "Expired".into(),
            1 => "This week".into(),
            14 => "Later".into(),
            _ => format!("In {} wk", i - 1),
        };
        let title = format!("{name} · {n} certificates");
        let selected = if n == 1 && !active {
            single[i].map(id).unwrap_or_default()
        } else {
            String::new()
        };
        chart = chart.child(
            area(format!("cert-bin-{i}"), &title, p)
                .help(title)
                .grow(1.)
                .w(0.)
                .h_full()
                .center()
                .radius(5.)
                .fill(if n == 0 {
                    p.ctrl
                } else {
                    ink.alpha(0.1 + 0.38 * n as f32 / peak)
                })
                .border(if active { 1.5 } else { 0. }, p.blue)
                .child(label(
                    if n > 0 { n.to_string() } else { String::new() },
                    11.,
                    550.,
                    p.fg,
                ))
                .on_press(move |s: &mut Workspace| {
                    s.panel.reports.bin = if active { None } else { Some(i) };
                    s.panel.second = TextEdit::new(&selected)
                }),
        )
    }
    let mut axis = row().w_full();
    for name in ["Expired", "Now", "2 wk", "30 days", "Later"] {
        if name != "Expired" {
            axis = axis.child(space())
        }
        axis = axis.child(label(name, 11., 450., p.sub))
    }
    col()
        .w_full()
        .gap(4.)
        .child(subtitle("Expiry over the next 90 days", p))
        .child(chart)
        .child(axis)
}
fn validity(c: &Value, p: P) -> El {
    let a = inventory::timestamp(val(c, "notBefore"));
    let b = inventory::timestamp(val(c, "notAfter"));
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let elapsed = if a == 0 || b == 0 {
        0.
    } else if b <= a {
        1.
    } else {
        ((now - a) as f32 / (b - a) as f32).clamp(0., 1.)
    };
    let ink = status(val(c, "status"), p);
    col()
        .w_full()
        .gap(5.)
        .child(
            row()
                .w_full()
                .h(5.)
                .fill(p.ctrl)
                .radius(3.)
                .child(
                    el().w(0.)
                        .grow(elapsed * 100.)
                        .h_full()
                        .fill(ink)
                        .radius(3.),
                )
                .child(el().w(0.).grow((1. - elapsed) * 100.)),
        )
        .child(note(
            format!(
                "{}   ·   {}   ·   {}",
                val(c, "notBefore"),
                days(c),
                val(c, "notAfter")
            ),
            ink,
        ))
}
fn relation(r: &Value, key: &str, p: P) -> El {
    let title = resource(r);
    let mut row_ = row()
        .w_full()
        .center_y()
        .gap(7.)
        .h(31.)
        .child(label(&title, 12., 500., p.fg).help(title).grow(1.));
    if let Some(target) = link(r, key, p) {
        row_ = row_.child(target)
    }
    row_
}
pub(super) fn detail(c: &Value, report: &Value, index: usize, inline: bool, p: P) -> El {
    let mut body = card(p).key(format!("certificate-card-{index}"));
    let mut top = row()
        .w_full()
        .h(30.)
        .center_y()
        .gap(7.)
        .child(label(display_name(c), 14., 600., p.fg).grow(1.))
        .child(label(label_for(c), 12., 550., status(val(c, "status"), p)));
    if !inline {
        top = top.child(
            button("certificate-close", "Close", p)
                .on_press(|s: &mut Workspace| s.panel.second = TextEdit::default()),
        )
    }
    body = body
        .child(top)
        .child(note(format!("Issued by {}", issuer(c)), p.sub));
    if !val(c, "notAfter").is_empty() {
        body = body.child(validity(c, p))
    }
    if !val(c, "parseError").is_empty() {
        body = body.child(note(val(c, "parseError"), p.red))
    }
    for issue in list(report, "issues")
        .iter()
        .filter(|i| i["certificateId"].is_string() && i["certificateId"] == c["id"])
    {
        body = body.child(note(
            val(issue, "message"),
            status(val(issue, "severity"), p),
        ));
    }
    if !inline
        && (c["status"] != "ok"
            || list(report, "issues")
                .iter()
                .any(|i| i["certificateId"].is_string() && i["certificateId"] == c["id"]))
    {
        let r = if c["certManager"]["certificate"].is_object() {
            &c["certManager"]["certificate"]
        } else if let Some(item) = list(c, "usedBy").first() {
            item
        } else {
            &c["owner"]
        };
        let text = format!(
            "Fix this TLS certificate problem on {}. The certificate is {}. Check Ingress and Gateway hosts, the cert-manager Certificate and the issuer.",
            resource(r),
            label_for(c)
        );
        body = body.child(fix("cert-fix", "Fix with AI", r, text, p))
    }
    let sans = list(c, "sans")
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if !sans.is_empty() {
        body = body
            .child(subtitle("Subject alternative names", p))
            .child(note(sans, p.fg))
    }
    if !list(c, "chain").is_empty() {
        body = body.child(subtitle("Chain", p))
    }
    for item in list(c, "chain") {
        body = body.child(note(
            format!(
                "{} → {} · {}{}",
                val(item, "subject"),
                val(item, "issuer"),
                val(item, "notAfter"),
                if item["isCA"] == true { " · CA" } else { "" }
            ),
            p.sub,
        ));
    }
    for (key, title) in [
        ("subject", "Subject"),
        ("issuer", "Issuer"),
        ("serialNumber", "Serial"),
        ("keyAlgorithm", "Key"),
        ("signatureAlgorithm", "Signature"),
        ("fingerprintSha256", "SHA-256"),
    ] {
        let value = val(c, key);
        if !value.is_empty() {
            let size = if key == "keyAlgorithm" && c["keySize"].is_number() {
                format!(" · {} bits", c["keySize"])
            } else {
                String::new()
            };
            body = body.child(note(format!("{title}   {value}{size}"), p.sub));
        }
    }
    if !inline {
        body = body
            .child(subtitle("Stored in", p))
            .child(relation(&c["owner"], "cert-owner", p))
    }
    if !list(c, "usedBy").is_empty() {
        body = body.child(subtitle("Used by", p))
    }
    for (n, item) in list(c, "usedBy").iter().enumerate() {
        body = body.child(relation(item, &format!("cert-use-{index}-{n}"), p));
        let hosts = list(item, "hosts")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if !hosts.is_empty() {
            body = body.child(note(hosts, p.sub))
        }
    }
    let cm = &c["certManager"];
    if cm.is_object() {
        let state = if cm["ready"] == true {
            "Ready"
        } else {
            "Not ready"
        };
        body = body
            .child(subtitle("cert-manager", p))
            .child(note(
                format!(
                    "{state} · {} pending · {} failed",
                    inventory::num(cm, "pendingRequests"),
                    inventory::num(cm, "failedRequests")
                ),
                p.fg,
            ))
            .child(relation(
                &cm["certificate"],
                &format!("cert-manager-{index}"),
                p,
            ))
            .child(relation(
                &cm["issuerRef"],
                &format!("cert-issuer-{index}"),
                p,
            ));
        for key in ["renewalTime", "reason", "message"] {
            if !val(cm, key).is_empty() {
                body = body.child(note(format!("{key}   {}", val(cm, key)), p.sub))
            }
        }
        for cond in list(cm, "conditions") {
            body = body.child(note(
                format!(
                    "{} · {} · {} · {}",
                    val(cond, "type"),
                    val(cond, "status"),
                    val(cond, "reason"),
                    val(cond, "message")
                ),
                p.sub,
            ))
        }
    }
    body
}

pub(super) fn render(f: &Panel, p: P) -> El {
    let d = &f.data["data"];
    let rows = list(d, "certificates");
    if d.is_null() {
        return failure(f, "Reading certificates…", p);
    }
    let visible = visible(rows, f);
    let mut content = col().w_full().gap(7.);
    for w in list(d, "warnings").iter().filter_map(Value::as_str) {
        content = content.child(note(w, p.orange))
    }
    let mut modes = strip();
    for (key, title) in [("table", "List"), ("issuer", "By issuer")] {
        let active = if key == "table" {
            f.section != "issuer"
        } else {
            f.section == "issuer"
        };
        modes = modes.child(
            pill(&format!("cert-{key}"), title, active, p)
                .on_press(move |s: &mut Workspace| s.panel.section = key.into()),
        )
    }
    content = content
        .child(
            bar()
                .child(el().min_w(0.).grow(1.).child(searchbar(f, p)))
                .child(modes),
        )
        .child(stats(rows, f, p))
        .child(timeline(rows, f, p));
    for issue in list(d, "issues")
        .iter()
        .filter(|x| val(x, "certificateId").is_empty())
    {
        content = content.child(note(
            val(issue, "message"),
            status(val(issue, "severity"), p),
        ))
    }
    let mut sources = strip();
    for (key, title) in [
        ("", "All"),
        ("secret", "Secrets"),
        ("webhook", "Webhooks"),
        ("cert-manager", "Pending"),
    ] {
        sources = sources.child(
            pill(
                &format!("cert-source-{}", if key.is_empty() { "all" } else { key }),
                title,
                f.reports.source == key,
                p,
            )
            .on_press(move |s: &mut Workspace| s.panel.reports.source = key),
        )
    }
    sources = sources.child(label(
        format!("{} of {}", visible.len(), rows.len()),
        12.,
        500.,
        p.sub,
    ));
    if !f.reports.status.is_empty()
        || !f.reports.source.is_empty()
        || f.reports.bin.is_some()
        || !f.filter.text.is_empty()
    {
        sources = sources.child(button("cert-clear", "Clear filters", p).on_press(
            |s: &mut Workspace| {
                s.panel.reports.status = "";
                s.panel.reports.source = "";
                s.panel.reports.bin = None;
                s.panel.filter = TextEdit::default()
            },
        ))
    }
    content = content.child(controls(sources));
    let mut sorts = strip();
    for (key, title) in [
        ("status", "Status"),
        ("name", "Name"),
        ("namespace", "Namespace"),
        ("issuer", "Issuer"),
        ("expires", "Expires"),
        ("key", "Key"),
        ("usedBy", "Used by"),
    ] {
        let active = f.reports.sort == key || (key == "status" && f.reports.sort.is_empty());
        let mark = if !active {
            ""
        } else if f.reports.descending {
            " ↓"
        } else {
            " ↑"
        };
        sorts = sorts.child(
            pill(
                &format!("cert-sort-{key}"),
                &format!("{title}{mark}"),
                active,
                p,
            )
            .on_press(move |s: &mut Workspace| {
                s.panel.reports.descending = active && !s.panel.reports.descending;
                s.panel.reports.sort = key
            }),
        )
    }
    content = content.child(controls(sorts));
    if visible.is_empty() {
        content = content.child(
            label(
                if rows.is_empty() {
                    "No certificates found."
                } else {
                    "No certificates match these filters."
                },
                13.,
                500.,
                p.sub,
            )
            .key("cert-empty"),
        )
    }
    let mut group = String::new();
    for (index, c) in visible {
        let title = display_name(c);
        let source = issuer(c);
        if f.section == "issuer" && source != group {
            group = source.clone();
            content = content.child(subtitle(&group, p))
        }
        let selected = id(c);
        let open = f.second.text == selected;
        content = content.child(
            area(format!("report-row-{index}"), title, p)
                .w_full()
                .gap(9.)
                .px(8.)
                .h(43.)
                .fill(if open { p.blue.alpha(0.12) } else { CLEAR })
                .child(dot(7., status(val(c, "status"), p)))
                .child(
                    col()
                        .w(0.)
                        .grow(1.)
                        .gap(3.)
                        .child(label(title, 13., 550., p.fg))
                        .child(label(
                            format!("{} · {}", val(&c["owner"], "namespace"), source),
                            11.,
                            400.,
                            p.sub,
                        )),
                )
                .child(label(label_for(c), 12., 500., status(val(c, "status"), p)))
                .child(label(days(c), 12., 500., p.sub))
                .child(label(
                    format!("{} uses", list(c, "usedBy").len()),
                    11.,
                    400.,
                    p.sub,
                ))
                .on_press(move |s: &mut Workspace| {
                    s.panel.second = if open {
                        TextEdit::default()
                    } else {
                        TextEdit::new(&selected)
                    }
                }),
        );
        if open {
            content = content.child(detail(c, d, index, false, p))
        }
    }
    if f.section == "issuer" {
        for entry in list(d, "issuers") {
            content = content.child(note(
                format!(
                    "{} · {} · {} · {}",
                    resource(&entry["ref"]),
                    val(entry, "type"),
                    if entry["ready"] == true {
                        "Ready"
                    } else {
                        "Not ready"
                    },
                    val(entry, "message")
                ),
                p.sub,
            ));
        }
    }
    scroll(content)
}
