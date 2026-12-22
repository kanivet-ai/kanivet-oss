//! The loading placeholders are non-interactive and preserve the release
//! context while the first read is pending.
use super::*;

fn skeleton_line(width: f32, p: P) -> El {
    el().w(width).h(10.).radius(4.).fill(p.ctrl)
}

pub(super) fn history_skeleton(p: P) -> El {
    let mut body = col().w_full().key("helm-history-skeleton");
    for n in 0..3 {
        if n > 0 {
            body = body.child(hline(p))
        }
        body = body.child(
            row()
                .w_full()
                .key(format!("helm-history-skeleton-{n}"))
                .h(58.)
                .px(12.)
                .center_y()
                .gap(12.)
                .child(
                    col()
                        .gap(6.)
                        .child(skeleton_line(40., p))
                        .child(skeleton_line(60., p)),
                )
                .child(
                    col()
                        .gap(6.)
                        .child(skeleton_line(120., p))
                        .child(skeleton_line(80., p)),
                )
                .child(space())
                .child(skeleton_line(70., p)),
        );
    }
    body
}

pub(super) fn code_block_skeleton(width: f32, p: P) -> El {
    let mut code = col().w_full().gap(9.).padding(12.);
    // The source randomizes the six widths between 70 and 100 percent.
    // Stable fractions avoid jitter on every Rune frame.
    for (n, fraction) in [0.74, 0.96, 0.84, 0.70, 0.91, 0.80].into_iter().enumerate() {
        code = code.child(
            skeleton_line((width - 76.).max(60.) * fraction, p)
                .key(format!("helm-code-skeleton-{n}")),
        );
    }
    col()
        .key("helm-code-skeleton")
        .w_full()
        .border(1., p.line)
        .radius(8.)
        .child(
            row()
                .w_full()
                .h(36.)
                .px(12.)
                .center_y()
                .child(skeleton_line(100., p)),
        )
        .child(hline(p))
        .child(code)
}

#[cfg(test)]
#[path = "inspector_helm_tests.rs"]
mod tests;
