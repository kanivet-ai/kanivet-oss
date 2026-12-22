// The only network peer of the desktop is the child we spawn on loopback.
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender, SyncSender},
};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, client::IntoClientRequest};

#[path = "workspace/transport.rs"]
pub mod transport;
pub type Response = Result<Value, String>;
#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}
pub enum Request {
    Console(u64, Option<String>, Receiver<transport::Input>),
    Operation(u64, String, Option<Value>),
    Manage(u64, Method, String, Value),
    Discover(u64, Option<Value>),
    Counts(Option<(u64, String)>),
    Clusters,
    Watch(u64, String, String, String, String, String),
    Details(u64, String, String, String, String, String, String, String),
    Logs(u64, Value),
    StopLogs(u32),
    Clear(u32),
    Quit,
}
#[derive(Debug)]
pub enum Update {
    Console(u64, transport::Output),
    Operation(u64, Response),
    Counts(u64, Response),
    Discovery(u64, Response),
    Reset(String),
    Ready(Vec<String>),
    // Keep availability and names atomic. An early Ready must never restore a
    // context before the app knows it is disabled.
    ContextIndex(Vec<String>, Vec<String>),
    Namespace(u64, Response),
    Details(u64, Response),
    Events(u64, Response),
    Stream(u64, Response),
}

// The high half identifies a resource view. The low half changes whenever
// it subscribes or requests a new object. Late responses cannot change peers.
pub fn owner(id: u64) -> u32 {
    (id >> 32) as u32
}
impl Update {
    pub fn owner(&self) -> Option<u32> {
        match self {
            Self::Discovery(..)
            | Self::Counts(..)
            | Self::Ready(_)
            | Self::ContextIndex(..)
            | Self::Reset(_)
            | Self::Operation(..)
            | Self::Console(..) => None,
            Self::Stream(id, _)
            | Self::Namespace(id, _)
            | Self::Details(id, _)
            | Self::Events(id, _) => Some(owner(*id)),
        }
    }
}
type Updates = SyncSender<Update>;
pub fn start() -> (Sender<Request>, Receiver<Update>, thread::JoinHandle<()>) {
    let (cmd, input) = mpsc::channel();
    let (events, out) = mpsc::sync_channel(48);
    let handle = thread::spawn(move || supervise(input, events));
    (cmd, out, handle)
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        for _ in 0..40 {
            if matches!(self.0.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[derive(Clone)]
struct Api {
    port: u16,
    secret: String,
    http: ureq::Agent,
}
fn launch() -> Result<(Process, Api), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().unwrap();
    #[cfg(test)]
    let dir = dir.parent().unwrap();
    let service = format!("kanivet-service{}", std::env::consts::EXE_SUFFIX);
    let workspace =
        dir.join(&service).is_file() || dir.parent().is_some_and(|p| p.join(&service).is_file());
    let name = if workspace {
        service
    } else {
        format!("kanivet-readonly{}", std::env::consts::EXE_SUFFIX)
    };
    let bin = if dir.join(&name).is_file() {
        dir.join(name)
    } else {
        dir.parent().unwrap().join(name)
    };
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|_| "Session creation failed")?;
    let secret = random
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let path = std::env::var("PATH").unwrap_or_default();
    #[cfg(all(target_os = "macos", not(test)))]
    let path = format!("/opt/homebrew/bin:/usr/local/bin:{path}");
    let mut child = Process(
        Command::new(bin)
            .args(workspace.then_some("--workspace"))
            .env("KANIVET_SESSION_SECRET", &secret)
            .env("PATH", path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start Kanivet backend ({e})"))?,
    );
    let stdout = child.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(port) = line
                .strip_prefix("KANIVET_PORT=")
                .and_then(|v| v.parse::<u16>().ok())
            {
                let _ = tx.send(port);
            }
        }
    });
    let port = rx
        .recv_timeout(Duration::from_secs(12))
        .map_err(|_| "Backend did not announce its port")?;
    let http = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(18)))
        .build()
        .into();
    Ok((child, Api { port, secret, http }))
}

