//! The API carries RFC 3339 instants. The timelines group the calendar dates at
//! the user's location, including the historical offset at each instant.
use super::*;
use time::{OffsetDateTime, UtcOffset};

#[derive(Clone, Copy)]
pub struct Clock {
    now: OffsetDateTime,
    demo: bool,
}

fn local(epoch: i64, demo: bool) -> OffsetDateTime {
    let t = OffsetDateTime::from_unix_timestamp(epoch).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    if demo {
        // Both fixture runners use a frozen UTC clock.
        return t;
    }
    UtcOffset::local_offset_at(t)
        .ok()
        .and_then(|offset| t.checked_to_offset(offset))
        .unwrap_or(t)
}

fn day_label(now: OffsetDateTime, time: OffsetDateTime) -> String {
    if time.unix_timestamp() <= 0 {
        return "Unknown time".into();
    }
    // Calendar arithmetic keeps a 23- or 25-hour day in a single bucket.
    match (now.date() - time.date()).whole_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => {
            let mut label = format!("{} {}", time.day(), &time.month().to_string()[..3]);
            if now.year() != time.year() {
                label.push_str(&format!(" {}", time.year()));
            }
            label
        }
    }
}

impl Clock {
    pub fn new(s: &Workspace) -> Self {
        Self {
            now: local(crate::fixture::clock(s), s.demo),
            demo: s.demo,
        }
    }

    pub fn day(self, entry: &Value) -> String {
        day_label(
            self.now,
            local(inventory::timestamp(val(entry, "time")), self.demo),
        )
    }

    pub fn when(self, stamp: &str) -> String {
        let epoch = inventory::timestamp(stamp);
        if epoch <= 0 {
            return "Unknown time".into();
        }
        let t = local(epoch, self.demo);
        let age = inventory::age_at(epoch, self.now.unix_timestamp());
        format!("{:02}:{:02} · {age}", t.hour(), t.minute())
    }

    pub fn seconds(self, epoch: i64) -> String {
        let t = local(epoch, self.demo);
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    }

    pub fn date_time(self, stamp: &str) -> String {
        let epoch = inventory::timestamp(stamp);
        if epoch <= 0 {
            return "Unknown time".into();
        }
        let t = local(epoch, self.demo);
        format!(
            "{:02}/{:02}/{}, {:02}:{:02}:{:02}",
            t.day(),
            t.month() as u8,
            t.year(),
            t.hour(),
            t.minute(),
            t.second()
        )
    }

    pub fn caption(self, e: &Value) -> String {
        let title = if val(e, "revision").is_empty() {
            val(e, "title").to_owned()
        } else {
            format!("rev {}", val(e, "revision"))
        };
        format!("{title} · {}", self.date_time(val(e, "time")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    #[test]
    fn calendar_days_use_local_midnight_across_offsets_and_dst() {
        let parse = |s: &str| OffsetDateTime::parse(s, &Rfc3339).unwrap();
        let now = parse("2026-03-30T00:15:00+02:00");
        assert_eq!(
            day_label(now, parse("2026-03-29T23:15:00+02:00")),
            "Yesterday"
        );
        assert_eq!(
            day_label(now, parse("2026-03-29T00:30:00+01:00")),
            "Yesterday"
        );
        let now = parse("2026-10-25T23:50:00+01:00");
        assert_eq!(day_label(now, parse("2026-10-25T00:05:00+02:00")), "Today");
        assert_eq!(day_label(now, parse("2026-03-29T01:15:00+01:00")), "29 Mar");
        assert_eq!(
            day_label(now, parse("2025-03-29T00:15:00+01:00")),
            "29 Mar 2025"
        );
        assert_eq!(day_label(now, OffsetDateTime::UNIX_EPOCH), "Unknown time");
        let c = Clock {
            now: parse("2026-01-02T00:10:30Z"),
            demo: true,
        };
        let stamp = "2026-01-02T01:50:30+02:00";
        assert_eq!(c.day(&json!({"time":stamp})), "Yesterday");
        assert_eq!(c.when(stamp), "23:50 · 20m");
        assert_eq!(
            c.caption(&json!({"revision":"5","time":stamp})),
            "rev 5 · 01/01/2026, 23:50:30"
        );
        assert_eq!(c.when("invalid"), "Unknown time");
    }
}
