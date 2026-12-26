//! File and change review inside the Spaces panel. The UI never opens a user
//! path. Review requests are bound to an existing Herdr terminal by the service.
use super::*;
#[path = "spaces_comparison.rs"]
mod comparison;
#[path = "spaces_github.rs"]
mod github;
use actions::spaces_model::{Preview, Review, files, valid_offer};
use rune_kit::diff::DiffView;
use std::collections::{BTreeMap, BTreeSet};

fn segment(key: &str, title: &str, active: bool, p: P) -> El {
    area(key, title, p)
        .role("tab")
        .px(10.)
        .h(26.)
        .center()
        .fill(if active { p.card } else { CLEAR })
        .child(label(title, 12., 500., if active { p.fg } else { p.sub }))
}
fn icon_button(key: &str, title: &str, icon: &'static Icon, p: P) -> El {
    tool(key, title, icon, p).help(title.to_owned())
}
fn empty(value: &str, p: P) -> El {
    fill().center().child(label(value, 13., 500., p.sub))
}
fn search_review(r: &Review, p: P) -> El {
    let title = match r.view {
        View::Files => "Search files",
        View::History => "Filter revisions",
        View::Github if r.github.pull().is_none() => "Filter pull requests",
        _ => "Filter files",
    };
    let field = field(&r.filter, "repository-filter", title, p, 29.)
        .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
            if e.key == Key::Escape && !s.panel.space.review.filter.text.is_empty() {
                s.panel.space.review.filter = TextEdit::default();
                s.panel.space.review.cursor = 0;
                return true;
            }
            if matches!(e.key, Key::Up | Key::Down | Key::Enter) {
                return navigate(s, e, tx);
            }
            false
        })
        .on_edit(|s: &mut Workspace| {
            s.panel.space.review.cursor = 0;
            &mut s.panel.space.review.filter
        });
    let mut bar = search(field, p, 29.).w_full();
    if !r.filter.text.is_empty() {
        bar = bar.child(
            icon_button("repository-clear", "Clear search", &i::X, p).on_press(
                |s: &mut Workspace, tx: &mut rune::Tx| {
                    let r = &mut s.panel.space.review;
                    r.filter = Default::default();
                    r.cursor = 0;
                    tx.focus("repository-filter", false);
                },
            ),
        )
    } else if r.view == View::Files {
        bar = bar.child(label(r.entries.len().to_string(), 11., 400., p.sub).key("file-count"));
    }
    bar
}

