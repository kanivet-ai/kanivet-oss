//! Session-local VT100 search. No PTY calls, command history or persisted text.
use super::*;
use rune::KeyEvent;
#[path = "spaces_search.rs"]
mod spaces;

#[derive(Default)]
pub(crate) struct Find {
    pub query: TextEdit,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub spaces: bool,
    hits: Vec<Hit>,
    active: usize,
    history: usize,
    dirty: bool,
    revision: u64,
}

// Each offset is relative to its physical row, even across a soft wrap.
// The screen is capped at 280 columns, 120 rows and 20,000 saved rows.
struct Hit {
    row: u16,
    end_row: u16,
    start: u16,
    end: u16,
}

pub(crate) fn shortcut(e: &KeyEvent) -> bool {
    e.is_command('f')
        || ((e.mods.ctrl || e.mods.cmd)
            && matches!(&e.key, Key::Text(s) if s.eq_ignore_ascii_case("f")))
}

impl Find {
    pub fn invalidate(&mut self) {
        if !self.query.text.is_empty() {
            self.dirty = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn refresh_key(&self) -> Option<String> {
        self.dirty
            .then(|| format!("terminal-find-refresh-{}", self.revision))
    }

    pub fn has_results(&self) -> bool {
        !self.hits.is_empty()
    }

    pub fn status(&self) -> String {
        if self.query.text.is_empty() {
            String::new()
        } else if self.hits.is_empty() {
            "No results".into()
        } else {
            format!("{}/{}", self.active + 1, self.hits.len())
        }
    }

    fn pattern(&self) -> Option<fancy_regex::Regex> {
        if self.query.text.is_empty() {
            return None;
        }
        let mut pattern = if self.regex {
            self.query.text.clone()
        } else {
            regex::escape(&self.query.text)
        };
        if self.word {
            pattern = format!(r"\b{pattern}\b");
        }
        fancy_regex::RegexBuilder::new(&pattern)
            .case_insensitive(!self.case)
            .backtrack_limit(20_000)
            .delegate_size_limit(2 << 20)
            .build()
            .ok()
    }

    fn rescan(&mut self, screen: &mut vt100::Screen, reset: bool) {
        self.dirty = false;
        self.hits.clear();
        let Some(pattern) = self.pattern() else {
            self.active = 0;
            return;
        };
        let saved = screen.scrollback();
        screen.set_scrollback(usize::MAX);
        self.history = screen.scrollback();
        let (height, cols) = screen.size();
        let mut logical = spaces::LogicalLine::default();
        // vt100 exposes one viewport at a time. The last page may overlap
        // its predecessor. Skip the already scanned rows at the page join.
        'pages: for top in (0..self.history + height as usize).step_by(height as usize) {
            let start = top.min(self.history);
            screen.set_scrollback(self.history - start);
            for (y, mut line) in screen.rows(0, cols).enumerate().skip(top - start) {
                if self.spaces {
                    let row = start + y;
                    let wraps = row + 1 < self.history + usize::from(height)
                        && screen.row_wrapped(y as u16);
                    logical.append(row as u16, line, wraps, &pattern, &mut self.hits);
                    continue;
                }
                // xterm's translateToString() includes blank cells. Wide and
                // combining characters occupy a different number of bytes.
                let used = if line.is_ascii() {
                    line.len()
                } else {
                    (0..cols)
                        .rev()
                        .find(|&x| {
                            screen
                                .cell(y as u16, x)
                                .is_some_and(|c| c.has_contents() || c.is_wide_continuation())
                        })
                        .map_or(0, |x| usize::from(x) + 1)
                };
                line.extend(std::iter::repeat_n(
                    ' ',
                    usize::from(cols).saturating_sub(used),
                ));
                for m in pattern.find_iter(&line) {
                    let Ok(m) = m else {
                        // Do not display a partial count after a regex limit.
                        self.hits.clear();
                        break 'pages;
                    };
                    self.hits.push(Hit {
                        row: (start + y) as u16,
                        end_row: (start + y) as u16,
                        start: m.start() as u16,
                        end: m.end() as u16,
                    });
                }
            }
        }
        screen.set_scrollback(saved);
        if reset {
            self.active = 0;
            self.reveal(screen);
        } else {
            self.active = self.active.min(self.hits.len().saturating_sub(1));
        }
    }

    fn reveal(&self, screen: &mut vt100::Screen) {
        let Some(hit) = self.hits.get(self.active) else {
            return;
        };
        let top = self.history.saturating_sub(screen.scrollback());
        let height = usize::from(screen.size().0);
        let y = usize::from(hit.row);
        if y < top + 2 || usize::from(hit.end_row) >= top + height {
            screen.set_scrollback(self.history.saturating_sub(y.saturating_sub(height / 2)));
        }
    }

    // One byte per visible cell. A wide continuation must stay in the same
    // renderer run as its leading cell, including an ANSI attribute boundary.
    pub fn marks(&self, screen: &vt100::Screen, y: u16, marks: &mut [u8]) {
        marks.fill(0);
        if self.dirty || self.hits.is_empty() {
            return;
        }
        let row = (self.history.saturating_sub(screen.scrollback()) + usize::from(y)) as u16;
        if self.spaces {
            if let Some(hit) = self.hits.get(self.active) {
                hit.mark_selection(row, screen, y, marks);
            }
            return;
        }
        let mut index = self.hits.partition_point(|h| h.row < row);
        if self.hits.get(index).is_none_or(|hit| hit.row != row) {
            return;
        }
        let mut byte = 0;
        for x in 0..marks.len() {
            let Some(cell) = screen.cell(y, x as u16) else {
                break;
            };
            if cell.is_wide_continuation() {
                if x > 0 {
                    marks[x] = marks[x - 1]
                }
                continue;
            }
            let end = byte + cell.contents().len().max(1);
            while let Some(hit) = self.hits.get(index) {
                if hit.row != row || usize::from(hit.start) >= end {
                    break;
                }
                if usize::from(hit.end) > byte || hit.start == hit.end {
                    marks[x] = marks[x].max(if index == self.active { 2 } else { 1 });
                }
                if usize::from(hit.end) > end {
                    break;
                }
                index += 1;
            }
            byte = end;
        }
    }
}

impl Terminal {
    pub fn toggle_find(&mut self) {
        if self.find.take().is_none() {
            self.find = Some(Find::default());
        }
    }

