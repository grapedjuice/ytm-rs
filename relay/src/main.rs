use std::{
    collections::HashMap,
    env,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::mpsc,
};
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::{
        handshake::server::{ErrorResponse, Request, Response},
        http,
        protocol::{frame::coding::CloseCode, CloseFrame, Message},
    },
    WebSocketStream,
};

type WsStream = WebSocketStream<TcpStream>;
type Outbound = mpsc::UnboundedSender<Message>;
type SharedState = Arc<Mutex<HashMap<String, Slot>>>;

#[derive(Debug)]
struct Slot {
    claim_hash: [u8; 32],
    last_seen: Instant,
    desktop: Option<(u64, Outbound)>,
    phones: HashMap<u32, Outbound>,
    next_sid: u32,
}

#[derive(Clone, Debug)]
struct Route {
    desktop_id: String,
    role: Role,
}

#[derive(Clone, Debug)]
enum Role {
    Desktop { claim: String },
    Phone,
}

const MAX_BINARY: usize = 128 * 1024;
const MAX_PHONES: usize = 8;
const CLAIM_MIN: usize = 16;
const CLAIM_MAX: usize = 128;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut args = env::args().skip(1);
    let mut arg_bind = None;
    while let Some(arg) = args.next() {
        if arg == "--bind" {
            arg_bind = args.next();
            break;
        }
    }
    let bind = arg_bind
        .or_else(|| env::var("RELAY_BIND").ok())
        .unwrap_or_else(|| "127.0.0.1:8787".to_owned());
    let listener = TcpListener::bind(&bind).await?;
    println!("Listening on {bind}");
    run_server(listener).await
}

pub async fn run_server(listener: TcpListener) -> std::io::Result<()> {
    let state: SharedState = Arc::new(Mutex::new(HashMap::new()));
    let next_generation = Arc::new(std::sync::atomic::AtomicU64::new(1));
    loop {
        let (stream, _) = listener.accept().await?;
        let state = Arc::clone(&state);
        let next_generation = Arc::clone(&next_generation);
        tokio::spawn(async move {
            if let Err(error) = handle_connection(stream, state, next_generation).await {
                eprintln!("Connection error: {error}");
            }
        });
    }
}

fn parse_route(uri: &http::Uri) -> Result<Route, &'static str> {
    let Some(id) = uri.path().strip_prefix("/connect/") else {
        return Err("invalid path");
    };
    if id.len() != 16 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid device id");
    }
    let mut version = None;
    let mut role = None;
    let mut claim = None;
    if let Some(query) = uri.query() {
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "v" => version = Some(value),
                "role" => role = Some(value),
                "claim" => claim = Some(value),
                _ => {}
            }
        }
    }
    if version != Some("1") {
        return Err("invalid version");
    }
    let role = match role {
        Some("desktop") => {
            let claim = claim.ok_or("invalid claim")?;
            if !(CLAIM_MIN..=CLAIM_MAX).contains(&claim.len())
                || !claim.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err("invalid claim");
            }
            Role::Desktop {
                claim: claim.to_ascii_lowercase(),
            }
        }
        Some("phone") => Role::Phone,
        _ => return Err("invalid role"),
    };
    Ok(Route {
        desktop_id: id.to_ascii_lowercase(),
        role,
    })
}

