//! Shared log indexing for the live Rune window and the offline replay.
#![forbid(unsafe_code)]

use rune_kit::AnsiLog;
use std::collections::{BTreeSet, VecDeque};

const HIGH: usize = 50_000;
const LOW: usize = 45_000;
pub const QUERY: &str = "timeout";

#[derive(Debug)]
pub struct Event {
    pub pod: String,
    pub container: String,
    pub stamp: String,
    pub data: String,
}

pub type Replay = Vec<Vec<Event>>;

/// The Node harness validates the WebSocket envelopes and writes one TSV row per event.
/// This adapter only accepts the generator's format. It never opens a Kubernetes session.
pub fn decode(input: &str) -> Result<Replay, String> {
    let mut batches = Replay::new();
    for (i, row) in input.lines().enumerate() {
        let bad = || format!("invalid replay row {}", i + 1);
        let mut fields = row.split('\t');
        let seq: usize = fields.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
        let pod = fields.next().ok_or_else(bad)?;
        let container = fields.next().ok_or_else(bad)?;
        let stamp = fields.next().ok_or_else(bad)?;
        let data = fields.next().ok_or_else(bad)?;
        if fields.next().is_some()
            || seq == 0
            || seq < batches.len()
            || seq > batches.len() + 1
            || pod.is_empty()
            || container.is_empty()
            || stamp.is_empty()
            || row.contains('\r')
        {
            return Err(bad());
        }
        if seq > batches.len() {
            batches.push(Vec::new());
        }
        let batch = batches.last_mut().unwrap();
        if batch.len() >= 200 {
            return Err(bad());
        }
        batch.push(Event {
            pod: pod.into(),
            container: container.into(),
            stamp: stamp.into(),
            data: data.into(),
        });
    }
    if batches.is_empty() {
        return Err("empty replay".into());
    }
    Ok(batches)
}

/// Match complete records by stable Rune sequence number. Never keep stale offsets after trim.
pub struct Feed {
    pub log: AnsiLog,
    hits: VecDeque<u64>,
    query: String,
}

impl Default for Feed {
    fn default() -> Self {
        Self {
            log: AnsiLog::with_max_lines(HIGH),
            hits: VecDeque::new(),
            query: QUERY.into(),
        }
    }
}

impl Feed {
    // Timestamps and Kubernetes pod/container names contain no spaces. Leave both
    // columns out of the index and out of the highlighted ranges.
    fn message(text: &str) -> &str {
        text.splitn(3, "  ").nth(2).unwrap_or_default()
    }

    pub fn set_query(&mut self, query: &str) {
        let query = query.to_ascii_lowercase();
        if query == self.query {
            return;
        }
        self.query = query;
        self.hits.clear();
        if !self.query.is_empty() {
            self.hits.extend(
                self.log
                    .lines()
                    .filter(|line| {
                        Self::message(line.text())
                            .to_ascii_lowercase()
                            .contains(&self.query)
                    })
                    .map(|line| line.seq()),
            );
        }
    }

    pub fn match_ranges(&self, row: usize) -> Vec<std::ops::Range<usize>> {
        let Some(line) = self.log.line(row) else {
            return vec![];
        };
        if self.hits.binary_search(&line.seq()).is_err() {
            return vec![];
        }
        let message = Self::message(line.text());
        let prefix = line.text().len() - message.len();
        message
            .to_ascii_lowercase()
            .match_indices(&self.query)
            .map(|(i, part)| prefix + i..prefix + i + part.len())
            .collect()
    }

    fn reset_rows(&mut self) {
        self.log = AnsiLog::with_max_lines(HIGH);
        self.hits.clear();
    }

    pub fn append(&mut self, batch: &[Event]) {
        self.append_for(batch, None);
    }

    fn append_for(&mut self, batch: &[Event], pod: Option<&str>) {
        let before = self.log.line_count();
        let mut added = 0;
        for event in batch
            .iter()
            .filter(|e| pod.is_none_or(|name| e.pod == name))
        {
            added += 1;
            // Different pods share this viewer. Keep ANSI styles local to each record.
            self.log.reset_style();
            self.log.push("\x1b[90m");
            self.log
                .push(event.stamp.get(11..23).unwrap_or(&event.stamp));
            self.log.push("  ");
            self.log.push(&event.pod);
            self.log.push("/");
            self.log.push(&event.container);
            self.log.push("  \x1b[0m");
            let last = self.log.line_count() - 1;
            let prefix = self.log.line(last).unwrap().text().len();
            self.log.push(&event.data);
            self.log.finish();
            self.log.push("\n");
            let line = self.log.line(last).unwrap();
            // Match the message only, just as the browser does.
            if !self.query.is_empty()
                && line
                    .text()
                    .get(prefix..)
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&self.query)
            {
                self.hits.push_back(line.seq());
            }
        }
        if before + added > HIGH {
            // Mimic Kanivet's 50k -> 45k trim at batch boundaries, not just Rune's ring cap.
            self.log.set_max_lines(Some(LOW));
            self.log.set_max_lines(Some(HIGH));
            while self
                .hits
                .front()
                .is_some_and(|id| *id < self.log.evicted_lines())
            {
                self.hits.pop_front();
            }
        }
    }

    pub fn hit_count(&self) -> usize {
        self.hits.len()
    }

    pub fn offsets(&self) -> Vec<usize> {
        let first = self.log.evicted_lines();
        self.hits.iter().map(|id| (id - first) as usize).collect()
    }
}