pub(super) fn repository(s: &Workspace, p: P, body: El) -> El {
    let r = &s.panel.space.review;
    let close =
        icon_button("repository-close", "Close panel", &i::X, p).on_press(|s: &mut Workspace| {
            s.panel.space.review.close();
            s.panel.error.clear();
        });
    let head = bar().child(
        label(
            if r.view == View::Suggestions {
                "Resource suggestions"
            } else if r.root.is_empty() {
                &r.cwd
            } else {
                &r.root
            },
            13.,
            600.,
            p.fg,
        )
        .min_w(0.)
        .grow(1.)
        .help(r.cwd.clone()),
    );
    if r.view == View::Suggestions {
        return body.child(head.child(close)).child(suggestions(s, p));
    }
    let mut tabs = row().radius(8.).padding(2.).gap(2.).fill(p.ctrl);
    for (mode, title) in [
        (View::Files, "Files"),
        (View::Working, "Changes"),
        (View::History, "History"),
        (View::Github, "GitHub"),
    ] {
        if mode == View::Github && r.address.contains('/') {
            continue;
        }
        let (addr, cwd) = (r.address.clone(), r.cwd.clone());
        let active = mode == r.view || (r.view == View::Commit && mode == View::History);
        tabs = tabs.child(
            segment(&format!("repository-{}", mode.key()), title, active, p)
                .on_press(move |s: &mut Workspace| s.space_repository(&addr, &cwd, mode)),
        );
    }
    let mut out = body.child(head.child(tabs).child(close));
    if r.view == View::Github {
        return out.child(github::render(s, p));
    }
    if r.view == View::History {
        return out.child(search_review(r, p)).child(history(r, p));
    }
    if r.view == View::Commit {
        out = out.child(
            bar()
                .child(
                    icon_button("repository-back", "Back to list", &i::BACK, p).on_press(
                        |s: &mut Workspace| {
                            let r = &mut s.panel.space.review;
                            r.return_to_list();
                            s.space_review_refresh();
                        },
                    ),
                )
                .child(
                    label(&r.title, 13., 600., p.fg)
                        .help(r.title.clone())
                        .min_w(0.)
                        .grow(1.),
                )
                .child(mono(
                    r.commit.chars().take(7).collect::<String>(),
                    12.,
                    500.,
                    p.sub,
                )),
        );
    }
    if r.view == View::Files {
        // FileBrowser.css switches the preview from an overlay to a permanent
        // second column based on the review container, not the host window.
        let wide = r.files_width >= 760.;
        let mut files = row()
            .key("file-browser")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .on_layout(|s: &mut Workspace, [_, _, w, _]| s.panel.space.review.files_width = w);
        if wide || r.selected.is_none() {
            let tree = fill()
                .key("file-tree")
                .min_w(0.)
                .gap(8.)
                .child(search_review(r, p))
                .child(file_list(r, p));
            files = if wide {
                files
                    .child(
                        tree.w((r.files_width * 0.26).clamp(235., 340.))
                            .grow(0.)
                            .h_full(),
                    )
                    .child(el().w(1.).h_full().fill(p.line))
            } else {
                files.child(tree)
            };
        }
        if r.selected.is_some() {
            files = files.child(file_preview(r, p, wide).w(0.).min_w(0.).grow(1.).h_full());
        } else if wide {
            files = files.child(
                empty("Select a file to preview", p)
                    .key("file-placeholder")
                    .w(0.)
                    .h_full(),
            );
        }
        out.child(files)
    } else {
        out.child(comparison::render(s, p))
    }
}

fn history(r: &Review, p: P) -> El {
    let query = r.filter.text.to_lowercase();
    let mut entries = col().w_full().gap(2.);
    let mut found = false;
    for (n, item) in r.revisions.iter().enumerate() {
        if !item.iter().any(|v| v.to_lowercase().contains(&query)) {
            continue;
        }
        found = true;
        let [id, title, author, date] = item.clone();
        let short = id.chars().take(7).collect::<String>();
        entries = entries.child(
            area(format!("revision-{n}"), &title, p)
                .h(50.)
                .w_full()
                .px(9.)
                .gap(10.)
                .child(
                    col()
                        .min_w(0.)
                        .grow(1.)
                        .gap(3.)
                        .child(label(&title, 13., 500., p.fg).help(title.clone()))
                        .child(label(format!("{author} · {date}"), 11.5, 400., p.sub)),
                )
                .child(mono(short, 12., 500., p.blue))
                .on_press(move |s: &mut Workspace| s.space_revision(&id, &title)),
        );
    }
    if !found {
        return empty(
            if query.is_empty() {
                "No commits"
            } else {
                "No matches"
            },
            p,
        );
    }
    fill().scroll(Default::default()).child(entries)
}