async fn handle_connection(
    stream: TcpStream,
    state: SharedState,
    next_generation: Arc<std::sync::atomic::AtomicU64>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut route = None;
    let ws = accept_hdr_async(
        stream,
        |request: &Request, response: Response| match parse_route(request.uri()) {
            Ok(parsed) => {
                route = Some(parsed);
                Ok(response)
            }
            Err(message) => Err(bad_request(message)),
        },
    )
    .await?;
    let route = route.ok_or("route missing after successful handshake")?;
    let (out_tx, out_rx) = mpsc::unbounded_channel();
    let (sink, source) = ws.split();

    match route.role {
        Role::Desktop { claim } => {
            let digest: [u8; 32] = Sha256::digest(claim.as_bytes()).into();
            let generation = next_generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let attached = {
                let mut slots = state.lock().expect("relay state poisoned");
                let slot = slots
                    .entry(route.desktop_id.clone())
                    .or_insert_with(|| Slot {
                        claim_hash: digest,
                        last_seen: Instant::now(),
                        desktop: None,
                        phones: HashMap::new(),
                        next_sid: 1,
                    });
                if slot.claim_hash != digest
                    && (slot.desktop.is_some()
                        || slot.last_seen.elapsed() < Duration::from_secs(86_400))
                {
                    None
                } else {
                    if slot.claim_hash != digest {
                        slot.claim_hash = digest;
                    }
                    let replaced = slot.desktop.take().map(|(_, sender)| sender);
                    let phones = if replaced.is_some() {
                        slot.phones
                            .drain()
                            .map(|(_, sender)| sender)
                            .collect::<Vec<_>>()
                    } else {
                        Vec::new()
                    };
                    slot.desktop = Some((generation, out_tx.clone()));
                    slot.last_seen = Instant::now();
                    Some((replaced, phones))
                }
            };
            let Some((replaced, phones)) = attached else {
                reject_after_upgrade(&out_tx, "claimed", "device id claimed", 4003);
                return pump_rejected(sink, out_rx).await;
            };
            if let Some(old) = replaced {
                send_close(&old, CloseCode::Normal, "replaced");
            }
            for phone in phones {
                send_close(&phone, CloseCode::Library(4004), "offline");
            }
            send_json(
                &out_tx,
                serde_json::json!({"t":"welcome", "id":route.desktop_id}),
            );
            run_desktop(&route.desktop_id, generation, state, sink, source, out_rx).await?;
        }
        Role::Phone => {
            let result = {
                let mut slots = state.lock().expect("relay state poisoned");
                slots.get_mut(&route.desktop_id).map(|slot| {
                    if slot
                        .desktop
                        .as_ref()
                        .is_none_or(|(_, sender)| sender.is_closed())
                    {
                        Err("offline")
                    } else if slot.phones.len() >= MAX_PHONES {
                        Err("busy")
                    } else {
                        let sid = allocate_sid(&mut slot.next_sid, &slot.phones);
                        slot.phones.insert(sid, out_tx.clone());
                        let desktop = slot.desktop.as_ref().map(|(_, sender)| sender.clone());
                        Ok((sid, desktop))
                    }
                })
            };
            let (sid, desktop) = match result {
                Some(Ok(result)) => result,
                Some(Err("busy")) => {
                    reject_with_body(&out_tx, serde_json::json!({"t":"busy"}), 4029, "busy");
                    return pump_rejected(sink, out_rx).await;
                }
                _ => {
                    reject_with_body(&out_tx, serde_json::json!({"t":"offline"}), 4004, "offline");
                    return pump_rejected(sink, out_rx).await;
                }
            };
            if let Some(desktop) = desktop {
                send_json(&desktop, serde_json::json!({"t":"open", "sid":sid}));
            }
            send_json(&out_tx, serde_json::json!({"t":"ready", "sid":sid}));
            run_phone(&route.desktop_id, sid, state, sink, source, out_rx).await?;
        }
    }
    Ok(())
}

fn bad_request(message: &str) -> ErrorResponse {
    http::Response::builder()
        .status(http::StatusCode::BAD_REQUEST)
        .body(Some(message.to_owned()))
        .expect("valid HTTP error response")
}

fn send_json(sender: &Outbound, value: serde_json::Value) {
    let _ = sender.send(Message::Text(value.to_string().into()));
}

fn send_close(sender: &Outbound, code: CloseCode, reason: &str) {
    let _ = sender.send(Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    })));
}

fn reject_after_upgrade(sender: &Outbound, code: &str, message: &str, close: u16) {
    send_json(
        sender,
        serde_json::json!({"t":"error", "code":code, "msg":message}),
    );
    send_close(sender, CloseCode::Library(close), message);
}

