//! Finds and downloads new versions from the project's GitHub releases.

use crate::{http, Error, Result};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const REPO: &str = "nothardi1/NOTPlayer";

/// The file each system installs. The release job uses the same names.
pub const FILE: &str = if cfg!(target_os = "android") { "NOTPlayer.apk" } else { "NOTPlayer-Setup.exe" };

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub size: u64,
    #[serde(skip)]
    url: String,
    #[serde(skip)]
    sha256: String,
}

/// Where to ask for the newest release, and where its files have to be. Only a
/// build made for tests/device.py has another place, set while it is compiled.
fn places() -> (String, String) {
    match option_env!("NP_TEST_UPDATES") {
        Some(at) => (format!("{at}/latest.json"), format!("{at}/")),
        None => (format!("https://api.github.com/repos/{REPO}/releases/latest"), format!("https://github.com/{REPO}/releases/download/")),
    }
}

/// The newest release, if it is newer than `current`.
pub fn check(current: &str) -> Result<Option<Release>> {
    let url = places().0;
    match http::get_bytes(&url, &[("accept", "application/vnd.github+json")], 2 << 20) {
        Ok(body) => {
            let v = serde_json::from_slice(&body).map_err(|e| Error::Network(e.to_string()))?;
            Ok(read(&v, current, FILE))
        }
        Err(Error::Status { status: 404, .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

fn read(v: &Value, current: &str, file: &str) -> Option<Release> {
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_owned();
    if number(&version)? <= number(current)? {
        return None;
    }
    let asset = v["assets"].as_array()?.iter().find(|a| a["name"] == file)?;
    let url = asset["browser_download_url"].as_str()?.to_owned();
    // Only files of this project, and only with a checksum to compare against.
    if !url.starts_with(&places().1) {
        return None;
    }
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let notes = v["body"].as_str().unwrap_or_default().trim().to_owned();
    Some(Release { version, notes, size: asset["size"].as_u64()?, url, sha256 })
}

fn number(v: &str) -> Option<[u32; 3]> {
    let mut parts = v.split('-').next()?.split('.').map(|p| p.parse::<u32>());
    Some([parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?])
}

/// Downloads a release and checks it against GitHub's checksum.
pub fn download(r: &Release, dir: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    let _ = fs::create_dir_all(dir);
    let folder = dir.join(&r.version);
    // Files of older updates are no longer needed.
    for old in fs::read_dir(dir)?.flatten().filter(|e| e.path() != folder) {
        let _ = fs::remove_dir_all(old.path());
    }
    fs::create_dir_all(&folder)?;
    let file = folder.join(FILE);
    http::download(&r.url, &file, progress)?;
    if checksum(&file)? != r.sha256 {
        let _ = fs::remove_file(&file);
        return Err(Error::Damaged);
    }
    Ok(file)
}

fn checksum(file: &Path) -> Result<String> {
    let mut f = fs::File::open(file)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&buf[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::tests::serve;
    use serde_json::json;

    fn answer(tag: &str) -> Value {
        json!({ "tag_name": tag, "body": " New \n", "assets": [
            { "name": "NOTPlayer.apk", "size": 1, "browser_download_url": "x", "digest": "sha256:1" },
            { "name": "NOTPlayer-Setup.exe", "size": 9, "digest": "sha256:AB",
              "browser_download_url": format!("https://github.com/{REPO}/releases/download/{tag}/NOTPlayer-Setup.exe") } ] })
    }

    #[test]
    fn only_newer_versions_count() {
        let f = "NOTPlayer-Setup.exe";
        let r = read(&answer("v0.10.0"), "0.9.3", f).unwrap();
        assert_eq!((r.version.as_str(), r.notes.as_str(), r.size, r.sha256.as_str()), ("0.10.0", "New", 9, "ab"));
        assert_eq!(read(&answer("v0.9.3"), "0.9.3", f), None);
        assert_eq!(read(&answer("v0.9.2"), "0.9.3", f), None);
        assert_eq!(read(&answer("nightly"), "0.9.3", f), None);
    }

    #[test]
    fn refuses_foreign_or_unchecked_files() {
        let mut v = answer("v9.0.0");
        assert_eq!(read(&v, "0.1.0", "NOTPlayer.apk"), None, "address outside the project");
        v["assets"][1]["digest"] = Value::Null;
        assert_eq!(read(&v, "0.1.0", "NOTPlayer-Setup.exe"), None, "no checksum");
        assert_eq!(read(&json!({}), "0.1.0", "NOTPlayer.apk"), None);
    }

    #[test]
    fn damaged_downloads_are_thrown_away() {
        let at = serve(|_, _| b"HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\nhello".to_vec());
        let dir = std::env::temp_dir().join(format!("np-up-{}", std::process::id()));
        fs::create_dir_all(dir.join("0.0.1")).unwrap();
        let mut r = Release { version: "1.0.0".into(), notes: String::new(), size: 5, url: at, sha256: "00".into() };
        assert_eq!(download(&r, &dir, &mut |_, _| {}).unwrap_err().code(), "damaged");
        r.sha256 = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into();
        let file = download(&r, &dir, &mut |_, _| {}).unwrap();
        assert_eq!(fs::read(file).unwrap(), b"hello");
        assert!(!dir.join("0.0.1").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
