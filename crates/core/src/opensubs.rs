//! Subtitle search on OpenSubtitles.com, with the user's own free API key.

use crate::{http, subs, subs::Cue, Error, Result};
use serde::Serialize;
use serde_json::{json, Value};

const API: &str = "https://api.opensubtitles.com/api/v1";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub file_id: u64,
    pub title: String,
    pub release: String,
    pub language: String,
    pub downloads: u64,
}

pub fn search(key: &str, query: &str) -> Result<Vec<Found>> {
    let key = require(key)?;
    let url = url::Url::parse_with_params(
        &format!("{API}/subtitles"),
        // The API redirects unless parameters are lowercase and sorted by name.
        [("languages", "en,ku"), ("query", &query.trim().to_lowercase())],
    )
    .map_err(|e| Error::Network(e.to_string()))?;
    let body = http::get_bytes(url.as_str(), &[("Api-Key", key), ("Accept", "application/json")], 4 << 20)?;
    let v: Value = serde_json::from_slice(&body).map_err(|e| Error::Network(e.to_string()))?;
    Ok(read_results(&v))
}

fn read_results(v: &Value) -> Vec<Found> {
    let mut out: Vec<Found> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let a = &d["attributes"];
            let f = &a["feature_details"];
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let mut title = text(&f["movie_name"]);
            if title.is_empty() {
                title = text(&f["title"]);
            }
            Some(Found {
                file_id: a["files"].get(0)?["file_id"].as_u64()?,
                title,
                release: text(&a["release"]),
                language: text(&a["language"]),
                downloads: a["download_count"].as_u64().unwrap_or(0),
            })
        })
        .collect();
    // Kurdish first, then the most used.
    out.sort_by_key(|f| (f.language != "ku", std::cmp::Reverse(f.downloads)));
    out.truncate(40);
    out
}

pub fn download(key: &str, file_id: u64) -> Result<Vec<Cue>> {
    let key = require(key)?;
    let answer = http::post_json(
        &format!("{API}/download"),
        &[("Api-Key", key), ("Accept", "application/json")],
        &json!({ "file_id": file_id }),
    )?;
    let link = answer["link"].as_str().ok_or_else(|| Error::Subtitle("no download link".into()))?;
    subs::parse_bytes(&http::get_bytes(link, &[], 8 << 20)?)
}

fn require(key: &str) -> Result<&str> {
    let key = key.trim();
    if key.is_empty() { Err(Error::MissingKey) } else { Ok(key) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_kurdish_first_and_skips_entries_without_a_file() {
        let v = json!({ "data": [
            { "attributes": { "language": "en", "release": "A.1080p", "download_count": 900,
              "feature_details": { "movie_name": "2010 - A" }, "files": [{ "file_id": 1 }] } },
            { "attributes": { "language": "ku", "download_count": 3,
              "feature_details": { "title": "A" }, "files": [{ "file_id": 2 }] } },
            { "attributes": { "language": "en", "files": [] } },
        ]});
        let r = read_results(&v);
        assert_eq!(r.iter().map(|f| f.file_id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(r[1].title, "2010 - A");
        assert!(read_results(&json!({})).is_empty());
    }

    #[test]
    fn needs_a_key() {
        assert_eq!(search("", "x").unwrap_err().code(), "missingKey");
    }
}