#[derive(Clone, Debug)]
struct TreeRow {
    path: String,
    index: Option<usize>,
    indent: usize,
}
fn visible(r: &Review) -> Vec<TreeRow> {
    let needle = r.filter.text.trim().to_lowercase();
    if r.view != View::Files || !needle.is_empty() {
        let mut entries = r.matches();
        if r.view == View::Files {
            entries.sort_by_key(|&n| {
                !r.entries[n]
                    .path
                    .rsplit('/')
                    .next()
                    .is_some_and(|s| s.to_lowercase().contains(&needle))
            });
        }
        return entries
            .into_iter()
            .map(|n| TreeRow {
                path: r.entries[n].path.clone(),
                index: Some(n),
                indent: 0,
            })
            .collect();
    }
    let mut rows = BTreeMap::new();
    let mut done = BTreeSet::new();
    for (n, f) in r.entries.iter().enumerate() {
        let mut indent = 0;
        let mut sort = vec![];
        let mut parent = "";
        for (i, name) in f.path.split('/').enumerate() {
            let end = if i == 0 {
                name.len()
            } else {
                parent.len() + 1 + name.len()
            };
            parent = &f.path[..end];
            let leaf = end == f.path.len();
            sort.push((leaf, name.to_lowercase(), name.to_string()));
            if leaf || done.insert(parent) {
                rows.insert(
                    sort.clone(),
                    TreeRow {
                        path: parent.into(),
                        index: leaf.then_some(n),
                        indent,
                    },
                );
            }
            if leaf || !r.expanded.contains(parent) {
                break;
            }
            indent += 1;
        }
    }
    rows.into_values().collect()
}
fn activate(s: &mut Workspace, entry: &TreeRow, n: usize) {
    let r = &mut s.panel.space.review;
    r.cursor = n;
    if let Some(index) = entry.index {
        s.space_preview(index)
    } else if !r.expanded.remove(&entry.path) {
        r.expanded.insert(entry.path.clone());
    }
}
fn navigate(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if comparison::keyboard(s, e, tx) {
        return true;
    }
    let r = &s.panel.space.review;
    if !matches!(r.view, View::Files | View::Working | View::Commit) {
        return false;
    }
    let rows = visible(r);
    let Some(last) = rows.len().checked_sub(1) else {
        return false;
    };
    let n = r.cursor.min(last);
    let entry = &rows[n];
    let next = match e.key {
        Key::Up => n.saturating_sub(1),
        Key::Down => (n + 1).min(last),
        Key::Enter => {
            activate(s, entry, n);
            return true;
        }
        Key::Left if entry.index.is_none() && r.expanded.contains(&entry.path) => {
            activate(s, entry, n);
            return true;
        }
        Key::Left => entry
            .path
            .rsplit_once('/')
            .and_then(|(parent, _)| rows.iter().position(|row| row.path == parent))
            .unwrap_or(n),
        Key::Right if entry.index.is_none() && !r.expanded.contains(&entry.path) => {
            activate(s, entry, n);
            return true;
        }
        Key::Right if entry.index.is_none() => (n + 1).min(last),
        _ => return false,
    };
    s.panel.space.review.cursor = next;
    tx.scroll_into_view(format!("repository-entry-{next}"));
    true
}

fn file_list(r: &Review, p: P) -> El {
    let rows = visible(r);
    if rows.is_empty() {
        return empty(
            if !r.filter.text.is_empty() {
                "No matching files"
            } else if r.view == View::Files {
                "No project files"
            } else {
                "No changed files"
            },
            p,
        );
    }
    let view = r.view;
    let content = col()
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            rows.len(),
            28.,
            |_: &Workspace, n| format!("repository-entry-{n}").into(),
            move |s: &Workspace, n| {
                let r = &s.panel.space.review;
                let e = rows[n].clone();
                let folder = e.index.is_none();
                let selected = e.index.is_some() && e.index == r.selected;
                let path = e.path.clone();
                let title = if view == View::Files && r.filter.text.trim().is_empty() {
                    path.rsplit('/').next().unwrap_or(&path)
                } else {
                    &path
                };
                let mut item = area(format!("repository-entry-{n}"), &path, p)
                    .w_full()
                    .h(28.)
                    .gap(6.)
                    .pl(8. + 14. * e.indent.min(10) as f32)
                    .pr(8.)
                    .help(path.clone())
                    .role("treeitem")
                    .on_key_preview(navigate)
                    .fill(if selected {
                        p.blue.alpha(0.25)
                    } else if r.cursor == n {
                        p.ctrl
                    } else {
                        CLEAR
                    });
                if folder {
                    item = item.child(pic(
                        if r.expanded.contains(&path) {
                            &i::DOWN
                        } else {
                            &i::RIGHT
                        },
                        12.,
                        p.sub,
                    ));
                } else if view == View::Files {
                    item = item.child(pic(&i::EDIT, 13., p.sub));
                }
                item = item.child(
                    label(title, 12.5, if folder { 600. } else { 400. }, p.fg)
                        .min_w(0.)
                        .grow(1.),
                );
                if let Some(f) = e.index.and_then(|idx| r.entries.get(idx)) {
                    if view != View::Files {
                        item = item.child(label(f.group, 10.5, 500., p.sub));
                    }
                    let color = match f.status.as_str() {
                        "A" | "?" => p.green,
                        "D" | "U" => p.red,
                        _ => p.orange,
                    };
                    item = item.child(mono(&f.status, 11., 600., color));
                }
                item.on_press(move |s: &mut Workspace| activate(s, &e, n))
            },
        );
    fill()
        .key(format!(
            "repository-list-{}-{}",
            r.view.key(),
            r.filter.text
        ))
        .role("tree")
        .label("Project files")
        .scroll(Default::default())
        .child(content)
}

