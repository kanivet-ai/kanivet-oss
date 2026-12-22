//! Overview seeds a new conversation for this cluster. Suggestion buttons
//! only edit the local input. Send and Enter explicitly submit the question.
use super::*;

const SUGGESTIONS: [(&str, &str); 3] = [
    (
        "Triage issues",
        "Which cluster issues should I investigate first, and why?",
    ),
    (
        "Check CIS scores",
        "How is this cluster scoring against the CIS benchmarks? Which checks are failing?",
    ),
    (
        "Review changes",
        "What changed in this cluster over the last 24 hours?",
    ),
];
fn submit(s: &mut Workspace) {
    let f = &s.panel;
    let question = f.first.text.trim().to_owned();
    if f.page != Overview
        || f.pending.is_some()
        || f.cluster != s.desk.current().cluster
        || f.cluster.is_empty()
        || question.is_empty()
    {
        return;
    }
    let cluster = f.cluster.clone();
    s.open_panel(Chat);
    if s.panel.page != Chat || s.panel.cluster != cluster {
        return;
    }
    s.panel.first = TextEdit::new(&question);
    // Consume this intent only on the matching initial read. If no provider is
    // available, the question remains visible for the user to review.
    if !s.demo
        && let Some((id, actions::Stage::Read)) = s.panel.pending
    {
        s.panel.cluster_question = Some((id, question));
    }
}
pub(super) fn card(f: &Panel, p: P) -> El {
    let editing = &f.first;
    let mut choices = row().center_y().gap(6.);
    for (n, (name, prompt)) in SUGGESTIONS.into_iter().enumerate() {
        choices = choices.child(
            area(format!("cluster-prompt-{n}"), name, p)
                .px(9.)
                .h(26.)
                .fill(p.ctrl)
                .child(label(name, 12., 500., p.fg))
                .on_press(move |s: &mut Workspace, tx: &mut rune::Tx| {
                    if s.panel.page == Overview {
                        s.panel.first = TextEdit::new(prompt);
                        tx.focus_when_shown("cluster-question", false)
                    }
                }),
        );
    }
    let input = field(
        editing,
        "cluster-question",
        "What would you like to know about this cluster?",
        p,
        32.,
    )
    .grow(1.)
    .min_w(0.)
    .on_edit(|s: &mut Workspace| &mut s.panel.first)
    .on_key_preview(|s: &mut Workspace, e: &rune::KeyEvent, _: &mut rune::Tx| {
        if e.key == Key::Enter && !e.mods.shift {
            submit(s);
            return true;
        }
        false
    });
    col()
        .w_full()
        .gap(8.)
        .padding(14.)
        .radius(12.)
        .fill(p.card)
        .child(
            row()
                .w_full()
                .gap(8.)
                .center_y()
                .child(pic(&i::AI, 21., p.blue))
                .child(label("Ask AI", 15., 600., p.fg)),
        )
        .child(
            row().w_full().center_y().gap(8.).child(input).child(
                primary("send-cluster-question", "Send →", p, false)
                    .help("Send question (Enter)")
                    .disabled(editing.text.trim().is_empty() || f.pending.is_some())
                    .on_press(submit),
            ),
        )
        .child(choices.h(28.))
}
