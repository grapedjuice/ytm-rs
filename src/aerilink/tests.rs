//! A phone made up here goes through all of it over a real connection on this computer, and
//! the sums are checked against numbers computed apart from this code.

use super::*;

use sha2::{Digest, Sha256, Sha512};

const CODE: &str = "123456";
const PHONE: &str = "0011223344556677";
const DESKTOP: &str = "8899aabbccddeeff";

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

fn h(parts: &[&[u8]]) -> Vec<u8> {
    Sha512::digest(parts.concat()).to_vec()
}

/// The server's side of SRP, which the phone has: it knows the code from being typed in.
struct Srp {
    salt: Vec<u8>,
    b: BigUint,
    v: BigUint,
    b_pub: Vec<u8>,
}

impl Srp {
    fn new(code: &str, salt: &[u8], secret: &[u8]) -> Self {
        let (n, g) = pair::group();
        let x = BigUint::from_bytes_be(&h(&[salt, &h(&[USER, b":", code.as_bytes()])]));
        let v = g.modpow(&x, n);
        let k = BigUint::from_bytes_be(&h(&[&n.to_bytes_be(), &pair::pad(g, 384)]));
        let b = BigUint::from_bytes_be(secret);
        let b_pub = ((k * &v + g.modpow(&b, n)) % n).to_bytes_be();
        Self { salt: salt.to_vec(), b, v, b_pub }
    }

    /// The proof it expects, the one it answers with, and the key, from the client's `A`.
    fn meet(&self, a_pub: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (n, g) = pair::group();
        let a = BigUint::from_bytes_be(a_pub);
        let u = BigUint::from_bytes_be(&h(&[&pair::pad(&a, 384), &pair::pad(&BigUint::from_bytes_be(&self.b_pub), 384)]));
        let key = h(&[&(a * self.v.modpow(&u, n)).modpow(&self.b, n).to_bytes_be()]);
        let xored: Vec<u8> = h(&[&n.to_bytes_be()]).iter().zip(h(&[&g.to_bytes_be()])).map(|(a, b)| a ^ b).collect();
        let m1 = h(&[&xored, &h(&[USER]), &self.salt, a_pub, &self.b_pub, &key]);
        let m2 = h(&[a_pub, &m1, &key]);
        (m1, m2, key)
    }
}

fn start(n: u8, r: u8) -> Start {
    Start { n: vec![n; 32], e: half(&[r; 32]) }
}

#[test]
fn pairing_comes_to_the_numbers_both_apps_test_with() {
    let salt: Vec<u8> = (0..16).collect();
    let phone = Srp::new(CODE, &salt, &[0x22; 32]);
    assert_eq!(sha(&phone.b_pub), "40ac0da8f0a28cc6a3e360fee68f75a55b4ae8fdcf01531c54b3888850edd78d");
    let ours = pair::srp_client(USER, CODE.as_bytes(), &salt, &phone.b_pub, &[0x11; 32]).unwrap();
    assert_eq!(sha(&ours.a_pub), "554d1db9c9d367c73c139993a6aec6bc5f4d7ab233f954bb85067f7fdee8c4b2");
    assert_eq!(hex(&ours.key[..32]), "7b645c2a1bcbd67265c3f6139c197d7b621092d6b1302047627694d41b6aa64a");
    assert_eq!(hex(&ours.m1[..32]), "eb4f4e5fee9e7a138610df6520672548a5aee37c293923397d6298ffff5a84a6");
    assert_eq!(hex(&ours.m2[..32]), "77daea6c7a090b32481bdf7a02be37b29d5b0c8419efdff2164d10558c10863b");
    assert_eq!((ours.m1, ours.m2, ours.key.clone()), phone.meet(&ours.a_pub));
    assert_eq!(hex(&pair_key(&ours.key, PHONE, DESKTOP)), "65fb1893de20b7f1cbc3d4d89b2bcd0f734ff969eea0aeebba23d8f51037062f");
}

