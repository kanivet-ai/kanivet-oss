//! A single review surface for the index, working tree, commits and cached
//! pull requests. File identities are indices of the current immutable list.
use super::*;

fn entry_key(view: View, index: usize, position: usize) -> String {
    if view == View::Github {
        format!("github-file-{index}")
    } else {
        format!("repository-entry-{position}")
    }
}

fn group_title(group: &str) -> &'static str {
    match group {
        "conflict" => "Conflicts · ours vs working tree",
        "staged" => "Staged",
        "working" => "Unstaged",
        "untracked" => "Untracked",
        _ => "Changed files",
    }
}

fn select(s: &mut Workspace, index: usize, position: usize, focus: bool, tx: &mut rune::Tx) {
    if s.panel.pending.is_some() {
        return;
    }
    let r = &mut s.panel.space.review;
    let key = entry_key(r.view, index, position);
    if !r.hidden {
        tx.scroll_into_view(key.clone());
        if focus {
            tx.focus(key, false);
        }
    }
    if r.selected == Some(index) {
        r.preferred = Some(index);
    } else {
        s.space_preview(index);
    }
}

fn step(s: &mut Workspace, previous: bool, focus: bool, tx: &mut rune::Tx) {
    let r = &s.panel.space.review;
    let ids = r.matches();
    let Some(active) = r.active_match(&ids) else {
        return;
    };
    let position = ids.iter().position(|&i| i == active).unwrap_or_default();
    let n = if previous {
        (position + ids.len() - 1) % ids.len()
    } else {
        (position + 1) % ids.len()
    };
    select(s, ids[n], n, focus, tx);
}

pub(super) fn keyboard(s: &mut Workspace, e: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let r = &s.panel.space.review;
    if !matches!(r.view, View::Working | View::Commit)
        && !(r.view == View::Github && r.github.pull().is_some())
    {
        return false;
    }
    match e.key {
        Key::Up | Key::Down => step(s, e.key == Key::Up, true, tx),
        Key::Enter => {
            let ids = r.matches();
            if let Some(idx) = r.active_match(&ids) {
                let position = ids.iter().position(|&i| i == idx).unwrap_or_default();
                select(s, idx, position, true, tx);
            }
        }
        _ => return false,
    }
    true
}

#[derive(Clone, Copy)]
enum ListRow {
    Header(&'static str),
    File(usize, usize),
}
impl ListRow {
    fn key(self, view: View) -> String {
        match self {
            Self::Header(group) => format!("review-group-{group}"),
            Self::File(index, position) => entry_key(view, index, position),
        }
    }
}

fn list_row(r: &Review, index: usize, position: usize, active: Option<usize>, p: P) -> El {
    let f = &r.entries[index];
    let (parent, base) = f.path.rsplit_once('/').unwrap_or(("", &f.path));
    let viewed = r.viewed.contains(&index);
    let status = match f.status.as_str() {
        "A" | "?" => p.green,
        "D" | "U" => p.red,
        _ => p.orange,
    };
    let mut name = col()
        .min_w(0.)
        .grow(1.)
        .gap(2.)
        .child(label(base, 12.5, 500., if viewed { p.sub } else { p.fg }).w_full());
    if !parent.is_empty() {
        name = name.child(label(parent, 10.5, 400., p.dim).w_full());
    }
    area(entry_key(r.view, index, position), &f.path, p)
        .role("option")
        .help(f.path.clone())
        .w_full()
        .h(39.)
        .px(8.)
        .gap(6.)
        .fill(if active == Some(index) {
            p.blue.alpha(0.25)
        } else {
            CLEAR
        })
        .child(if viewed {
            label("✓", 12., 600., p.green).w(13.)
        } else {
            pic(&i::EDIT, 13., p.sub)
        })
        .child(name)
        .child(mono(&f.status, 11., 600., status))
        .on_key_preview(keyboard)
        .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| select(s, index, position, false, tx))
}

