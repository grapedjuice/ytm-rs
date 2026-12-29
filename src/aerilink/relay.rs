use super::*;
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::interval;
use tokio_tungstenite::tungstenite::Message;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum RelayStatus {
    #[default]
    Off,
    Connecting,
    Connected,
    Error(String),
}

pub fn normalize_relay_url(raw: &str) -> Option<String> {
    if raw.chars().any(char::is_control) { return None; }
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let lowered = raw.to_ascii_lowercase();
    if raw.contains('?') || raw.contains('#') {
        return None;
    }
    let candidate = if lowered.starts_with("http://") {
        let v = &raw[7..];
        format!("ws://{v}")
    } else if lowered.starts_with("https://") {
        let v = &raw[8..];
        format!("wss://{v}")
    } else if lowered.starts_with("ws://") || lowered.starts_with("wss://") {
        raw.to_owned()
    } else if raw.contains("://") {
        return None;
    } else {
        format!("wss://{}", raw.trim_end_matches('/'))
    };
    let url = url::Url::parse(&candidate).ok()?;
    if !matches!(url.scheme(), "ws" | "wss") || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    Some(candidate.trim_end_matches('/').to_owned())
}

pub fn format_desktop_id(id: &str) -> String {
    if id.len() == 16 {
        format!("{}-{}-{}-{}", &id[0..4], &id[4..8], &id[8..12], &id[12..16])
    } else {
        id.to_owned()
    }
}