#[test]
fn a_sessions_keys_come_to_the_numbers_both_apps_test_with() {
    let key: Vec<u8> = (0..32).map(|i| u8::from_str_radix(&"65fb1893de20b7f1cbc3d4d89b2bcd0f734ff969eea0aeebba23d8f51037062f"[i * 2..i * 2 + 2], 16).unwrap()).collect();
    let (phone, desktop) = (start(0x33, 0x55), start(0x44, 0x66));
    assert_eq!(sha(&phone.e), "c7ac69fd376724c8b5be30200a591214821fcf205b32f11efd219a6b8fad658a");
    assert_eq!(sha(&desktop.e), "8fb0520db914542a1febb9e0b2d93efdd4e96777d7b90260d71cc71bb730c291");
    let dh = meet(&[0x66; 32], &phone.e).unwrap();
    assert_eq!(meet(&[0x55; 32], &desktop.e).unwrap(), dh);
    assert_eq!(sha(&dh), "547672820450b3ece94457880bf94eba3e984af5956a06e582516eaa278666b1");
    let (p2d, d2p) = session_keys(&key, &dh, &phone, &desktop);
    assert_eq!(hex(&p2d), "2de1e1b60143289d2b32426a06a19f834a2a29271eed2560490cb06cc1040583");
    assert_eq!(hex(&d2p), "fcc4c927693e988b5784fdb5a16281f3ea983d2dfc995af7bead11fbd012732b");

    // What goes over the wire with them, from either side.
    let ping = frame(r#"{"t":"ping"}"#);
    let (mut theirs, mut ours) = (Cipher::with(p2d, d2p), Cipher::with(d2p, p2d));
    assert_eq!(hex(&theirs.seal(&ping)), "100003e0afdc1310cbc3d601a372c994e6887ce6a49cf6ec0c7311d306b930a90e15");
    assert_eq!(hex(&ours.seal(&ping)), "1000822af3d1730b69232d3143d1b8f49dc0bab9a7486d660211ac9debe74c785730");
    // Then one too long for a block.
    let long = theirs.seal(&frame(&format!(r#"{{"t":"x","p":"{}"}}"#, "a".repeat(1500))));
    assert_eq!((long.len(), sha(&long).as_str()), (1556, "476da677b2fb402ba5924d5ceb404b7945e14813cae7336a5f831dd2f8a10026"));
}

#[test]
fn a_half_that_settles_the_outcome_is_refused() {
    let (n, _) = pair::group();
    let one = BigUint::from(1u32);
    for bad in [BigUint::ZERO, one.clone(), n - &one, n.clone(), n + &one] {
        assert!(meet(&[7; 32], &pair::pad(&bad, 384)).is_none());
    }
    assert!(meet(&[7; 32], &[0xff; 384]).is_some());
}

#[test]
fn only_the_same_secret_is_the_same() {
    assert!(same(b"abc", b"abc"));
    assert!(!same(b"abc", b"abd") && !same(b"abc", b"ab") && !same(b"", b"a"));
}

#[test]
fn codes_are_six_digits() {
    let codes: HashSet<String> = (0..50).map(|_| digits().unwrap()).collect();
    assert!(codes.len() > 40);
    assert!(codes.iter().all(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit())));
}

#[test]
fn only_this_network_is_nearby() {
    let near = |ip: &str| crate::sources::nearby(ip.parse().unwrap());
    for ip in ["127.0.0.1", "10.0.0.7", "172.16.0.1", "172.31.255.254", "192.168.1.20", "169.254.3.4", "::1", "fe80::1", "fd12:3456::1", "::ffff:192.168.1.20"] {
        assert!(near(ip), "{ip}");
    }
    for ip in ["8.8.8.8", "172.32.0.1", "192.169.0.1", "100.64.0.1", "0.0.0.0", "255.255.255.255", "224.0.0.251", "2001:4860:4860::8888", "::ffff:8.8.8.8", "ff02::fb"] {
        assert!(!near(ip), "{ip}");
    }
}

#[test]
fn a_sources_address_is_held_to_whats_typed_in() {
    let may = crate::sources::may_sync;
    assert!(may("https://music.example.com/addon"));
    assert!(may("http://192.168.1.20:8080/"));
    // Not as it's kept, so its id would be another's.
    assert!(!may("music.example.com") && !may("https://Music.example.com/addon/") && !may(" https://music.example.com/addon"));
    // On this computer, it would be the phone's own.
    for url in ["http://localhost:8080/", "http://127.0.0.1:8080/", "http://[::1]:8080/", "http://aeri.localhost:1/"] {
        assert!(!may(url), "{url}");
        assert!(crate::sources::on_this_computer(url), "{url}");
    }
    assert!(!may("file:///C:/Windows/win.ini") && !may("ftp://example.com/") && !may("http://169.254.169.254/") && !may("http://example.com/addon") && !may("not an address"));
    assert!(!may(&format!("https://example.com/{}", "a".repeat(3000))));
}

// ---- a phone ----

fn pocket(id: &str, key: [u8; 32], share_sources: bool) -> Phone {
    Phone { id: id.to_owned(), name: "Pocket".to_owned(), key: BASE64.encode(key), added: 1, last_seen: 1, share_sources, sources_since: 0, share_plays: false, plays_since: 0 }
}

struct Desk {
    shared: Arc<Shared>,
    events: Receiver<Event>,
    port: u16,
    _served: tokio::task::JoinSet<()>,
}

fn shared(data_dir: Option<PathBuf>, events: Sender<Event>) -> Arc<Shared> {
    Arc::new(Shared {
        data_dir,
        id: DESKTOP.to_owned(),
        name: "Desk".to_owned(),
        phones: Mutex::default(),
        saving: Mutex::default(),
        code: Mutex::default(),
        sessions: Mutex::default(),
        reached_at: Mutex::default(),
        keeps_plays: AtomicBool::new(true),
        sums: Arc::new(Semaphore::new(1)),
        state: watch::Sender::default(),
        events,
        wake: Box::new(|| {}),
        position: Box::new(|| Some(4321)),
        relay_status: Arc::new(Mutex::new(RelayStatus::Off)),
    })
}

async fn desk() -> Desk {
    let (events, rx) = unbounded();
    let shared = shared(None, events);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut served = tokio::task::JoinSet::new();
    served.spawn(accept(listener, shared.clone(), Arc::new(Semaphore::new(CONNECTIONS)), Arc::new(Semaphore::new(UNPROVEN))));
    Desk { shared, events: rx, port, _served: served }
}

impl Desk {
    fn show_code(&self) {
        *lock(&self.shared.code) = Some(Code { digits: CODE.to_owned(), until: Some(Instant::now() + CODE_FOR), tries: 0, serial: serial() });
    }

    fn tries(&self) -> Option<u8> {
        lock(&self.shared.code).as_ref().map(|c| c.tries)
    }

    /// A phone that paired before, under `key`.
    fn knows(&self, id: &str, key: [u8; 32], share_sources: bool) {
        lock(&self.shared.phones).push(pocket(id, key, share_sources));
    }

    /// A phone that paired before, under `key`, whose listening history is shared with it.
    fn knows_plays(&self, id: &str, key: [u8; 32]) {
        lock(&self.shared.phones).push(Phone { share_plays: true, ..pocket(id, key, false) });
    }

    async fn event(&self) -> Event {
        for _ in 0..500 {
            if let Ok(e) = self.events.try_recv() {
                return e;
            }
            // Real time: some tests stop tokio's.
            tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(10))).await.unwrap();
        }
        panic!("nothing happened");
    }

    async fn asked(&self) -> Ask {
        match self.event().await {
            Event::Asked { ask, .. } => ask,
            _ => panic!("something else happened"),
        }
    }

    /// A phone connects: which connection it is, and the kinds they share.
    async fn opened(&self) -> (u64, Vec<Kind>) {
        match self.event().await {
            Event::Open { serial, name, kinds, .. } => {
                assert_eq!(name, "Pocket");
                (serial, kinds)
            }
            _ => panic!("something else happened"),
        }
    }

    /// A phone connects in place of the one before, if there was one: since when things are
    /// kept the same with it.
    async fn since(&self) -> Since {
        loop {
            match self.event().await {
                Event::Open { since, .. } => return since,
                Event::Closed { .. } => {}
                _ => panic!("something else happened"),
            }
        }
    }

    async fn plain(&self) -> Plain {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        stream.write_all(&PREAMBLE).await.unwrap();
        let mut theirs = [0; 5];
        stream.read_exact(&mut theirs).await.unwrap();
        assert_eq!(theirs, PREAMBLE);
        Plain(stream)
    }

    /// Pair with `code`: the key both have now, or why there's none.
    async fn pair(&self, id: &str, code: &str) -> Result<[u8; 32], String> {
        let mut c = self.plain().await;
        let srp = Srp::new(code, &random().unwrap()[..16], &random().unwrap());
        c.say(json!({ "t": "pair", "v": 1, "id": id, "name": "Pocket", "salt": BASE64.encode(&srp.salt), "B": BASE64.encode(&srp.b_pub), "later": [1] })).await;
        let said = c.hear().await.ok_or("hung up")?;
        if said["t"] == "no" {
            return Err(said["code"].as_str().unwrap().to_owned());
        }
        assert_eq!((said["t"].as_str(), said["id"].as_str(), said["name"].as_str()), (Some("pair"), Some(DESKTOP), Some("Desk")));
        let (m1, m2, key) = srp.meet(&BASE64.decode(said["A"].as_str().unwrap()).unwrap());
        if BASE64.decode(said["M1"].as_str().unwrap()).unwrap() != m1 {
            return Err("wrong code".to_owned());
        }
        c.say(json!({ "t": "pair", "M2": BASE64.encode(m2) })).await;
        let said = c.hear().await.ok_or("hung up")?;
        if said["t"] == "no" {
            return Err(said["code"].as_str().unwrap().to_owned());
        }
        assert_eq!(said, json!({ "t": "pair", "ok": true }));
        assert_eq!(c.hear().await, None);
        Ok(pair_key(&key, id, DESKTOP))
    }

    /// The keys made, and nothing sealed sent yet.
    async fn dial(&self, id: &str, key: &[u8; 32]) -> Result<Fake, String> {
        let mut c = self.plain().await;
        let r = random().unwrap();
        let ours = Start { n: random().unwrap(), e: half(&r) };
        c.say(json!({ "t": "open", "v": 1, "id": id, "n": BASE64.encode(&ours.n), "e": BASE64.encode(&ours.e) })).await;
        let said = c.hear().await.ok_or("hung up")?;
        if said["t"] == "no" {
            return Err(said["code"].as_str().unwrap().to_owned());
        }
        let field = |k: &str| BASE64.decode(said[k].as_str().unwrap()).unwrap();
        let theirs = Start { n: field("n"), e: field("e") };
        let (p2d, d2p) = session_keys(key, &meet(&r, &theirs.e).unwrap(), &ours, &theirs);
        Ok(Fake { stream: c.0, cipher: Cipher::with(p2d, d2p), raw: Vec::new(), plain: Vec::new() })
    }

    /// A session under way, hellos exchanged.
    async fn session(&self, id: &str, key: &[u8; 32], caps: &[&str]) -> Fake {
        let mut phone = self.dial(id, key).await.unwrap();
        phone.hello(caps).await;
        let hello = phone.hear().await.unwrap();
        assert_eq!((hello["t"].as_str(), hello["app"].as_str(), hello["name"].as_str()), (Some("hello"), Some("desktop"), Some("Desk")));
        phone
    }
}

struct Plain(TcpStream);

impl Plain {
    async fn say(&mut self, v: Value) {
        self.0.write_all(&frame(&v.to_string())).await.unwrap();
    }

    /// `None`: it hung up.
    async fn hear(&mut self) -> Option<Value> {
        let len = self.0.read_u32().await.ok()?;
        let mut bytes = vec![0; len as usize];
        self.0.read_exact(&mut bytes).await.ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

struct Fake {
    stream: TcpStream,
    cipher: Cipher,
    raw: Vec<u8>,
    plain: Vec<u8>,
}

impl Fake {
    async fn send(&mut self, sealed: &[u8]) {
        self.stream.write_all(sealed).await.unwrap();
    }

    async fn say(&mut self, v: Value) {
        let sealed = self.cipher.seal(&frame(&v.to_string()));
        self.send(&sealed).await;
    }

    async fn hello(&mut self, caps: &[&str]) {
        self.say(json!({ "t": "hello", "app": "phone", "ver": "1.0", "name": "Pocket", "now": 1, "caps": caps, "mood": "good" })).await;
    }

    async fn hear(&mut self) -> Option<Value> {
        loop {
            if let Some(len) = self.plain.first_chunk::<4>() {
                let len = u32::from_be_bytes(*len) as usize;
                if self.plain.len() >= 4 + len {
                    let said = serde_json::from_slice(&self.plain[4..4 + len]).unwrap();
                    self.plain.drain(..4 + len);
                    return Some(said);
                }
            }
            if self.stream.read_buf(&mut self.raw).await.ok()? == 0 {
                return None;
            }
            self.cipher.open(&mut self.raw, &mut self.plain).unwrap();
        }
    }

    /// The next message of kind `t`.
    async fn hear_a(&mut self, t: &str) -> Value {
        loop {
            let said = self.hear().await.expect("still connected");
            if said["t"] == t {
                return said;
            }
        }
    }

    /// Everything until it hangs up.
    async fn rest(&mut self) -> Vec<Value> {
        let mut all = Vec::new();
        while let Some(said) = self.hear().await {
            all.push(said);
        }
        all
    }
}

const ALL: [&str; 9] = ["remote", "play", "speed", "come", "control", "sound", "hidden", "sources", "plays"];

#[tokio::test]
async fn a_phone_pairs_and_connects() {
    let desk = desk().await;
    desk.show_code();
    let key = desk.pair(PHONE, CODE).await.unwrap();
    assert!(matches!(desk.event().await, Event::Paired { name } if name == "Pocket"));
    // The code did its one job.
    assert_eq!(desk.tries(), None);
    assert_eq!(desk.pair("0000000000000001", CODE).await, Err("closed".to_owned()));

    let mut phone = desk.session(PHONE, &key, &ALL).await;
    let (serial, kinds) = desk.opened().await;
    // Neither the sources nor the listening history is switched on for it here.
    assert_eq!(kinds, [Kind::Sound, Kind::Hidden]);
    phone.say(json!({ "t": "cmd", "n": 1, "k": "pause" })).await;
    assert_eq!(desk.asked().await, Ask::Cmd { n: 1, cmd: Cmd::Pause { moved: false } });
    {
        let sessions = lock(&desk.shared.sessions);
        assert_eq!((sessions.len(), sessions[0].serial), (1, serial));
        assert!(sessions[0].send(json!({ "t": "ok", "n": 1 }).to_string()));
    }
    assert_eq!(phone.hear().await.unwrap(), json!({ "t": "ok", "n": 1 }));
    drop(phone);
    assert!(matches!(desk.event().await, Event::Closed { serial: s } if s == serial));
    assert!(lock(&desk.shared.sessions).is_empty());
    assert!(lock(&desk.shared.phones)[0].last_seen > 1);
}

#[tokio::test]
async fn a_code_has_five_tries_and_a_wrong_one_tells_nothing() {
    let desk = desk().await;
    assert_eq!(desk.pair(PHONE, CODE).await, Err("closed".to_owned()));
    desk.show_code();
    for tries in 1..=TRIES {
        assert_eq!(desk.pair(PHONE, "654321").await, Err("wrong code".to_owned()));
        assert_eq!(desk.tries(), Some(tries));
    }
    // Not even the right one now.
    assert_eq!(desk.pair(PHONE, CODE).await, Err("tries".to_owned()));
    assert!(lock(&desk.shared.phones).is_empty());
    // A new code starts over; one that ran out doesn't count.
    desk.show_code();
    lock(&desk.shared.code).as_mut().unwrap().until = Some(Instant::now());
    assert_eq!(desk.pair(PHONE, CODE).await, Err("closed".to_owned()));
    desk.show_code();
    assert!(desk.pair(PHONE, CODE).await.is_ok());
}

#[tokio::test]
async fn tries_are_counted_as_they_start_however_many_at_once() {
    let desk = desk().await;
    desk.show_code();
    // They hang up without a word on how it went, or never answer.
    let mut open = Vec::new();
    for tries in 1..=3 {
        let mut c = desk.plain().await;
        let srp = Srp::new("000000", &[1; 16], &[2; 32]);
        c.say(json!({ "t": "pair", "v": 1, "id": PHONE, "name": "x", "salt": BASE64.encode(&srp.salt), "B": BASE64.encode(&srp.b_pub) })).await;
        assert_eq!(c.hear().await.unwrap()["t"], "pair");
        assert_eq!(desk.tries(), Some(tries));
        open.push(c);
    }
    // A made-up proof gets nothing, and gives no try back.
    let mut c = open.pop().unwrap();
    c.say(json!({ "t": "pair", "M2": BASE64.encode([3; 64]) })).await;
    assert_eq!(c.hear().await, None);
    assert_eq!(desk.tries(), Some(3));
    // Under way when the last try goes: refused at the count, not only at the door.
    let code = lock(&desk.shared.code).as_ref().unwrap().serial;
    assert_eq!([(); 3].map(|()| desk.shared.count_try(code)), [Ok(()), Ok(()), Err("tries")]);
    assert_eq!(desk.shared.count_try(code + 1), Err("closed"));
    assert!(lock(&desk.shared.phones).is_empty());
}

#[tokio::test]
async fn a_code_thats_gone_meanwhile_pairs_nothing() {
    let desk = desk().await;
    desk.show_code();
    let mut c = desk.plain().await;
    let srp = Srp::new(CODE, &[1; 16], &[2; 32]);
    c.say(json!({ "t": "pair", "v": 1, "id": PHONE, "name": "x", "salt": BASE64.encode(&srp.salt), "B": BASE64.encode(&srp.b_pub) })).await;
    let said = c.hear().await.unwrap();
    let (_, m2, _) = srp.meet(&BASE64.decode(said["A"].as_str().unwrap()).unwrap());
    lock(&desk.shared.code).take();
    c.say(json!({ "t": "pair", "M2": BASE64.encode(m2) })).await;
    assert_eq!(c.hear().await.unwrap(), json!({ "t": "no", "code": "closed" }));
    assert!(lock(&desk.shared.phones).is_empty());
}

#[tokio::test]
async fn pairing_wants_every_field_as_it_should_be() {
    let desk = desk().await;
    desk.show_code();
    let good = json!({ "t": "pair", "v": 1, "id": PHONE, "name": "x", "salt": BASE64.encode([1; 16]), "B": BASE64.encode([2; 384]) });
    let n = BASE64.encode(pair::group().0.to_bytes_be());
    for (field, bad) in [
        ("id", json!("../../etc/passwd")),
        ("id", json!("0011223344556677889")),
        ("id", json!("00112233445566FF")),
        ("salt", json!(BASE64.encode([1; 15]))),
        ("salt", json!("?")),
        ("B", json!("")),
        ("B", json!(n)),
        ("B", json!(BASE64.encode([0; 384]))),
        ("B", json!(BASE64.encode([2; 385]))),
        ("B", json!(7)),
        ("t", json!("cmd")),
        ("t", json!(null)),
        // Another version's, or none.
        ("v", json!(2)),
        ("v", json!("1")),
        ("v", json!(null)),
    ] {
        let mut asked = good.clone();
        asked[field] = bad;
        let mut c = desk.plain().await;
        c.say(asked).await;
        assert_eq!(c.hear().await, None, "{field}");
    }
    assert_eq!(desk.tries(), Some(0));
}

#[tokio::test]
async fn another_versions_handshake_is_hung_up_on() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    for v in [json!(0), json!(2), json!("1"), json!(null)] {
        let mut c = desk.plain().await;
        c.say(json!({ "t": "open", "v": v, "id": PHONE, "n": BASE64.encode([1; 32]), "e": BASE64.encode([2; 384]) })).await;
        assert_eq!(c.hear().await, None);
    }
    // The same in the one that's spoken here.
    let mut c = desk.plain().await;
    c.say(json!({ "t": "open", "v": 1, "id": PHONE, "n": BASE64.encode([1; 32]), "e": BASE64.encode([2; 384]) })).await;
    assert_eq!(c.hear().await.unwrap()["t"], "open");
}

#[tokio::test]
async fn an_unknown_phone_and_a_wrong_key_get_nowhere() {
    let desk = desk().await;
    assert_eq!(desk.dial(PHONE, &[1; 32]).await.err().unwrap(), "unpaired");
    desk.knows(PHONE, [1; 32], false);
    // It says the right id, and that's all it has: what it seals doesn't open.
    let mut phone = desk.dial(PHONE, &[2; 32]).await.unwrap();
    let sealed = phone.cipher.seal(&frame(&json!({ "t": "hello", "caps": ALL }).to_string()));
    phone.send(&sealed).await;
    let mut left = Vec::new();
    let _ = phone.stream.read_to_end(&mut left).await;
    assert!(desk.events.is_empty() && lock(&desk.shared.sessions).is_empty());
    // Nothing but this computer's hello went out, and it can't read that.
    assert!(phone.cipher.open(&mut left, &mut Vec::new()).is_err());
}

#[tokio::test]
async fn a_changed_block_ends_it() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    let mut sealed = phone.cipher.seal(&frame(&json!({ "t": "cmd", "n": 1, "k": "next" }).to_string()));
    let last = sealed.len() - 20;
    sealed[last] ^= 1;
    phone.send(&sealed).await;
    assert!(phone.rest().await.is_empty());
    assert!(matches!(desk.event().await, Event::Closed { .. }));
}

#[tokio::test]
async fn a_repeated_block_ends_it() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    let sealed = phone.cipher.seal(&frame(&json!({ "t": "cmd", "n": 1, "k": "next" }).to_string()));
    phone.send(&sealed).await;
    assert_eq!(desk.asked().await, Ask::Cmd { n: 1, cmd: Cmd::Next });
    phone.send(&sealed).await;
    assert!(phone.rest().await.is_empty());
    assert!(matches!(desk.event().await, Event::Closed { .. }));
    // Nor does a session's start recorded and played back get another: the keys are new.
    let mut again = desk.dial(PHONE, &[1; 32]).await.unwrap();
    again.send(&sealed).await;
    let mut left = Vec::new();
    let _ = again.stream.read_to_end(&mut left).await;
    assert!(desk.events.is_empty());
}