fn files(r: &Review, ids: &[usize], active: Option<usize>, p: P) -> El {
    let mut rows = Vec::with_capacity(ids.len() + 4);
    let mut previous = "";
    for (position, &idx) in ids.iter().enumerate() {
        let group = r.entries[idx].group;
        if previous != group {
            rows.push(ListRow::Header(group));
            previous = group;
        }
        rows.push(ListRow::File(idx, position));
    }
    let search = bar()
        .child(search_review(r, p).min_w(0.).w(0.).grow(1.))
        .child(label(ids.len().to_string(), 11., 500., p.sub).key("review-match-count"));
    let mut out = fill().min_w(0.).gap(4.).child(search);
    if ids.is_empty() {
        return out.child(empty("No matching files", p));
    }
    let view = r.view;
    let rows = std::rc::Rc::new(rows);
    let keys = rows.clone();
    let entries = col()
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            rows.len(),
            39.,
            move |_: &Workspace, n| keys[n].key(view).into(),
            move |s: &Workspace, n| {
                let r = &s.panel.space.review;
                match rows[n] {
                    ListRow::Header(group) => row()
                        .w_full()
                        .h(39.)
                        .px(7.)
                        .center_y()
                        .child(label(group_title(group), 11.5, 600., p.sub))
                        .key(rows[n].key(view)),
                    ListRow::File(idx, pos) if idx < r.entries.len() => {
                        list_row(r, idx, pos, active, p)
                    }
                    _ => el(),
                }
            },
        );
    out = out.child(
        fill()
            .key(format!("review-list-{}-{}", r.view.key(), r.filter.text))
            .role("listbox")
            .label("Changed files")
            .scroll(Default::default())
            .child(entries),
    );
    out
}

fn summary(r: &Review, p: P) -> El {
    let branch = if r.branch.is_empty() {
        "Review".to_owned()
    } else {
        r.branch.replacen("...", " → ", 1)
    };
    let total = r.entries.len();
    let done = r.viewed.len();
    let mut header = row().w_full().h(28.).gap(8.).center_y().child(
        label(&branch, 12., 500., p.sub)
            .help(if r.branch.is_empty() {
                r.root.clone()
            } else {
                r.branch.clone()
            })
            .min_w(0.)
            .grow(1.),
    );
    if total > 0 {
        header = header
            .child(
                row()
                    .size(92., 5.)
                    .radius(3.)
                    .clip_rounded(3.)
                    .fill(p.ctrl)
                    .child(
                        el().w(92. * done as f32 / total as f32)
                            .h_full()
                            .fill(p.green),
                    ),
            )
            .child(
                label(format!("{done} / {total} viewed"), 11.5, 500., p.sub).key("review-progress"),
            );
    }
    header
}

fn viewed(r: &Review, index: usize, p: P) -> El {
    let checked = r.viewed.contains(&index);
    area("review-viewed", "Viewed", p)
        .role("checkbox")
        .h(25.)
        .gap(6.)
        .px(4.)
        .child(
            el().size(14., 14.)
                .radius(4.)
                .center()
                .border(1., if checked { p.blue } else { p.dim })
                .fill(if checked { p.blue } else { CLEAR })
                .child(label(if checked { "✓" } else { "" }, 11., 600., WHITE)),
        )
        .child(label("Viewed", 12., 500., p.sub))
        .on_press(move |s: &mut Workspace| {
            let r = &mut s.panel.space.review;
            if r.selected != Some(index) || index >= r.entries.len() {
                return;
            }
            if !r.viewed.remove(&index) {
                r.viewed.insert(index);
            }
        })
}

