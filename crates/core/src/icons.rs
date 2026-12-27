//! A website's own icon, found the way browsers do, for the home screen.

use crate::http;
use base64::{engine::general_purpose::STANDARD, Engine};
use regex::Regex;
use std::{
    fs,
    path::Path,
    sync::LazyLock,
    time::{Duration, SystemTime},
};
use url::Url;

const KEEP: Duration = Duration::from_secs(30 * 24 * 3600);
/// Sites without an icon are asked again sooner.
const KEEP_NONE: Duration = Duration::from_secs(24 * 3600);
const MAX_ICON: u64 = 600_000;
const MAX_PICTURE: u64 = 5 << 20;
const MOST_PICTURES: usize = 800;
const HEADERS: &[(&str, &str)] = &[("accept", "text/html,image/*,*/*;q=0.8"), ("accept-language", "ckb,ku,ar,en;q=0.6")];

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<link\b[^>]{1,1500}>").unwrap());
static ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)\b(rel|href|sizes)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#).unwrap());

/// The icon as a `data:` address, or `None` if the site has none.
pub fn icon(page: &str, cache: &Path) -> Option<String> {
    let page = Url::parse(page).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let name: String = page.host_str()?.chars().map(|c| if c.is_alphanumeric() || c == '.' { c } else { '_' }).collect();
    let file = cache.join(name);
    if let Ok(meta) = fs::metadata(&file) {
        let limit = if meta.len() == 0 { KEEP_NONE } else { KEEP };
        let age = meta.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).unwrap_or_default();
        if age < limit {
            return fs::read(&file).ok().and_then(|b| to_data(&b));
        }
    }
    let found = find(&page);
    // Being offline is not the same as having no icon, so it is not remembered.
    if let Some(bytes) = &found {
        let _ = fs::create_dir_all(cache);
        let _ = fs::write(&file, bytes.as_deref().unwrap_or_default());
    }
    found.flatten().and_then(|b| to_data(&b))
}

/// A film's picture as a `data:` address. `page` is where it was seen, because
/// many sites only hand out pictures to their own pages.
pub fn picture(url: &str, page: &str, cache: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let url = Url::parse(url).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let name: String = Sha256::digest(url.as_str()).iter().take(16).map(|b| format!("{b:02x}")).collect();
    let file = cache.join(name);
    if let Ok(bytes) = fs::read(&file) {
        return to_data(&bytes);
    }
    let page = Url::parse(page).ok().filter(|p| matches!(p.scheme(), "http" | "https"));
    let mut headers = HEADERS.to_vec();
    if let Some(p) = &page {
        headers.push(("referer", p.as_str()));
    }
    let bytes = http::get_within(url.as_str(), &headers, MAX_PICTURE, Duration::from_secs(20)).ok().filter(|b| kind(b).is_some())?;
    let _ = fs::create_dir_all(cache);
    let _ = fs::write(&file, &bytes);
    make_room(cache);
    to_data(&bytes)
}

/// Pictures from searches pile up, so the oldest go once there are many.
fn make_room(cache: &Path) {
    let Ok(dir) = fs::read_dir(cache) else { return };
    let mut files: Vec<_> = dir.flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    if files.len() > MOST_PICTURES {
        files.sort();
        files.iter().take(files.len() - MOST_PICTURES * 3 / 4).for_each(|f| drop(fs::remove_file(&f.1)));
    }
}

/// `None` when the site could not be reached at all.
fn find(page: &Url) -> Option<Option<Vec<u8>>> {
    let home = page.join("/").ok()?;
    let mut reached = false;
    for address in [&home, page] {
        let Ok(html) = http::get_bytes(address.as_str(), HEADERS, 3 << 20) else { continue };
        reached = true;
        for link in candidates(&String::from_utf8_lossy(&html), address) {
            if let Some(i) = load(&link) {
                return Some(Some(i));
            }
        }
        if home == *page {
            break;
        }
    }
    let plain = ["/apple-touch-icon.png", "/favicon.ico"].iter().find_map(|p| load(&home.join(p).ok()?));
    if plain.is_some() || reached { Some(plain) } else { None }
}

