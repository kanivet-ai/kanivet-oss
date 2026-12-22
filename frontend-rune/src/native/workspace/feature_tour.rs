//! Rightsizing onboarding. The layout snapshot stores only the seen tour IDs.
use super::*;
use inventory::{list, val};
pub const ID: &str = "rightsizing-v1";
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Welcome,
    Sidebar,
    Report,
    Filters,
    Profile,
    Workload,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Report {
    Setup,
    Error,
    Computing,
    Loading,
    Ready,
}

#[derive(Default)]
pub struct Tour {
    pub seen: bool,
    pub step: Option<Step>,
    pub ready_since: Option<f64>,
    pub paused: bool,
    pub cluster: String,
    pub opening: Option<f64>,
    pub history: Vec<Step>,
}
impl Tour {
    pub fn start(&mut self, cluster: &str) {
        self.cluster = cluster.into();
        self.step = Some(Step::Welcome);
        self.paused = false;
        self.history.clear();
        self.opening = None;
    }
    pub fn finish(&mut self) {
        *self = Self {
            seen: true,
            ..Default::default()
        };
    }
    pub fn dismiss_target(&mut self) {
        if self.step.is_some() && !self.paused {
            self.finish();
        }
    }
    pub fn forward(&mut self, step: Step) {
        if let Some(old) = self.step.replace(step) {
            self.history.push(old);
        }
    }
    pub fn ready(&mut self, clock: f64, cluster: &str) -> bool {
        if self.seen || cluster.is_empty() {
            return false;
        }
        if self.step.is_none() {
            if self.ready_since.is_some_and(|t| clock - t >= 1.5) {
                self.start(cluster);
                return true;
            }
        } else if self.paused && self.ready_since.is_some_and(|t| clock - t >= 0.6) {
            self.paused = false;
            return true;
        }
        false
    }
}
pub fn report(f: &actions::Panel) -> Report {
    let data = &f.data["data"];
    let rows = !list(data, "workloads").is_empty();
    match val(data, "status") {
        "no-history-source" | "needs-tenant" | "no-container-data" => Report::Setup,
        "error" => Report::Error,
        _ if !rows && !f.error.is_empty() => Report::Error,
        _ if !rows && (data["status"] == "computing" || data["progress"].is_object()) => {
            Report::Computing
        }
        _ if f.data.is_null() => Report::Loading,
        _ => Report::Ready,
    }
}
impl Workspace {
    pub fn poll_tour(&mut self, clock: f64, tx: &mut rune::Tx) -> bool {
        if self.tour.seen || (self.demo && self.tour.step.is_none()) {
            return false;
        }
        let cluster = &self.desk.current().cluster;
        if self.tour.step.is_some() && cluster != &self.tour.cluster {
            self.tour = Tour::default();
            self.tour.ready_since = Some(clock);
            return true;
        }
        if self.tour.ready_since.is_none() {
            return false;
        }
        if self.tour.ready(clock, cluster) {
            return true;
        }
        if let Some(start) = self.tour.opening {
            if self.panel.page == Page::Rightsizing
                && (clock - start >= 20.
                    || (clock - start >= 0.25 && report(&self.panel) != Report::Loading))
            {
                self.tour.opening = None;
                self.tour.forward(Step::Report);
                tx.scroll_into_view("sizing-stats");
                return true;
            }
        }
        false
    }
    pub fn tour_previous(&mut self) {
        if self.tour.opening.is_none() && self.tour.history.len() > 1 {
            self.tour.step = self.tour.history.pop();
        }
    }
    pub fn tour_next(&mut self, tx: &mut rune::Tx, has_row: bool) {
        if self.tour.paused
            || self.tour.opening.is_some()
            || self.tour.cluster != self.desk.current().cluster
        {
            return;
        }
        tx.instant();
        match self.tour.step {
            Some(Step::Welcome) => {
                self.tour.forward(Step::Sidebar);
                tx.scroll_into_view("Rightsizing");
            }
            Some(Step::Sidebar) => {
                if self.panel.page != Page::Rightsizing {
                    self.open_panel(Page::Rightsizing);
                }
                if self.panel.page == Page::Rightsizing {
                    self.tour.opening = Some(tx.clock());
                }
            }
            Some(Step::Report) if report(&self.panel) == Report::Ready => {
                self.tour.forward(Step::Filters)
            }
            Some(Step::Filters) => self.tour.forward(Step::Profile),
            Some(Step::Profile) if has_row => self.tour.forward(Step::Workload),
            _ => self.tour.finish(),
        }
    }
}