fn claim(shared: &Shared) -> String {
    let secret = if let Some(dir) = &shared.data_dir {
        crate::vault::get("link-relay", dir)
            .filter(|v| v.len() == 32)
            .unwrap_or_else(|| {
                let mut bytes = vec![0; 32];
                if getrandom::fill(&mut bytes).is_err() {
                    return bytes;
                }
                if let Err(e) = crate::vault::set("link-relay", dir, &bytes) {
                    log::warn!("link: relay secret not saved: {e:#}");
                }
                bytes
            })
    } else {
        let mut bytes = vec![0; 32];
        let _ = getrandom::fill(&mut bytes);
        bytes
    };
    Sha256::digest([secret.as_slice(), b"claim"].concat())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn status(shared: &Shared, value: RelayStatus) {
    *lock(&shared.relay_status) = value;
    (shared.wake)();
}

pub(super) async fn run_relay(
    shared: Arc<Shared>,
    all: Arc<Semaphore>,
    unproven: Arc<Semaphore>,
    mut relay_rx: watch::Receiver<Option<String>>,
) {
    let delays = [2u64, 4, 8, 15, 30];
    let claim = claim(&shared);
    let mut backoff_step = 0usize;
    loop {
        let configured = relay_rx.borrow().clone();
        let effective = configured.or_else(|| {
            std::env::var("YTM_LINK_RELAY")
                .ok()
                .and_then(|v| normalize_relay_url(&v))
        });
        let Some(base) = effective else {
            status(&shared, RelayStatus::Off);
            if relay_rx.changed().await.is_err() {
                return;
            }
            continue;
        };
        status(&shared, RelayStatus::Connecting);
        let url = format!(
            "{base}/connect/{}?role=desktop&claim={}&v=1",
            shared.id,
            claim
        );
        let connection = tokio::select! {
            result = tokio_tungstenite::connect_async(&url) => Some(result),
            changed = relay_rx.changed() => { let _ = changed; None },
        };
        let Some(connection) = connection else { continue };
        let mut outcome = None;
        let result = match connection {
            Ok((ws, _)) => {
                let (mut sink, mut stream) = ws.split();
                let welcome = tokio::select! {
                    result = timeout(Duration::from_secs(10), stream.next()) => Some(result),
                    changed = relay_rx.changed() => { let _ = changed; None },
                };
                let Some(welcome) = welcome else { continue };
                match welcome {
                    Ok(Some(Ok(Message::Text(text))))
                        if serde_json::from_str::<Value>(&text)
                            .ok()
                            .and_then(|v| v.get("t").and_then(Value::as_str).map(str::to_owned))
                            .as_deref()
                            == Some("welcome") =>
                    {
                        status(&shared, RelayStatus::Connected);
                        outcome = Some(relay_loop(
                            &shared,
                            &mut sink,
                            &mut stream,
                            &mut relay_rx,
                            all.clone(),
                            unproven.clone(),
                        )
                        .await);
                        None
                    }
                    Ok(Some(Ok(Message::Text(text)))) => {
                        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                        Some(
                            v.get("msg")
                                .and_then(Value::as_str)
                                .unwrap_or("Relay rejected the connection")
                                .to_owned(),
                        )
                    }
                    _ => Some("Relay did not welcome the connection".to_owned()),
                }
            }
            Err(e) => Some(e.to_string()),
        };
        if outcome.as_ref().is_some_and(|o| o.changed) || relay_rx.has_changed().unwrap_or(false) {
            continue;
        }
        if let Some(error) = result.or_else(|| outcome.as_ref().and_then(|o| o.error.clone())) {
            status(&shared, RelayStatus::Error(error));
        } else {
            status(&shared, RelayStatus::Off);
        }
        let stayed = outcome.as_ref().is_some_and(|o| o.stayed);
        if stayed {
            backoff_step = 0;
        }
        let pause = sleep(Duration::from_secs(delays[backoff_step]));
        tokio::pin!(pause);
        tokio::select! { _ = &mut pause => {}, changed = relay_rx.changed() => if changed.is_err() { return; } }
        if stayed {
            backoff_step = 0;
        } else {
            backoff_step = (backoff_step + 1).min(delays.len() - 1);
        }
    }
}

struct RelayOutcome {
    changed: bool,
    stayed: bool,
    error: Option<String>,
}

async fn relay_loop<S, R>(
    shared: &Arc<Shared>,
    sink: &mut S,
    stream: &mut R,
    relay_rx: &mut watch::Receiver<Option<String>>,
    all: Arc<Semaphore>,
    unproven: Arc<Semaphore>,
) -> RelayOutcome
where
    S: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
    R: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();
    let mut streams: HashMap<u32, mpsc::Sender<Vec<u8>>> = HashMap::new();
    let mut ping = interval(Duration::from_secs(25));
    ping.tick().await;
    let started = Instant::now();
    loop {
        tokio::select! {
            changed = relay_rx.changed() => { let _ = changed; streams.clear(); return RelayOutcome { changed: true, stayed: started.elapsed() >= Duration::from_secs(15), error: None }; }
            outgoing = out_rx.recv() => match outgoing { Some(message) => if sink.send(message).await.is_err() { streams.clear(); return RelayOutcome { changed: false, stayed: started.elapsed() >= Duration::from_secs(15), error: Some("Relay connection closed".into()) }; }, None => return RelayOutcome { changed: false, stayed: false, error: None } },
            _ = ping.tick() => if sink.send(Message::Text("ping".into())).await.is_err() { streams.clear(); return RelayOutcome { changed: false, stayed: started.elapsed() >= Duration::from_secs(15), error: Some("Relay connection closed".into()) }; },
            incoming = stream.next() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let v: Value = match serde_json::from_str(&text) { Ok(v) => v, Err(_) => continue };
                    match v.get("t").and_then(Value::as_str) {
                        Some("open") => if let Some(sid) = v.get("sid").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()) {
                            let permits = all.clone().try_acquire_owned().ok().zip(unproven.clone().try_acquire_owned().ok());
                            let Some((place, trial)) = permits else { let _ = out_tx.send(Message::Text(json!({"t":"close","sid":sid}).to_string().into())); continue; };
                            let (incoming_tx, mut incoming_rx) = mpsc::channel::<Vec<u8>>(512);
                            streams.insert(sid, incoming_tx);
                            let (app, relay) = tokio::io::duplex(64 * 1024);
                            let (app_read, app_write) = tokio::io::split(app);
                            let (mut relay_read, mut relay_write) = tokio::io::split(relay);
                            let tx = out_tx.clone();
                            tokio::spawn(async move { while let Some(bytes) = incoming_rx.recv().await { if relay_write.write_all(&bytes).await.is_err() { break; } } let _ = relay_write.shutdown().await; });
                            let tx2 = tx.clone();
                            tokio::spawn(async move { let mut buf = vec![0; 64 * 1024]; loop { match relay_read.read(&mut buf).await { Ok(0) | Err(_) => break, Ok(n) => { let mut frame = Vec::with_capacity(4+n); frame.extend_from_slice(&sid.to_be_bytes()); frame.extend_from_slice(&buf[..n]); if tx2.send(Message::Binary(frame.into())).is_err() { break; } } } } let _ = tx.send(Message::Text(json!({"t":"close","sid":sid}).to_string().into())); });
                            let s = shared.clone();
                            tokio::spawn(async move { let _ = serve_parts(LinkRead::Relay(app_read), LinkWrite::Relay(app_write), s, trial).await; drop(place); });
                        },
                        Some("close") => if let Some(sid) = v.get("sid").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()) { streams.remove(&sid); },
                        Some("error") => { streams.clear(); return RelayOutcome { changed: false, stayed: started.elapsed() >= Duration::from_secs(15), error: Some(v.get("msg").and_then(Value::as_str).unwrap_or("Relay error").to_owned()) }; },
                        _ => {}
                    }
                }
                Some(Ok(Message::Binary(bytes))) if bytes.len() >= 4 => {
                    let sid = u32::from_be_bytes(bytes[..4].try_into().unwrap_or([0;4]));
                    if let Some(tx) = streams.get(&sid) && tx.try_send(bytes[4..].to_vec()).is_err() {
                        streams.remove(&sid);
                        let _ = out_tx.send(Message::Text(json!({"t":"close","sid":sid}).to_string().into()));
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => { streams.clear(); return RelayOutcome { changed: false, stayed: started.elapsed() >= Duration::from_secs(15), error: Some("Relay connection closed".into()) }; }
                _ => {}
            }
        }
    }
}