fn load(url: &Url) -> Option<Vec<u8>> {
    http::get_bytes(url.as_str(), HEADERS, MAX_ICON).ok().filter(|b| kind(b).is_some())
}

/// Icon addresses from the page's `<link>` tags, the sharpest first.
fn candidates(html: &str, base: &Url) -> Vec<Url> {
    let mut found: Vec<(i32, Url)> = LINK
        .find_iter(html)
        .filter_map(|tag| {
            let (mut rel, mut href, mut size) = (String::new(), String::new(), 0);
            for a in ATTR.captures_iter(tag.as_str()) {
                let v = a.get(2).or(a.get(3)).or(a.get(4)).map_or("", |m| m.as_str()).trim();
                match a[1].to_lowercase().as_str() {
                    "rel" => rel = v.to_lowercase(),
                    "href" => href = v.replace("&amp;", "&"),
                    _ => size = v.split(['x', 'X']).next().and_then(|n| n.trim().parse().ok()).unwrap_or(0),
                }
            }
            if href.is_empty() || !rel.contains("icon") || rel.contains("mask") {
                return None;
            }
            let guess = match () {
                _ if size > 0 => size,
                _ if rel.contains("apple") => 180,
                _ if href.to_lowercase().contains(".svg") => 170,
                _ => 32,
            };
            // Beyond about 200 pixels a bigger picture only costs time.
            let score = if guess > 512 { 100 } else { guess.min(200) };
            Some((-score, base.join(&href).ok()?))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().map(|f| f.1).filter(|u| matches!(u.scheme(), "http" | "https")).take(4).collect()
}

/// Goes by content, because servers often send an error page as an "icon".
fn kind(b: &[u8]) -> Option<&'static str> {
    let text = || String::from_utf8_lossy(&b[..b.len().min(600)]).to_lowercase();
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => Some("image/avif"),
        [0, 0, 1, 0, n, ..] if *n > 0 => Some("image/x-icon"),
        _ if text().contains("<svg") && !text().contains("<html") => Some("image/svg+xml"),
        _ => None,
    }
}

fn to_data(b: &[u8]) -> Option<String> {
    Some(format!("data:{};base64,{}", kind(b)?, STANDARD.encode(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::tests::serve;

    #[test]
    fn prefers_sharp_icons() {
        let base = Url::parse("https://a.example/x/").unwrap();
        let html = r#"<link rel="stylesheet" href="a.css"><LINK REL='shortcut icon' HREF=/f.ico>
            <link rel="icon" type="image/png" sizes="192x192" href="i192.png?a=1&amp;b=2"><link rel="mask-icon" href="m.svg">
            <link rel="apple-touch-icon" href="//cdn.example/t.png"><link href="javascript:1" rel="icon">"#;
        let got: Vec<String> = candidates(html, &base).iter().map(Url::to_string).collect();
        assert_eq!(got, ["https://a.example/x/i192.png?a=1&b=2", "https://cdn.example/t.png", "https://a.example/f.ico"]);
    }

    #[test]
    fn skips_error_pages_and_remembers() {
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let at = serve(move |path, _| {
            let body: Vec<u8> = match path {
                "/" => b"<link rel=icon sizes=180x180 href=/gone.png><link rel=icon href=/ok.png>".to_vec(),
                "/gone.png" => b"<html>not found</html>".to_vec(),
                _ => png.clone(),
            };
            [format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len()).into_bytes(), body].concat()
        });
        let dir = std::env::temp_dir().join(format!("np-icons-{}", std::process::id()));
        let first = icon(&format!("{at}/watch"), &dir).unwrap();
        assert!(first.starts_with("data:image/png;base64,"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(icon(&at, &dir).unwrap(), first);
        assert_eq!(icon("file:///etc/passwd", &dir), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn knows_pictures_by_content() {
        assert_eq!(kind(b"<?xml version=\"1.0\"?><svg xmlns="), Some("image/svg+xml"));
        assert_eq!(kind(b"<!doctype html><html><svg>"), None);
        assert_eq!(kind(b""), None);
    }
}
