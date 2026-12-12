//! Lightweight HTTP client singleton (rustls-tls) matching desktop `crate::proxy`.

use std::sync::OnceLock;
use std::time::Duration;

pub const CONNECT: Duration = Duration::from_secs(10);

static HTTP: OnceLock<reqwest::Client> = OnceLock::new();

#[derive(Clone, Copy, Default)]
pub struct ActiveProxy;

impl ActiveProxy {
    pub fn resolve(&self) -> Option<&'static str> {
        None
    }
}

pub fn active() -> ActiveProxy {
    ActiveProxy
}

pub fn can_switch_exit() -> bool {
    false
}

pub async fn new_circuit(_available: impl AsyncFn(&reqwest::Client) -> bool) -> bool {
    false
}

pub fn http() -> reqwest::Client {
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("rustls reqwest client")
    })
    .clone()
}