fn reject_with_body(sender: &Outbound, body: serde_json::Value, close: u16, reason: &str) {
    send_json(sender, body);
    send_close(sender, CloseCode::Library(close), reason);
}

async fn pump_rejected<S>(
    mut sink: S,
    mut receiver: mpsc::UnboundedReceiver<Message>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    S: futures_util::Sink<Message> + Unpin,
    S::Error: std::error::Error + Send + Sync + 'static,
{
    while let Some(message) = receiver.recv().await {
        let closed = matches!(message, Message::Close(_));
        sink.send(message).await?;
        if closed {
            break;
        }
    }
    Ok(())
}

async fn run_phone(
    id: &str,
    sid: u32,
    state: SharedState,
    mut sink: futures_util::stream::SplitSink<WsStream, Message>,
    mut source: futures_util::stream::SplitStream<WsStream>,
    mut outbound: mpsc::UnboundedReceiver<Message>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    loop {
        tokio::select! {
            message = outbound.recv() => match message {
                Some(message) => { let close = matches!(message, Message::Close(_)); sink.send(message).await?; if close { break; } }
                None => break,
            },
            message = source.next() => match message {
                Some(Ok(Message::Text(text))) if text == "ping" => sink.send(Message::Text("pong".into())).await?,
                Some(Ok(Message::Binary(data))) => {
                    if data.len() > MAX_BINARY { sink.send(close_message(CloseCode::Size, "too_large")).await?; break; }
                    let desktop = {
                        let slots = state.lock().expect("relay state poisoned");
                        slots.get(id).and_then(|slot| slot.desktop.as_ref().map(|(_, sender)| sender.clone()))
                    };
                    if let Some(desktop) = desktop {
                        let mut frame = Vec::with_capacity(data.len() + 4);
                        frame.extend_from_slice(&sid.to_be_bytes());
                        frame.extend_from_slice(&data);
                        let _ = desktop.send(Message::Binary(frame.into()));
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {},
                Some(Err(error)) => return Err(Box::new(error)),
            }
        }
    }
    let (removed, desktop) = {
        let mut slots = state.lock().expect("relay state poisoned");
        slots.get_mut(id).map(|slot| {
            let removed = slot.phones.remove(&sid).is_some();
            let desktop = slot.desktop.as_ref().map(|(_, sender)| sender.clone());
            (removed, desktop)
        })
    }
    .unwrap_or((false, None));
    if removed {
        if let Some(desktop) = desktop {
            send_json(&desktop, serde_json::json!({"t":"close", "sid":sid}));
        }
    }
    Ok(())
}

async fn run_desktop(
    id: &str,
    generation: u64,
    state: SharedState,
    mut sink: futures_util::stream::SplitSink<WsStream, Message>,
    mut source: futures_util::stream::SplitStream<WsStream>,
    mut outbound: mpsc::UnboundedReceiver<Message>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    loop {
        tokio::select! {
            message = outbound.recv() => match message {
                Some(message) => { let close = matches!(message, Message::Close(_)); sink.send(message).await?; if close { break; } }
                None => break,
            },
            message = source.next() => match message {
                Some(Ok(Message::Text(text))) if text == "ping" => sink.send(Message::Text("pong".into())).await?,
                Some(Ok(Message::Binary(data))) => {
                    if data.len() > MAX_BINARY + 4 { sink.send(close_message(CloseCode::Size, "too_large")).await?; break; }
                    if data.len() >= 4 {
                        let sid = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                        let phone = state.lock().expect("relay state poisoned").get(id).and_then(|slot| slot.phones.get(&sid).cloned());
                        if let Some(phone) = phone { let _ = phone.send(Message::Binary(data.slice(4..))); }
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        if value.get("t").and_then(serde_json::Value::as_str) == Some("close") {
                            if let Some(sid) = value.get("sid").and_then(serde_json::Value::as_u64).and_then(|number| u32::try_from(number).ok()) {
                                let phone = state.lock().expect("relay state poisoned").get_mut(id).and_then(|slot| slot.phones.remove(&sid));
                                if let Some(phone) = phone { send_close(&phone, CloseCode::Normal, "closed"); }
                            }
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {},
                Some(Err(error)) => return Err(Box::new(error)),
            }
        }
    }
    let phones = {
        let mut slots = state.lock().expect("relay state poisoned");
        if let Some(slot) = slots.get_mut(id) {
            if slot
                .desktop
                .as_ref()
                .is_some_and(|(current, _)| *current == generation)
            {
                slot.desktop = None;
                slot.last_seen = Instant::now();
                slot.phones
                    .drain()
                    .map(|(_, sender)| sender)
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    };
    for phone in phones {
        send_close(&phone, CloseCode::Library(4004), "offline");
    }
    Ok(())
}

fn close_message(code: CloseCode, reason: &str) -> Message {
    Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }))
}

fn allocate_sid(next_sid: &mut u32, active: &HashMap<u32, Outbound>) -> u32 {
    loop {
        let sid = *next_sid;
        *next_sid = next_sid.wrapping_add(1);
        if *next_sid == 0 {
            *next_sid = 1;
        }
        if sid != 0 && !active.contains_key(&sid) {
            return sid;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::connect_async;

    type Client = WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

    async fn server() -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let _ = run_server(listener).await;
        });
        (format!("ws://{addr}"), task)
    }

    async fn connect(base: &str, path: &str) -> Client {
        connect_async(format!("{base}{path}")).await.unwrap().0
    }

    async fn next_json(ws: &mut Client) -> serde_json::Value {
        loop {
            if let Some(Ok(Message::Text(text))) = ws.next().await {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    async fn close_code(ws: &mut Client) -> u16 {
        loop {
            match ws.next().await {
                Some(Ok(Message::Close(Some(frame)))) => return u16::from(frame.code),
                Some(Ok(_)) => {}
                other => panic!("expected close frame, got {other:?}"),
            }
        }
    }

    fn desktop_path(claim: &str) -> String {
        format!("/connect/0123456789ABCDEF?v=1&role=desktop&claim={claim}")
    }
    fn phone_path() -> &'static str {
        "/connect/0123456789abcdef?v=1&role=phone"
    }

    #[tokio::test]
    async fn offline_phone_gets_error_and_4004() {
        let (base, task) = server().await;
        let mut phone = connect(&base, phone_path()).await;
        assert_eq!(next_json(&mut phone).await["t"], "offline");
        assert_eq!(close_code(&mut phone).await, 4004);
        task.abort();
    }

    #[tokio::test]
    async fn desktop_claim_and_replacement() {
        let (base, task) = server().await;
        let mut desktop = connect(&base, &desktop_path("0123456789abcdef")).await;
        assert_eq!(next_json(&mut desktop).await["t"], "welcome");
        let mut phone = connect(&base, phone_path()).await;
        assert_eq!(next_json(&mut desktop).await["t"], "open");
        assert_eq!(next_json(&mut phone).await["t"], "ready");

        let mut other = connect(&base, &desktop_path("fedcba9876543210")).await;
        assert_eq!(next_json(&mut other).await["code"], "claimed");
        assert_eq!(close_code(&mut other).await, 4003);

        let mut replacement = connect(&base, &desktop_path("0123456789ABCDEF")).await;
        assert_eq!(next_json(&mut replacement).await["t"], "welcome");
        assert_eq!(close_code(&mut desktop).await, 1000);
        assert_eq!(close_code(&mut phone).await, 4004);
        task.abort();
    }

    #[tokio::test]
    async fn concurrent_phones_are_multiplexed_without_crosstalk() {
        let (base, task) = server().await;
        let mut desktop = connect(&base, &desktop_path("0123456789abcdef")).await;
        assert_eq!(next_json(&mut desktop).await["t"], "welcome");
        let mut first = connect(&base, phone_path()).await;
        let open1 = next_json(&mut desktop).await;
        let ready1 = next_json(&mut first).await;
        let mut second = connect(&base, phone_path()).await;
        let open2 = next_json(&mut desktop).await;
        let ready2 = next_json(&mut second).await;
        let sid1 = ready1["sid"].as_u64().unwrap() as u32;
        let sid2 = ready2["sid"].as_u64().unwrap() as u32;
        assert_eq!(open1["sid"], sid1);
        assert_eq!(open2["sid"], sid2);
        first
            .send(Message::Binary(vec![1, 2].into()))
            .await
            .unwrap();
        second
            .send(Message::Binary(vec![3, 4].into()))
            .await
            .unwrap();
        let mut received = HashMap::new();
        for _ in 0..2 {
            if let Some(Ok(Message::Binary(frame))) = desktop.next().await {
                let sid = u32::from_be_bytes(frame[..4].try_into().unwrap());
                received.insert(sid, frame[4..].to_vec());
            }
        }
        assert_eq!(received.get(&sid1), Some(&vec![1, 2]));
        assert_eq!(received.get(&sid2), Some(&vec![3, 4]));
        desktop
            .send(Message::Binary(
                [sid1.to_be_bytes().as_slice(), &[8]].concat().into(),
            ))
            .await
            .unwrap();
        desktop
            .send(Message::Binary(
                [sid2.to_be_bytes().as_slice(), &[9]].concat().into(),
            ))
            .await
            .unwrap();
        assert_eq!(first.next().await.unwrap().unwrap().into_data(), vec![8]);
        assert_eq!(second.next().await.unwrap().unwrap().into_data(), vec![9]);
        task.abort();
    }

    #[tokio::test]
    async fn desktop_close_only_closes_selected_phone_and_disconnect_offlines_rest() {
        let (base, task) = server().await;
        let mut desktop = connect(&base, &desktop_path("0123456789abcdef")).await;
        let _ = next_json(&mut desktop).await;
        let mut first = connect(&base, phone_path()).await;
        let sid1 = next_json(&mut desktop).await["sid"].as_u64().unwrap();
        let _ = next_json(&mut first).await;
        let mut second = connect(&base, phone_path()).await;
        let _ = next_json(&mut desktop).await;
        let _ = next_json(&mut second).await;
        desktop
            .send(Message::Text(
                serde_json::json!({"t":"close", "sid":sid1})
                    .to_string()
                    .into(),
            ))
            .await
            .unwrap();
        assert_eq!(close_code(&mut first).await, 1000);
        desktop.close(None).await.unwrap();
        assert_eq!(close_code(&mut second).await, 4004);
        task.abort();
    }

    #[tokio::test]
    async fn ping_returns_pong_for_both_roles() {
        let (base, task) = server().await;
        let mut desktop = connect(&base, &desktop_path("0123456789abcdef")).await;
        let _ = next_json(&mut desktop).await;
        desktop.send(Message::Text("ping".into())).await.unwrap();
        assert_eq!(
            desktop.next().await.unwrap().unwrap().into_text().unwrap(),
            "pong"
        );
        let mut phone = connect(&base, phone_path()).await;
        let _ = next_json(&mut desktop).await;
        let _ = next_json(&mut phone).await;
        phone.send(Message::Text("ping".into())).await.unwrap();
        assert_eq!(
            phone.next().await.unwrap().unwrap().into_text().unwrap(),
            "pong"
        );
        task.abort();
    }

    #[test]
    fn validates_route_and_sid_allocation() {
        let uri: http::Uri = "/connect/0123456789ABCDEF?v=1&role=desktop&claim=ABCDEF0123456789"
            .parse()
            .unwrap();
        let route = parse_route(&uri).unwrap();
        assert_eq!(route.desktop_id, "0123456789abcdef");
        assert!(parse_route(&"/connect/short?v=1&role=phone".parse().unwrap()).is_err());
        let mut active = HashMap::new();
        let (tx, _) = mpsc::unbounded_channel();
        active.insert(1, tx);
        let mut next = u32::MAX;
        assert_eq!(allocate_sid(&mut next, &active), u32::MAX);
        assert_eq!(next, 1);
        assert_eq!(allocate_sid(&mut next, &active), 2);
    }
}