pub fn enc(v: &str) -> String {
    utf8_percent_encode(v, NON_ALPHANUMERIC).to_string()
}
impl Api {
    fn get(&self, path: &str) -> Response {
        let url = format!("http://127.0.0.1:{}/api/v1/{path}", self.port);
        let mut res = self
            .http
            .get(url)
            .header("X-Session-Secret", &self.secret)
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(403) => {
                    "Access denied. Check the context and credentials.".to_string()
                }
                ureq::Error::StatusCode(404) => "Resource no longer exists.".to_string(),
                ureq::Error::StatusCode(code) => {
                    format!("Request failed (HTTP {code}). Check cluster access.")
                }
                _ => "The backend did not respond.".to_string(),
            })?;
        let body = res
            .body_mut()
            .with_config()
            .limit(32 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| "Could not read the response")?;
        serde_json::from_slice(&body).map_err(|_| "Invalid response from Kanivet".into())
    }
    fn operation(&self, path: &str, payload: Option<Value>) -> Response {
        let method = if payload.is_some() {
            Method::Post
        } else {
            Method::Get
        };
        self.manage(method, path, payload.unwrap_or_default())
    }
    fn manage(&self, method: Method, path: &str, body: Value) -> Response {
        let url = format!("http://127.0.0.1:{}/api/v1/{path}", self.port);
        let mut res = match method {
            Method::Post | Method::Put => (if method == Method::Post {
                self.http.post(url)
            } else {
                self.http.put(url)
            })
            .header("X-Session-Secret", &self.secret)
            .header("Content-Type", "application/json")
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(
                if path.starts_with("cluster/login?") {
                    210
                } else if path == "workspace/helm" {
                    360
                } else {
                    32
                },
            )))
            .build()
            .send(serde_json::to_vec(&body).map_err(|_| "Could not encode the request")?),
            Method::Get | Method::Delete => (if method == Method::Get {
                self.http.get(url)
            } else {
                self.http.delete(url)
            })
            .header("X-Session-Secret", &self.secret)
            .config()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(if path.starts_with("images/") {
                if path.starts_with("images/info?") || path.starts_with("images/status?") {
                    60
                } else {
                    310
                }
            } else {
                32
            })))
            .build()
            .call(),
        }
        .map_err(|_| "Request interrupted. Refresh to check the result before retrying.")?;
        let status = res.status();
        let data = res
            .body_mut()
            .with_config()
            .limit(32 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| "Could not read the response")?;
        let result = serde_json::from_slice::<Value>(&data)
            .map_err(|_| format!("Invalid response ({status})"))?;
        if status.is_success() {
            Ok(result)
        } else if path.starts_with("images/") {
            // Retain the upstream classification on this read-only route.
            let kind = result["kind"].as_str().unwrap_or("internal");
            let message = result["error"]
                .as_str()
                .unwrap_or("Image service unavailable");
            Err(format!(
                "{kind}|{}",
                message.chars().take(1000).collect::<String>()
            ))
        } else {
            Err(result["error"]
                .as_str()
                .map(|s| s.chars().take(1000).collect())
                .unwrap_or_else(|| status.to_string()))
        }
    }
    fn clusters(&self) -> Result<(Vec<String>, Vec<String>), String> {
        let res = self.get("clusters")?;
        let disabled = res["clusters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["disabled"] == true)
            .filter_map(|row| row["name"].as_str().map(str::to_owned))
            .collect();
        let mut names = res["clusters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        Ok((names, disabled))
    }
    fn listen(
        &self,
        payload: &Value,
        id: Feed,
        events: &Updates,
        stopped: &AtomicBool,
    ) -> Result<(), ()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|_| ())?;
        tcp.set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| ())?;
        tcp.set_write_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| ())?;
        let mut req = format!("ws://{addr}/api/v1/ws")
            .into_client_request()
            .map_err(|_| ())?;
        req.headers_mut()
            .insert("X-Session-Secret", self.secret.parse().map_err(|_| ())?);
        let (mut socket, _) = tungstenite::client(req, tcp).map_err(|_| ())?;
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(240)))
            .map_err(|_| ())?;
        if stopped.load(Ordering::Relaxed) {
            return Ok(());
        }
        socket
            .send(Message::Text(payload.to_string().into()))
            .map_err(|_| ())?;
        let mut last = Instant::now();
        while !stopped.load(Ordering::Relaxed) {
            let frame = match socket.read() {
                Ok(m) => m,
                Err(Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                        && last.elapsed() < Duration::from_secs(35) =>
                {
                    continue;
                }
                _ => return Err(()),
            };
            last = Instant::now();
            let bytes = match &frame {
                Message::Text(t) => t.as_bytes(),
                Message::Binary(b) => b.as_ref(),
                Message::Close(_) => return Err(()),
                _ => continue,
            };
            let msg: Value = serde_json::from_slice(bytes).map_err(|_| ())?;
            if crate::inventory::message(&msg) == "heartbeat" {
                continue;
            }
            let resync = matches!(
                msg["errorCode"].as_str(),
                Some("desynced" | "watch_stopped")
            ) || msg["events"].as_array().is_some_and(|events| {
                events
                    .iter()
                    .any(|e| matches!(e["errorCode"].as_str(), Some("desynced" | "watch_stopped")))
            });
            if events.send(id.event(Ok(msg))).is_err() {
                return Ok(());
            }
            if resync {
                return Err(());
            }
        }
        let _ = socket.close(None);
        Ok(())
    }
}

