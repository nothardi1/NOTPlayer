//! Small blocking HTTP helper. Call it from a worker thread.

use crate::{Error, Result};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

pub const USER_AGENT: &str = concat!("NOTPlayer v", env!("CARGO_PKG_VERSION"));

fn init_tls() {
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

/// Downloads a large file and returns its size. A dropped connection leaves a
/// `.part` file behind, and the next call continues from there.
pub fn download(url: &str, file: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<u64> {
    if let Ok(meta) = fs::metadata(file) {
        return Ok(meta.len());
    }
    let part = file.with_extension("part");
    init_tls();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build()
        .into();
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut res = agent.get(url).header("range", format!("bytes={have}-")).call().map_err(net)?;
    let status = res.status().as_u16();
    let resumed = status == 206;
    if !resumed && status != 200 {
        // 416 means the saved part does not match the file any more.
        if status == 416 {
            let _ = fs::remove_file(&part);
        }
        return Err(Error::Status { status, message: format!("could not download {url}") });
    }
    let start = if resumed { have } else { 0 };
    let length = res
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .ok_or_else(|| Error::Network("unknown download size".into()))?;
    let size = start + length;
    let mut out = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
    let mut body = res.body_mut().as_reader();
    let (mut done, mut told) = (start, start);
    let step = (size / 100).clamp(100_000, 2_000_000);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = body.read(&mut buf).map_err(|e| Error::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        if done - told >= step {
            told = done;
            progress(done, size);
        }
    }
    out.sync_all()?;
    drop(out);
    if done != size {
        return Err(Error::Network("the download stopped early".into()));
    }
    fs::rename(&part, file)?;
    progress(size, size);
    Ok(size)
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
    };

    /// A tiny web server that answers each request with what `answer` returns.
    pub(crate) fn serve(answer: impl Fn(&str, Option<u64>) -> Vec<u8> + Send + 'static) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut first, mut range) = (String::new(), None);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) < 3 {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("range: bytes=") {
                        range = v.trim().trim_end_matches('-').parse().ok();
                    }
                }
                let _ = (&s).write_all(&answer(first.split(' ').nth(1).unwrap_or("/"), range));
            }
        });
        at
    }

    #[test]
    fn continues_a_broken_download() {
        let data: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect();
        let full = data.clone();
        let at = serve(move |_, range| {
            let from = range.unwrap_or(0) as usize;
            let code = if from > 0 { "206 Partial Content" } else { "200 OK" };
            let mut out = format!("HTTP/1.1 {code}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", full.len() - from).into_bytes();
            // The first answer breaks off in the middle.
            let to = if from == 0 { 200_000 } else { full.len() };
            out.extend(&full[from..to]);
            out
        });
        let dir = std::env::temp_dir().join(format!("np-dl-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.bin");
        assert!(download(&at, &file, &mut |_, _| {}).is_err());
        assert!(!file.exists());
        assert_eq!(download(&at, &file, &mut |_, _| {}).unwrap(), 300_000);
        assert_eq!(fs::read(&file).unwrap(), data);
        let _ = fs::remove_dir_all(dir);
    }
}