fn markdown(text: &str, p: P) -> El {
    super::super::markdown::markdown(text, p)
        .key("repository-markdown")
        .padding(14.)
}

fn find_next(s: &mut Workspace, tx: &mut rune::Tx, back: bool) {
    let preview = &mut s.panel.space.review.preview;
    let hits = preview.search();
    if hits.is_empty() {
        return;
    }
    let line = if back {
        hits.iter()
            .rev()
            .copied()
            .find(|&n| n < preview.line)
            .unwrap_or(*hits.last().unwrap())
    } else {
        hits.iter()
            .copied()
            .find(|&n| n > preview.line)
            .unwrap_or(hits[0])
    };
    preview.line = line;
    tx.scroll_to_y("repository-source", line as f32 * 20.);
    tx.scroll_into_view(format!("repository-line-{line}"));
}
fn file_status(v: &Preview, kind: &str, p: P) -> El {
    let mut footer = row()
        .key("file-status")
        .w_full()
        .h(25.)
        .px(12.)
        .gap(7.)
        .center_y()
        .fill(p.card)
        .child(label(kind, 11., 400., p.sub).key("file-language").grow(1.));
    if let Some(size) = v.size {
        footer = footer
            .child(label(files::size_label(size), 11., 400., p.sub).key("file-size"))
            .child(vert(p, 14.));
    }
    footer.child(label("Read only", 11., 400., p.sub))
}

fn raster_image(path: &str, image: &rune::Image, p: P) -> El {
    static CHECKS: std::sync::LazyLock<rune::Pixels> = std::sync::LazyLock::new(|| {
        rune::Pixels::from_rgba(
            2,
            2,
            vec![
                0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0,
            ],
        )
    });
    let Some([w, h]) = image.intrinsic_size() else {
        return empty("Loading preview…", p);
    };
    fill().fill(p.bg).padding(24.).center().child(
        el().aspect_fit(w / h)
            .max_w(w)
            .max_h(h)
            .pixels_tile(&CHECKS, [16., 16.])
            .pixels_tint(p.hover)
            .image_filter(rune::ImageFilter::Nearest)
            .child(
                el().key("file-image")
                    .role("image")
                    .label(path.to_owned())
                    .w_full()
                    .h_full()
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
            ),
    )
}

