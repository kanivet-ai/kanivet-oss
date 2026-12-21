//! Separate connection per PTY. Closing its input channel closes the session.
//! Never replay keystrokes or reconnect a shell automatically.
use super::*;
use base64::prelude::*;

pub enum Input {
    Data(String),
    Size(u16, u16),
}
#[derive(Debug)]
pub enum Output {
    Ready,
    Bytes(Vec<u8>),
    Closed(String),
}

pub(super) fn serve(
    api: Api,
    id: u64,
    remote: Option<String>,
    input: Receiver<Input>,
    tx: Updates,
) {
    let result = run(&api, id, remote, input, &tx);
    let status = match result {
        Ok(()) => "Session ended".to_owned(),
        Err(e) => e,
    };
    let _ = tx.send(Update::Console(id, Output::Closed(status)));
}
fn run(
    api: &Api,
    id: u64,
    remote: Option<String>,
    input: Receiver<Input>,
    tx: &Updates,
) -> Result<(), String> {
    let emit = |v| {
        tx.send(Update::Console(id, v))
            .map_err(|_| "Session closed")
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], api.port));
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|_| "Could not connect to Kanivet")?;
    tcp.set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| "Could not configure terminal")?;
    tcp.set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| "Could not configure terminal")?;
    let suffix = remote.as_deref().unwrap_or("");
    let mut req = format!("ws://{addr}/api/v1/ws{suffix}")
        .into_client_request()
        .map_err(|_| "Invalid terminal target")?;
    req.headers_mut().insert(
        "X-Session-Secret",
        api.secret.parse().map_err(|_| "Could not start session")?,
    );
    let (mut socket, _) =
        tungstenite::client(req, tcp).map_err(|_| "Terminal connection failed")?;
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_millis(25)))
        .map_err(|_| "Could not configure terminal")?;
    let packet =
        |v: Value| Message::Text(json!({"type":"terminal","payload":v}).to_string().into());
    let mut session = String::new();
    if remote.is_some() {
        emit(Output::Ready)?
    } else {
        socket
            .send(packet(json!({"action":"create","cols":96,"rows":26})))
            .map_err(|_| "Could not start a terminal")?;
    }
    let started = Instant::now();
    loop {
        if remote.is_some() || !session.is_empty() {
            for _ in 0..64 {
                let next = match input.try_recv() {
                    Ok(Input::Size(cols, rows)) if remote.is_some() => Message::Text(
                        json!({"type":"resize","cols":cols,"rows":rows})
                            .to_string()
                            .into(),
                    ),
                    Ok(Input::Size(cols, rows)) => packet(
                        json!({"action":"resize","cols":cols,"rows":rows,"sessionId":session}),
                    ),
                    Ok(Input::Data(data)) if remote.is_some() => {
                        Message::Binary(data.into_bytes().into())
                    }
                    Ok(Input::Data(data)) => {
                        packet(json!({"action":"input","sessionId":session,"data":data}))
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        if !session.is_empty() {
                            let _ =
                                socket.send(packet(json!({"action":"close","sessionId":session})));
                        }
                        let _ = socket.close(None);
                        return Ok(());
                    }
                };
                socket.send(next).map_err(|_| "Terminal disconnected")?;
            }
        } else if started.elapsed() > Duration::from_secs(12) {
            return Err("Shell startup timed out".into());
        }
        let message = match socket.read() {
            Ok(Message::Text(t)) => t.as_bytes().to_vec(),
            Ok(Message::Binary(data)) => data.to_vec(),
            Ok(Message::Close(_)) | Err(Error::ConnectionClosed) => return Ok(()),
            Ok(_) => continue,
            Err(Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue;
            }
            Err(_) => return Err("Terminal disconnected".into()),
        };
        if remote.is_some() {
            emit(Output::Bytes(message))?;
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(&message) else {
            continue;
        };
        if value["type"] != "terminal" {
            continue;
        }
        let body = &value["payload"];
        match body["type"].as_str() {
            Some("created") => {
                session = body["sessionId"]
                    .as_str()
                    .ok_or("Missing terminal session")?
                    .into();
                emit(Output::Ready)?;
            }
            Some("output") if body["sessionId"] == session => {
                let text = body["data"].as_str().unwrap_or_default();
                let bytes = if body["encoding"] == "base64" {
                    BASE64_STANDARD
                        .decode(text)
                        .map_err(|_| "Invalid terminal frame")?
                } else {
                    text.as_bytes().to_owned()
                };
                emit(Output::Bytes(bytes))?
            }
            Some("error") => {
                return Err(body["error"]
                    .as_str()
                    .unwrap_or("Session closed")
                    .to_owned());
            }
            _ => {}
        }
    }
}