fn navigation(r: &Review, ids: &[usize], active: Option<usize>, p: P) -> El {
    let mut line = bar().child(
        icon_button(
            "review-hide",
            if r.hidden { "Show files" } else { "Hide files" },
            &i::PANE,
            p,
        )
        .on_press(|s: &mut Workspace| {
            let r = &mut s.panel.space.review;
            r.hidden = !r.hidden;
        }),
    );
    if let Some(index) = active {
        let n = ids.iter().position(|&i| i == index).unwrap_or_default();
        line = line
            .child(
                icon_button("review-prev", "Previous file", &i::BACK, p)
                    .disabled(ids.len() < 2 || r.accepts_result())
                    .on_press(|s: &mut Workspace, tx: &mut rune::Tx| step(s, true, false, tx)),
            )
            .child(
                label(format!("{} of {}", n + 1, ids.len()), 12., 500., p.sub)
                    .key("review-file-position"),
            )
            .child(
                icon_button("review-next", "Next file", &i::NEXT, p)
                    .disabled(ids.len() < 2 || r.accepts_result())
                    .on_press(|s: &mut Workspace, tx: &mut rune::Tx| step(s, false, false, tx)),
            )
            .child(space())
            .child(viewed(r, index, p));
    }
    line
}

fn resize(r: &Review, width: f32, p: P) -> El {
    let max = (r.comparison_width - 340.).clamp(195., 540.);
    el().w(8.)
        .h_full()
        .center()
        .key("review-divider")
        .focusable(true)
        .label("Changed files width")
        .role("separator")
        .help("Drag to resize. Double-click to reset.")
        .hover(p.blue.alpha(0.22))
        .child(el().w(1.).h_full().fill(p.line))
        .on_drag(move |s: &mut Workspace, g, tx| {
            tx.instant();
            if g.phase == Phase::Down {
                g.data = width;
            }
            s.panel.space.review.list_width = (g.data + g.dx).clamp(195., max);
        })
        .on_double_press(|s: &mut Workspace| s.panel.space.review.list_width = 0.)
        .on_key_preview(
            move |s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
                let delta = match e.key {
                    Key::Left => -24.,
                    Key::Right => 24.,
                    _ => return false,
                };
                s.panel.space.review.list_width = (width + delta).clamp(195., max);
                true
            },
        )
}

fn preview(s: &Workspace, index: usize, p: P) -> El {
    let r = &s.panel.space.review;
    let f = &r.entries[index];
    let v = &r.preview;
    let mut path = f.path.clone();
    if r.view == View::Github
        && let Some(file) = r.github.files.get(index)
    {
        let before = val(file, "previous_filename");
        if !before.is_empty() {
            path = format!("{before} → {path}");
        }
    }
    let mut caption = bar()
        .child(
            label(&path, 12.5, 500., p.fg)
                .key("review-path")
                .min_w(0.)
                .grow(1.)
                .help(path),
        )
        .child(mono(format!("+{}", v.additions), 12., 500., p.green))
        .child(mono(format!("−{}", v.deletions), 12., 500., p.red));
    if v.changes.is_empty() {
        let msg = if r.accepts_result() {
            "Loading changes…"
        } else if v.notice.is_empty() {
            "No text changes"
        } else {
            &v.notice
        };
        return fill().child(caption).child(empty(msg, p));
    }
    caption = caption
        .child(
            icon_button("change-prev", "Previous change", &i::BACK, p)
                .on_press(|s: &mut Workspace, tx: &mut rune::Tx| jump(s, tx, true)),
        )
        .child(
            icon_button("change-next", "Next change", &i::NEXT, p)
                .on_press(|s: &mut Workspace, tx: &mut rune::Tx| jump(s, tx, false)),
        );
    for (mode, key, title) in [
        (true, "review-unified", "Unified"),
        (false, "review-split", "Side by side"),
    ] {
        caption = caption.child(segment(key, title, mode == r.unified, p).on_press(
            move |s: &mut Workspace| {
                let r = &mut s.panel.space.review;
                r.manual_layout = true;
                r.unified = mode;
                r.preview.mode(mode);
            },
        ));
    }
    let diff = DiffView::new(
        |s: &Workspace| &s.panel.space.review.preview.diff,
        |s: &mut Workspace| &mut s.panel.space.review.preview.diff,
    )
    .key("repository-diff")
    .header_height(0.)
    .sticky_headers(false)
    .scroll_bar(true)
    .focusable(true)
    .caret_browsing(true)
    .code_font(TextStyle::new(12., 400.).mono().lh(18.))
    .build(s, &Kit::neutral(p.dark));
    let mut body = fill().min_w(0.).child(caption);
    if v.partial_patch {
        body = body.child(
            label(
                "Partial patch · Displayed changes differ from GitHub’s file totals.",
                11.5,
                500.,
                p.orange,
            )
            .key("review-partial-patch")
            .w_full()
            .h(22.),
        );
    }
    body.child(fill().child(diff))
}

