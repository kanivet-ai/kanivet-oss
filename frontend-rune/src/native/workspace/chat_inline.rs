//! Render user-facing reply text. The only active ranges are validated resource
//! references. A link ID indexes a local vector and is never a URL or command.
use super::*;
use regex::Regex;
use serde_json::json;
use std::sync::LazyLock;

static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\x60[^\x60]+\x60|\*\*[^*]+\*\*").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[A-Za-z][^>]*>").unwrap());
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!?\[([^\]]*)\]\([^)]*\)").unwrap());
static REF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Z][A-Za-z]+)/(?:([a-z0-9][-a-z0-9]*)/)?([a-z0-9][-.a-z0-9]*)$").unwrap()
});
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\bbearer\s+\S+|(?:password|passwd|authorization|client[_-]?secret|secret[_-]?key|token|api[_-]?key)["']?\s*[:=]\s*.+|(?:sk-|ghp_|github_pat_)[a-z0-9_-]{16,})"#).unwrap()
});
static PRIVATE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)-----BEGIN [^-]*PRIVATE KEY-----.*?(?:-----END [^-]*PRIVATE KEY-----|\z)|<(?:think|thinking|analysis)>.*?(?:</(?:think|thinking|analysis)>|\z)").unwrap()
});

static SECRET_MANIFEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?im)(?:^|[\s,{])["']?kind["']?\s*:\s*["']?secret\b"#).unwrap());

pub(super) fn display(value: &str) -> String {
    if SECRET_MANIFEST.is_match(value) {
        return "Secret manifest withheld.".into();
    }
    let v = PRIVATE_BLOCK.replace_all(value, "[withheld]");
    CREDENTIAL.replace_all(&v, "[redacted]").into_owned()
}

fn active(f: &Panel) -> bool {
    diagnosis::available(f)
        && f.pending.is_none()
        && f.confirm.is_none()
        && f.data["chat"]["running"] != true
        && (f.diagnosis || f.first.text.is_empty())
}

fn resource(code: &str, cluster: &str) -> Option<inspection::Link> {
    let c = REF.captures(code.trim())?;
    let namespace = c.get(2).map_or("", |x| x.as_str());
    diagnosis::link(
        &json!({"kind":&c[1],"namespace":namespace,"name":&c[3]}),
        cluster,
    )
}

pub(super) fn open(s: &mut Workspace, cluster: &str, id: &str, link: inspection::Link) {
    if !active(&s.panel)
        || s.panel.focus != id
        || s.panel.cluster != cluster
        || s.desk.current().cluster != cluster
    {
        return;
    }
    if s.panel.diagnosis {
        diagnosis::open_resource(s, link);
    } else {
        s.panel_close();
        if s.panel.page == Closed {
            s.follow_link(link, false)
        }
    }
}

#[derive(Default)]
struct Line {
    plain: String,
    spans: Vec<rune::Span>,
    refs: Vec<(std::ops::Range<usize>, inspection::Link)>,
}

fn parse(f: &Panel, raw: &str, p: P) -> Line {
    let safe = display(raw);
    let clean = TAG.replace_all(&safe, "");
    let clean = URL.replace_all(&clean, "$1");
    let mut line = Line::default();
    let mut last = 0;
    let enabled = active(f);
    for t in TOKEN.find_iter(&clean) {
        line.plain.push_str(&clean[last..t.start()]);
        let token = t.as_str();
        let start = line.plain.len();
        if token.starts_with("**") {
            line.plain.push_str(&token[2..token.len() - 2]);
            line.spans
                .push(rune::Span::new(start, line.plain.len()).bold());
        } else {
            let code = &token[1..token.len() - 1];
            if enabled && let Some(l) = resource(code, &f.cluster) {
                line.plain.push_str(&l.kind);
                line.spans.push(
                    rune::Span::new(start, line.plain.len())
                        .weight(600.)
                        .color(p.sub),
                );
                let at = line.plain.len();
                line.plain.push(' ');
                if !l.namespace.is_empty() {
                    line.plain.push_str(&l.namespace);
                    line.plain.push('/');
                }
                line.plain.push_str(&l.name);
                line.spans.push(
                    rune::Span::new(at, line.plain.len())
                        .color(p.blue)
                        .weight(500.),
                );
                line.refs.push((start..line.plain.len(), l));
            } else {
                line.plain.push_str(code);
                line.spans.push(
                    rune::Span::new(start, line.plain.len())
                        .mono()
                        .bg(p.ctrl, 1.)
                        .size(12.),
                );
            }
        }
        last = t.end();
    }
    line.plain.push_str(&clean[last..]);
    line
}

fn inline(f: &Panel, raw: &str, size: f32, weight: f32, ink: Color, p: P) -> El {
    let line = parse(f, raw, p);
    let mut node = text(line.plain)
        .w_full()
        .wrap()
        .selectable(true)
        .color(ink)
        .font(TextStyle::new(size, weight).lh(size * 1.5))
        .spans(line.spans);
    if line.refs.is_empty() {
        return node;
    }
    let mut refs = Vec::new();
    for (range, l) in line.refs {
        let name = format!("Inspect {} {}", l.kind, l.name);
        node = node.link(
            rune::Link::new(range, refs.len().to_string())
                .label(&name)
                .help(name),
        );
        refs.push(l);
    }
    let cluster = f.cluster.clone();
    let id = f.focus.clone();
    node.on_link(move |s: &mut Workspace, key: &str, _: &mut rune::Tx| {
        if let Ok(i) = key.parse::<usize>()
            && let Some(l) = refs.get(i)
        {
            open(s, &cluster, &id, l.clone());
        }
    })
}

pub(super) fn finding(f: &Panel, t: &str, ink: Color, p: P) -> El {
    inline(f, t, 12.5, 400., ink, p)
}

fn table_cells(row: &str) -> Vec<&str> {
    row.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}
fn table_start(a: &str, b: &str) -> bool {
    a.contains('|')
        && b.contains('|')
        && b.contains('-')
        && b.chars().all(|c| matches!(c, '|' | ' ' | ':' | '-'))
}

pub(super) fn markdown(f: &Panel, raw: &str, key: &str, p: P) -> El {
    let mut body = col().w_full().gap(6.);
    let safe = display(raw);
    let lines: Vec<_> = safe.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        let k = format!("{key}-{i}");
        i += 1;
        if line.is_empty() {
            continue;
        }
        if line.starts_with("\x60\x60\x60") || line.starts_with("~~~") {
            let start = i;
            while i < lines.len() && !lines[i].trim().starts_with(&line[..3]) {
                i += 1;
            }
            let code = lines[start..i].join("\n");
            i += 1;
            // Patches belong only in the independently gated proposal preview.
            if line.ends_with("kanivet-patch") {
                continue;
            }
            body = body.child(
                mono(code, 12., 400., p.fg)
                    .key(k)
                    .w_full()
                    .wrap()
                    .selectable(true)
                    .padding(9.)
                    .fill(p.ctrl)
                    .radius(6.),
            );
            continue;
        }
        if i < lines.len() && table_start(line, lines[i]) {
            let header = table_cells(line);
            let align = table_cells(lines[i]);
            let mut rows = vec![header];
            i += 1;
            while i < lines.len()
                && lines[i].contains('|')
                && !lines[i].trim_start().starts_with("\x60\x60\x60")
            {
                rows.push(table_cells(lines[i]));
                i += 1;
            }
            let mut table = col().key(k).w_full().border(1., p.line).radius(6.);
            for (n, cells) in rows.iter().enumerate() {
                let mut r = row().w_full().fill(if n == 0 { p.ctrl } else { p.card });
                for j in 0..rows[0].len() {
                    let a = align.get(j).copied().unwrap_or("");
                    let mut cell = inline(
                        f,
                        cells.get(j).copied().unwrap_or(""),
                        12.,
                        if n == 0 { 600. } else { 400. },
                        p.fg,
                        p,
                    );
                    if a.ends_with(':') {
                        cell = cell.align(if a.starts_with(':') {
                            rune::Align::Center
                        } else {
                            rune::Align::End
                        });
                    }
                    r = r.child(col().w(0.).min_w(0.).grow(1.).padding(5.).child(cell));
                }
                if n > 0 {
                    table = table.child(hline(p));
                }
                table = table.child(r);
            }
            body = body.child(table);
            continue;
        }
        if matches!(line, "---" | "___" | "***") {
            body = body.child(hline(p));
            continue;
        }
        let heading = line.bytes().take_while(|c| *c == b'#').count();
        let row = if (1..=6).contains(&heading) && line[heading..].starts_with(' ') {
            inline(
                f,
                line[heading..].trim_start(),
                match heading {
                    1 => 16.,
                    2 => 14.5,
                    _ => 13.5,
                },
                600.,
                p.fg,
                p,
            )
        } else if let Some(q) = line.strip_prefix('>') {
            inline(f, q.trim_start(), 13., 400., p.sub, p)
                .pl(8.)
                .py(3.)
                .fill(p.ctrl)
        } else {
            let value = if line.starts_with("- ") || line.starts_with("* ") {
                format!("• {}", &line[2..])
            } else {
                line.to_owned()
            };
            inline(f, &value, 13., 400., p.fg, p)
        };
        body = body.child(row.key(k));
    }
    body
}

#[cfg(test)]
#[path = "chat_inline_tests.rs"]
mod tests;
