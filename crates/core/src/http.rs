//! Small blocking HTTP helper. Call it from a worker thread.

use crate::{Error, Result};
use std::time::Duration;

pub const USER_AGENT: &str = concat!("NOTPlayer v", env!("CARGO_PKG_VERSION"));

pub fn init_tls() {
    static TLS: std::sync::Once = std::sync::Once::new();
    // Deprecated only for lacking post-quantum key exchange, which HTTPS does not need yet.
    #[allow(deprecated)]
    TLS.call_once(|| drop(rustls::crypto::ring::default_provider().install_default()));
}

pub fn agent(timeout: Duration) -> ureq::Agent {
    init_tls();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build()
        .into()
}

pub fn get_bytes(url: &str, headers: &[(&str, &str)], max: u64) -> Result<Vec<u8>> {
    let mut req = agent(Duration::from_secs(60)).get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut res = req.call().map_err(net)?;
    let status = res.status().as_u16();
    let body = res.body_mut().with_config().limit(max).read_to_vec().map_err(net)?;
    if !(200..300).contains(&status) {
        return Err(status_error(status, &body));
    }
    Ok(body)
}

pub fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &serde_json::Value,
) -> Result<serde_json::Value> {
    let mut req = agent(Duration::from_secs(120)).post(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut res = req.send_json(body).map_err(net)?;
    let status = res.status().as_u16();
    let bytes = res.body_mut().read_to_vec().map_err(net)?;
    if !(200..300).contains(&status) {
        return Err(status_error(status, &bytes));
    }
    serde_json::from_slice(&bytes).map_err(|e| Error::Network(e.to_string()))
}

fn net(e: ureq::Error) -> Error {
    Error::Network(e.to_string())
}

fn status_error(status: u16, body: &[u8]) -> Error {
    let text = String::from_utf8_lossy(body);
    let message = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.pointer("/message"))
                .and_then(|m| m.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| text.chars().take(200).collect());
    Error::Status { status, message }
}
