//! Local, explicit GitHub CLI handoff. No polling, login, checkout or PR write.
use super::*;
use actions::spaces_model::{GitHub, GitHubRead};

fn number(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or_default()
}
fn scroll_list() -> El {
    fill().scroll(ScrollSpec {
        stick_bottom: false,
    })
}

pub(super) fn render(s: &Workspace, p: P) -> El {
    let f = &s.panel;
    let r = &f.space.review;
    let g = &r.github;
    if r.address.contains('/') {
        return empty("GitHub review requires a local workspace.", p);
    }
    if r.accepts_result() {
        return empty("Loading repository review…", p);
    }
    let mut out = fill().gap(8.);
    let mut header = bar().child(
        label(
            if g.repo.is_empty() {
                "Pull requests"
            } else {
                &g.repo
            },
            14.,
            600.,
            p.fg,
        )
        .grow(1.),
    );
    if !g.login.is_empty() {
        header = header.child(
            button("github-identity", &format!("@{}", g.login), p)
                .help("Check the active GitHub CLI account again")
                .on_press(|s: &mut Workspace| s.space_github(GitHubRead::Account, None)),
        );
    }
    out = out.child(header);
    if g.repo.is_empty() {
        return out.child(
            button("github-origin-retry", "Check local origin again", p)
                .on_press(Workspace::space_review_refresh),
        );
    }
    if g.login.is_empty() {
        let mut lines = col()
            .gap(10.)
            .center()
            .w_full()
            .child(label("Connect GitHub CLI", 16., 600., p.fg))
            .child(label(
                "Check the active github.com account using your local GitHub CLI.",
                13.,
                400.,
                p.sub,
            ));
        if !f.error.is_empty() {
            lines = lines
                .child(label(
                    "Sign in outside Kanivet, then try again.",
                    13.,
                    500.,
                    p.orange,
                ))
                .child(mono("gh auth login --hostname github.com", 12., 500., p.fg));
        }
        return out.child(
            fill().center().child(
                lines.child(
                    primary("github-account", "Check account", p, false)
                        .on_press(|s: &mut Workspace| s.space_github(GitHubRead::Account, None)),
                ),
            ),
        );
    }
    if let Some(pr) = g.pull() {
        return out.child(review(g, pr, p));
    }
    let list = primary(
        "github-pulls",
        if g.pulls.is_some() {
            "Refresh pull requests"
        } else {
            "Load open pull requests"
        },
        p,
        false,
    )
    .on_press(|s: &mut Workspace| s.space_github(GitHubRead::Pulls, None));
    let Some(pulls) = &g.pulls else {
        return out.child(
            fill()
                .center()
                .gap(8.)
                .child(label(
                    format!("Read open pull requests for {} as @{}.", g.repo, g.login),
                    13.,
                    500.,
                    p.sub,
                ))
                .child(list),
        );
    };
    out = out.child(bar().child(search_review(r, p).w(0.).grow(1.)).child(list));
    let needle = r.filter.text.to_lowercase();
    let mut found = false;
    let mut entries = col().w_full().gap(3.);
    for (i, pull) in pulls.iter().enumerate() {
        let id = number(pull, "number");
        let text = format!("#{id}   {}", val(pull, "title"));
        let meta = format!(
            "@{}  ·  {} → {}  ·  {}",
            val(pull, "author"),
            val(pull, "head"),
            val(pull, "base"),
            val(pull, "date").split('T').next().unwrap_or_default()
        );
        if !format!("{text} {meta}").to_lowercase().contains(&needle) {
            continue;
        }
        found = true;
        let mut item = area(format!("github-pr-{id}"), &text, p)
            .w_full()
            .h(51.)
            .px(10.)
            .gap(8.)
            .child(
                col()
                    .min_w(0.)
                    .grow(1.)
                    .gap(3.)
                    .child(label(&text, 13., 500., p.fg).help(text))
                    .child(label(meta, 11.5, 400., p.sub)),
            );
        if pull["draft"] == true {
            item = item.child(label("Draft", 12., 500., p.orange));
        }
        entries = entries.child(
            item.on_press(move |s: &mut Workspace| s.space_github(GitHubRead::Files, Some(i))),
        );
    }
    if pulls.len() == 50 {
        out = out.child(label(
            "Showing the first 50 open pull requests",
            11.5,
            400.,
            p.dim,
        ));
    }
    out.child(if found {
        scroll_list().child(entries)
    } else {
        empty(
            if needle.is_empty() {
                "No open pull requests"
            } else {
                "No matching pull requests"
            },
            p,
        )
    })
}