#[tokio::test]
async fn its_own_words_sent_back_end_it() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.dial(PHONE, &[1; 32]).await.unwrap();
    let mut hello = vec![0; 2048];
    let got = phone.stream.read(&mut hello).await.unwrap();
    phone.send(&hello[..got]).await;
    let _ = phone.stream.read_to_end(&mut hello).await;
    assert!(desk.events.is_empty() && lock(&desk.shared.sessions).is_empty());
}

#[tokio::test]
async fn a_message_too_long_ends_it() {
    let desk = desk().await;
    // Before there are keys, 4 KiB. The length alone is enough.
    let mut c = desk.plain().await;
    c.0.write_all(&(SMALL as u32 + 1).to_be_bytes()).await.unwrap();
    assert_eq!(c.hear().await, None);
    // After, 1 MiB.
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    let pad = LARGE - json!({ "t": "x", "p": "" }).to_string().len();
    phone.say(json!({ "t": "x", "p": "a".repeat(pad) })).await;
    phone.say(json!({ "t": "cmd", "n": 1, "k": "play" })).await;
    assert_eq!(desk.asked().await, Ask::Cmd { n: 1, cmd: Cmd::Play });
    let sealed = phone.cipher.seal(&(LARGE as u32 + 1).to_be_bytes());
    phone.send(&sealed).await;
    assert!(phone.rest().await.is_empty());
    assert!(matches!(desk.event().await, Event::Closed { .. }));
}

#[tokio::test]
async fn something_else_on_the_port_is_hung_up_on() {
    let desk = desk().await;
    let mut stream = TcpStream::connect(("127.0.0.1", desk.port)).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    let mut got = Vec::new();
    let _ = stream.read_to_end(&mut got).await;
    assert!(got.is_empty() || got == PREAMBLE, "{got:?}");
    for not_json in [&b"hello"[..], b"[1]", b"\"t\"", b"\xff\xfe"] {
        let mut c = desk.plain().await;
        c.0.write_all(&[&(not_json.len() as u32).to_be_bytes()[..], not_json].concat()).await.unwrap();
        assert_eq!(c.hear().await, None);
    }
}

#[tokio::test]
async fn whats_unknown_is_passed_over() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.dial(PHONE, &[1; 32]).await.unwrap();
    // Before its hello, nothing counts.
    phone.say(json!({ "t": "cmd", "n": 1, "k": "next" })).await;
    phone.hello(&["remote", "telepathy"]).await;
    let (_, kinds) = desk.opened().await;
    assert!(kinds.is_empty());
    phone.say(json!({ "t": "teleport", "n": 2 })).await;
    phone.say(json!({ "n": 3 })).await;
    phone.say(json!({ "t": 4 })).await;
    phone.say(json!({ "t": "ping" })).await;
    // Not agreed on.
    phone.say(json!({ "t": "take", "n": 5 })).await;
    phone.say(json!({ "t": "get", "kind": "sound", "ids": ["eq"] })).await;
    // Known, with something new in it.
    phone.say(json!({ "t": "cmd", "n": 6, "k": "prev", "why": { "not": [] } })).await;
    assert_eq!(desk.asked().await, Ask::Cmd { n: 6, cmd: Cmd::Prev });
    // A command from a later version gets an answer, since it has a number.
    phone.say(json!({ "t": "cmd", "n": 7, "k": "fly" })).await;
    assert_eq!(desk.asked().await, Ask::Bad { n: 7 });
}

#[tokio::test]
async fn sources_are_for_a_phone_theyre_switched_on_for() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], true);
    let mut phone = desk.dial(PHONE, &[1; 32]).await.unwrap();
    phone.hello(&["sources"]).await;
    let caps = phone.hear().await.unwrap()["caps"].clone();
    // The sources are switched on for it here, the listening history isn't.
    let said: Vec<&str> = ALL.iter().copied().filter(|c| *c != "plays").chain(["settings"]).collect();
    assert_eq!(caps, json!(said));
    assert_eq!(desk.opened().await.1, [Kind::Sources]);
    // The phone's own switch is off.
    let mut phone = desk.session(PHONE, &[1; 32], &ALL[..7]).await;
    let (mut kinds, mut closed) = (None, false);
    while kinds.is_none() || !closed {
        match desk.event().await {
            Event::Open { kinds: now, .. } => kinds = Some(now),
            Event::Closed { .. } => closed = true,
            _ => panic!("something else happened"),
        }
    }
    assert_eq!(kinds.unwrap(), [Kind::Sound, Kind::Hidden]);
    phone.say(json!({ "t": "list", "kind": "sources", "items": {} })).await;
    phone.say(json!({ "t": "list", "kind": "hidden", "items": { "s:dQw4w9WgXcQ": -5, "s:no": 1, "a:UC123": 7, "x": 1 } })).await;
    let times = BTreeMap::from([("a:UC123".to_owned(), 7), ("s:dQw4w9WgXcQ".to_owned(), -5)]);
    assert_eq!(desk.asked().await, Ask::List { kind: Kind::Hidden, times });
}

#[tokio::test]
async fn an_older_phone_that_offers_themes_gets_nothing_for_them() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &["themes", "sound", "hidden"]).await;
    assert_eq!(desk.opened().await.1, [Kind::Sound, Kind::Hidden]);
    // What it still says of them is passed over, and what comes after is read.
    phone.say(json!({ "t": "list", "kind": "themes", "items": {} })).await;
    phone.say(json!({ "t": "list", "kind": "hidden", "items": {} })).await;
    assert_eq!(desk.asked().await, Ask::List { kind: Kind::Hidden, times: BTreeMap::new() });
}

