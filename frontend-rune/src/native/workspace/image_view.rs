use super::*;
use images::{ImageTab, Read, View};
use serde_json::Value;

fn size(n: &Value) -> String {
    let mut value = n.as_f64().unwrap_or_default();
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if value < 1024. || unit == "TiB" {
            return if unit == "B" {
                format!("{value:.0} B")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.;
    }
    String::new()
}
fn short(v: &str) -> String {
    v.chars().take(19).collect()
}

pub(super) fn tab(s: &Workspace, p: P, t: &ImageTab) -> El {
    let id = t.id;
    let active = t.active
        && !s.comparison_on(t.pane)
        && !s.topology_on(t.pane)
        && s.grid.image_on(t.pane).is_some();
    let close = move |s: &mut Workspace| {
        if let Some(t) = s.grid.images.remove(&id) {
            s.grid.close_empty(t.pane)
        }
    };
    area(format!("image-tab-{id}"), &t.reference, p)
        .h(26.)
        .max_w(206.)
        .px(8.)
        .gap(6.)
        .fill(if active { p.card } else { CLEAR })
        .box_shadow(tab_shadow(active, p))
        .child(pic(&i::STORAGE, 14., if active { p.blue } else { p.sub }))
        .child(
            label(
                images::short_reference(&t.reference),
                11.5,
                400.,
                if active { p.fg } else { p.sub },
            )
            .help(t.reference.clone()),
        )
        .child(
            area(format!("close-image-{id}"), "Close image", p)
                .size(16., 22.)
                .center()
                .child(pic(&i::X, 11., p.sub))
                .on_press(close),
        )
        .on_press(move |s: &mut Workspace| s.focus_image(id))
        .on_middle_press(close)
}
fn button(key: &str, title: &str, p: P) -> El {
    area(key, title, p)
        .h(26.)
        .px(10.)
        .center()
        .fill(p.ctrl)
        .child(label(title, 12., 500., p.fg))
}
fn copy(key: &str, title: &str, v: &str, p: P) -> El {
    let value = v.to_owned();
    tool(key, title, &i::COPY, p)
        .size(23., 23.)
        .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(value.clone()))
}
fn heading(text: &str, p: P) -> El {
    label(text, 12., 600., p.sub).h(22.)
}
fn kv(key: &str, value: &str, p: P) -> El {
    row()
        .w_full()
        .h(32.)
        .center_y()
        .px(10.)
        .gap(8.)
        .fill(p.card)
        .child(label(key, 12., 500., p.sub).w(146.).help(key.to_owned()))
        .child(
            mono(value, 12., 400., p.fg)
                .grow(1.)
                .help(value.to_owned())
                .selectable(true),
        )
}
fn overview(t: &ImageTab, p: P) -> El {
    let c = &t.info["config"];
    let mut out = col()
        .w_full()
        .padding(14.)
        .gap(1.)
        .child(heading("Runtime", p));
    for (field, title) in [
        ("entrypoint", "Entrypoint"),
        ("cmd", "Command"),
        ("user", "User"),
        ("workingDir", "Working directory"),
        ("exposedPorts", "Exposed ports"),
        ("volumes", "Volumes"),
        ("stopSignal", "Stop signal"),
        ("platform", "Platform"),
        ("author", "Author"),
    ] {
        let mut v = if field == "platform" {
            val(&t.info, field).to_owned()
        } else if c[field].is_array() {
            list(c, field)
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(if matches!(field, "entrypoint" | "cmd") {
                    " "
                } else {
                    ", "
                })
        } else {
            val(c, field).to_owned()
        };
        if v.is_empty() {
            match field {
                "entrypoint" | "cmd" => v = "none".into(),
                "user" => v = "root (no USER set)".into(),
                _ => continue,
            }
        }
        out = out.child(kv(title, &v, p));
    }
    out = out.child(el().h(10.)).child(heading("Environment", p));
    if list(c, "env").is_empty() {
        out = out.child(label("No environment variables", 12., 400., p.sub).h(28.))
    }
    for e in list(c, "env") {
        let value = if e["redacted"] == true {
            "Hidden"
        } else {
            val(e, "value")
        };
        out = out.child(kv(val(e, "name"), value, p))
    }
    if let Some(labels) = c["labels"].as_object().filter(|v| !v.is_empty()) {
        out = out.child(el().h(10.)).child(heading("Labels", p));
        for (k, v) in labels {
            out = out.child(kv(k, v.as_str().unwrap_or_default(), p))
        }
    }
    scroll(out)
}
fn scroll(content: El) -> El {
    fill()
        .min_w(0.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
}
fn layers(t: &ImageTab, p: P) -> El {
    let id = t.id;
    let mut out = col()
        .w_full()
        .padding(14.)
        .gap(4.)
        .child(heading("Layers", p));
    let layers = list(&t.info, "layers");
    let max = layers
        .iter()
        .filter_map(|v| v["size"].as_u64())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    if layers.is_empty() {
        out = out.child(label("No filesystem layers", 13., 400., p.sub))
    }
    for layer in layers {
        let n = layer["index"].as_u64().unwrap_or_default();
        let title = val(layer, "createdBy");
        let text = if title.is_empty() {
            val(layer, "digest")
        } else {
            title
        };
        let fraction = layer["size"].as_u64().unwrap_or_default() as f32 / max;
        out = out.child(
            area(format!("image-layer-{n}"), text, p)
                .w_full()
                .h(42.)
                .px(12.)
                .gap(9.)
                .fill(p.card)
                .child(label(format!("{}", n + 1), 12., 500., p.sub).w(26.))
                .child(mono(text, 12., 400., p.fg).grow(1.).help(text.to_owned()))
                .child(
                    row()
                        .w(84.)
                        .h(5.)
                        .radius(3.)
                        .fill(p.ctrl)
                        .child(el().h(5.).w(fraction * 84.).radius(3.).fill(p.blue)),
                )
                .child(label(size(&layer["size"]), 11.5, 500., p.sub).w(70.))
                .child(pic(&i::RIGHT, 12., p.dim))
                .on_press(move |s: &mut Workspace| {
                    if let Some(t) = s.grid.images.get_mut(&id) {
                        t.view = View::Files
                    }
                    s.image_read(id, Read::Layer(n))
                }),
        );
    }
    let history = list(&t.info, "history");
    if history.iter().any(|e| e["emptyLayer"] == true) {
        out = out.child(heading("Build steps without filesystem changes", p));
        for h in history.iter().filter(|e| e["emptyLayer"] == true) {
            out = out.child(kv(val(h, "created"), val(h, "createdBy"), p))
        }
    }
    scroll(out)
}
fn submit(s: &mut Workspace, id: u64) {
    if let Some(t) = s.grid.images.get(&id) {
        let q = t.query.text.trim();
        s.image_read(
            id,
            if q.is_empty() {
                Read::Directory("/".into())
            } else {
                Read::Search(q.into())
            },
        );
    }
}
fn files(t: &ImageTab, p: P) -> El {
    let id = t.id;
    let root = move |s: &mut Workspace| s.image_read(id, Read::Directory("/".into()));
    let mut tools = row()
        .w_full()
        .h(34.)
        .center_y()
        .gap(6.)
        .child(
            search(
                field(&t.query, "image-query", "Search files…", p, 28.)
                    .on_edit(move |s: &mut Workspace| {
                        &mut s.grid.images.get_mut(&id).unwrap().query
                    })
                    .on_key_preview(
                        move |s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
                            if e.key == Key::Enter {
                                submit(s, id);
                                return true;
                            }
                            if e.key == Key::Escape {
                                root(s);
                                return true;
                            }
                            false
                        },
                    ),
                p,
                28.,
            )
            .grow(1.),
        )
        .child(
            button("image-search", "Search", p).on_press(move |s: &mut Workspace| submit(s, id)),
        );
    let listing = &t.files;
    let layer = listing["layer"].as_u64();
    let path = val(listing, "path");
    let name =
        if let Some(n) = layer {
            tools = tools.child(button("image-clear", "Clear layer filter", p).on_press(root));
            format!(
                "Layer {}   +{}  ~{}  −{}",
                n + 1,
                listing["added"],
                listing["modified"],
                listing["deleted"]
            )
        } else if listing["query"].is_string() {
            tools = tools.child(button("image-clear", "Clear", p).on_press(root));
            "Search results".into()
        } else {
            if path != "/" {
                let up = path
                    .rsplit_once('/')
                    .map(|x| x.0)
                    .filter(|x| !x.is_empty())
                    .unwrap_or("/")
                    .to_owned();
                tools = tools.child(button("image-up", "Up", p).on_press(
                    move |s: &mut Workspace| s.image_read(id, Read::Directory(up.clone())),
                ))
            }
            path.to_owned()
        };
    let entries = list(
        listing,
        if layer.is_some() {
            "changes"
        } else {
            "entries"
        },
    );
    let mut rows = col().w_full().gap(2.);
    if entries.is_empty() {
        rows = rows.child(label("No files found", 12., 400., p.sub))
    }
    for (idx, item) in entries.iter().enumerate() {
        let path = val(item, "path").to_owned();
        let title = if val(item, "name").is_empty() || listing["query"].is_string() {
            path.clone()
        } else {
            val(item, "name").to_owned()
        };
        let op = val(item, "op");
        let dir = item["type"] == "dir";
        let ink = match op {
            "deleted" => p.red,
            "added" => p.green,
            "modified" => p.orange,
            _ => p.fg,
        };
        let mut button = area(format!("image-entry-{idx}"), &title, p)
            .h(28.)
            .px(6.)
            .gap(5.)
            .w_full()
            .child(pic(
                if dir { &i::RIGHT } else { &i::ROW_CONFIGMAPS },
                13.,
                p.sub,
            ))
            .child(label(title, 12., 400., ink).grow(1.).help(path.clone()))
            .child(label(
                if op.is_empty() {
                    size(if dir {
                        &item["totalSize"]
                    } else {
                        &item["size"]
                    })
                } else {
                    op.into()
                },
                11.,
                500.,
                p.sub,
            ));
        if op != "deleted" {
            button = button.on_press(move |s: &mut Workspace| {
                s.image_read(
                    id,
                    if dir {
                        Read::Directory(path.clone())
                    } else {
                        Read::File(path.clone())
                    },
                )
            })
        }
        rows = rows.child(button)
    }
    if listing["truncated"] == true {
        rows = rows.child(label("Showing the first results", 12., 400., p.orange))
    }
    let file = &t.file;
    let preview = if file.is_null() {
        fill()
            .center()
            .child(label("Select a file to preview", 13., 400., p.sub))
    } else {
        let content = val(file, "content");
        let mut head = row().w_full().center_y().h(28.).child(
            mono(val(file, "path"), 12., 500., p.fg)
                .grow(1.)
                .help(val(file, "path").to_owned()),
        );
        if !content.is_empty() {
            head = head.child(copy("copy-image-file", "Copy contents", content, p))
        }
        let mut panel = fill().min_w(0.).gap(5.).child(head);
        if file["truncated"] == true {
            panel = panel.child(label("Preview truncated", 12., 500., p.orange))
        }
        let v = if file["binary"] == true {
            "Binary file"
        } else if content.is_empty() {
            "Empty file"
        } else {
            content
        };
        panel.child(scroll(
            text(v.to_owned())
                .wrap()
                .w_full()
                .font(TextStyle::new(12., 400.).mono().lh(17.))
                .selectable(true)
                .color(p.fg),
        ))
    };
    fill().padding(12.).gap(6.).child(tools).child(
        row()
            .w_full()
            .min_h(0.)
            .grow(1.)
            .gap(12.)
            .child(
                col()
                    .w(225.)
                    .min_h(0.)
                    .child(heading(&name, p))
                    .child(scroll(rows)),
            )
            .child(preview),
    )
}