    pub fn refresh_find(&mut self, reset: bool) {
        if let Some(find) = &mut self.find {
            find.rescan(self.parser.screen_mut(), reset);
        }
    }

    pub fn move_find(&mut self, previous: bool) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        let screen = self.parser.screen_mut();
        if find.dirty {
            find.rescan(screen, false)
        }
        let n = find.hits.len();
        if n == 0 {
            return;
        }
        find.active = (find.active + if previous { n - 1 } else { 1 }) % n;
        find.reveal(screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle};
    use rune::{Env, Runtime};
    use std::sync::mpsc::Receiver;

    type Rt = Runtime<Workspace>;

    // Inject only VT100 output, with no Console request or transport thread.
    // The test receiver is a tripwire for accidental sends during search.
    fn synthetic(size: (f32, f32), output: &str) -> (Rt, Receiver<Input>) {
        let mut s = Workspace::default();
        fixture::open(&mut s, "pods", true);
        let (input, rx) = sync_channel(32);
        s.panel.page = Page::Terminal;
        s.panel.console = Some(Terminal {
            id: 7,
            parser: Terminal::buffer(Page::Terminal),
            container: String::new(),
            input,
            status: "Fixture".into(),
            ready: true,
            find: None,
        });
        let mut rt = Runtime::new(s, view::render, size, Env::new(true, 1.));
        rt.frame(0.);
        settle(&mut rt);
        feed(&mut rt, output);
        for m in rx.try_iter() {
            assert!(matches!(m, Input::Size(..)))
        }
        (rt, rx)
    }
    fn feed(rt: &mut Rt, output: &str) {
        let data = output.as_bytes().to_vec();
        rt.update(move |s, _| {
            s.panel
                .console
                .as_mut()
                .unwrap()
                .update(7, Output::Bytes(data))
        });
        settle(rt);
    }
    fn term(rt: &Rt) -> &Terminal {
        rt.state.panel.console.as_ref().unwrap()
    }
    fn find(rt: &Rt) -> &Find {
        term(rt).find.as_ref().unwrap()
    }
    fn focused(rt: &Rt, key: &str) -> bool {
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(key) && e.focused)
    }
    fn rect(rt: &Rt, key: &str) -> [f32; 4] {
        rt.elements()
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect
    }
    fn assert_counter(rt: &mut Rt, expected: &str) {
        // The default 15 frames can catch an opacity transition mid-flight.
        // Advance the virtual clock through the remainder before sampling.
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        let elements = rt.elements();
        let element = |key| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
        };
        assert_eq!(
            element("terminal-find-count")
                .text
                .as_deref()
                .unwrap_or_default(),
            expected
        );
        let disabled = matches!(expected, "" | "No results");
        for key in ["find-prev", "find-next"] {
            assert_eq!(element(key).disabled, disabled);
            let opacity = element(key).opacity;
            let expected_opacity = if disabled { 0.4 } else { 1. };
            assert!(
                (opacity - expected_opacity).abs() < 0.001,
                "{key} has opacity {opacity}, expected {expected_opacity} for {expected}"
            );
        }
    }
    fn key(rt: &mut Rt, key: impl Into<KeyEvent>) {
        rt.key(key.into());
        settle(rt);
    }
    fn literal(rt: &mut Rt, s: &str) {
        key(rt, Key::Text(s.into()))
    }
    #[test]
    fn search_toolbar_modes_navigation_and_focus() {
        let (mut rt, rx) = synthetic((1440., 900.), "main MAIN mainly main");
        click(&mut rt, "terminal-search");
        assert!(focused(&rt, "terminal-find"));
        let [x, y, w, _] = rect(&rt, "terminal-screen");
        let [l, t, width, height] = rect(&rt, "terminal-find-bar");
        assert!(
            (x + w - l - width - 12.).abs() < 1.
                && (t - y - 8.).abs() < 1.
                && height == 34.
                && width == 396.,
            "screen {x} {y} {w}, find {l} {t} {width} {height}"
        );
        assert_counter(&mut rt, "");
        for key in ["find-case", "find-word", "find-regex"] {
            assert_eq!(&rect(&rt, key)[2..], &[22., 18.]);
        }
        for key in ["find-prev", "find-next", "find-close"] {
            assert_eq!(&rect(&rt, key)[2..], &[22., 22.]);
        }
        literal(&mut rt, "main");
        assert_counter(&mut rt, "1/4");
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("MAIN"))
        );
        click(&mut rt, "find-case");
        assert_counter(&mut rt, "1/3");
        click(&mut rt, "find-word");
        assert_counter(&mut rt, "1/2");
        click(&mut rt, "find-prev");
        assert_counter(&mut rt, "2/2");
        click(&mut rt, "find-next");
        assert_counter(&mut rt, "1/2");
        let mut prev = KeyEvent::from(Key::Enter);
        prev.mods.shift = true;
        key(&mut rt, prev);
        assert_counter(&mut rt, "2/2");
        key(&mut rt, Key::Enter);
        assert_counter(&mut rt, "1/2");
        click(&mut rt, "find-close");
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("main MAIN mainly main"))
        );
        assert!(term(&rt).find.is_none());
        assert!(focused(&rt, "terminal-screen"));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn shortcuts_bad_regex_and_live_results_stay_local() {
        let (mut rt, rx) = synthetic((900., 560.), "exit=2\r\nexit=3");
        click(&mut rt, "terminal-screen");
        let mut ctrl = KeyEvent::from(Key::Text("f".into()));
        ctrl.mods.ctrl = true;
        key(&mut rt, ctrl);
        assert!(focused(&rt, "terminal-find"));
        literal(&mut rt, "exit=[23]");
        assert_counter(&mut rt, "No results");
        click(&mut rt, "find-regex");
        assert_counter(&mut rt, "1/2");
        feed(&mut rt, "\r\nexit=3");
        assert_counter(&mut rt, "1/3");
        literal(&mut rt, "(");
        assert_counter(&mut rt, "No results");
        key(&mut rt, Key::Enter);
        key(&mut rt, Key::Escape);
        assert!(term(&rt).find.is_none());
        assert!(focused(&rt, "terminal-screen"));
        key(&mut rt, Key::Command('f'));
        assert!(focused(&rt, "terminal-find"));
        assert_counter(&mut rt, "");
        assert!(!find(&rt).regex);
        key(&mut rt, Key::Command('f'));
        assert!(term(&rt).find.is_none());
        assert!(focused(&rt, "terminal-screen"));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn traverse_history_across_viewports_and_ansi_wide_columns() {
        let text = format!(
            "\x1b[32m界 token token\x1b[0m\r\n{}token",
            "line\r\n".repeat(90)
        );
        let (mut rt, rx) = synthetic((900., 560.), &text);
        click(&mut rt, "terminal-search");
        literal(&mut rt, "token");
        assert_counter(&mut rt, "1/3");
        let screen = term(&rt).parser.screen();
        assert!(screen.scrollback() > 0);
        let mut marks = vec![0; usize::from(screen.size().1)];
        find(&rt).marks(screen, 0, &mut marks);
        assert_eq!(&marks[..14], &[0, 0, 0, 2, 2, 2, 2, 2, 0, 1, 1, 1, 1, 1]);
        click(&mut rt, "find-prev");
        assert_counter(&mut rt, "3/3");
        assert_eq!(term(&rt).parser.screen().scrollback(), 0);
        click(&mut rt, "find-next");
        assert_counter(&mut rt, "1/3");
        assert!(term(&rt).parser.screen().scrollback() > 0);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn search_counts_each_retained_line_once_and_ignores_evicted_rows() {
        for (page, history) in [
            (Page::Terminal, 10_000),
            (Page::Shell, 10_000),
            (Page::Spaces, 20_000),
        ] {
            let mut parser = Terminal::buffer(page);
            parser.screen_mut().set_size(5, 16);
            let text = format!(
                "gone\r\nkeep first\r\n{}keep last",
                "keep\r\n".repeat(history + 3)
            );
            parser.process(text.as_bytes());
            let mut f = Find::default();
            f.query.text = "keep".into();
            f.rescan(parser.screen_mut(), true);
            assert_eq!(f.history, history);
            assert_eq!(f.hits.len(), history + 5);
            assert!(
                f.hits
                    .iter()
                    .enumerate()
                    .all(|(i, hit)| usize::from(hit.row) == i)
            );
            assert_eq!(parser.screen().scrollback(), history);
            f.query.text = "gone".into();
            f.rescan(parser.screen_mut(), true);
            assert_eq!(f.status(), "No results");
            assert_eq!(parser.screen().scrollback(), history);
        }
    }
}
