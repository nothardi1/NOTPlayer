//! The home screen's list of sites. It lives in the project's repository and is
//! edited on the admin page, so new sites reach everyone without a new version.

use crate::{http, Error, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const LIST: &str = "https://raw.githubusercontent.com/nothardi1/NOTPlayer/main/data/sites.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub sections: Vec<Section>,
    /// The server that translates for everyone, if the owner has set one up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    #[serde(default)]
    pub sites: Vec<Site>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The address of its search page with `{}` for the words, where the app cannot find that by itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search: String,
    /// Shortcuts to parts of the site.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub title: String,
    pub url: String,
}

/// The list from the last time there was a connection.
pub fn saved(file: &Path) -> Option<List> {
    read(&fs::read(file).ok()?).ok()
}

/// Loads the current list and keeps a copy in `file`.
pub fn load(address: &str, file: &Path) -> Result<List> {
    let body = http::get_bytes(address, &[], 1 << 20)?;
    let list = read(&body)?;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(file, body)?;
    Ok(list)
}

/// A mistake in one entry only costs that entry, never the whole home screen.
fn read(body: &[u8]) -> Result<List> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|e| Error::List(e.to_string()))?;
    let sections = v["sections"].as_array().ok_or_else(|| Error::List("no sections".into()))?;
    let sections = sections
        .iter()
        .take(40)
        .filter_map(|s| {
            let title = text(&s["title"], 60)?;
            let sites: Vec<Site> = s["sites"].as_array()?.iter().take(300).filter_map(site).collect();
            (!sites.is_empty()).then_some(Section { title, sites })
        })
        .collect();
    let translator = address(&v["translator"]).filter(|a| a.starts_with("https://")).map(|a| a.trim_end_matches('/').to_owned());
    Ok(List { sections, translator })
}

fn site(v: &serde_json::Value) -> Option<Site> {
    let parts = v["parts"].as_array().map(Vec::as_slice).unwrap_or_default();
    Some(Site {
        title: text(&v["title"], 60)?,
        url: address(&v["url"])?,
        about: text(&v["about"], 160).unwrap_or_default(),
        search: text(&v["search"], 400).filter(|s| s.contains("{}") && address(&v["search"]).is_some()).unwrap_or_default(),
        parts: parts
            .iter()
            .take(12)
            .filter_map(|p| Some(Part { title: text(&p["title"], 40)?, url: address(&p["url"])? }))
            .collect(),
    })
}

fn text(v: &serde_json::Value, max: usize) -> Option<String> {
    let t: String = v.as_str()?.trim().chars().take(max).collect();
    (!t.is_empty()).then_some(t)
}

fn address(v: &serde_json::Value) -> Option<String> {
    let url = url::Url::parse(v.as_str()?.trim()).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host_str().is_some()).then(|| url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_list_is_complete() {
        let raw = include_bytes!("../../../ui/src/lib/built-in.json");
        let v: serde_json::Value = serde_json::from_slice(raw).unwrap();
        let count = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|s| s["sites"].as_array().unwrap().len()).sum::<usize>();
        let list = read(raw).unwrap();
        assert_eq!(list.sections.iter().map(|s| s.sites.len()).sum::<usize>(), count(&v["sections"]));
    }

    #[test]
    fn bad_entries_are_left_out() {
        let list = read(
            r#"{"sections":[
                {"title":" A ","sites":[
                    {"title":"ok","url":"https://a.example/x","search":"https://a.example/?q={}","parts":[{"title":"p","url":"javascript:alert(1)"},{"title":"q","url":"https://a.example/q"}]},
                    {"title":"file","url":"file:///etc/passwd"}, {"title":"","url":"https://b.example"}, {"url":3}, 7]},
                {"title":"empty","sites":[]}, {"sites":[{"title":"x","url":"https://c.example"}]}]}"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(list.sections.len(), 1);
        assert_eq!(list.sections[0].title, "A");
        assert_eq!(list.sections[0].sites.len(), 1);
        assert_eq!(list.sections[0].sites[0].parts, [Part { title: "q".into(), url: "https://a.example/q".into() }]);
        assert_eq!(list.sections[0].sites[0].search, "https://a.example/?q={}");
        assert_eq!(list.translator, None);
        let with = |a: &str| read(format!(r#"{{"sections":[],"translator":"{a}"}}"#).as_bytes()).unwrap().translator;
        assert_eq!(with("https://t.example.workers.dev/").as_deref(), Some("https://t.example.workers.dev"));
        assert_eq!(with("http://t.example"), None);
        assert!(read(b"<html>").is_err());
        assert!(read(b"{}").is_err());
    }

    #[test]
    fn a_bad_download_keeps_the_saved_list() {
        let good = r#"{"sections":[{"title":"A","sites":[{"title":"x","url":"https://x.example/"}]}]}"#;
        let at = crate::http::tests::serve(move |path, _| {
            let body = if path == "/good" { good } else { "oops" };
            format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).into_bytes()
        });
        let file = std::env::temp_dir().join(format!("np-sites-{}/sites.json", std::process::id()));
        assert!(saved(&file).is_none());
        let first = load(&format!("{at}/good"), &file).unwrap();
        assert!(load(&format!("{at}/bad"), &file).is_err());
        assert_eq!(saved(&file), Some(first));
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }
}