/// Controls for the interactive viewer. Replay time stops when paused.
pub struct Viewer {
    pub generation: u64,
    pub batches: Replay,
    pub feed: Feed,
    pub cursor: usize,
    pub paused: bool,
    pub pods: Vec<String>,
    pub selected: Option<usize>,
}

impl Viewer {
    pub fn new(batches: Replay) -> Self {
        let pods = batches
            .iter()
            .flatten()
            .map(|e| e.pod.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect();
        Self {
            batches,
            pods,
            feed: Feed::default(),
            cursor: 0,
            selected: None,
            generation: 0,
            paused: false,
        }
    }

    pub fn step(&mut self) -> bool {
        let Some(batch) = self.batches.get(self.cursor) else {
            return false;
        };
        self.feed
            .append_for(batch, self.selected.map(|i| self.pods[i].as_str()));
        self.cursor += 1;
        true
    }

    pub fn tick(&mut self) -> bool {
        !self.paused && self.step()
    }

    pub fn restart(&mut self) {
        self.generation += 1;
        self.feed.reset_rows();
        self.cursor = 0;
        self.paused = false;
        self.step();
    }

    pub fn select(&mut self, pod: Option<usize>) {
        if self.selected == pod || pod.is_some_and(|i| i >= self.pods.len()) {
            return;
        }
        self.selected = pod;
        self.generation += 1;
        let old = self.cursor;
        self.feed.reset_rows();
        self.cursor = 0;
        for _ in 0..old {
            self.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TWO: &str = "1\tpod-a\tapi\t2026-01-01T12:00:00.000Z\t\x1b[31mTIMEOUT\n2\tpod-b\tapi\t2026-01-01T12:00:00.001Z\tok\n";

    #[test]
    fn rejects_missing_or_out_of_order_records() {
        for s in [
            "",
            "2\ta\tb\tt\tbad",
            "1\ta",
            "0\ta\tb\tt\tbad",
            "1\ta\tb\tt\tx\n2\ta\tb\tt\tx\n1\ta\tb\tt\tx",
        ] {
            assert!(decode(s).is_err());
        }
    }

    #[test]
    fn preserves_ansi_and_pod_context_without_leaking_color() {
        let mut v = Viewer::new(decode(TWO).unwrap());
        assert!(v.tick() && v.tick() && !v.tick());
        assert_eq!(v.feed.offsets(), [0]);
        let a = v.feed.log.line(0).unwrap();
        assert_eq!(a.text(), "12:00:00.000  pod-a/api  TIMEOUT");
        assert_eq!(a.runs().len(), 2);
        assert_eq!(v.feed.log.line(1).unwrap().runs().len(), 1);
    }

    #[test]
    fn respects_pause_selection_and_restart() {
        let mut v = Viewer::new(decode(TWO).unwrap());
        v.restart();
        v.paused = true;
        assert!(!v.tick());
        assert!(v.step());
        v.select(Some(1));
        assert_eq!(v.feed.hit_count(), 0);
        assert_eq!(v.feed.log.line_count(), 1);
        assert!(v.feed.log.plain_text().contains("pod-b"));
        v.select(None);
        assert_eq!(v.feed.offsets(), [0]);
        v.restart();
        assert_eq!(v.cursor, 1);
        assert!(v.tick());
        assert_eq!(v.feed.log.line_count(), 2);
    }

    #[test]
    fn trims_on_batch_boundary_with_stable_offsets() {
        let batch = decode(&"1\tpod\tapi\tt\tTimeout\n".repeat(200)).unwrap();
        let mut feed = Feed::default();
        for _ in 0..250 {
            feed.append(&batch[0]);
        }
        assert_eq!(feed.log.line_count(), HIGH);
        feed.append(&batch[0]);
        assert_eq!(feed.log.evicted_lines(), 5200);
        assert_eq!(feed.offsets(), (0..LOW).collect::<Vec<_>>());
    }

    #[test]
    fn ignores_matches_in_pod_name() {
        let mut v = Viewer::new(decode("1\ttimeout\tapi\tt\tOK\n").unwrap());
        v.tick();
        assert_eq!(v.feed.hit_count(), 0);
    }

    #[test]
    fn search_reindexes_messages_and_survives_selection_and_replay() {
        let mut v = Viewer::new(decode(TWO).unwrap());
        v.step();
        v.feed.set_query("PoD");
        assert!(v.feed.match_ranges(0).is_empty());
        v.feed.set_query("OK");
        assert_eq!(v.feed.hit_count(), 0);
        v.step();
        assert_eq!(v.feed.offsets(), [1]);
        v.select(Some(1));
        assert_eq!(v.feed.offsets(), [0]);
        let ranges = v.feed.match_ranges(0);
        assert_eq!(&v.feed.log.line(0).unwrap().text()[ranges[0].clone()], "ok");
        v.restart();
        v.step();
        assert_eq!(v.feed.hit_count(), 1);
        v.feed.set_query("");
        assert_eq!(v.feed.hit_count(), 0);
        assert!(v.feed.match_ranges(0).is_empty());
    }
}
