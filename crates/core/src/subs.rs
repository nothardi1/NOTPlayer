//! Reading, fixing and writing subtitles (SRT, WebVTT, ASS/SSA, and ZIPs of them).

use crate::{Error, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{io::Read, sync::LazyLock};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cue {
    /// Milliseconds from the start of the video.
    pub start: i64,
    pub end: i64,
    pub text: String,
}

static TIMING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"((?:\d+:)?\d{1,2}:\d{1,2}[.,]\d{1,3})\s*-->\s*((?:\d+:)?\d{1,2}:\d{1,2}[.,]\d{1,3})").unwrap()
});
static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^<>\n]{1,80}>|\{\\[^}]*\}").unwrap());
/// Credits and advertising lines that subtitle sites add.
static PROMO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)opensubtitles|addic7ed|yts\.[a-z]{2}|subtitles? (?:by|downloaded)|sync(?:ed)? (?:and|&) correct|https?://|www\.\w").unwrap()
});

/// Reads a subtitle file of unknown format and text encoding.
pub fn parse_bytes(bytes: &[u8]) -> Result<Vec<Cue>> {
    if bytes.starts_with(b"PK\x03\x04") {
        return parse_zip(bytes);
    }
    parse_text(&decode(bytes))
}

pub fn parse_text(text: &str) -> Result<Vec<Cue>> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = if text.contains("[Events]") || text.contains("\nDialogue:") {
        parse_ass(&text)
    } else {
        parse_timed(&text)
    };
    cues.retain(|c| !c.text.is_empty() && c.end > c.start && !PROMO.is_match(&c.text));
    cues.sort_by_key(|c| (c.start, c.end));
    cues.dedup();
    if cues.is_empty() {
        return Err(Error::Subtitle("no timed lines found".into()));
    }
    Ok(cues)
}

fn parse_zip(bytes: &[u8]) -> Result<Vec<Cue>> {
    let bad = |e: zip::result::ZipError| Error::Subtitle(e.to_string());
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(bad)?;
    let mut best: Option<Vec<Cue>> = None;
    for i in 0..zip.len().min(200) {
        let file = zip.by_index(i).map_err(bad)?;
        let name = file.name().to_lowercase();
        if ![".srt", ".vtt", ".ass", ".ssa"].iter().any(|e| name.ends_with(e)) {
            continue;
        }
        let mut data = Vec::new();
        file.take(8 << 20).read_to_end(&mut data)?;
        if let Ok(cues) = parse_text(&decode(&data)) {
            if best.as_ref().is_none_or(|b| cues.len() > b.len()) {
                best = Some(cues);
            }
        }
    }
    best.ok_or_else(|| Error::Subtitle("the ZIP has no subtitle file".into()))
}

/// UTF-8 and UTF-16 are recognised by content. Anything else is treated as
/// Arabic Windows-1256 when it looks like it, otherwise Western Windows-1252.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode(bytes).0.into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    let high = bytes.iter().filter(|b| **b >= 0x80).count();
    let letters = bytes.iter().filter(|b| b.is_ascii_alphabetic()).count();
    let enc = if high > letters { encoding_rs::WINDOWS_1256 } else { encoding_rs::WINDOWS_1252 };
    enc.decode(bytes).0.into_owned()
}

fn parse_timed(text: &str) -> Vec<Cue> {
    let mut cues: Vec<Cue> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let Some(t) = TIMING.captures(lines[i]) else {
            i += 1;
            continue;
        };
        i += 1;
        let mut body = Vec::new();
        while i < lines.len() && !lines[i].trim().is_empty() && !TIMING.is_match(lines[i]) {
            body.push(lines[i]);
            i += 1;
        }
        // Without a blank line in between, the next cue's number ends up here.
        if i < lines.len() && TIMING.is_match(lines[i]) && body.last().is_some_and(|l| l.trim().parse::<u32>().is_ok()) {
            body.pop();
        }
        cues.push(Cue { start: millis(&t[1]), end: millis(&t[2]), text: clean(&body.join("\n")) });
    }
    cues
}

fn parse_ass(text: &str) -> Vec<Cue> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.strip_prefix("Dialogue:")?.splitn(10, ',');
            let start = millis(f.nth(1)?.trim());
            let end = millis(f.next()?.trim());
            let body = f.nth(6)?;
            Some(Cue { start, end, text: clean(&body.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", " ")) })
        })
        .collect()
}