fn review(g: &GitHub, pr: &Value, p: P) -> El {
    let title = format!("#{}   {}", number(pr, "number"), val(pr, "title"));
    let mut out = fill().gap(7.).child(
        bar()
            .child(
                button("github-back", "Back to list", p).on_press(|s: &mut Workspace| {
                    let g = &mut s.panel.space.review.github;
                    g.selected = None;
                    g.file = None;
                    g.files.clear();
                    g.read = GitHubRead::Pulls;
                    s.panel.error.clear();
                }),
            )
            .child(label(&title, 13., 600., p.fg).grow(1.).help(title))
            .child(label(
                format!("{} of {} files", g.files.len(), g.total),
                12.,
                400.,
                p.sub,
            )),
    );
    let mut names = col().w_full().gap(2.);
    for (i, file) in g.files.iter().enumerate() {
        let path = val(file, "filename");
        let caption = format!(
            "{}  +{}  −{}",
            val(file, "status"),
            number(file, "additions"),
            number(file, "deletions")
        );
        names = names.child(
            area(format!("github-file-{i}"), path, p)
                .w_full()
                .h(44.)
                .px(8.)
                .fill(if g.file == Some(i) {
                    p.blue.alpha(0.18)
                } else {
                    CLEAR
                })
                .child(
                    col()
                        .w_full()
                        .gap(3.)
                        .child(label(path, 12., 500., p.fg).help(path.to_owned()))
                        .child(label(caption, 11., 400., p.sub)),
                )
                .on_press(move |s: &mut Workspace| s.panel.space.review.github.file = Some(i)),
        );
    }
    let Some(file) = g.file.and_then(|i| g.files.get(i)) else {
        return out.child(empty("No files to preview", p));
    };
    let patch = val(file, "patch");
    let mut lines = col().w_full().gap(1.);
    for line in patch.lines().take(1000) {
        let color = match line.as_bytes().first() {
            Some(b'+') => p.green,
            Some(b'-') => p.red,
            Some(b'@') => p.blue,
            _ => p.fg,
        };
        lines = lines.child(
            mono(line, 12., 400., color)
                .w_full()
                .h(17.)
                .help(line.to_owned()),
        );
    }
    if patch.lines().nth(1000).is_some() {
        lines = lines.child(label("Preview limited to 1,000 lines", 12., 500., p.orange));
    }
    if patch.is_empty() {
        lines = lines.child(label(
            "GitHub did not provide a text patch for this file.",
            12.,
            400.,
            p.sub,
        ));
    }
    out = out.child(label(val(file, "filename"), 12., 500., p.sub));
    out.child(
        row()
            .w_full()
            .min_h(0.)
            .grow(1.)
            .gap(8.)
            .items_stretch()
            .child(col().w(260.).h_full().child(scroll_list().child(names)))
            .child(scroll_list().min_w(0.).w(0.).grow(1.).child(lines)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, input, settle, setup};
    use rune::Runtime;
    fn fixture() -> Runtime<Workspace> {
        let mut rt = setup("pods");
        click(&mut rt, "spaces");
        let sha = "a".repeat(40);
        rt.update(|s,_|s.panel.data=json!({
            "terminals":[{"space":"Synthetic","spaceId":"local-group","address":"t1","title":"Main","cwd":"/project"}],
            "reviewFixture":{
                "files":{"root":"/project","tracked":"main.rs\0"},
                "github":{"root":"/project","repository":"org/project"},
                "github-account":{"root":"/project","repository":"org/project","login":"viewer"},
                "github-pulls":{"root":"/project","repository":"org/project","login":"viewer","pulls":[
                    {"number":7,"title":"Fix parser","head":"feature","base":"main","sha":sha,"author":"writer","draft":true}
                ]},
                "github-files":{"root":"/project","repository":"org/project","login":"viewer","sha":sha,"pull":7,"count":2,"files":[
                    {"filename":"main.rs","status":"modified","additions":1,"deletions":1,"patch":"@@ -1 +1 @@\n-old\n+new"},
                    {"filename":"image.bin","status":"added"}
                ]}
            }
        }));
        settle(&mut rt);
        click(&mut rt, "space-files-t1");
        click(&mut rt, "repository-github");
        rt
    }
    #[test]
    fn github_origin_requires_account_then_repository_confirmation() {
        let mut rt = fixture();
        assert_eq!(rt.state.panel.space.review.github.repo, "org/project");
        assert!(rt.state.panel.space.review.github.login.is_empty());
        assert!(rt.find("github-pulls").is_none());
        click(&mut rt, "github-account");
        assert_eq!(rt.state.panel.space.review.github.login, "viewer");
        assert!(rt.find("github-pr-7").is_none());
        click(&mut rt, "github-pulls");
        input(&mut rt, "repository-filter", "absent");
        assert!(rt.find("github-pr-7").is_none());
        click(&mut rt, "repository-clear");
        click(&mut rt, "github-pr-7");
        assert_eq!(rt.state.panel.space.review.github.files.len(), 2);
        click(&mut rt, "github-file-1");
        assert_eq!(rt.state.panel.space.review.github.file, Some(1));
        click(&mut rt, "github-back");
        click(&mut rt, "panel-refresh");
        assert!(rt.state.panel.space.review.github.login.is_empty());
        assert!(rt.state.panel.space.review.github.pulls.is_none());
    }
    #[test]
    fn github_review_rejects_origin_account_and_revision_drift() {
        let mut rt = fixture();
        rt.update(|s, _| {
            s.panel.data["reviewFixture"]["github-account"]["repository"] = json!("other/name")
        });
        click(&mut rt, "github-account");
        assert!(rt.state.panel.error.contains("repository changed"));
        rt.update(|s, _| {
            s.panel.data["reviewFixture"]["github-account"]["repository"] = json!("org/project")
        });
        click(&mut rt, "github-account");
        rt.update(|s, _| s.panel.data["reviewFixture"]["github-pulls"]["login"] = json!("other"));
        click(&mut rt, "github-pulls");
        assert!(rt.state.panel.error.contains("account changed"));
        assert!(rt.find("github-pr-7").is_none());
        rt.update(|s, _| {
            s.panel.data["reviewFixture"]["github-pulls"]["login"] = json!("viewer");
            s.panel.data["reviewFixture"]["github-files"]["sha"] = json!("b".repeat(40));
        });
        click(&mut rt, "github-pulls");
        click(&mut rt, "github-pr-7");
        assert!(rt.state.panel.error.contains("pull request changed"));
        assert!(rt.state.panel.space.review.github.files.is_empty());
    }
    #[test]
    fn github_never_uses_remote_machine_or_retries_without_action() {
        let mut rt = fixture();
        rt.update(|s, _| s.panel.data["reviewFixture"]["github-account"] = Value::Null);
        click(&mut rt, "github-account");
        assert!(rt.state.panel.space.review.github.login.is_empty());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("gh auth login --hostname github.com"))
        );
        rt.update(|s, _| s.space_repository("remote/t1", "/project", View::Github));
        settle(&mut rt);
        assert!(rt.find("github-account").is_none());
        assert!(rt.find("repository-github").is_none());
    }
}