#[test]
fn a_play_is_told_apart_by_when_it_started_and_its_song() {
    for id in ["p:5:dQw4w9WgXcQ", "p:1766500000000:dQw4w9WgXcQ"] {
        assert!(valid_item(Kind::Plays, id), "{id}");
    }
    for id in ["p:1:notaVideoId!", "p:dQw4w9WgXcQ", "p:1:dQw4w9WgXcQ:x", "x:1:dQw4w9WgXcQ", "p::dQw4w9WgXcQ", "p:x:dQw4w9WgXcQ"] {
        assert!(!valid_item(Kind::Plays, id), "{id}");
    }
    assert_eq!(play_id(5, "dQw4w9WgXcQ").as_deref(), Some("p:5:dQw4w9WgXcQ"));
    assert!(play_id(5, "not a video id").is_none());
}

#[tokio::test]
async fn settings_are_for_a_phone_that_has_them_switched_on() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    // One without the switch, or with it off, says nothing of them.
    let _phone = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.opened().await.1, [Kind::Sound, Kind::Hidden]);
    let mut phone = desk.dial(PHONE, &[1; 32]).await.unwrap();
    phone.hello(&["hidden", "settings"]).await;
    let kinds = loop {
        if let Event::Open { kinds, .. } = desk.event().await {
            break kinds;
        }
    };
    assert_eq!(kinds, [Kind::Hidden, Kind::Settings]);
}

#[tokio::test]
async fn plays_come_over_as_they_are() {
    let desk = desk().await;
    // The listening history is shared with it, on this side and on the phone's.
    desk.knows_plays(PHONE, [1; 32]);
    let _phone = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.opened().await.1, [Kind::Sound, Kind::Hidden, Kind::Plays]);
}

#[tokio::test]
async fn no_plays_while_the_history_is_off() {
    let desk = desk().await;
    desk.shared.keep_plays(false);
    desk.knows_plays(PHONE, [1; 32]);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.opened().await.1, [Kind::Sound, Kind::Hidden]);
    // Plays sent all the same don't get to the app: what it hears next is what came after.
    phone.say(json!({ "t": "put", "kind": "plays", "items": [{ "id": "p:6:aaaaaaaaaaa", "at": 9, "del": true }] })).await;
    phone.say(json!({ "t": "list", "kind": "hidden", "items": {} })).await;
    assert_eq!(desk.asked().await, Ask::List { kind: Kind::Hidden, times: BTreeMap::new() });
    // It's still shared with the phone, for when the history is on again.
    assert!(lock(&desk.shared.phones)[0].share_plays);
}

#[tokio::test]
async fn switching_the_history_ends_only_what_shares_it() {
    const OTHER: &str = "ffeeddccbbaa9988";
    let desk = desk().await;
    desk.knows_plays(PHONE, [1; 32]);
    desk.knows(OTHER, [2; 32], false);
    let mut sharing = desk.session(PHONE, &[1; 32], &ALL).await;
    let first = desk.since().await;
    let _other = desk.session(OTHER, &[2; 32], &ALL).await;
    desk.since().await;
    let connected = || lock(&desk.shared.sessions).iter().map(|s| s.phone.clone()).collect::<Vec<_>>();
    // Told what it was already, nothing ends.
    desk.shared.keep_plays(true);
    assert_eq!(connected(), [PHONE, OTHER]);
    desk.shared.keep_plays(false);
    assert_eq!(connected(), [OTHER]);
    assert!(sharing.rest().await.is_empty());
    // Connected while it's off, since when it's shared is left as it was.
    let mut sharing = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.since().await.plays, first.plays);
    // Back on, things go on from where they were.
    desk.shared.keep_plays(true);
    assert!(sharing.rest().await.is_empty());
    let _sharing = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.since().await, first);
}

#[test]
fn a_play_comes_as_its_id_names_it() {
    let play = json!({ "started_ms": 5, "video_id": "dQw4w9WgXcQ", "title": "Song", "artists": ["Artist"], "heard_ms": 100_000, "length_ms": 200_000, "ended": "done" });
    // An id that isn't a play's is dropped; a deleted one goes on to the ledger, which has no
    // deletions of plays.
    assert_eq!(
        read(json!({ "t": "put", "kind": "plays", "items": [
            { "id": "p:5:dQw4w9WgXcQ", "at": 9, "data": play.clone() },
            { "id": "p:x:dQw4w9WgXcQ", "at": 9, "data": play },
            { "id": "p:6:aaaaaaaaaaa", "at": 9, "del": true },
        ] })),
        Some(Ask::Put {
            kind: Kind::Plays,
            items: vec![
                Item { id: "p:5:dQw4w9WgXcQ".into(), at: 9.into(), data: Some(play) },
                Item { id: "p:6:aaaaaaaaaaa".into(), at: 9.into(), data: None },
            ],
        })
    );
}

#[tokio::test]
async fn a_phone_is_connected_once_and_gone_when_forgotten() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut first = desk.session(PHONE, &[1; 32], &ALL).await;
    let (old, _) = desk.opened().await;
    let mut second = desk.session(PHONE, &[1; 32], &ALL).await;
    assert!(first.rest().await.is_empty());
    let (mut new, mut closed) = (0, 0);
    for _ in 0..2 {
        match desk.event().await {
            Event::Open { serial, .. } => new = serial,
            Event::Closed { serial } => closed = serial,
            _ => panic!("something else happened"),
        }
    }
    assert!(closed == old && new > old);
    // What `Link::forget` does.
    lock(&desk.shared.phones).clear();
    lock(&desk.shared.sessions).retain(|s| s.phone != PHONE);
    assert!(second.rest().await.is_empty());
    assert_eq!(desk.dial(PHONE, &[1; 32]).await.err().unwrap(), "unpaired");
}

#[tokio::test]
async fn pairing_again_ends_the_connection_from_before() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], true);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.show_code();
    let key = desk.pair(PHONE, CODE).await.unwrap();
    phone.rest().await;
    let phones = lock(&desk.shared.phones).clone();
    // Sharing the sources is asked for anew.
    assert!(phones.len() == 1 && phones[0].key == BASE64.encode(key) && !phones[0].share_sources);
    // And things are kept the same from now on, not from when it first was.
    assert!(phones[0].added > crate::unix_ms() - 60_000);
}

#[tokio::test]
async fn sources_are_kept_the_same_since_both_share_them() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], true);
    let start = crate::unix_ms();
    let _phone = desk.session(PHONE, &[1; 32], &ALL).await;
    let first = desk.since().await;
    assert_eq!((first.of(Kind::Hidden), first.of(Kind::Sound)), (1, 1));
    assert!(first.of(Kind::Sources) >= start);
    // It stays that way from one connection to the next.
    let _phone = desk.session(PHONE, &[1; 32], &ALL).await;
    assert_eq!(desk.since().await, first);
    // Until one of them doesn't: then it starts anew.
    let _phone = desk.session(PHONE, &[1; 32], &ALL[..7]).await;
    assert_eq!(desk.since().await.sources, 0);
    std::thread::sleep(Duration::from_millis(20));
    let _phone = desk.session(PHONE, &[1; 32], &ALL).await;
    assert!(desk.since().await.sources > first.sources);
}

#[test]
fn whats_saved_goes_to_the_disk_in_order() {
    let saved = Arc::new(Mutex::new(Vec::new()));
    for i in 0..50 {
        let saved = saved.clone();
        saves::later(move || {
            std::thread::sleep(Duration::from_micros(50 * (50 - i)));
            lock(&saved).push(i);
        });
    }
    // As the app closes: the last one is there too.
    super::saved(Duration::MAX);
    assert_eq!(*lock(&saved), (0..50).collect::<Vec<_>>());
}

#[test]
fn a_phone_that_couldnt_be_forgotten_is_told_of() {
    // Too long a name for a credential store, and no such folder.
    let dir = std::env::temp_dir().join("aerilink".repeat(100));
    let mut link = Link::default();
    let running = shared(Some(dir), link.event_tx.clone());
    lock(&running.phones).push(pocket(PHONE, [1; 32], false));
    link.running = Some((running, oneshot::channel().0, std::thread::spawn(|| {})));
    link.forget(PHONE);
    assert!(!link.has_phones());
    super::saved(Duration::MAX);
    assert!(matches!(link.events.try_recv(), Ok(Event::NotForgotten { name }) if name == "Pocket"));
}

#[tokio::test]
async fn too_many_are_turned_away() {
    let desk = desk().await;
    let mut waiting = Vec::new();
    for _ in 0..UNPROVEN {
        waiting.push(desk.plain().await);
    }
    let mut stream = TcpStream::connect(("127.0.0.1", desk.port)).await.unwrap();
    let mut got = Vec::new();
    stream.read_to_end(&mut got).await.unwrap();
    let mut busy = PREAMBLE.to_vec();
    busy.extend(frame(r#"{"code":"busy","t":"no"}"#));
    assert_eq!((got.len(), &got[..9]), (busy.len(), &busy[..9]));
    drop(stream);
    // A phone hears so whatever it said meanwhile, all of it or not.
    assert_eq!(desk.dial(PHONE, &[1; 32]).await.err().unwrap(), "busy");
    let mut c = desk.plain().await;
    c.0.write_all(&[0, 0, 16, 0, b'{']).await.unwrap();
    assert_eq!(c.hear().await, Some(json!({ "t": "no", "code": "busy" })));
    assert_eq!(c.hear().await, None);
    drop(c);
    // One less, and there's room again.
    waiting.pop();
    for _ in 0..200 {
        let mut stream = TcpStream::connect(("127.0.0.1", desk.port)).await.unwrap();
        let mut got = [0; 6];
        if timeout(Duration::from_millis(50), stream.read_exact(&mut got)).await.is_err() {
            return;
        }
    }
    panic!("still no room");
}

#[tokio::test]
async fn one_that_says_nothing_isnt_waited_for() {
    let desk = desk().await;
    let mut c = desk.plain().await;
    // From here on the clock jumps ahead whenever there's nothing to do.
    tokio::time::pause();
    let from = Instant::now();
    assert_eq!(c.hear().await, None);
    assert!(from.elapsed() <= HANDSHAKE + Duration::from_secs(1));
}

#[tokio::test]
async fn it_says_its_there_and_gives_up_on_a_phone_that_doesnt() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    tokio::time::pause();
    let from = Instant::now();
    assert_eq!(phone.rest().await, [json!({ "t": "ping" }), json!({ "t": "ping" })]);
    assert!(from.elapsed() >= GONE - Duration::from_secs(1) && from.elapsed() < GONE + Duration::from_secs(1));
}

#[tokio::test]
async fn it_tells_whats_playing_as_it_changes_and_where_it_is() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    let (serial, _) = desk.opened().await;
    let state = |n: u64, handled: Vec<(u64, u64)>| State { body: Arc::new(Map::from_iter([("index".to_owned(), n.into())])), handled };
    // Not for this connection: one from before.
    desk.shared.state.send_replace(state(1, vec![(serial + 1, 9)]));
    desk.shared.state.send_replace(state(2, vec![(serial + 1, 9), (serial, 0)]));
    assert_eq!(phone.hear().await.unwrap(), json!({ "t": "state", "index": 2, "cmd": 0 }));
    // Many at once are one or two.
    for n in 3..100 {
        desk.shared.state.send_replace(state(n, vec![(serial, n)]));
    }
    let mut heard = 0;
    while phone.hear_a("state").await != json!({ "t": "state", "index": 99, "cmd": 99 }) {
        heard += 1;
    }
    assert!(heard < 3);
    tokio::time::pause();
    assert_eq!(phone.hear().await.unwrap(), json!({ "t": "tick", "pos": 4321 }));
}

