use super::*;
// Render a small, inert Markdown subset. No HTML, URL activation, or images.
pub(super) fn markdown(text: &str, p: P) -> El {
    let mut body = col().w_full().gap(6.);
    let mut fence = false;
    static LINK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"!?\[([^\]]*)\]\([^)]*\)").unwrap());
    static TAG: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"</?[A-Za-z][^>]*>").unwrap());
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            body = body.child(
                mono(raw, 12., 400., p.fg)
                    .w_full()
                    .px(9.)
                    .py(3.)
                    .fill(p.ctrl)
                    .wrap()
                    .selectable(true),
            );
            continue;
        }
        if matches!(line, "---" | "___" | "***") {
            body = body.child(hline(p));
            continue;
        }
        let heading = line.bytes().take_while(|c| *c == b'#').count();
        let heading = if heading <= 6 && line[heading..].starts_with(' ') {
            heading
        } else {
            0
        };
        let line = &line[heading..];
        let quote = line.starts_with('>');
        let line = TAG.replace_all(line, "");
        let line = LINK
            .replace_all(&line, "$1")
            .replace("**", "")
            .replace("`", "")
            .replace("- [ ] ", "☐ ")
            .replace("- [x] ", "☑ ");
        let mut line = line.trim().to_owned();
        if line.starts_with("- ") || line.starts_with("* ") {
            line = format!("• {}", &line[2..]);
        }
        let size = match heading {
            1 => 23.,
            2 => 19.,
            3..=6 => 16.,
            _ => 13.,
        };
        body = body.child(
            rune::text(line)
                .wrap()
                .selectable(true)
                .w_full()
                .color(if quote { p.sub } else { p.fg })
                .font(TextStyle::new(size, if heading > 0 { 600. } else { 400. }).lh(size * 1.5)),
        );
    }
    body
}