pub(super) fn render(t: &ImageTab, p: P, w: f32) -> El {
    let id = t.id;
    let info = &t.info;
    let digest = val(info, "digest");
    let reference = &t.reference;
    let mut meta = row().w_full().h(20.).center_y().gap(5.);
    if digest.is_empty() {
        meta = meta.child(label(
            if t.error.is_empty() {
                "Fetching manifest…"
            } else {
                "Not available"
            },
            12.,
            400.,
            p.sub,
        ));
    } else {
        meta = meta
            .child(mono(short(digest), 11.5, 400., p.sub).help(digest.to_owned()))
            .child(copy("copy-image-digest", "Copy digest", digest, p))
            .child(label(
                format!("{}  ·  {}", size(&info["size"]), val(info, "authMethod")),
                11.5,
                400.,
                p.sub,
            ));
    }
    if w > 610. {
        let (key, title, caption) = if let Some(source) = &t.template {
            (
                "image-workload",
                "Return to workload",
                format!(
                    "{} {}/{}",
                    source.owner.kind, t.namespace, source.owner.name
                ),
            )
        } else {
            (
                "image-pod",
                "Return to pod",
                format!("Running in {}/{}", t.namespace, t.pod),
            )
        };
        meta = meta.child(
            area(key, title, p)
                .h(22.)
                .child(label(caption, 11.5, 400., p.blue))
                .on_press(move |s: &mut Workspace| {
                    if let Some(t) = s.grid.images.get_mut(&id) {
                        t.active = false;
                        let link = t
                            .template
                            .as_ref()
                            .map(|source| source.owner.clone())
                            .unwrap_or_else(|| inspection::Link {
                                uid: t.pod_uid.clone(),
                                ..inspection::Link::core("Pod", &t.pod, &t.namespace)
                            });
                        s.inspect_link(link, false)
                    }
                }),
        )
    }
    let mut head = row()
        .w_full()
        .h(88.)
        .px(14.)
        .gap(10.)
        .center_y()
        .fill(p.win)
        .child(
            el().size(36., 36.)
                .radius(10.)
                .fill(p.blue)
                .center()
                .child(pic(&i::STORAGE, 20., WHITE)),
        )
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(4.)
                .child(label(
                    reference.rsplit('/').next().unwrap_or(reference),
                    16.,
                    600.,
                    p.fg,
                ))
                .child(mono(reference, 11.5, 400., p.sub).help(reference.clone()))
                .child(meta),
        );
    if let Some(choices) = info["platforms"].as_array().filter(|v| v.len() > 1) {
        let selected = val(info, "platform");
        let next = choices[(choices
            .iter()
            .position(|v| v == selected)
            .unwrap_or_default()
            + 1)
            % choices.len()]
        .as_str()
        .unwrap_or_default()
        .to_owned();
        head = head.child(
            button("image-platform", selected, p)
                .help(format!("Switch to {next}"))
                .on_press(move |s: &mut Workspace| {
                    if let Some(t) = s.grid.images.get_mut(&id) {
                        t.platform = next.clone()
                    }
                    s.image_read(id, Read::Info)
                }),
        )
    }
    let mut out = fill().child(
        head.child(
            tool("reload-image", "Reload", &i::RELOAD, p)
                .on_press(move |s: &mut Workspace| s.image_read(id, Read::Info)),
        ),
    );
    let tag = &info["tag"];
    if tag["moved"] == true {
        out=out.child(label(format!("The pod runs {} but :{} now points at {}. A restart would pull a different image.",short(val(tag,"runningDigest")),val(tag,"tag"),short(val(tag,"currentDigest"))),12.,500.,p.orange).h(30.).px(14.))
    }
    let mut tabs = row().center_y().px(2.).h(26.).radius(7.).fill(p.ctrl);
    for (key, name, view) in [
        ("image-overview", "Overview".to_owned(), View::Overview),
        (
            "image-layers",
            if info.is_null() {
                "Layers".into()
            } else {
                format!("Layers ({})", list(info, "layers").len())
            },
            View::Layers,
        ),
        ("image-files", "Files".into(), View::Files),
    ] {
        let active = view == t.view;
        tabs = tabs.child(
            area(key, &name, p)
                .role("tab")
                .px(12.)
                .h(22.)
                .center()
                .fill(if active { p.card } else { CLEAR })
                .child(label(name, 12., 500., if active { p.fg } else { p.sub }))
                .on_press(move |s: &mut Workspace| s.image_view(id, view)),
        )
    }
    out = out
        .child(
            row()
                .h(42.)
                .w_full()
                .px(14.)
                .center_y()
                .fill(p.win)
                .child(tabs),
        )
        .child(hline(p));
    if !t.error.is_empty() && (info.is_null() || t.view == View::Files) {
        let (kind, detail) = t.error.split_once('|').unwrap_or(("", &t.error));
        let title = match kind {
            "auth" => "The registry needs credentials",
            "not_found" => "Image not found",
            "unreachable" => "Registry unreachable",
            "invalid" => "Invalid image reference",
            "too_large" => "Image too large",
            _ => "Could not inspect the image",
        };
        let retry = t.read.clone();
        out.child(
            fill()
                .center()
                .gap(12.)
                .child(label(title, 16., 600., p.fg))
                .child(
                    text(detail.to_owned())
                        .wrap()
                        .w((w - 48.).min(480.))
                        .color(p.sub)
                        .font(TextStyle::new(13., 400.)),
                )
                .child(
                    button("image-retry", "Try again", p)
                        .on_press(move |s: &mut Workspace| s.image_read(id, retry.clone())),
                ),
        )
    } else if t.pending.is_some() && (info.is_null() || t.view == View::Files) {
        let status = &t.progress;
        let msg = if info.is_null() {
            "Fetching manifest and config…".into()
        } else if status["indexing"] == true {
            format!(
                "Indexing layers   {} / {}   {}",
                status["layersDone"],
                status["layersTotal"],
                size(&status["bytesDone"])
            )
        } else {
            "Loading files…".into()
        };
        out.child(fill().center().child(label(msg, 13., 500., p.sub)))
    } else {
        out.child(match t.view {
            View::Overview => overview(t, p),
            View::Layers => layers(t, p),
            View::Files => files(t, p),
        })
    }
}
