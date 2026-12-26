//! Report controls and read queries. Keep evidence independent of the list behind it.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[derive(Default)]
pub struct State {
    pub help: bool,
    pub filters_open: bool,
    pub facet: &'static str,
    pub facet_search: TextEdit,
    pub values: BTreeMap<&'static str, BTreeSet<String>>,
    pub bounds: [TextEdit; 4],
    pub dismissed: bool,
    pub savings: u32,
    pub sort: &'static str,
    pub group: &'static str,
    pub collapsed: BTreeSet<String>,
    pub selected: BTreeSet<String>,
    pub expanded: BTreeSet<String>,
    pub evidence: Option<Sheet>,
    updated: Option<Instant>,
    price_polls: u8,
}

#[derive(Default)]
pub struct Sheet {
    pub row: Value,
    pub data: Value,
    pub container: String,
    pub candidate: Option<[f64; 2]>,
    pub choices: BTreeMap<String, [f64; 2]>,
    pub output: &'static str,
    pub details: bool,
}

pub fn identity(v: &Value) -> String {
    ["namespace", "vclusterNamespace", "kind", "name"]
        .map(|k| val(v, k))
        .join("/")
}

impl State {
    pub fn toggle(&mut self, field: &'static str, name: String) {
        let set = self.values.entry(field).or_default();
        if !set.remove(&name) {
            set.insert(name);
        }
    }
    pub fn has(&self, field: &str, name: &str) -> bool {
        self.values.get(field).is_some_and(|s| s.contains(name))
    }
    pub fn accepts(&self, field: &str, name: &str) -> bool {
        self.values
            .get(field)
            .is_none_or(|s| s.is_empty() || s.contains(name))
    }
    pub fn reset(&mut self) {
        self.values.clear();
        self.bounds = Default::default();
        self.facet = "";
        self.facet_search = TextEdit::default();
        self.dismissed = false;
        self.savings = 0;
    }
    pub fn bounds(&self, index: usize) -> f64 {
        self.bounds[index]
            .text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.)
            .unwrap_or([0., 999999., 0., 200.][index])
    }
}
impl Panel {
    pub fn cost_request(&self, force: bool) -> String {
        let cluster = enc(&self.cluster);
        if self.page == FinOps {
            let resource = match self.section.as_str() {
                "pods" => "pods",
                "workloads" => "workloads",
                _ => "dashboard",
            };
            let refresh = if force && resource == "dashboard" {
                "&refresh=true"
            } else {
                ""
            };
            return format!("finops/{resource}?cluster={cluster}{refresh}");
        }
        let params = format!(
            "cluster={cluster}&profile={}&window={}{}",
            enc(&self.metric),
            enc(&self.range),
            if force { "&refresh=1" } else { "" }
        );
        if let Some(sheet) = &self.cost.evidence {
            let mut path = format!("rightsizing/workload?{params}");
            for key in ["namespace", "vclusterNamespace", "kind", "name"] {
                path.push_str(&format!("&{key}={}", enc(val(&sheet.row, key))));
            }
            return path;
        }
        format!("rightsizing/report?{params}")
    }
    pub fn cost_result(&mut self, reply: Response) {
        self.error.clear();
        self.cost.updated = Some(Instant::now());
        let value = match reply {
            Ok(v) => v,
            Err(e) => {
                self.error = e;
                return;
            }
        };
        let d = &value["data"];
        if let Some(sheet) = &mut self.cost.evidence {
            if identity(&d["workload"]) != identity(&sheet.row) {
                self.error = "Evidence describes a different workload. Reopen this row.".into();
                return;
            }
            sheet.data = d.clone();
            return;
        }
        let scope = if self.page == FinOps {
            &d["summary"]
        } else {
            d
        };
        if [
            ("cluster", self.cluster.as_str()),
            ("profile", &self.metric),
            ("window", &self.range),
        ]
        .iter()
        .any(|(key, expected)| {
            scope[*key]
                .as_str()
                .is_some_and(|s| !s.is_empty() && s != *expected)
        }) {
            self.error = "The report scope changed. Refresh to retry.".into();
            return;
        }
        if self.page == Rightsizing {
            let ids: BTreeSet<_> = list(d, "workloads").iter().map(identity).collect();
            self.cost.selected.retain(|id| ids.contains(id));
        } else {
            let pricing = &scope["pricingInfo"];
            if pricing["supported"] == true && inventory::num(pricing, "nodesMissingPrice") > 0 {
                self.cost.price_polls = self.cost.price_polls.saturating_add(1)
            } else {
                self.cost.price_polls = 0
            }
        }
        self.data = value;
    }
    pub fn cost_dismiss(&mut self) -> bool {
        if self.cost.help {
            self.cost.help = false;
        } else if !self.cost.facet.is_empty() {
            self.cost.facet = "";
            self.cost.facet_search = TextEdit::default();
        } else if self.cost.evidence.take().is_some() {
            self.pending = None;
            self.second = TextEdit::default();
            self.error.clear();
        } else if self.cost.filters_open {
            self.cost.filters_open = false;
        } else {
            return false;
        }
        true
    }
}
impl Workspace {
    pub fn load_cost(&mut self, force: bool) {
        if matches!(self.panel.page, FinOps | Rightsizing) && self.panel.pending.is_none() {
            self.dispatch(Stage::Read, self.panel.cost_request(force), None)
        }
    }
    pub fn poll_cost_reports(&mut self) {
        let f = &self.panel;
        if self.demo
            || !matches!(f.page, FinOps | Rightsizing)
            || f.pending.is_some()
            || f.cost.evidence.is_some()
            || !self.desk.ready
            || self.desk.tx.is_none()
            || self.desk.current().cluster != f.cluster
        {
            return;
        }
        let data = &f.data["data"];
        let delay = if f.page == Rightsizing
            && (data["status"] == "computing" || data["progress"].is_object())
        {
            2
        } else if f.page == FinOps && (1..=30).contains(&f.cost.price_polls) {
            10
        } else {
            60
        };
        if f.cost
            .updated
            .is_some_and(|t| t.elapsed().as_secs() >= delay)
        {
            self.load_cost(false);
        }
    }
    pub fn cost_evidence(&mut self, index: usize) {
        let f = &mut self.panel;
        if f.page != Rightsizing || self.desk.current().cluster != f.cluster {
            return;
        }
        let Some(row) = list(&f.data["data"], "workloads").get(index) else {
            return;
        };
        if ["namespace", "kind", "name"]
            .iter()
            .any(|k| val(row, k).is_empty())
        {
            return;
        }
        f.pending = None;
        f.second = TextEdit::new(identity(row));
        f.cost.facet = "";
        f.cost.evidence = Some(Sheet {
            row: row.clone(),
            ..Default::default()
        });
        self.load_cost(false);
    }
}