fn clean(s: &str) -> String {
    let s = TAGS.replace_all(s, "");
    let s = s
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&lrm;", "")
        .replace("&rlm;", "")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn millis(s: &str) -> i64 {
    let (clock, frac) = s.split_once(['.', ',']).unwrap_or((s, "0"));
    let secs = clock.split(':').fold(0i64, |acc, p| acc * 60 + p.trim().parse::<i64>().unwrap_or(0));
    let ms = format!("{frac:0<3}")[..3].parse::<i64>().unwrap_or(0);
    secs * 1000 + ms
}

fn stamp(ms: i64, sep: char) -> String {
    let ms = ms.max(0);
    format!("{:02}:{:02}:{:02}{sep}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

pub fn to_srt(cues: &[Cue]) -> String {
    // The byte-order mark makes older players read Kurdish letters correctly.
    let mut out = String::from("\u{feff}");
    for (i, c) in cues.iter().enumerate() {
        out += &format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, stamp(c.start, ','), stamp(c.end, ','), c.text.replace('\n', "\r\n"));
    }
    out
}

pub fn shift(cues: &mut [Cue], by_ms: i64) {
    for c in cues {
        c.start += by_ms;
        c.end += by_ms;
    }
}

/// Unifies the letters that differ between Arabic, Persian and Kurdish
/// keyboards and models, so the text renders the same everywhere.
pub fn tidy_sorani(s: &str) -> String {
    let s = s
        .replace("ه\u{200c}", "ە")
        .replace(['ي', 'ى'], "ی")
        .replace('ك', "ک");
    let chars: Vec<char> = s.trim().chars().collect();
    let arabic = |c: Option<&char>| c.is_some_and(|c| ('\u{0600}'..='\u{06ff}').contains(c));
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let after_arabic = i > 0 && arabic(chars.get(i - 1));
            match c {
                '?' if after_arabic => '؟',
                ',' if after_arabic => '،',
                ';' if after_arabic => '؛',
                c => c,
            }
        })
        .collect()
}

/// Share of letters that are Arabic-script, used to notice that a track is
/// already Kurdish or Arabic and does not need translating from English.
pub fn arabic_share(cues: &[Cue]) -> f32 {
    let (mut ar, mut all) = (0u32, 0u32);
    for c in cues.iter().take(200).flat_map(|c| c.text.chars()).filter(|c| c.is_alphabetic()) {
        all += 1;
        ar += ('\u{0600}'..='\u{06ff}').contains(&c) as u32;
    }
    if all == 0 { 0.0 } else { ar as f32 / all as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SRT: &str = "1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>Hello</i> there.\r\nHow are you?\r\n\r\n2\r\n00:01:00,5 --> 00:01:02,000\r\n{\\an8}Fine.\r\n";

    #[test]
    fn reads_srt() {
        let c = parse_text(SRT).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], Cue { start: 1000, end: 2500, text: "Hello there.\nHow are you?".into() });
        assert_eq!((c[1].start, c[1].text.as_str()), (60_500, "Fine."));
    }

    #[test]
    fn reads_vtt_with_short_times_and_settings() {
        let c = parse_text("WEBVTT\n\nNOTE x\n\nintro\n00:01.000 --> 00:03.000 align:start position:10%\n<c.yellow>Hi &amp; bye</c>\n").unwrap();
        assert_eq!(c, [Cue { start: 1000, end: 3000, text: "Hi & bye".into() }]);
    }

    #[test]
    fn reads_ass_with_commas_in_the_text() {
        let c = parse_text("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,{\\i1}Well, yes\\Nindeed\n").unwrap();
        assert_eq!(c, [Cue { start: 1500, end: 3000, text: "Well, yes\nindeed".into() }]);
    }

    #[test]
    fn survives_missing_blank_lines_and_drops_adverts() {
        let c = parse_text("1\n00:00:01,000 --> 00:00:02,000\nOne\n2\n00:00:03,000 --> 00:00:04,000\nTwo\n\n3\n00:00:05,000 --> 00:00:06,000\nDownloaded from www.example.com\n").unwrap();
        assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
    }

    #[test]
    fn detects_encodings() {
        let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain("سڵاو".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&utf16), "سڵاو");
        assert_eq!(decode(b"caf\xe9 au lait"), "café au lait");
        let (ar, _, _) = encoding_rs::WINDOWS_1256.encode("مرحبا بكم");
        assert_eq!(decode(&ar), "مرحبا بكم");
    }

    #[test]
    fn reads_zip() {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("readme.nfo", o).unwrap();
        z.write_all(b"ad").unwrap();
        z.start_file("Film.EN.srt", o).unwrap();
        z.write_all(SRT.as_bytes()).unwrap();
        assert_eq!(parse_bytes(&z.finish().unwrap().into_inner()).unwrap().len(), 2);
    }

    #[test]
    fn writes_srt_that_reads_back() {
        let mut c = parse_text(SRT).unwrap();
        shift(&mut c, 1500);
        let again = parse_text(&to_srt(&c)).unwrap();
        assert_eq!(again, c);
        assert_eq!(again[0].start, 2500);
    }

    #[test]
    fn tidies_sorani() {
        assert_eq!(tidy_sorani("ئايا تۆ لێره\u{200c}ى, كاكه\u{200c}?"), "ئایا تۆ لێرەی، کاکە؟");
        assert_eq!(tidy_sorani("OK?"), "OK?");
    }

    #[test]
    fn knows_arabic_script_from_english() {
        let c = |t: &str| [Cue { start: 0, end: 1, text: t.into() }];
        assert!(arabic_share(&c("چۆنی باشی")) > 0.9);
        assert!(arabic_share(&c("How are you")) < 0.1);
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        for bad in [&b""[..], b"hello", b"PK\x03\x04broken", b"\xff\xfe\x00"] {
            assert!(parse_bytes(bad).is_err());
        }
    }
}