#[tokio::test]
async fn a_phone_says_whether_it_counts_by_the_speed_comes_and_is_controlled() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    // One that can't take over what plays can't come for it either, and one that's controlled
    // does all that it asks for.
    for (caps, does) in [
        (&["remote", "play"][..], (false, false, false)),
        (&["come"], (false, false, false)),
        (&["remote", "control"], (false, false, false)),
        (&["play", "control"], (false, false, false)),
        (&["remote", "play", "control"], (false, false, true)),
        (&ALL[..], (true, true, true)),
    ] {
        let _phone = desk.session(PHONE, &[1; 32], caps).await;
        let said = loop {
            if let Event::Open { id, speed, comes, control, .. } = desk.event().await {
                assert_eq!(id, PHONE);
                break (speed, comes, control);
            }
        };
        assert_eq!(said, does);
    }
}

#[tokio::test]
async fn a_phone_thats_asked_to_come_takes_over_or_stays() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &["play", "come"]).await;
    let (serial, _) = desk.opened().await;
    lock(&desk.shared.sessions).iter().find(|s| s.serial == serial).unwrap().send(json!({ "t": "come" }).to_string());
    assert_eq!(phone.hear().await.unwrap(), json!({ "t": "come" }));
    phone.say(json!({ "t": "take", "n": 1 })).await;
    assert_eq!(desk.asked().await, Ask::Take { n: 1 });
    phone.say(json!({ "t": "stay" })).await;
    assert_eq!(desk.asked().await, Ask::Stay);
}

#[tokio::test]
async fn a_phone_without_the_remote_isnt_told_whats_playing() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &["play"]).await;
    let (serial, _) = desk.opened().await;
    desk.shared.state.send_replace(State { body: Arc::default(), handled: vec![(serial, 0)] });
    tokio::time::pause();
    assert!(phone.rest().await.iter().all(|m| m["t"] == "ping"));
}

#[tokio::test]
async fn one_that_takes_nothing_is_cut_off() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    let text = json!({ "t": "x", "p": "a".repeat(LARGE - 100) }).to_string();
    // It reads none of it: more than this waits only so long.
    let sent = (0..40).take_while(|_| lock(&desk.shared.sessions)[0].send(text.clone())).count();
    assert!((BACKLOG / LARGE..=BACKLOG / LARGE + 1).contains(&sent), "{sent}");
    lock(&desk.shared.sessions).clear();
    phone.rest().await;
}

#[tokio::test]
async fn one_that_asks_faster_than_its_done_waits() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    for n in 1..=WAITING as u64 + 10 {
        phone.say(json!({ "t": "cmd", "n": n, "k": "next" })).await;
    }
    let mut held = Vec::new();
    while let Event::Asked { ask, room, .. } = desk.event().await {
        assert_eq!(ask, Ask::Cmd { n: held.len() as u64 + 1, cmd: Cmd::Next });
        held.push(room);
        if held.len() == WAITING {
            break;
        }
    }
    sleep(Duration::from_millis(100)).await;
    assert!(desk.events.is_empty());
    held.pop();
    assert_eq!(desk.asked().await, Ask::Cmd { n: WAITING as u64 + 1, cmd: Cmd::Next });
}

#[tokio::test]
async fn what_a_phone_plays_waits_like_the_rest() {
    let desk = desk().await;
    desk.knows(PHONE, [1; 32], false);
    let mut phone = desk.session(PHONE, &[1; 32], &ALL).await;
    desk.opened().await;
    for n in 0..WAITING as u64 + 10 {
        phone.say(json!({ "t": "state", "playing": true, "pos": n })).await;
        // Something wrong in one is no reason to hang up, and it takes no room.
        phone.say(json!({ "t": "state", "playing": true, "pos": "far" })).await;
    }
    phone.say(json!({ "t": "cmd", "n": 1, "k": "next" })).await;
    let mut held = Vec::new();
    while held.len() < WAITING {
        let Event::Asked { ask: Ask::There(there), room, .. } = desk.event().await else { panic!("something else happened") };
        assert_eq!(there.pos, Duration::from_millis(held.len() as u64));
        held.push(room);
    }
    sleep(Duration::from_millis(100)).await;
    assert!(desk.events.is_empty());
    // The rest is there once there's room, in the order it was said.
    drop(held);
    for n in WAITING as u64..WAITING as u64 + 10 {
        assert!(matches!(desk.asked().await, Ask::There(there) if there.pos == Duration::from_millis(n)));
    }
    assert_eq!(desk.asked().await, Ask::Cmd { n: 1, cmd: Cmd::Next });
}

// ---- where it's found ----

#[test]
fn a_phone_is_told_the_addresses_it_can_reach() {
    let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
    let found = [
        ("Loopback Pseudo-Interface 1", "127.0.0.1"),
        ("Wi-Fi", "192.168.86.38"),
        // Came up a moment ago.
        ("Ethernet 3", "169.254.10.20"),
        ("vEthernet (WSL (Hyper-V firewall))", "172.28.64.1"),
        ("VirtualBox Host-Only Network", "192.168.56.1"),
        ("docker0", "172.17.0.1"),
        // Tailscale's CGNAT address is reachable; public and duplicate addresses are not.
        ("Tailscale", "100.101.102.103"),
        ("wan", "203.0.113.7"),
        ("Ethernet", "192.168.1.210"),
        ("Ethernet", "192.168.1.210"),
    ];
    let found = || found.iter().map(|(name, at)| (*name, ip(at)));
    assert_eq!(reachable(found(), Some(ip("192.168.1.210"))), [ip("192.168.1.210"), ip("192.168.86.38"), ip("100.101.102.103")]);
    assert_eq!(reachable(found(), None), [ip("192.168.86.38"), ip("100.101.102.103"), ip("192.168.1.210")]);
    // A virtual switch that has the computer's real network.
    assert_eq!(reachable(found(), Some(ip("172.28.64.1")))[0], ip("172.28.64.1"));
    let many = (1..30).map(|n| ("Ethernet", Ipv4Addr::new(10, 0, 0, n)));
    let told = reachable(many, Some(ip("10.0.0.20")));
    assert_eq!((told.len(), told[0], told[1]), (ADDRESSES, ip("10.0.0.20"), ip("10.0.0.1")));
}

#[test]
fn the_advert_has_the_addresses() {
    let says = |at: &[Ipv4Addr]| advert_says(DESKTOP, at).into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>();
    let id = format!("id={DESKTOP}");
    assert_eq!(says(&[]), ["v=1", &id]);
    assert_eq!(says(&[Ipv4Addr::new(192, 168, 1, 210), Ipv4Addr::new(192, 168, 86, 38)]), ["v=1", &id, "a=192.168.1.210,192.168.86.38"]);
    // The most there can be fits (255 bytes).
    assert!(says(&[Ipv4Addr::new(192, 168, 100, 100); ADDRESSES])[2].len() < 255);
}

#[test]
fn the_log_has_a_few_lines_a_minute_about_those_turned_away() {
    let start = Instant::now();
    let mut lines = Lines { said: 0, since: start };
    // One a second, for two minutes.
    let said = (0..120).filter(|n| lines.another(start + Duration::from_secs(*n))).collect::<Vec<_>>();
    let lines = u64::from(LINES);
    assert_eq!(said, (0..lines).chain(60..60 + lines).collect::<Vec<_>>());
}

// ---- what's asked ----

fn all() -> Caps {
    Caps { remote: true, play: true, speed: true, come: true, control: true, kinds: Kind::ALL.to_vec(), ahead: 0 }
}

fn read(v: Value) -> Option<Ask> {
    match v {
        Value::Object(said) => ask(said, &all()),
        _ => None,
    }
}

fn song(id: &str) -> Value {
    json!({ "id": id, "title": "Song", "artists": [{ "name": "Someone", "id": null }], "album": null, "duration": 200, "thumbs": [], "track_nr": null, "plays": null, "year": 1999 })
}

/// A song as the phone's own tests have it, to the letter.
const RICK: &str = r#"{"id":"dQw4w9WgXcQ","title":"Never","artists":[{"name":"Rick","id":null}],"album":null,"duration":213,"thumbs":[],"track_nr":null,"plays":null,"stands_for":null}"#;

#[test]
fn a_song_is_the_same_to_both_apps() {
    let rick = Track { id: "dQw4w9WgXcQ".into(), title: "Never".into(), artists: vec![crate::model::Link { name: "Rick".into(), id: None }], duration: Some(213), ..Default::default() };
    let theirs: Value = serde_json::from_str(RICK).unwrap();
    assert_eq!(track(theirs.clone()), Some(rick.clone()));
    // What it goes back as, but for a field that's only there when it says something.
    let mut ours = serde_json::to_value(&rick).unwrap();
    ours["stands_for"] = Value::Null;
    assert_eq!(ours, theirs);
}