// Offline examples mirror the service envelopes, including the two array responses.
pub fn demo(f: &Panel) -> Value {
    if f.page == FinOps {
        let pod = json!({"podName":"checkout-api","namespace":"shop","nodeName":"worker-01","monthlyCost":75.0,"cpuRequest":500,"memoryRequest":536870912,"cpuUsed":100,"memoryUsed":104857600,"hasUsage":true,"overallEfficiency":20.0});
        let workload = json!({"kind":"Deployment","name":"checkout","namespace":"shop","replicas":2,"monthlyCost":150.0,"pods":[pod],
            "hpa":{"minReplicas":1,"maxReplicas":6,"currentReplicas":2,"minMonthlyCost":75.0,"maxMonthlyCost":450.0},
            "cpuRequest":1000,"memoryRequest":1073741824,"cpuUsed":200,"memoryUsed":209715200,"hasUsage":true,"overallEfficiency":20.0});
        return match f.section.as_str() {
            "pods" => json!({"data":[pod]}),
            "workloads" => json!({"data":[workload]}),
            _ => {
                json!({"data":{"summary":{"monthlyCost":360.0,"nodeCount":1,"podCount":2,"lastUpdated":"","usageAvailable":true,
                "pricingInfo":{"source":"aws-api","supported":true,"nodesWithPricing":1},"cpuEfficiency":55.0,"memoryEfficiency":45.0,"overallEfficiency":50.0,
                "idleCost":174.0,"idlePercentage":48.33,"breakdown":{"controlPlaneCost":36.0}},
                "namespaces":[{"namespace":"shop","podCount":2,"monthlyCost":150.0,"hasUsage":true,"overallEfficiency":20.0,"cpuRequest":1000,"memoryRequest":1073741824,"topWorkloads":[workload]}],
                "nodes":[{"nodeName":"worker-01","instanceType":"m5.large","cpuAllocatable":2000,"cpuRequested":1100,"memoryAllocatable":8589934592_u64,"memoryRequested":3865470566_u64,"monthlyCost":324.0,"allocatedMonthlyCost":150.0,"podCount":2}],
                "recommendations":[{"type":"underutilized-node","resource":"worker-01","priority":"medium","recommendation":"Review idle capacity","projectedSavings":20.0}]}})
            }
        };
    }
    if let Some(ev) = &f.cost.evidence {
        return json!({"data":{"workload":ev.row,"series":{"api":{"cpuP95":[0.12,0.14,null,0.19,0.18,0.21],"memMax":[101711872,114294784,118489088,null,132120576,150994944]}},
            "distributions":{"api":{"q":[0,0.5,0.95,1],"cpu":[0,0.1,0.2,0.25],"dailyMemPeaks":[128974848,150994944]}}}});
    }
    json!({"data":{"status":"ready","profile":f.metric,"window":f.range,"summary":{"workloads":1,"over":1,"monthlySavings":42.0,"shrinking":1},
        "workloads":[{"kind":"Deployment","name":"checkout","namespace":"shop","verdict":"over-provisioned","confidence":"high","replicas":2,"riskScore":35,"monthlySavings":42.0,"priced":true,
        "labels":{"team":"platform","app.kubernetes.io/instance":"store"},
        "containers":[{"container":"api","confidence":"high","verdict":"over-provisioned",
        "cpu":{"request":0.5,"recommended":0.25,"p95":0.2,"peak":0.25},"memory":{"request":536870912,"recommended":268435456,"peak":150994944},
        "data":{"days":7,"samples":2016,"coverage":1.0},"cpuMonthly":120.0,"memMonthly":48.0,
        "findings":[{"title":"Requests exceed usage","message":"The workload can run with fewer reserved resources."}]}]}]}})
}