pub(super) fn render(s: &Workspace, p: P) -> El {
    let r = &s.panel.space.review;
    let ids = r.matches();
    let active = r.active_match(&ids);
    let out = fill().gap(4.).child(summary(r, p));
    if r.entries.is_empty() {
        return out.child(empty(
            if r.accepts_result() {
                "Loading changes…"
            } else if r.view == View::Working && s.panel.error.is_empty() {
                "Working tree clean"
            } else {
                "No changed files"
            },
            p,
        ));
    }
    let mut content = row()
        .w_full()
        .min_h(0.)
        .grow(1.)
        .items_stretch()
        .gap(4.)
        .on_layout(|s: &mut Workspace, [_, _, w, _]| s.panel.space.review.comparison_width = w);
    if !r.hidden {
        let width = if r.list_width > 0. {
            r.list_width
        } else {
            245.
        }
        .min((r.comparison_width - 340.).clamp(195., 540.));
        content = content
            .child(col().w(width).h_full().child(files(r, &ids, active, p)))
            .child(resize(r, width, p));
    }
    let mut right = col()
        .w(0.)
        .min_w(0.)
        .grow(1.)
        .h_full()
        .on_layout(|s: &mut Workspace, [_, _, w, _]| {
            let r = &mut s.panel.space.review;
            if !r.manual_layout && w > 0. && r.unified != (w < 710.) {
                r.unified = w < 710.;
                r.preview.mode(r.unified);
            }
        })
        .child(navigation(r, &ids, active, p));
    if let Some(index) = active {
        let position = ids.iter().position(|&i| i == index).unwrap_or_default();
        if !r.hidden {
            let target = entry_key(r.view, index, position);
            right = right.child(
                el().size(0., 0.)
                    .key(format!("review-scroll-{index}-{position}"))
                    .on_mount(move |_: &mut Workspace, tx| tx.scroll_into_view(target.clone())),
            );
        }
        right = right.child(if Some(index) == r.selected {
            preview(s, index, p)
        } else if r.accepts_result() || s.panel.pending.is_some() {
            empty("Loading changes…", p)
        } else {
            // The filter changed. Load only the first matching local file
            // or select a patch already cached by the approved pull read.
            let view = r.view;
            empty("Loading changes…", p)
                .key(format!("review-match-{index}"))
                .on_mount(move |s: &mut Workspace, _| {
                    let r = &s.panel.space.review;
                    if r.view == view && r.active_match(&r.matches()) == Some(index) {
                        s.space_display_entry(index, false);
                    }
                })
        });
    } else {
        right = right.child(empty("No matching files", p));
    }
    out.child(content.child(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::{KeyEvent, Runtime};
    type Rt = Runtime<Workspace>;
    fn shown(rt: &Rt, title: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some(title))
    }
    fn review(rt: &Rt) -> &Review {
        &rt.state.panel.space.review
    }
    fn workspace() -> Rt {
        let mut rt = setup("pods");
        click(&mut rt, "spaces");
        rt.update(|s, _| s.panel.data = actions::spaces_model::review_fixture());
        settle(&mut rt);
        click(&mut rt, "space-working-t1");
        rt
    }
    fn pulls(rt: &mut Rt) {
        click(rt, "repository-github");
        click(rt, "github-account");
        click(rt, "github-pulls");
        input(rt, "repository-filter", "parser");
        click(rt, "github-pr-7");
    }

    #[test]
    fn staged_and_working_views_track_the_same_path_independently() {
        let mut rt = workspace();
        for key in [
            "review-group-staged",
            "review-group-working",
            "review-group-untracked",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        assert!(shown(&rt, "feature → origin/feature"));
        click(&mut rt, "review-viewed");
        assert!(shown(&rt, "1 / 3 viewed"));
        click(&mut rt, "review-next");
        assert_eq!(review(&rt).selected_entry().unwrap().group, "working");
        click(&mut rt, "review-viewed");
        assert_eq!(review(&rt).viewed.len(), 2);
        click(&mut rt, "review-prev");
        click(&mut rt, "review-viewed");
        assert_eq!(review(&rt).viewed.iter().copied().collect::<Vec<_>>(), [1]);
        click(&mut rt, "review-prev");
        assert_eq!(review(&rt).selected, Some(2));
        click(&mut rt, "review-next");
        assert_eq!(review(&rt).selected, Some(0));
        click(&mut rt, "panel-refresh");
        assert!(review(&rt).viewed.is_empty());
        assert_eq!(rt.state.operation_id, 0);
    }

    #[test]
    fn filtered_selection_follows_matches_and_restores_the_explicit_choice() {
        let mut rt = workspace();
        click(&mut rt, "repository-entry-1");
        assert_eq!(review(&rt).selected, Some(1));
        input(&mut rt, "repository-filter", "notes");
        assert_eq!(review(&rt).selected, Some(2));
        assert!(shown(&rt, "1 of 1"));
        assert_eq!(review(&rt).preview.additions, 1);
        click(&mut rt, "repository-clear");
        assert_eq!(review(&rt).selected, Some(1));
        input(&mut rt, "repository-filter", "absent");
        assert!(shown(&rt, "No matching files"));
        assert!(rt.find("review-viewed").is_none());
        click(&mut rt, "repository-clear");
        click(&mut rt, "repository-entry-2");
        rt.update(|_, tx| tx.focus("repository-entry-2", false));
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Down));
        settle(&mut rt);
        assert_eq!(review(&rt).selected, Some(0));
        rt.key(KeyEvent::from(Key::Up));
        settle(&mut rt);
        assert_eq!(review(&rt).selected, Some(2));
    }

    #[test]
    fn sparse_pull_diff_keeps_offsets_and_uses_only_cached_patches() {
        let mut rt = workspace();
        pulls(&mut rt);
        assert!(review(&rt).filter.text.is_empty());
        let v = &review(&rt).preview;
        assert_eq!(v.changes.len(), 2);
        let file = &v.diff.files()[0];
        assert_eq!(file.hunks[1].old_start, 80);
        assert_eq!(file.old_path.as_deref(), Some("old/lib.rs"));
        assert_eq!(file.new_path.as_deref(), Some("src/lib.rs"));
        assert_eq!((v.additions, v.deletions), (17, 12));
        assert!(rt.find("review-partial-patch").is_some());
        assert!(shown(&rt, "old/lib.rs → src/lib.rs"));
        assert!(shown(&rt, "Showing the first 3 of 4 files"));
        rt.update(|s, _| s.panel.data["reviewFixture"] = Value::Null);
        click(&mut rt, "review-unified");
        click(&mut rt, "change-next");
        assert_eq!(review(&rt).preview.position, Some(0));
        click(&mut rt, "change-prev");
        assert_eq!(review(&rt).preview.position, Some(1));
        click(&mut rt, "review-viewed");
        click(&mut rt, "review-next");
        assert_eq!(review(&rt).github.file, Some(1));
        assert_eq!(review(&rt).preview.changes.len(), 2);
        assert!(rt.find("review-partial-patch").is_none());
        click(&mut rt, "github-file-2");
        assert!(review(&rt).preview.notice.contains("text patch"));
        assert!(rt.find("change-next").is_none());
        click(&mut rt, "github-file-0");
        assert!(review(&rt).unified);
        assert_eq!(review(&rt).preview.changes.len(), 2);
        assert_eq!(review(&rt).preview.position, None);
        click(&mut rt, "review-hide");
        assert!(rt.find("repository-filter").is_none());
        click(&mut rt, "review-split");
        assert!(!review(&rt).unified);
        click(&mut rt, "review-hide");
        input(&mut rt, "repository-filter", "logo");
        assert_eq!(review(&rt).selected, Some(2));
        click(&mut rt, "github-back");
        assert_eq!(review(&rt).filter.text, "parser");
        assert!(review(&rt).viewed.is_empty() && review(&rt).entries.is_empty());
        assert!(rt.state.panel.error.is_empty() && rt.state.panel.pending.is_none());
        assert!(rt.find("github-pr-7").is_some());
    }

    #[test]
    fn sparse_review_keeps_late_changes_and_rejects_malformed_patch_rows() {
        let mut rt = workspace();
        rt.update(|s, _| {
            let files = &mut s.panel.data["reviewFixture"]["github-files"]["files"];
            files[0] = json!({
                "filename":"literal\nname.rs","status":"modified","additions":1,"deletions":1,
                "patch":format!("@@ -1,1101 +1,1101 @@\n{}-before\n+after\n"," line\n".repeat(1100))
            });
            files[1]["patch"] = json!("unrecognized diff content");
        });
        pulls(&mut rt);
        let v = &review(&rt).preview;
        assert_eq!(v.changes.len(), 1);
        assert!(!v.partial_patch);
        let diff = &v.diff.files()[0];
        assert_eq!(diff.hunks[0].lines.last().unwrap().new, Some(1101));
        assert_eq!(diff.new_path.as_deref(), Some("literal\nname.rs"));
        click(&mut rt, "change-next");
        assert_eq!(review(&rt).preview.position, Some(0));
        click(&mut rt, "github-file-1");
        assert!(review(&rt).preview.notice.contains("Unsupported"));
        assert!(review(&rt).preview.changes.is_empty());
        assert!(rt.find("repository-diff").is_none());
    }

    #[test]
    fn committed_review_returns_to_history_filter_and_clears_marks() {
        let mut rt = workspace();
        click(&mut rt, "review-viewed");
        click(&mut rt, "repository-history");
        input(&mut rt, "repository-filter", "ada");
        click(&mut rt, "revision-0");
        assert!(review(&rt).viewed.is_empty());
        assert!(rt.find("review-group-commit").is_some());
        click(&mut rt, "review-viewed");
        assert!(shown(&rt, "1 / 1 viewed"));
        click(&mut rt, "repository-back");
        assert_eq!(review(&rt).filter.text, "ada");
        assert!(review(&rt).viewed.is_empty());
        assert!(rt.find("revision-0").is_some());
    }

    #[test]
    fn review_divider_preserves_selection_and_explicit_diff_layout() {
        let mut rt = workspace();
        click(&mut rt, "review-next");
        click(&mut rt, "review-unified");
        let (x, y) = rt.find("review-divider").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x + 70., y);
        rt.pointer_up(x + 70., y);
        settle(&mut rt);
        assert!(review(&rt).list_width > 245.);
        assert!(review(&rt).unified);
        assert_eq!(review(&rt).selected, Some(1));
        let width = review(&rt).list_width;
        rt.update(|_, tx| tx.focus("review-divider", false));
        settle(&mut rt);
        rt.key(KeyEvent::from(Key::Left));
        settle(&mut rt);
        assert_eq!(review(&rt).list_width, width - 24.);
        click(&mut rt, "review-hide");
        assert!(rt.find("review-divider").is_none());
        click(&mut rt, "review-hide");
        assert!(review(&rt).unified && rt.find("review-divider").is_some());
    }
}