struct Stream(Arc<AtomicBool>);
impl Drop for Stream {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
#[derive(Clone, Copy)]
enum Feed {
    View(u64),
    Counts(u64),
    Discovery(u64),
}
impl Feed {
    fn event(self, data: Response) -> Update {
        match self {
            Self::View(id) => Update::Stream(id, data),
            Self::Counts(epoch) => Update::Counts(epoch, data),
            Self::Discovery(key) => Update::Discovery(key, data),
        }
    }
}
fn subscribe(api: &Api, id: Feed, body: Value, events: &Updates) -> Stream {
    let token = Stream(Arc::new(AtomicBool::new(false)));
    let (stop, api, tx) = (token.0.clone(), api.clone(), events.clone());
    thread::spawn(move || {
        let mut delay = 5;
        while !stop.load(Ordering::Relaxed) {
            let start = Instant::now();
            if api.listen(&body, id, &tx, &stop).is_ok() {
                return;
            }
            if matches!(id, Feed::Discovery(_)) {
                if !stop.load(Ordering::Relaxed) {
                    let _ = tx
                        .send(id.event(Err("Discovery disconnected. Run discovery again.".into())));
                }
                return;
            }
            if stop.load(Ordering::Relaxed)
                || tx
                    .send(id.event(Err("Disconnected · retrying".into())))
                    .is_err()
            {
                return;
            }
            if start.elapsed() > Duration::from_secs(10) {
                delay = 5;
            }
            for _ in 0..delay {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            delay = (delay * 2).min(100);
        }
    });
    token
}
fn supervise(input: Receiver<Request>, events: Updates) {
    use Request::*;
    let mut failures = 0;
    loop {
        let started = Instant::now();
        let result = launch().and_then(|(process, api)| {
            let clusters = api.clusters()?;
            Ok((process, api, clusters))
        });
        let failure = result.as_ref().err().cloned();
        if let Ok((mut process, api, (clusters, disabled))) = result {
            if events
                .send(Update::ContextIndex(clusters, disabled))
                .is_err()
            {
                return;
            }
            let mut _counts = None;
            let mut discovery = std::collections::HashMap::new();
            let mut watches = std::collections::HashMap::new();
            let mut logs = std::collections::HashMap::new();
            loop {
                if !matches!(process.0.try_wait(), Ok(None)) {
                    break;
                }
                let request = match input.recv_timeout(Duration::from_millis(300)) {
                    Ok(req) => req,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => return,
                };
                match request {
                    Quit => return,
                    Console(id, remote, input) => {
                        let (tx, client) = (events.clone(), api.clone());
                        thread::spawn(move || transport::serve(client, id, remote, input, tx));
                    }
                    Operation(id, path, body) => {
                        let (tx, client) = (events.clone(), api.clone());
                        thread::spawn(move || {
                            let _ = tx.send(Update::Operation(id, client.operation(&path, body)));
                        });
                    }
                    Clear(scope) => {
                        watches.remove(&scope);
                        logs.remove(&scope);
                    }
                    Manage(id, method, path, body) => {
                        let (tx, client) = (events.clone(), api.clone());
                        thread::spawn(move || {
                            let _ =
                                tx.send(Update::Operation(id, client.manage(method, &path, body)));
                        });
                    }
                    Discover(id, selected) => {
                        discovery.remove(&id);
                        if let Some(payload) = selected {
                            discovery.insert(
                                id,
                                subscribe(
                                    &api,
                                    Feed::Discovery(id),
                                    json!({"type":"cloud.discover","payload":payload}),
                                    &events,
                                ),
                            );
                        }
                    }
                    Counts(selected) => {
                        _counts = selected.map(|(epoch, cluster)| {
                            let body = json!({"type":"subscribe","payload":{"action":"subscribe","topic":format!("counts:{cluster}")}});
                            subscribe(&api, Feed::Counts(epoch), body, &events)
                        });
                    }
                    Clusters => break,
                    StopLogs(scope) => {
                        logs.remove(&scope);
                    }
                    Watch(id, cluster, group, version, kind, namespace) => {
                        logs.remove(&owner(id));
                        let body = json!({"type":"subscribe","payload":{"channel":"items","cluster":cluster,"group":group,"version":version,"kind":kind,"namespace":namespace,"sortBy":"name","sortOrder":"asc"}});
                        watches.insert(owner(id), subscribe(&api, Feed::View(id), body, &events));
                        let (tx, api) = (events.clone(), api.clone());
                        thread::spawn(move || {
                            let res =
                                api.get(&format!("cluster/namespaces?cluster={}", enc(&cluster)));
                            let _ = tx.send(Update::Namespace(id, res));
                        });
                    }
                    Logs(id, body) => {
                        logs.insert(owner(id), subscribe(&api, Feed::View(id), body, &events));
                    }
                    Details(id, cluster, group, version, kind, ns, name, uid) => {
                        let g = if group.is_empty() { "_" } else { &group };
                        let url = format!(
                            "/{}/{}/{}/{}/{}?cluster={}",
                            enc(g),
                            enc(&version),
                            enc(&kind),
                            enc(&ns),
                            enc(&name),
                            enc(&cluster)
                        );
                        let (tx, client, path) = (events.clone(), api.clone(), url.clone());
                        thread::spawn(move || {
                            let _ = tx.send(Update::Details(
                                id,
                                client.get(&format!("cluster/resource{path}&fresh=1")),
                            ));
                        });
                        let (tx, client) = (events.clone(), api.clone());
                        thread::spawn(move || {
                            let _ = tx.send(Update::Events(
                                id,
                                client.get(&format!(
                                    "cluster/resource-events{url}&uid={}",
                                    enc(&uid)
                                )),
                            ));
                        });
                    }
                }
            }
        }
        if started.elapsed() > Duration::from_secs(10) {
            failures = 0;
        }
        failures += 1;
        let msg = failure.unwrap_or_else(|| "Reconnecting to Kanivet".into());
        if events.send(Update::Reset(msg)).is_err() {
            return;
        }
        loop {
            let timeout = if failures >= 5 {
                Duration::from_secs(60)
            } else {
                Duration::from_millis(450 * failures)
            };
            match input.recv_timeout(timeout) {
                Ok(Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Ok(Console(id, _, _)) => {
                    let _ = events.send(Update::Console(
                        id,
                        transport::Output::Closed("Backend disconnected".into()),
                    ));
                }
                Ok(Discover(id, Some(_))) => {
                    let _ = events.send(Update::Discovery(id, Err("Backend disconnected".into())));
                }
                Ok(Manage(id, _, _, _)) | Ok(Operation(id, _, _)) => {
                    let _ = events.send(Update::Operation(
                        id,
                        Err("Backend disconnected. Refresh before retrying.".into()),
                    ));
                }
                Ok(Clusters) => {
                    failures = 0;
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                _ => continue,
            }
        }
    }
}

#[cfg(test)]
pub fn verify_routes() {
    let (_child, api) = launch().unwrap();
    let address = format!("http://127.0.0.1:{}/api/v1", api.port);
    for route in ["clusters", "ws"] {
        let response = api.http.get(format!("{address}/{route}")).call();
        assert!(matches!(response, Err(ureq::Error::StatusCode(403))));
    }
    assert!(matches!(
        api.http
            .post(format!("{address}/clusters"))
            .header("X-Session-Secret", &api.secret)
            .send_empty(),
        Err(ureq::Error::StatusCode(404 | 405))
    ));
    assert!(matches!(
        api.http
            .get(format!("{address}/cluster/exec"))
            .header("X-Session-Secret", &api.secret)
            .call(),
        Err(ureq::Error::StatusCode(404))
    ));
}