/// The commands are lines of the phone's own tests; the rest is what it writes for these.
#[test]
fn what_the_phone_writes_is_what_is_read() {
    let heard = |text: &str| match object(text.as_bytes()) {
        Ok(said) => ask(said, &all()),
        Err(e) => panic!("{e}"),
    };
    let id = "dQw4w9WgXcQ".to_owned();
    let rick = track(serde_json::from_str(RICK).unwrap()).unwrap();
    for (text, cmd) in [
        (r#"{"t":"cmd","n":4,"k":"pause"}"#.to_owned(), Cmd::Pause { moved: false }),
        (r#"{"t":"cmd","n":4,"k":"pause","moved":true}"#.to_owned(), Cmd::Pause { moved: true }),
        (r#"{"t":"cmd","n":4,"k":"seek","pos":0}"#.to_owned(), Cmd::Seek(Duration::ZERO)),
        (r#"{"t":"cmd","n":4,"k":"volume","value":0.35}"#.to_owned(), Cmd::Volume(0.35)),
        (r#"{"t":"cmd","n":4,"k":"like","value":true}"#.to_owned(), Cmd::Like(true)),
        (r#"{"t":"cmd","n":4,"k":"repeat","value":"one"}"#.to_owned(), Cmd::Repeat(RepeatMode::One)),
        (r#"{"t":"cmd","n":4,"k":"move","from":7,"to":4,"id":"dQw4w9WgXcQ"}"#.to_owned(), Cmd::Move { from: 7, to: 4, id: id.clone() }),
        (format!(r#"{{"t":"cmd","n":4,"k":"add","track":{RICK},"next":true}}"#), Cmd::Add { track: Box::new(rick.clone()), next: true }),
    ] {
        assert_eq!(heard(&text), Some(Ask::Cmd { n: 4, cmd }), "{text}");
    }
    assert_eq!(heard(r#"{"t":"take","n":5}"#), Some(Ask::Take { n: 5 }));
    assert_eq!(heard(r#"{"t":"stay"}"#), Some(Ask::Stay));
    assert_eq!(heard(r#"{"t":"queue"}"#), Some(Ask::Queue));
    assert_eq!(heard(r#"{"t":"ping"}"#), None);
    let give = Give { items: vec![rick.clone(), rick], index: 1, pos: Duration::from_millis(61_250), playing: true, repeat: RepeatMode::Off, order: Some(vec![id.clone(), id]) };
    let text = format!(r#"{{"t":"give","n":6,"items":[{RICK},{RICK}],"index":1,"pos":61250,"playing":true,"repeat":"off","order":["dQw4w9WgXcQ","dQw4w9WgXcQ"],"title":"Mix"}}"#);
    assert_eq!(heard(&text), Some(Ask::Give { n: 6, give: Box::new(give) }));
    let times = BTreeMap::from([("a:UC123".to_owned(), 1_766_500_000_000), ("s:dQw4w9WgXcQ".to_owned(), -1_766_400_000_000)]);
    assert_eq!(heard(r#"{"t":"list","kind":"hidden","items":{"s:dQw4w9WgXcQ":-1766400000000,"a:UC123":1766500000000}}"#), Some(Ask::List { kind: Kind::Hidden, times }));
    assert_eq!(heard(r#"{"t":"list","kind":"sources","items":{}}"#), Some(Ask::List { kind: Kind::Sources, times: BTreeMap::new() }));
    assert_eq!(heard(r#"{"t":"get","kind":"sound","ids":["eq","normalize"]}"#), Some(Ask::Get { kind: Kind::Sound, ids: vec!["eq".into(), "normalize".into()] }));
    let items = vec![
        Item { id: "eq_gains".into(), at: 1_766_500_000_000.into(), data: Some(json!("3.5,0,0,0,0,0,0,0,0,0")) },
        Item { id: "normalize".into(), at: 0.into(), data: Some(json!("quiet")) },
    ];
    assert_eq!(heard(r#"{"t":"put","kind":"sound","items":[{"id":"eq_gains","at":1766500000000,"data":"3.5,0,0,0,0,0,0,0,0,0"},{"id":"normalize","at":0,"data":"quiet"}]}"#), Some(Ask::Put { kind: Kind::Sound, items }));
    let items = vec![
        Item { id: "a:UC123".into(), at: 7.into(), data: Some(json!({ "name": "Rick", "main": "UC123" })) },
        Item { id: "s:dQw4w9WgXcQ".into(), at: 1_766_400_000_000.into(), data: None },
    ];
    assert_eq!(heard(r#"{"t":"put","kind":"hidden","items":[{"id":"a:UC123","at":7,"data":{"name":"Rick","main":"UC123"}},{"id":"s:dQw4w9WgXcQ","at":1766400000000,"del":true}]}"#), Some(Ask::Put { kind: Kind::Hidden, items }));
}

const A: &str = "aaaaaaaaaaa";
const B: &str = "bbbbbbbbbbb";
const C: &str = "ccccccccccc";

#[test]
fn commands_are_read() {
    let cmd = |mut v: Value| {
        v["t"] = "cmd".into();
        v["n"] = 9.into();
        match read(v) {
            Some(Ask::Cmd { n: 9, cmd }) => Some(cmd),
            Some(Ask::Bad { n: 9 }) => None,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(cmd(json!({ "k": "seek", "pos": 61500 })), Some(Cmd::Seek(Duration::from_millis(61500))));
    assert_eq!(cmd(json!({ "k": "seek", "pos": 1e300 })), Some(Cmd::Seek(Duration::from_secs(7 * 24 * 3600))));
    assert_eq!(cmd(json!({ "k": "volume", "value": 0.42 })), Some(Cmd::Volume(0.42)));
    assert_eq!(cmd(json!({ "k": "volume", "value": 1 })), Some(Cmd::Volume(1.0)));
    assert_eq!(cmd(json!({ "k": "like", "value": true })), Some(Cmd::Like(true)));
    assert_eq!(cmd(json!({ "k": "dislike", "value": false })), Some(Cmd::Dislike(false)));
    assert_eq!(cmd(json!({ "k": "repeat", "value": "one" })), Some(Cmd::Repeat(RepeatMode::One)));
    assert_eq!(cmd(json!({ "k": "jump", "index": 3, "id": A })), Some(Cmd::Jump { index: 3, id: A.into() }));
    assert_eq!(cmd(json!({ "k": "move", "from": 3, "to": 1, "id": A })), Some(Cmd::Move { from: 3, to: 1, id: A.into() }));
    assert!(matches!(cmd(json!({ "k": "add", "track": song(A), "next": true })), Some(Cmd::Add { track, next: true }) if track.id == A));
    for bad in [
        json!({}),
        json!({ "k": 1 }),
        json!({ "k": "seek" }),
        json!({ "k": "seek", "pos": -1 }),
        json!({ "k": "volume", "value": 1.5 }),
        json!({ "k": "volume", "value": "loud" }),
        json!({ "k": "like" }),
        json!({ "k": "repeat", "value": "some" }),
        json!({ "k": "jump", "index": -1, "id": A }),
        json!({ "k": "jump", "index": 1 }),
        json!({ "k": "add", "track": song("../../../evil"), "next": true }),
        json!({ "k": "add", "track": { "id": A } }),
        json!({ "k": "add" }),
    ] {
        assert_eq!(cmd(bad.clone()), None, "{bad}");
    }
    // Without a number there's nobody to answer.
    assert_eq!(read(json!({ "t": "cmd", "k": "next" })), None);
}

/// One side's output is the other's input.
#[test]
fn a_command_goes_out_as_one_is_read() {
    let song = track(song(A)).unwrap();
    for cmd in [
        Cmd::Play,
        Cmd::Pause { moved: false },
        Cmd::Pause { moved: true },
        Cmd::Next,
        Cmd::Prev,
        Cmd::Shuffle,
        Cmd::Seek(Duration::from_millis(61_250)),
        Cmd::Volume(0.0),
        Cmd::Volume(0.35),
        Cmd::Volume(1.0),
        Cmd::Like(true),
        Cmd::Like(false),
        Cmd::Dislike(true),
        Cmd::Dislike(false),
        Cmd::Repeat(RepeatMode::Off),
        Cmd::Repeat(RepeatMode::All),
        Cmd::Repeat(RepeatMode::One),
        Cmd::Jump { index: 3, id: A.into() },
        Cmd::Remove { index: 3, id: A.into() },
        Cmd::Move { from: 3, to: 1, id: A.into() },
        Cmd::Add { track: Box::new(song.clone()), next: true },
        Cmd::Add { track: Box::new(song), next: false },
    ] {
        // As text, as it goes over the wire.
        let text = cmd_message(9, &cmd).to_string();
        assert_eq!(ask(object(text.as_bytes()).unwrap(), &all()), Some(Ask::Cmd { n: 9, cmd }), "{text}");
    }
    assert_eq!(cmd_message(4, &Cmd::Volume(0.35)), json!({ "t": "cmd", "n": 4, "k": "volume", "value": 0.35 }));
    assert_eq!(cmd_message(4, &Cmd::Pause { moved: false }), json!({ "t": "cmd", "n": 4, "k": "pause" }));
    assert_eq!(read(take_message(5)), Some(Ask::Take { n: 5 }));
    assert_eq!(watch_message(true), json!({ "t": "watch", "on": true }));
    assert_eq!(watch_message(false), json!({ "t": "watch", "on": false }));
    // No command either side knows, so that it's answered and nothing is done.
    assert_eq!(read(probe_message(6)), Some(Ask::Bad { n: 6 }));
}

/// The app found a phone gone: only that connection ends, and the phone can have another.
#[tokio::test]
async fn a_connection_can_be_ended_from_here() {
    let desk = desk().await;
    let (a, b) = ("00112233445566aa", "00112233445566bb");
    desk.knows(a, [7; 32], false);
    desk.knows(b, [8; 32], false);
    let mut gone = desk.session(a, &[7; 32], &["remote", "play", "control"]).await;
    let (first, _) = desk.opened().await;
    let _other = desk.session(b, &[8; 32], &["remote"]).await;
    let (second, _) = desk.opened().await;
    desk.shared.hang_up(first);
    assert!(matches!(desk.event().await, Event::Closed { serial } if serial == first));
    while gone.hear().await.is_some() {}
    let _again = desk.session(a, &[7; 32], &["remote", "play", "control"]).await;
    let (third, _) = desk.opened().await;
    let open: Vec<u64> = lock(&desk.shared.sessions).iter().map(|s| s.serial).collect();
    assert_eq!(open, [second, third]);
}

#[test]
fn what_a_phone_plays_is_read() {
    let there = |v: Value| match read(v) {
        Some(Ask::There(there)) => Some(*there),
        None => None,
        other => panic!("{other:?}"),
    };
    let sent = json!({
        "t": "state", "track": song(A), "index": 7, "count": 60, "playing": true, "loading": false, "pos": 61250, "dur": 200000, "liked": true, "disliked": false,
        "repeat": "all", "shuffle": true, "volume": 0.42, "jam": "guest", "queue": 9007199254740991u64, "speed": 1.5, "cmd": 12, "mood": "good",
    });
    let full = There {
        track: track(song(A)),
        index: 7,
        count: 60,
        playing: true,
        loading: false,
        pos: Duration::from_millis(61_250),
        dur: Duration::from_secs(200),
        liked: true,
        disliked: false,
        repeat: RepeatMode::All,
        shuffle: true,
        volume: 0.42,
        jam: true,
        queue: 9_007_199_254_740_991,
        speed: 1.5,
        cmd: 12,
    };
    assert!(full.track.is_some());
    assert_eq!(there(sent.clone()), Some(full));
    // Nothing plays, and that's all it says.
    let nothing = There {
        track: None,
        index: 0,
        count: 0,
        playing: false,
        loading: false,
        pos: Duration::ZERO,
        dur: Duration::ZERO,
        liked: false,
        disliked: false,
        repeat: RepeatMode::Off,
        shuffle: false,
        volume: 1.0,
        jam: false,
        queue: 0,
        speed: 1.0,
        cmd: 0,
    };
    assert_eq!(there(json!({ "t": "state", "track": null, "playing": false, "jam": null })), Some(nothing));
    // A jam's host has its own queue.
    let mut host = sent.clone();
    host["jam"] = "host".into();
    assert!(!there(host).unwrap().jam);
    for (field, bad) in [
        ("track", json!(song("../../../evil"))),
        ("track", json!({ "id": A })),
        ("track", json!(A)),
        ("index", json!(60)),
        ("index", json!(-1)),
        ("count", json!(0)),
        ("count", json!(QUEUE + 1)),
        ("count", json!(u64::MAX)),
        ("playing", json!(1)),
        ("playing", json!(null)),
        ("loading", json!("no")),
        ("pos", json!(-1)),
        ("pos", json!("1")),
        ("dur", json!(-1)),
        ("liked", json!(1)),
        ("disliked", json!([])),
        ("repeat", json!("some")),
        ("shuffle", json!({})),
        ("volume", json!(1.01)),
        ("volume", json!(-0.1)),
        ("volume", json!("loud")),
        ("jam", json!(true)),
        ("queue", json!(-1)),
        ("queue", json!(0.5)),
        ("speed", json!(0)),
        ("speed", json!(0.49)),
        ("speed", json!(2.01)),
        ("speed", json!(1e300)),
        ("speed", json!("fast")),
        ("cmd", json!(-1)),
    ] {
        let mut v = sent.clone();
        v[field] = bad.clone();
        assert_eq!(there(v), None, "{field}: {bad}");
    }
    // Not in a queue that has nothing.
    assert_eq!(there(json!({ "t": "state", "playing": false, "index": 1 })), None);
    assert_eq!(read(json!({ "t": "tick", "pos": 4321 })), Some(Ask::At(Duration::from_millis(4321))));
    for bad in [json!({ "t": "tick" }), json!({ "t": "tick", "pos": -1 }), json!({ "t": "tick", "pos": "1" })] {
        assert_eq!(read(bad.clone()), None, "{bad}");
    }
}

#[test]
fn a_phones_songs_keep_their_places() {
    let sent = json!({ "t": "queue", "queue": 77, "first": 40, "items": [song(A), song("local:/sdcard/x.mp3"), 7, song(B)] });
    let Some(Ask::Songs { number: 77, items }) = read(sent.clone()) else { panic!("not read") };
    assert_eq!(items.iter().map(|(at, t)| (*at, t.id.as_str())).collect::<Vec<_>>(), [(40, A), (43, B)]);
    assert_eq!(read(json!({ "t": "queue", "queue": 0, "first": 0, "items": [] })), Some(Ask::Songs { number: 0, items: Vec::new() }));
    for (field, bad) in [("queue", json!(-1)), ("queue", json!(null)), ("first", json!(-1)), ("first", json!(null)), ("first", json!(u64::MAX)), ("items", json!({})), ("items", json!(null)), ("items", Value::Array(vec![song(A); SONGS + 1]))] {
        let mut v = sent.clone();
        v[field] = bad;
        assert_eq!(read(v), None, "{field}");
    }
    // Without any it asks for the ones here.
    assert_eq!(read(json!({ "t": "queue" })), Some(Ask::Queue));
}

#[test]
fn a_phones_answers_are_read() {
    assert_eq!(read(json!({ "t": "ok", "n": 3 })), Some(Ask::Done { n: 3 }));
    assert_eq!(read(json!({ "t": "ok" })), None);
    assert_eq!(read(json!({ "t": "no", "n": 3, "code": "moved" })), Some(Ask::Refused { n: Some(3), code: "moved".into() }));
    assert_eq!(read(json!({ "t": "no" })), Some(Ask::Refused { n: None, code: String::new() }));
    // Fit to be shown or logged, whatever it is.
    let Some(Ask::Refused { n: Some(3), code }) = read(json!({ "t": "no", "n": 3, "code": format!("a\n\u{202e}{}", "b".repeat(5000)) })) else { panic!("not read") };
    assert!(code.starts_with("ab") && code.len() == 40, "{code}");

    let sent = json!({ "t": "give", "re": 8, "items": [song(A), song(B)], "index": 1, "pos": 61000, "playing": true, "repeat": "off" });
    let give = Give { items: vec![track(song(A)).unwrap(), track(song(B)).unwrap()], index: 1, pos: Duration::from_secs(61), playing: true, repeat: RepeatMode::Off, order: None };
    assert_eq!(read(sent.clone()), Some(Ask::Given { re: 8, give: Box::new(give.clone()) }));
    // One that can't be read is answered for, so nobody waits for it.
    let mut bad = sent.clone();
    bad["index"] = 2.into();
    assert_eq!(read(bad), Some(Ask::Refused { n: Some(8), code: "bad".into() }));
    // With a number of its own it's the phone handing it over.
    let mut own = sent.clone();
    own["n"] = 4.into();
    assert_eq!(read(own), Some(Ask::Give { n: 4, give: Box::new(give) }));
    let mut neither = sent;
    neither.as_object_mut().unwrap().remove("re");
    assert_eq!(read(neither), None);
}

#[test]
fn a_phone_thats_not_controlled_only_asks() {
    let before = Caps { control: false, ..all() };
    let heard = |v: Value| match v {
        Value::Object(said) => ask(said, &before),
        _ => None,
    };
    for v in [
        json!({ "t": "state", "track": song(A), "index": 0, "count": 1, "playing": true }),
        json!({ "t": "tick", "pos": 1 }),
        json!({ "t": "ok", "n": 1 }),
        json!({ "t": "no", "n": 1, "code": "empty" }),
        json!({ "t": "give", "re": 1, "items": [song(A)], "index": 0, "pos": 0, "playing": true, "repeat": "off" }),
    ] {
        assert!(read(v.clone()).is_some(), "{v}");
        assert_eq!(heard(v.clone()), None, "{v}");
    }
    // What it asked for before means what it did.
    assert_eq!(heard(json!({ "t": "queue", "queue": 1, "first": 0, "items": [] })), Some(Ask::Queue));
    assert_eq!(heard(json!({ "t": "cmd", "n": 1, "k": "pause", "moved": true })), Some(Ask::Cmd { n: 1, cmd: Cmd::Pause { moved: false } }));
}

#[test]
fn a_queue_handed_over_is_read_without_what_isnt_a_song() {
    let give = |v: Value| match read(v) {
        Some(Ask::Give { n: 4, give }) => Some(*give),
        Some(Ask::Bad { n: 4 }) => None,
        other => panic!("{other:?}"),
    };
    let sent = json!({
        "t": "give", "n": 4, "items": [song(A), song("local:/sdcard/x.mp3"), song(B), song(C)], "index": 2, "pos": 61000,
        "playing": true, "repeat": "all", "order": [C, B, "zzzzzzzzzzz", A], "title": "Road trip",
    });
    let got = give(sent.clone()).unwrap();
    assert_eq!(got.items.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), [A, B, C]);
    assert_eq!((got.index, got.pos, got.playing, got.repeat), (1, Duration::from_secs(61), true, RepeatMode::All));
    assert_eq!(got.order, Some(vec![C.to_owned(), B.to_owned(), A.to_owned()]));
    for (field, bad) in [("index", json!(1)), ("index", json!(4)), ("items", json!([])), ("items", json!(null)), ("pos", json!(null)), ("playing", json!(1)), ("repeat", json!(true)), ("order", json!("a"))] {
        let mut v = sent.clone();
        v[field] = bad;
        assert_eq!(give(v), None, "{field}");
    }
    let mut v = sent.clone();
    v["items"] = Value::Array(vec![song(A); SONGS + 1]);
    assert_eq!(give(v), None);
    let mut v = sent;
    v.as_object_mut().unwrap().remove("order");
    assert_eq!(give(v).unwrap().order, None);
}

#[test]
fn only_items_there_can_be_are_kept_the_same() {
    for (kind, good, bad) in [
        (Kind::Sound, &["eq", "normalize"][..], &["eq_other", "volume", ""][..]),
        (Kind::Hidden, &["s:dQw4w9WgXcQ", "a:UCabc-_1"][..], &["dQw4w9WgXcQ", "s:short", "a:", "a:x y", "b:dQw4w9WgXcQ"][..]),
        (Kind::Settings, &["gapless", "crossfade_secs", "hide_explicit"][..], &["volume", "crossfade_style", "eq", ""][..]),
        (Kind::Sources, &["0123456789abcdef", "order"][..], &["0123456789ABCDEF", "https://x", ""][..]),
    ] {
        for id in good {
            assert!(valid_item(kind, id), "{kind:?} {id}");
        }
        for id in bad {
            assert!(!valid_item(kind, id), "{kind:?} {id}");
        }
    }
}

#[test]
fn what_was_put_is_read_item_by_item() {
    let got = read(json!({ "t": "put", "kind": "hidden", "items": [
        { "id": "s:dQw4w9WgXcQ", "at": 5, "data": { "title": "Song" } },
        { "id": "a:UC1", "at": 6, "del": true, "data": 1 },
        { "id": "a:UC2", "at": 6 },
        { "id": "a:UC3", "data": {} },
        { "id": "a:UC4", "at": -6, "data": {} },
        { "id": "../UC4", "at": 6, "data": {} },
        7,
    ] }));
    let items = vec![
        Item { id: "s:dQw4w9WgXcQ".into(), at: 5.into(), data: Some(json!({ "title": "Song" })) },
        Item { id: "a:UC1".into(), at: 6.into(), data: None },
    ];
    assert_eq!(got, Some(Ask::Put { kind: Kind::Hidden, items }));
    assert_eq!(read(json!({ "t": "get", "kind": "sound", "ids": ["eq", 5, "volume"] })), Some(Ask::Get { kind: Kind::Sound, ids: vec!["eq".into()] }));
    assert_eq!(read(json!({ "t": "get", "kind": "passwords", "ids": ["eq"] })), None);
}

#[test]
fn the_name_of_a_device_is_cut_and_cleaned() {
    assert_eq!(shown_name("  Pixel\u{202e} 9\n "), "Pixel 9");
    assert_eq!(shown_name(&"x".repeat(99)).len(), 40);
    assert!(!computer_name().is_empty());
}

#[test]
fn allowed_peers_include_tailscale_cgnat() {
    for ip in ["192.168.1.2", "10.0.0.3", "127.0.0.1", "169.254.2.1", "100.64.0.1", "100.127.255.254"] {
        assert!(allowed_peer(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["8.8.8.8", "100.128.0.1"] {
        assert!(!allowed_peer(ip.parse().unwrap()), "{ip}");
    }
}

#[test]
fn relay_urls_are_normalized_and_ids_are_grouped() {
    assert_eq!(normalize_relay_url(" https://relay.example.com/ ").as_deref(), Some("wss://relay.example.com"));
    assert_eq!(normalize_relay_url("http://localhost:8080/").as_deref(), Some("ws://localhost:8080"));
    assert_eq!(normalize_relay_url("relay.example.com:443").as_deref(), Some("wss://relay.example.com:443"));
    assert_eq!(normalize_relay_url("HTTPS://relay.example.com///").as_deref(), Some("wss://relay.example.com"));
    assert_eq!(normalize_relay_url("relay.example.com///").as_deref(), Some("wss://relay.example.com"));
    for bad in ["", "wss://", "wss://relay.example.com/a b", "ws://relay.example.com\n", "ftp://relay.example.com", "https://user:pass@relay.example.com", "wss://relay.example.com/path?token=x", "wss://relay.example.com/path#fragment"] {
        assert_eq!(normalize_relay_url(bad), None, "{bad:?}");
    }
    assert_eq!(format_desktop_id(DESKTOP), "8899-aabb-ccdd-eeff");
}

#[tokio::test]
async fn relay_pairs_and_carries_encrypted_sessions() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let relay_task = tokio::spawn(async move {
        let mut desktop = None;
        while desktop.is_none() {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = accept_async(tcp).await.unwrap();
            ws.send(Message::Text(json!({"t":"welcome","id":DESKTOP}).to_string().into())).await.unwrap();
            desktop = Some(ws);
        }
        let mut desktop = desktop.unwrap();
        desktop.send(Message::Text(json!({"t":"open","sid":17}).to_string().into())).await.unwrap();
        let (tcp, _) = listener.accept().await.unwrap();
        let mut phone = accept_async(tcp).await.unwrap();
        phone.send(Message::Text(json!({"t":"ready","sid":17}).to_string().into())).await.unwrap();
        loop {
            tokio::select! {
                msg = phone.next() => match msg {
                    Some(Ok(Message::Binary(bytes))) => { let mut frame = 17u32.to_be_bytes().to_vec(); frame.extend_from_slice(&bytes); if desktop.send(Message::Binary(frame.into())).await.is_err() { break; } }
                    _ => break,
                },
                msg = desktop.next() => match msg {
                    Some(Ok(Message::Binary(bytes))) if bytes.len() >= 4 => { if phone.send(Message::Binary(bytes[4..].to_vec().into())).await.is_err() { break; } }
                    Some(Ok(Message::Text(text))) if serde_json::from_str::<Value>(&text).ok().is_some_and(|v| v["t"] == "close" && v["sid"] == 17) => { phone.send(Message::Text(text)).await.unwrap(); break; }
                    Some(Ok(Message::Text(text))) if text == "ping" => {},
                    Some(Ok(_)) => {},
                    _ => break,
                }
            }
        }
        let (tcp, _) = listener.accept().await.unwrap();
        let mut phone = accept_async(tcp).await.unwrap();
        desktop.send(Message::Text(json!({"t":"open","sid":18}).to_string().into())).await.unwrap();
        phone.send(Message::Text(json!({"t":"ready","sid":18}).to_string().into())).await.unwrap();
        loop {
            tokio::select! {
                msg = phone.next() => match msg {
                    Some(Ok(Message::Binary(bytes))) => { let mut frame = 18u32.to_be_bytes().to_vec(); frame.extend_from_slice(&bytes); if desktop.send(Message::Binary(frame.into())).await.is_err() { break; } }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {},
                },
                msg = desktop.next() => match msg {
                    Some(Ok(Message::Binary(bytes))) if bytes.len() >= 4 => { if phone.send(Message::Binary(bytes[4..].to_vec().into())).await.is_err() { break; } }
                    Some(Ok(Message::Text(text))) if text == "ping" => {},
                    Some(Ok(_)) => {},
                    _ => break,
                }
            }
        }
    });
    let (events, event_rx) = unbounded();
    let shared = shared(None, events);
    *lock(&shared.code) = Some(Code { digits: CODE.to_owned(), until: Some(Instant::now() + CODE_FOR), tries: 0, serial: serial() });
    let (relay_tx, relay_rx) = watch::channel(Some(format!("ws://{addr}")));
    let relay_run = tokio::spawn(relay::run_relay(shared.clone(), Arc::new(Semaphore::new(CONNECTIONS)), Arc::new(Semaphore::new(UNPROVEN)), relay_rx));
    tokio::time::timeout(Duration::from_secs(5), async { while *lock(&shared.relay_status) != RelayStatus::Connected { tokio::task::yield_now().await; } }).await.unwrap();

    type PhoneWs = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;
    async fn receive_json(phone: &mut PhoneWs, buffer: &mut Vec<u8>) -> Value {
        loop {
            if buffer.len() >= 4 {
                let len = u32::from_be_bytes(buffer[..4].try_into().unwrap()) as usize;
                if buffer.len() >= 4 + len {
                    let payload = buffer.drain(..4 + len).skip(4).collect::<Vec<_>>();
                    return serde_json::from_slice(&payload).unwrap();
                }
            }
            if let Some(Ok(Message::Binary(bytes))) = phone.next().await { buffer.extend_from_slice(&bytes); }
        }
    }
    async fn receive_preamble(phone: &mut PhoneWs, buffer: &mut Vec<u8>) {
        while buffer.len() < PREAMBLE.len() {
            if let Some(Ok(Message::Binary(bytes))) = phone.next().await { buffer.extend_from_slice(&bytes); }
        }
        assert_eq!(buffer.drain(..PREAMBLE.len()).collect::<Vec<_>>(), PREAMBLE);
    }

    let (mut phone, _) = connect_async(format!("ws://{addr}/phone")).await.unwrap();
    let ready: Value = serde_json::from_str(phone.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(ready, json!({"t":"ready","sid":17}));
    phone.send(Message::Binary(PREAMBLE.to_vec().into())).await.unwrap();
    let mut buffer = Vec::new();
    async fn send_json(phone: &mut PhoneWs, v: Value) { phone.send(Message::Binary(frame(&v.to_string()).into())).await.unwrap(); }
    let srp = Srp::new(CODE, &[0x31; 16], &[0x42; 32]);
    send_json(&mut phone, json!({"t":"pair","v":1,"id":PHONE,"name":"Pocket","salt":BASE64.encode(&srp.salt),"B":BASE64.encode(&srp.b_pub)})).await;
    receive_preamble(&mut phone, &mut buffer).await;
    let said = receive_json(&mut phone, &mut buffer).await;
    let (m1, m2, _) = srp.meet(&BASE64.decode(said["A"].as_str().unwrap()).unwrap());
    assert_eq!(BASE64.decode(said["M1"].as_str().unwrap()).unwrap(), m1);
    send_json(&mut phone, json!({"t":"pair","M2":BASE64.encode(m2)})).await;
    assert_eq!(receive_json(&mut phone, &mut buffer).await, json!({"t":"pair","ok":true}));
    assert!(matches!(event_rx.try_recv(), Ok(Event::Paired { name }) if name == "Pocket"));
    assert_eq!(lock(&shared.phones).len(), 1);
    let key = BASE64.decode(&lock(&shared.phones)[0].key).unwrap();

    let closed: Value = serde_json::from_str(phone.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(closed, json!({"t":"close","sid":17}));
    drop(phone);
    let (mut phone, _) = connect_async(format!("ws://{addr}/phone")).await.unwrap();
    let ready: Value = serde_json::from_str(phone.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(ready, json!({"t":"ready","sid":18}));
    phone.send(Message::Binary(PREAMBLE.to_vec().into())).await.unwrap();
    let mut buffer = Vec::new();
    let r = [0x55; 32];
    let ours = Start { n: vec![0x33; 32], e: half(&r) };
    send_json(&mut phone, json!({"t":"open","v":1,"id":PHONE,"n":BASE64.encode(&ours.n),"e":BASE64.encode(&ours.e)})).await;
    receive_preamble(&mut phone, &mut buffer).await;
    let said = receive_json(&mut phone, &mut buffer).await;
    let theirs = Start { n: BASE64.decode(said["n"].as_str().unwrap()).unwrap(), e: BASE64.decode(said["e"].as_str().unwrap()).unwrap() };
    let (p2d, d2p) = session_keys(&key, &meet(&r, &theirs.e).unwrap(), &ours, &theirs);
    let mut cipher = Cipher::with(p2d, d2p);
    let hello = cipher.seal(&frame(&json!({"t":"hello","app":"phone","ver":"1","name":"Pocket","now":1,"caps":["remote","play","control"],"mood":"good"}).to_string()));
    phone.send(Message::Binary(hello.into())).await.unwrap();
    let opened = tokio::time::timeout(Duration::from_secs(5), async { loop { if let Ok(Event::Open { .. }) = event_rx.try_recv() { break; } tokio::task::yield_now().await; } }).await;
    assert!(opened.is_ok());
    let sealed = cipher.seal(&frame(&json!({"t":"cmd","n":1,"k":"play"}).to_string()));
    phone.send(Message::Binary(sealed.into())).await.unwrap();
    let sealed = cipher.seal(&frame(&json!({"t":"queue"}).to_string()));
    phone.send(Message::Binary(sealed.into())).await.unwrap();
    let mut asks = Vec::new();
    while asks.len() < 2 {
        if let Ok(Event::Asked { ask, .. }) = event_rx.try_recv() { asks.push(ask); } else { tokio::task::yield_now().await; }
    }
    assert!(asks.iter().any(|a| matches!(a, Ask::Cmd { cmd: Cmd::Play, .. })));
    assert!(asks.iter().any(|a| matches!(a, Ask::Queue)));
    relay_tx.send(None).unwrap();
    relay_run.abort();
    relay_task.abort();
}
