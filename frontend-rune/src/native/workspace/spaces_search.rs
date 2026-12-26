//! A single Spaces match can span soft wraps, including a scrollback page
//! boundary. Keep byte offsets local to each physical row for VT100 markers.
use super::Hit;

#[derive(Default)]
pub(super) struct LogicalLine {
    text: String,
    offsets: Vec<(usize, u16)>,
}

impl LogicalLine {
    pub(super) fn append(
        &mut self,
        row: u16,
        line: String,
        wraps: bool,
        pattern: &fancy_regex::Regex,
        hits: &mut Vec<Hit>,
    ) {
        self.offsets.push((self.text.len(), row));
        let text = if self.offsets.len() == 1 && !wraps {
            &line
        } else {
            self.text.push_str(&line);
            if wraps {
                return;
            }
            &self.text
        };
        // One monotonic walk of row boundaries, even for long unbroken output.
        let mut i = 0;
        for m in pattern.find_iter(text).flatten() {
            if m.start() == m.end() {
                continue;
            }
            while i + 1 < self.offsets.len() && self.offsets[i + 1].0 <= m.start() {
                i += 1;
            }
            let (start, row) = self.offsets[i];
            while i + 1 < self.offsets.len() && self.offsets[i + 1].0 < m.end() {
                i += 1;
            }
            let (end, end_row) = self.offsets[i];
            hits.push(Hit {
                row,
                end_row,
                start: (m.start() - start) as u16,
                end: (m.end() - end) as u16,
            });
        }
        self.text.clear();
        self.offsets.clear();
    }
}

impl Hit {
    pub(super) fn mark_selection(
        &self,
        row: u16,
        screen: &vt100::Screen,
        y: u16,
        marks: &mut [u8],
    ) {
        if row < self.row || row > self.end_row {
            return;
        }
        let start = if row == self.row {
            usize::from(self.start)
        } else {
            0
        };
        let end = if row == self.end_row {
            usize::from(self.end)
        } else {
            usize::MAX
        };
        let mut byte = 0;
        for x in 0..marks.len() {
            let Some(cell) = screen.cell(y, x as u16) else {
                break;
            };
            if cell.is_wide_continuation() {
                if x > 0 {
                    marks[x] = marks[x - 1];
                }
                continue;
            }
            if byte >= end {
                break;
            }
            byte += cell.contents().len().max(1);
            if byte > start {
                marks[x] = 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Find;
    use crate::{Page, console::Terminal};

    #[test]
    fn spaces_soft_wraps_select_once_across_rows_and_viewports() {
        let mut parser = Terminal::buffer(Page::Spaces);
        parser.screen_mut().set_size(5, 16);
        // The first result crosses both a soft wrap and a VT viewport boundary.
        parser.process(b"a\r\nb\r\nc\r\nd\r\n0123456789abcd\x1b[32mFI");
        parser.process("nd界\x1b[0m\r\nfi\r\nnd界\r\n".as_bytes());
        parser.process("line\r\n".repeat(90).as_bytes());
        parser.process("find界".as_bytes());
        let mut f = Find::default();
        f.spaces = true;
        f.query.text = "find界".into();
        f.rescan(parser.screen_mut(), true);
        assert_eq!(f.status(), "1/2");
        assert_eq!((f.hits[0].row, f.hits[0].end_row), (4, 5));
        let mut marks = [0; 16];
        f.marks(parser.screen(), 2, &mut marks);
        assert_eq!(&marks[12..], &[0, 0, 2, 2]);
        f.marks(parser.screen(), 3, &mut marks);
        assert_eq!(&marks[..5], &[2, 2, 2, 2, 0]);
        f.active = 1;
        f.reveal(parser.screen_mut());
        assert_eq!(parser.screen().scrollback(), 0);
    }

    #[test]
    fn spaces_long_logical_lines_retain_physical_byte_offsets() {
        let mut parser = Terminal::buffer(Page::Spaces);
        parser.screen_mut().set_size(5, 16);
        let text = "0123456789abcTOKEN".repeat(15_000);
        parser.process(text.as_bytes());
        let mut f = Find::default();
        f.spaces = true;
        f.query.text = "token".into();
        f.rescan(parser.screen_mut(), true);
        assert_eq!(f.status(), "1/15000");
        let last = f.hits.last().unwrap();
        assert_eq!(
            usize::from(last.end_row) * 16 + usize::from(last.end),
            text.len()
        );
    }
}