fn file_preview(r: &Review, p: P, wide: bool) -> El {
    let Some(f) = r.selected_entry() else {
        return empty("Choose a file", p);
    };
    let v = &r.preview;
    let path = f.path.clone();
    let reading = v.markdown(&path) && !v.source;
    let (parent, name) = path.split_at(path.rfind('/').map_or(0, |i| i + 1));
    let mut head = bar().h(39.).px(9.).gap(2.).fill(p.card);
    if !wide {
        head = head.child(
            icon_button("file-back", "Back to files", &i::BACK, p).on_press(|s: &mut Workspace| {
                s.panel.space.review.reset_selection();
                s.panel.error.clear();
            }),
        );
    }
    head = head
        .child(
            row()
                .center_y()
                .px(5.)
                .child(label(parent, 12., 400., p.sub))
                .child(label(name, 12.5, 600., p.fg))
                .help(path.clone())
                .min_w(0.)
                .grow(1.),
        )
        .child(
            icon_button("file-copy", "Copy relative path", &i::COPY, p)
                .on_press(move |_: &mut Workspace, tx: &mut rune::Tx| tx.copy(path.clone())),
        );
    let notice = if r.accepts_result() {
        "Loading preview…"
    } else if v.image.as_ref().is_some_and(|im| im.error().is_some()) {
        "Unable to decode this image."
    } else {
        &v.notice
    };
    if !notice.is_empty() {
        return fill()
            .child(head)
            .child(empty(notice, p))
            .child(file_status(v, "File", p));
    }
    if let Some(image) = &v.image {
        return fill()
            .child(head)
            .child(raster_image(&f.path, image, p))
            .child(file_status(v, "Image", p));
    }
    let footer = file_status(v, files::language(&f.path), p);
    if v.markdown(&f.path) {
        head = head.child(
            button(
                "file-markdown",
                if reading {
                    "Show Markdown source"
                } else {
                    "Preview Markdown"
                },
                p,
            )
            .on_press(|s: &mut Workspace| {
                let v = &mut s.panel.space.review.preview;
                v.source = !v.source;
                v.find = false;
            }),
        )
    }
    if reading {
        return fill()
            .child(head)
            .child(
                fill()
                    .scroll(Default::default())
                    .fill(p.bg)
                    .child(markdown(&v.text, p)),
            )
            .child(footer);
    }
    head = head
        .child(
            icon_button("file-find", "Find in file", &i::SEARCH, p).on_press(
                |s: &mut Workspace, tx: &mut rune::Tx| {
                    let v = &mut s.panel.space.review.preview;
                    v.find = !v.find;
                    if v.find {
                        tx.focus("file-find-text", false)
                    }
                },
            ),
        )
        .child(
            icon_button("file-wrap", "Wrap lines", &i::WRAP, p)
                .fill(if v.wrap { p.ctrl } else { CLEAR })
                .on_press(|s: &mut Workspace| {
                    let r = &mut s.panel.space.review;
                    r.preview.wrap = !r.preview.wrap;
                    r.wrap_override = Some(r.preview.wrap);
                }),
        );
    let mut body = fill().child(head);
    if v.find {
        let hits = v.search();
        let count = hits.len();
        let n = hits
            .iter()
            .position(|&n| n == v.line)
            .map(|i| i + 1)
            .unwrap_or_default();
        body = body.child(
            bar()
                .child(
                    field(&v.query, "file-find-text", "Find in file", p, 28.)
                        .grow(1.)
                        .on_edit(|s: &mut Workspace| {
                            let v = &mut s.panel.space.review.preview;
                            v.line = usize::MAX;
                            &mut v.query
                        })
                        .on_key_preview(
                            |s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx| {
                                match e.key {
                                    Key::Enter => find_next(s, tx, e.mods.shift),
                                    Key::Escape => {
                                        s.panel.space.review.preview.find = false;
                                        tx.focus("file-find", false);
                                    }
                                    _ => return false,
                                }
                                true
                            },
                        ),
                )
                .child(label(format!("{n} / {count}"), 12., 500., p.sub))
                .child(
                    icon_button("file-prev-match", "Previous match", &i::BACK, p)
                        .disabled(count == 0)
                        .on_press(|s: &mut Workspace, tx: &mut rune::Tx| find_next(s, tx, true)),
                )
                .child(
                    icon_button("file-next-match", "Next match", &i::NEXT, p)
                        .disabled(count == 0)
                        .on_press(|s: &mut Workspace, tx: &mut rune::Tx| find_next(s, tx, false)),
                ),
        );
    }
    let offsets = std::rc::Rc::new(
        v.text
            .match_indices('\n')
            .map(|(i, _)| i + 1)
            .chain(std::iter::once(v.text.len()))
            .collect::<Vec<_>>(),
    );
    let lines = offsets.len();
    let content = col()
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            lines,
            20.,
            |_: &Workspace, n| format!("repository-line-{n}").into(),
            move |s: &Workspace, n| {
                let v = &s.panel.space.review.preview;
                let start = if n == 0 { 0 } else { offsets[n - 1] };
                let data = v
                    .text
                    .get(start..offsets[n])
                    .unwrap_or_default()
                    .trim_end_matches(['\n', '\r']);
                let highlight = v.find
                    && !v.query.text.is_empty()
                    && data.to_lowercase().contains(&v.query.text.to_lowercase());
                let bg = if highlight && n == v.line {
                    p.orange.alpha(0.35)
                } else if highlight {
                    p.orange.alpha(0.15)
                } else {
                    CLEAR
                };
                let text = rune::text(data.to_string())
                    .font(TextStyle::new(13., 400.).mono().lh(20.))
                    .color(p.fg)
                    .selectable(true);
                row()
                    .key(format!("repository-line-{n}"))
                    .min_h(20.)
                    .w_full()
                    .fill(bg)
                    .child(mono((n + 1).to_string(), 11., 400., p.dim).w(55.).pl(8.))
                    .child(if v.wrap {
                        text.min_w(0.).grow(1.).wrap()
                    } else {
                        text
                    })
            },
        );
    let scroll = fill()
        .key("repository-source")
        .fill(p.bg)
        .scroll(Default::default());
    body.child(if v.wrap { scroll } else { scroll.scroll_x() }.child(content))
        .child(footer)
}

