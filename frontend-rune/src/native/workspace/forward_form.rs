//! Local draft state. Selecting a destination never submits a forward.
use super::*;

#[derive(Default)]
pub struct Form {
    pub editing: String,
    pub target: Value,
    pub remote: TextEdit,
    pub local: TextEdit,
    pub picker: bool,
    pub query: TextEdit,
    pub query_width: f32,
    pub choice: usize,
    pub active: bool,
    // Events queued for a prior draft must not edit a new one.
    pub token: std::rc::Rc<()>,
}

fn valid_name(s: &str, namespace: bool) -> bool {
    !s.is_empty()
        && s.len() <= if namespace { 63 } else { 253 }
        && (!namespace || !s.contains('.'))
        && s.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

fn allowed(r: &Value) -> bool {
    matches!(val(r, "kind"), "Service" | "Pod")
        && valid_name(val(r, "namespace"), true)
        && valid_name(val(r, "name"), false)
}

fn port(s: &str) -> Option<u16> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u16>().ok().filter(|n| *n > 0)
}
fn number(v: &Value) -> TextEdit {
    v.as_u64()
        .filter(|n| *n > 0)
        .map(|n| TextEdit::new(n.to_string()))
        .unwrap_or_default()
}

impl Form {
    pub fn new() -> Self {
        Self {
            picker: true,
            ..Self::default()
        }
    }

    pub fn edit(row: &Value) -> Self {
        Self {
            editing: val(row, "id").into(),
            target: json!({"kind":row["kind"],"namespace":row["namespace"],"name":row["name"]}),
            // A Service's exposed port may differ from its resolved pod port.
            remote: number(&row["port"]),
            local: number(&row["localPort"]),
            active: row["active"] == true,
            ..Self::default()
        }
    }

    pub fn choices(&self, targets: &Value) -> Vec<Value> {
        let q = self.query.text.trim().to_lowercase();
        list(targets, "targets")
            .iter()
            .filter(|item| {
                let r = &item["ref"];
                if !allowed(r) {
                    return false;
                }
                let name = title(r).to_lowercase();
                q.split_whitespace().all(|word| name.contains(word))
            })
            .take(60)
            .cloned()
            .collect()
    }

    pub fn pick(&mut self, item: &Value) {
        if !self.editing.is_empty() || !allowed(&item["ref"]) {
            return;
        }
        self.target = item["ref"].clone();
        self.remote = number(&item["ports"][0]);
        self.query = TextEdit::default();
        self.choice = 0;
        self.picker = false;
    }

    pub fn clear(&mut self) {
        if self.editing.is_empty() {
            self.target = Value::Null;
            self.remote = TextEdit::default();
            self.query = TextEdit::default();
            self.choice = 0;
            self.picker = true;
        }
    }

    pub fn ports(&self) -> Result<(u16, u16), String> {
        let remote =
            port(self.remote.text.trim()).ok_or("Enter a remote port between 1 and 65535.")?;
        let local = match self.local.text.trim() {
            "" => 0,
            value => port(value)
                .ok_or("Enter a local port between 1 and 65535 or leave it blank for Auto.")?,
        };
        Ok((remote, local))
    }

    pub fn key(&mut self, e: &rune::KeyEvent, targets: &Value) -> bool {
        if !self.editing.is_empty() {
            return false;
        }
        match e.key {
            rune::Key::Escape if self.picker => self.picker = false,
            rune::Key::Up | rune::Key::Down => {
                self.picker = true;
                let last = self.choices(targets).len().saturating_sub(1);
                self.choice = if e.key == rune::Key::Down {
                    self.choice.saturating_add(1)
                } else {
                    self.choice.saturating_sub(1)
                }
                .min(last);
            }
            rune::Key::Enter if self.picker => {
                let choices = self.choices(targets);
                if let Some(item) = choices.get(self.choice) {
                    self.pick(item);
                }
            }
            _ => return false,
        }
        true
    }
}
