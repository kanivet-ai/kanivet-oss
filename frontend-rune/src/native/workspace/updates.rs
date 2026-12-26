//! Manual checks only. The preview has no trusted native installer.
use super::*;

pub const VERSION: &str = "0.14.0";
fn components(raw: &str) -> Option<[u32; 3]> {
    let mut parts = raw.split('.');
    let mut v = [0; 3];
    for item in &mut v {
        let text = parts.next()?;
        if text.len() > 6 || !text.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *item = text.parse().ok()?;
    }
    parts.next().is_none().then_some(v)
}
#[derive(Default, Debug, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking(u64),
    Available(String),
    Current,
    Unpublished,
    Error,
    Stuck,
}
#[derive(Default)]
pub struct Banner {
    pub state: State,
    failures: u8,
}
impl Banner {
    pub(super) fn receive(&mut self, token: u64, result: Response) {
        if self.state != State::Checking(token) {
            return;
        }
        let value = result.ok();
        self.state = match value.as_ref().and_then(|v| v["version"].as_str()) {
            Some("") => State::Unpublished,
            Some(version) if components(version).is_some() => {
                if components(version) > components(VERSION) {
                    State::Available(version.into())
                } else {
                    State::Current
                }
            }
            _ => {
                self.failures = self.failures.saturating_add(1);
                if self.failures >= 3 {
                    State::Stuck
                } else {
                    State::Error
                }
            }
        };
        if !matches!(self.state, State::Error | State::Stuck) {
            self.failures = 0;
        }
    }
}

impl Workspace {
    pub fn check_releases(&mut self) {
        if self.demo
            || self.panel.page != Appearance
            || matches!(self.panel.updates.state, State::Checking(_))
        {
            return;
        }
        if self.desk.tx.is_none() || !self.desk.ready {
            self.panel.updates.state = State::Error;
            return;
        }
        self.operation_id += 1;
        self.panel.updates.state = State::Checking(self.operation_id);
        self.desk.send(Request::Operation(
            self.operation_id,
            "workspace/releases".into(),
            None,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{click, settle, setup};
    #[test]
    fn release_banner_rejects_late_replies_and_wrong_versions() {
        let mut b = Banner::default();
        for n in 1..=3 {
            b.state = State::Checking(n);
            b.receive(n, Err("offline".to_owned()));
        }
        assert_eq!(b.state, State::Stuck);
        b.state = State::Checking(4);
        b.receive(3, Ok(json!({"version":"1.0.0"})));
        assert_eq!(b.state, State::Checking(4));
        for (raw, expected) in [
            ("", State::Unpublished),
            ("0.9.9", State::Current),
            (VERSION, State::Current),
            ("0.15.0", State::Available("0.15.0".into())),
            ("0.15.1/download", State::Error),
        ] {
            b.state = State::Checking(5);
            b.receive(5, Ok(json!({"version":raw})));
            assert_eq!(b.state, expected);
        }
    }
    #[test]
    fn demo_can_dismiss_but_cannot_check_or_open_releases() {
        let mut rt = setup("pods");
        rt.update(|s, _| {
            s.open_panel(Appearance);
            s.check_releases();
            assert_eq!(s.panel.updates.state, State::Idle);
            s.panel.updates.state = State::Checking(34);
            s.panel_response(34, Ok(json!({"version":"0.99.0"})));
        });
        settle(&mut rt);
        for id in ["release-check", "release-page"] {
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some(id) && e.disabled)
            );
        }
        click(&mut rt, "release-dismiss");
        assert_eq!(rt.state.panel.updates.state, State::Idle);
        assert!(rt.find("release-page").is_none());
    }
}