fn jump(s: &mut Workspace, tx: &mut rune::Tx, previous: bool) {
    let v = &mut s.panel.space.review.preview;
    let len = v.changes.len();
    if len == 0 {
        return;
    }
    let idx = if previous {
        (v.position.unwrap_or_default() + len - 1) % len
    } else {
        v.position.map_or(0, |n| (n + 1) % len)
    };
    v.position = Some(idx);
    v.diff.scroll_to_line(0, v.changes[idx], tx);
}

fn offer_link(s: &Workspace, v: &Value) -> Option<crate::inspection::Link> {
    if val(v, "cluster").is_empty()
        || val(v, "cluster") != s.desk.current().cluster
        || val(v, "uid").is_empty()
        || val(v, "view") != "overview"
        || !valid_offer(v)
    {
        return None;
    }
    crate::inspection::Link::owner(v, val(v, "namespace"))
}

fn suggestions(s: &Workspace, p: P) -> El {
    let mut out = col().key("space-suggestions-view").w_full().gap(6.);
    let offers = &s.panel.space.review.suggestions;
    if offers.is_empty() {
        out = out.child(label("No pending suggestions", 13., 500., p.sub));
    }
    for (n, item) in offers.iter().enumerate() {
        let id = val(item, "id").to_owned();
        let target = format!(
            "{} · {} {}/{}",
            val(item, "cluster"),
            val(item, "kind"),
            val(item, "namespace"),
            val(item, "name")
        );
        let mut row = bar()
            .child(label(val(item, "client"), 12., 500., p.sub))
            .child(
                label(&target, 13., 500., p.fg)
                    .min_w(0.)
                    .grow(1.)
                    .help(target.clone()),
            );
        if offer_link(s, item).is_some() {
            let offer = item.clone();
            row = row.child(
                button(&format!("suggestion-open-{n}"), "Open resource", p).on_press(
                    move |s: &mut Workspace| {
                        if let Some(link) = offer_link(s, &offer) {
                            s.panel_close();
                            s.record();
                            s.inspect_link(link, false);
                        } else {
                            s.panel.error =
                                "The selection changed or the suggestion expired.".into()
                        }
                    },
                ),
            )
        } else {
            row = row.child(label(
                format!("{} · review only", val(item, "view")),
                12.,
                500.,
                p.sub,
            ));
        }
        out = out.child(
            row.child(button(&format!("suggestion-hide-{n}"), "Hide", p).on_press(
                move |s: &mut Workspace| {
                    let r = &mut s.panel.space.review;
                    r.dismissed.insert(id.clone());
                    r.suggestions.retain(|v| val(v, "id") != id);
                },
            )),
        )
    }
    fill().scroll(Default::default()).child(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::Runtime;
    fn fixture() -> Runtime<Workspace> {
        let mut rt = setup("pods");
        click(&mut rt, "spaces");
        rt.update(|s,_| {
            s.panel.data=json!({
                "terminals":[{"space":"Synthetic","spaceId":"local-group","address":"t1","title":"Main","cwd":"/project"}],
                "reviewFixture":{
                    "files":{"root":"/project","status":"## main\0 M README.md\0","tracked":"src/a.rs\0README.md\0"},
                    "file":{
                        "src/a.rs":{"root":"/project","notice":"Binary file or unsupported encoding"},
                        "README.md":{"root":"/project","text":"# Notes\n[project](https://example.invalid/never)\n- [x] notes\n"}
                    },
                    "working":{"root":"/project","status":"## main\0 M README.md\0?? new.txt\0"},
                    "history":{"root":"/project","history":"0000000000000000000000000000000000000000\0First commit\0Example\02026-12-01\0"},
                    "commit":{"root":"/project","commit":"M\0README.md\0"},
                    "diff":{
                        "README.md":{"root":"/project","patch":"@@ -1 +1 @@\n-before\n+after\n"},
                        "new.txt":{"root":"/project","text":"new\n"}
                    },
                    "suggestions":[
                        {"id":"expired","expires":"2000-01-01T00:00:00Z"},
                        {"id":"other","cluster":"demo-east","expires":"2099-01-01T00:00:00Z","kind":"Pod","namespace":"shop","name":"wrong","uid":"uid-2","apiVersion":"v1","view":"overview"},
                        {"id":"same","cluster":"demo-west","expires":"2099-01-01T00:00:00Z","kind":"Pod","namespace":"shop","name":"checkout","uid":"uid-1","apiVersion":"v1","view":"overview"}
                    ]
                }
            });
        });
        settle(&mut rt);
        rt
    }

    #[test]
    fn image_preview_is_scoped_read_only_and_responsive() {
        use base64::prelude::*;
        let mut rt = fixture();
        let png = rune::encode_png_rgba8(32, 16, &vec![128; 32 * 16 * 4]).unwrap();
        let image = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&png));
        rt.update(move |s, _| {
            s.space_images = Some(rune::ImageCache::new(std::sync::Arc::new(||{})));
            let d = &mut s.panel.data["reviewFixture"];
            d["files"] = json!({"root":"/project", "tracked":"a.png\0wrong.png\0notes.txt\0"});
            d["file"] = json!({
                "a.png":{"root":"/project", "address":"t1", "file":"a.png", "size":png.len(), "image":image},
                "wrong.png":{"root":"/other", "address":"t1", "file":"wrong.png", "size":png.len(), "image":image},
                "notes.txt":{"root":"/project","text":"line\nline","size":9}
            });
        });
        settle(&mut rt);
        click(&mut rt, "space-files-t1");
        click(&mut rt, "repository-entry-0");
        let im = rt.state.panel.space.review.preview.image.as_ref().unwrap();
        assert_eq!(im.wait().unwrap(), [32, 16]);
        rt.update(|_, _| {});
        settle(&mut rt);
        let elems = rt.elements();
        let get = |key| {
            elems
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
        };
        assert_eq!(&get("file-image").rect[2..], &[32., 16.]);
        assert_eq!(get("file-language").text.as_deref(), Some("Image"));
        assert!(rt.find("file-copy").is_some() && rt.find("file-tree").is_some());
        for key in ["file-find", "file-wrap", "file-markdown", "file-back"] {
            assert!(rt.find(key).is_none());
        }
        rt.set_viewport((820., 650.), 1.);
        settle(&mut rt);
        assert!(rt.find("file-tree").is_none());
        click(&mut rt, "file-back");
        assert!(rt.state.panel.space.review.preview.image.is_none());
        click(&mut rt, "repository-entry-1");
        assert!(rt.state.panel.space.review.preview.wrap);
        click(&mut rt, "file-wrap");
        click(&mut rt, "file-back");
        click(&mut rt, "repository-entry-1");
        assert!(!rt.state.panel.space.review.preview.wrap);
        click(&mut rt, "file-back");
        click(&mut rt, "repository-entry-2");
        assert!(rt.state.panel.error.contains("checkout changed"));
        assert!(rt.state.panel.space.review.preview.image.is_none());
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn repository_tree_filter_markdown_search_and_back() {
        let mut rt = fixture();
        click(&mut rt, "space-files-t1");
        assert!(rt.find("file-placeholder").is_some());
        rt.set_viewport((820., 650.), 1.);
        settle(&mut rt);
        assert!(rt.find("file-placeholder").is_none());
        assert_eq!(visible(&rt.state.panel.space.review)[0].path, "src");
        click(&mut rt, "repository-entry-0");
        assert_eq!(visible(&rt.state.panel.space.review)[1].path, "src/a.rs");
        click(&mut rt, "repository-entry-1");
        assert!(
            rt.state
                .panel
                .space
                .review
                .preview
                .notice
                .contains("Binary")
        );
        click(&mut rt, "file-back");
        input(&mut rt, "repository-filter", "readme");
        click(&mut rt, "repository-entry-0");
        assert!(rt.find("repository-markdown").is_some());
        click(&mut rt, "file-markdown");
        click(&mut rt, "file-wrap");
        click(&mut rt, "file-find");
        input(&mut rt, "file-find-text", "NOTES");
        click(&mut rt, "file-next-match");
        assert_eq!(rt.state.panel.space.review.preview.line, 0);
        click(&mut rt, "file-prev-match");
        assert_eq!(rt.state.panel.space.review.preview.line, 2);
        click(&mut rt, "file-back");
        click(&mut rt, "repository-clear");
        click(&mut rt, "repository-close");
        assert!(!rt.state.panel.space.review.is_open());
        assert!(rt.find("attach-t1").is_some());
        assert!(rt.state.panel.console.is_none());
        assert_eq!(rt.state.operation_id, 0);
    }
    #[test]
    fn working_history_commit_and_diff_controls() {
        let mut rt = fixture();
        click(&mut rt, "space-working-t1");
        let v = &rt.state.panel.space.review.preview;
        assert_eq!((v.additions, v.deletions), (1, 1));
        click(&mut rt, "review-unified");
        assert!(rt.state.panel.space.review.unified);
        click(&mut rt, "review-hide");
        assert!(rt.find("repository-filter").is_none());
        click(&mut rt, "review-split");
        click(&mut rt, "change-next");
        assert_eq!(rt.state.panel.space.review.preview.position, Some(0));
        click(&mut rt, "review-next");
        assert_eq!(
            rt.state.panel.space.review.selected_entry().unwrap().path,
            "new.txt"
        );
        click(&mut rt, "review-prev");
        click(&mut rt, "repository-history");
        input(&mut rt, "repository-filter", "example");
        click(&mut rt, "revision-0");
        assert_eq!(rt.state.panel.space.review.view, View::Commit);
        assert_eq!(
            rt.state.panel.space.review.selected_entry().unwrap().group,
            "commit"
        );
        click(&mut rt, "repository-back");
        assert_eq!(rt.state.panel.space.review.view, View::History);
        assert!(rt.state.panel.console.is_none());
        assert_eq!(rt.state.operation_id, 0);
    }
    #[test]
    fn suggestions_check_scope_expiry_identity_and_hide_locally() {
        let mut rt = fixture();
        click(&mut rt, "space-suggestions");
        assert_eq!(rt.state.panel.space.review.suggestions.len(), 2);
        assert!(rt.find("suggestion-open-0").is_none());
        assert!(rt.find("suggestion-open-1").is_some());
        click(&mut rt, "suggestion-hide-0");
        click(&mut rt, "panel-refresh");
        assert_eq!(rt.state.panel.space.review.suggestions.len(), 1);
        assert_eq!(rt.state.operation_id, 0);
        click(&mut rt, "suggestion-open-0");
        let link = rt.state.grid.inspection.active.as_ref().unwrap();
        assert_eq!(link.name, "checkout");
        assert_eq!(link.uid, "uid-1");
        assert_eq!(rt.state.panel.page, Page::Closed);
        assert!(rt.state.desk.tx.is_none());
    }
}
