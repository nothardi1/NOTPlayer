//! What someone watched, wants to watch, and how long they have been watching.
//! It lives on this device and, for those with an account, also on the server.

use crate::{titles::Title, Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A video counts as watched from here on, so that trailers and ads do not.
const LONG_ENOUGH: u64 = 4 * 60_000;
const SEEN_ENOUGH: u64 = 15_000;
const WRITE_EVERY: Duration = Duration::from_secs(15);
/// So that a file never grows without end. The oldest that is only history goes first.
const MOST: usize = 3000;
/// The server takes values up to 6000 bytes, so a profile picture travels in parts.
const PART: usize = 5800;
const MOST_PARTS: usize = 9;
/// Servers and versions from before there were pictures leave keys like this alone.
const FACE: &str = "time:face:";
/// One day of watching on one device: `time:day:<device>:<date>`.
const DAY: &str = "time:day:";
/// Three years, for each device.
const MOST_DAYS: usize = 1100;

/// One film or series. Times are milliseconds since 1970, 0 means "not in this list".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub image: String,
    pub site: String,
    pub series: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<u32>,
    pub position: u64,
    pub duration: u64,
    pub played: u64,
    pub watched: u64,
    pub later: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    /// `None` once it was removed, so that the removal can be passed on too.
    entry: Option<Entry>,
    changed: u64,
    sent: bool,
}

/// The profile picture: a small JPEG in base64, or empty after it was removed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Face {
    data: String,
    changed: u64,
    sent: bool,
    /// What has arrived of a newer one: when it was made, how many parts it has, and this part.
    parts: BTreeMap<usize, (u64, usize, String)>,
}

/// How long something was watched, with what is needed to show it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Watched {
    pub ms: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub series: bool,
}

/// By the key of the title. What could not be recognized as one is under "".
pub type Watching = BTreeMap<String, Watched>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Day {
    titles: Watching,
    changed: u64,
    sent: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    device: String,
    records: BTreeMap<String, Record>,
    /// Milliseconds of watching for each device of the same person.
    times: BTreeMap<String, u64>,
    time_changed: u64,
    time_sent: bool,
    face: Face,
    /// By device and date, such as 2026-12-28.
    days: BTreeMap<String, BTreeMap<String, Day>>,
}

pub struct Library {
    file: PathBuf,
    saved: Saved,
    dirty: bool,
    written: Instant,
    /// How long the title that is on now has been playing.
    now: (String, u64),
}

/// What the server keeps: it does not look inside.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub key: String,
    /// JSON, or empty after a removal.
    pub value: String,
    pub changed: u64,
}

#[derive(Debug, Serialize)]
pub struct Shown<'a> {
    pub key: &'a str,
    #[serde(flatten)]
    pub entry: &'a Entry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum List {
    Watched,
    Later,
    Played,
}

/// Device and date from the key of a day.
fn day_of(key: &str) -> Option<(&str, &str)> {
    key.strip_prefix(DAY)?.rsplit_once(':').filter(|(_, date)| is_date(date))
}

fn is_date(t: &str) -> bool {
    t.len() == 10 && t.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn is_base64(t: &str) -> bool {
    t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Library {
    /// `device` is a random name, used if there is none yet.
    pub fn open(file: &Path, device: &str) -> Self {
        let mut saved: Saved = fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if saved.device.is_empty() {
            saved.device = device.into();
        }
        Self { file: file.into(), saved, dirty: false, written: Instant::now(), now: Default::default() }
    }

    pub fn entries(&self) -> Vec<Shown<'_>> {
        self.saved.records.iter().filter_map(|(key, r)| Some(Shown { key, entry: r.entry.as_ref()? })).collect()
    }

    pub fn milliseconds(&self) -> u64 {
        self.saved.times.values().sum()
    }

    /// The profile picture as a JPEG in base64.
    pub fn face(&self) -> Option<&str> {
        Some(self.saved.face.data.as_str()).filter(|d| !d.is_empty())
    }

    /// Takes a new picture, or `None` to remove it.
    pub fn set_face(&mut self, data: Option<&str>) -> Result<()> {
        let data = data.unwrap_or_default();
        // Every JPEG begins like this.
        if !data.is_empty() && (!data.starts_with("/9j/") || data.len() > PART * MOST_PARTS || !is_base64(data)) {
            return Err(Error::Account("badPicture"));
        }
        let changed = now().max(self.saved.face.changed + 1);
        self.saved.face = Face { data: data.into(), changed, ..Default::default() };
        self.dirty = true;
        Ok(())
    }

    fn face_parts(&self) -> Vec<Wire> {
        let f = &self.saved.face;
        if f.sent || f.changed == 0 {
            return Vec::new();
        }
        let parts: Vec<&[u8]> = f.data.as_bytes().chunks(PART).collect();
        // A removal is one part of a picture without any.
        (0..parts.len().max(1)).map(|n| Wire {
            key: format!("{FACE}{n}"),
            value: format!("{}|{}|{}", f.changed, parts.len(), parts.get(n).and_then(|p| std::str::from_utf8(p).ok()).unwrap_or_default()),
            changed: f.changed,
        }).collect()
    }

    /// Returns whether the picture is another one now, once all its parts are there.
    fn take_face(&mut self, place: &str, value: &str) -> bool {
        let f = &mut self.saved.face;
        let mut v = value.splitn(3, '|');
        let (Ok(place), Some(Ok(made)), Some(Ok(of)), Some(data)) = (place.parse::<usize>(), v.next().map(str::parse::<u64>), v.next().map(str::parse::<usize>), v.next()) else { return false };
        if made <= f.changed || place >= of.max(1) || of > MOST_PARTS || !is_base64(data) {
            return false;
        }
        if f.parts.get(&place).is_none_or(|p| p.0 < made) {
            f.parts.insert(place, (made, of, data.into()));
        }
        let newest = f.parts.values().map(|p| p.0).max().unwrap_or(0);
        let whole: Vec<_> = f.parts.values().filter(|p| p.0 == newest).collect();
        if whole.len() < whole[0].1.max(1) {
            return false;
        }
        let data = whole.iter().map(|p| p.2.as_str()).collect();
        *f = Face { data, changed: newest, sent: true, ..Default::default() };
        true
    }

    /// What was watched on each day, on all devices together.
    pub fn days(&self) -> BTreeMap<&str, Watching> {
        let mut all: BTreeMap<&str, Watching> = BTreeMap::new();
        for (date, day) in self.saved.days.values().flatten() {
            let here = all.entry(date).or_default();
            for (key, w) in &day.titles {
                let sum = here.entry(key.clone()).or_default();
                *sum = Watched { ms: sum.ms + w.ms, ..w.clone() };
            }
        }
        all
    }

    fn log(&mut self, date: &str, title: Option<&Title>, added: u64) {
        let days = self.saved.days.entry(self.saved.device.clone()).or_default();
        let day = days.entry(date.into()).or_default();
        let w = day.titles.entry(title.map(|t| t.key.clone()).unwrap_or_default()).or_default();
        w.ms += added;
        if let Some(t) = title {
            (w.name, w.series) = (t.name.chars().take(90).collect(), t.series);
        }
        // It has to fit into one value on the server. The least watched give up their names.
        while day.titles.len() > 1 && serde_json::to_string(&day.titles).map_or(0, |t| t.len()) > PART {
            let Some(least) = day.titles.iter().filter(|(k, _)| !k.is_empty()).min_by_key(|(_, w)| w.ms).map(|(k, _)| k.clone()) else { break };
            let ms = day.titles.remove(&least).map_or(0, |w| w.ms);
            day.titles.entry(String::new()).or_default().ms += ms;
        }
        (day.changed, day.sent) = (now().max(day.changed + 1), false);
        while days.len() > MOST_DAYS {
            days.pop_first();
        }
    }

    /// Called every few seconds while a video plays. `added` is the time since the
    /// last call, `date` the day where the viewer is.
    pub fn play(&mut self, title: Option<&Title>, position: u64, duration: u64, added: u64, date: &str) {
        let added = added.min(10 * 60_000);
        if added > 0 {
            *self.saved.times.entry(self.saved.device.clone()).or_default() += added;
            (self.saved.time_changed, self.saved.time_sent) = (now(), false);
            if is_date(date) {
                self.log(date, title, added);
            }
            self.dirty = true;
        }
        let Some(t) = title else { return };
        if self.now.0 != t.url {
            self.now = (t.url.clone(), 0);
        }
        self.now.1 += added;
        if duration < LONG_ENOUGH || self.now.1 < SEEN_ENOUGH {
            return;
        }
        self.change(t, |e| {
            (e.url, e.season, e.episode, e.series) = (t.url.clone(), t.season, t.episode, e.series || t.series);
            (e.position, e.duration, e.played) = (position.min(duration), duration, now());
        });
    }

    pub fn mark(&mut self, title: &Title, list: List, on: bool) {
        self.change(title, |e| {
            let at = if on { now() } else { 0 };
            match list {
                List::Watched => {
                    e.watched = at;
                    // What was watched is no longer waiting to be watched.
                    if on { e.later = 0 }
                }
                List::Later => e.later = at,
                List::Played => (e.played, e.position, e.duration) = (at, 0, 0),
            }
        });
    }

    fn change(&mut self, t: &Title, edit: impl FnOnce(&mut Entry)) {
        let r = self.saved.records.entry(t.key.clone()).or_default();
        let mut e = r.entry.take().unwrap_or_else(|| Entry {
            name: t.name.clone(), url: t.url.clone(), site: t.site.clone(), series: t.series, season: t.season, episode: t.episode, ..Default::default()
        });
        if e.image.is_empty() {
            e.image = t.image.clone();
        }
        edit(&mut e);
        r.entry = (e.played + e.watched + e.later > 0).then_some(e);
        // Always later than before, even if the clock was set back.
        (r.changed, r.sent) = (now().max(r.changed + 1), false);
        self.dirty = true;
        if self.saved.records.len() > MOST {
            let age = |r: &Record| r.entry.as_ref().map_or(0, |e| if e.watched + e.later > 0 { u64::MAX } else { e.played });
            if let Some(k) = self.saved.records.iter().min_by_key(|(_, r)| age(r)).map(|(k, _)| k.clone()) {
                self.saved.records.remove(&k);
            }
        }
    }

    /// Writes changes, but not at every tick of a playing video unless `at_once`.
    pub fn save(&mut self, at_once: bool) -> Result<()> {
        if !self.dirty || (!at_once && self.written.elapsed() < WRITE_EVERY) {
            return Ok(());
        }
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec(&self.saved).unwrap_or_default())?;
        fs::rename(&tmp, &self.file)?;
        (self.dirty, self.written) = (false, Instant::now());
        Ok(())
    }

    /// What the server does not know yet.
    pub fn outgoing(&self, most: usize) -> Vec<Wire> {
        let mine = self.saved.times.get(&self.saved.device).copied().unwrap_or(0);
        let time = (!self.saved.time_sent && mine > 0).then(|| Wire { key: format!("time:{}", self.saved.device), value: mine.to_string(), changed: self.saved.time_changed });
        let records = self.saved.records.iter().filter(|(_, r)| !r.sent).map(|(k, r)| Wire {
            key: k.clone(),
            value: r.entry.as_ref().and_then(|e| serde_json::to_string(e).ok()).unwrap_or_default(),
            changed: r.changed,
        });
        let device = &self.saved.device;
        let days = self.saved.days.get(device).into_iter().flatten().filter(|(_, d)| !d.sent).map(|(date, d)| Wire {
            key: format!("{DAY}{device}:{date}"),
            value: serde_json::to_string(&d.titles).unwrap_or_default(),
            changed: d.changed,
        });
        time.into_iter().chain(self.face_parts()).chain(days).chain(records).take(most).collect()
    }

    /// Marks what has arrived. Anything changed since then goes again next time.
    pub fn sent(&mut self, records: &[Wire]) {
        for w in records {
            if w.key.starts_with(FACE) {
                self.saved.face.sent = self.saved.face.changed == w.changed;
            } else if let Some((device, date)) = day_of(&w.key) {
                if let Some(d) = self.saved.days.get_mut(device).and_then(|d| d.get_mut(date)).filter(|d| d.changed == w.changed) {
                    d.sent = true;
                }
            } else if w.key.starts_with("time:") {
                self.saved.time_sent = self.saved.time_changed == w.changed;
            } else if let Some(r) = self.saved.records.get_mut(&w.key).filter(|r| r.changed == w.changed) {
                r.sent = true;
            }
        }
        self.dirty = true;
    }

    /// Takes over what is newer. Returns whether anything changed.
    pub fn incoming(&mut self, records: Vec<Wire>) -> bool {
        let mut any = false;
        for w in records {
            if let Some(place) = w.key.strip_prefix(FACE) {
                any |= self.take_face(place, &w.value);
                continue;
            }
            if let Some((device, date)) = day_of(&w.key) {
                let day = self.saved.days.entry(device.into()).or_default().entry(date.into()).or_default();
                if let (true, Ok(titles)) = (w.changed > day.changed, serde_json::from_str(&w.value)) {
                    *day = Day { titles, changed: w.changed, sent: true };
                    any = true;
                }
                continue;
            }
            if let Some(device) = w.key.strip_prefix("time:") {
                let ms = w.value.parse().unwrap_or(0);
                let known = self.saved.times.entry(device.into()).or_default();
                if ms > *known {
                    (*known, any) = (ms, true);
                }
                continue;
            }
            let r = self.saved.records.entry(w.key).or_default();
            if w.changed > r.changed {
                *r = Record { entry: serde_json::from_str(&w.value).ok(), changed: w.changed, sent: true };
                any = true;
            }
        }
        self.dirty |= any;
        any
    }

    /// For another person on this device. Everything of the last one goes.
    pub fn clear(&mut self, device: &str) {
        self.saved = Saved { device: device.into(), ..Default::default() };
        self.now = Default::default();
        self.dirty = true;
    }

    /// A new account does not know anything of this device yet. Only the picture is
    /// always the one of the account.
    pub fn send_all(&mut self) {
        self.saved.face = Face::default();
        self.saved.records.values_mut().for_each(|r| r.sent = false);
        self.saved.time_sent = false;
        self.saved.days.values_mut().flat_map(|d| d.values_mut()).for_each(|d| d.sent = false);
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(n: u32) -> Title {
        Title { key: "a.example|train".into(), name: "Train".into(), url: format!("https://a.example/{n}"), image: "https://a.example/i.jpg".into(), site: "a.example".into(), series: true, season: Some(1), episode: Some(n) }
    }
    fn fresh(name: &str) -> Library {
        let file = std::env::temp_dir().join(format!("np-lib-{}-{name}.json", std::process::id()));
        let _ = fs::remove_file(&file);
        Library::open(&file, name)
    }

    #[test]
    fn remembers_the_last_episode_and_the_time() {
        let mut l = fresh("one");
        l.play(Some(&title(1)), 5_000, 45 * 60_000, 5_000, "2026-12-28");
        assert!(l.entries().is_empty(), "a few seconds are only a look");
        l.play(Some(&title(1)), 20_000, 45 * 60_000, 15_000, "2026-12-28");
        l.play(Some(&title(2)), 15_000, 45 * 60_000, 15_000, "2026-12-28");
        l.play(Some(&title(3)), 60_000, 90_000, 60_000, "2026-12-28");
        l.play(None, 0, 0, 5_000, "2026-12-28");
        let e = l.entries()[0].entry.clone();
        assert_eq!((l.entries().len(), e.episode, e.position), (1, Some(2), 15_000));
        assert_eq!(l.milliseconds(), 100_000);
        l.save(true).unwrap();
        let again = Library::open(&l.file, "other");
        assert_eq!((again.milliseconds(), again.entries()[0].entry), (100_000, &e));
        let _ = fs::remove_file(&l.file);
    }

    #[test]
    fn every_day_of_every_device() {
        let (mut a, mut b) = (fresh("day-a"), fresh("day-b"));
        a.play(Some(&title(1)), 0, 45 * 60_000, 60_000, "2026-12-27");
        a.play(Some(&title(2)), 0, 45 * 60_000, 30_000, "2026-12-28");
        a.play(None, 0, 0, 5_000, "2026-12-28");
        a.play(None, 0, 0, 5_000, "today");
        b.play(Some(&title(3)), 0, 45 * 60_000, 10_000, "2026-12-28");
        let given = a.outgoing(99);
        assert!(given.iter().any(|w| w.key == "time:day:day-a:2026-12-28" && w.value == r#"{"":{"ms":5000},"a.example|train":{"ms":30000,"name":"Train","series":true}}"#), "{given:?}");
        a.sent(&given);
        assert!(a.outgoing(99).is_empty());
        assert!(b.incoming(given.clone()) && !b.incoming(given));
        a.incoming(b.outgoing(99));
        assert_eq!(a.days(), b.days());
        let ms = |l: &Library, date: &str, key: &str| l.days()[date][key].ms;
        assert_eq!((ms(&a, "2026-12-27", "a.example|train"), ms(&a, "2026-12-28", "a.example|train"), ms(&a, "2026-12-28", "")), (60_000, 40_000, 5_000));
        // A day with very many titles still fits, and no time gets lost.
        for n in 0..300u64 {
            let t = Title { key: format!("b.example|{n}"), name: "ناوێکی درێژ بۆ فیلمێک".repeat(9), ..Default::default() };
            a.play(Some(&t), 0, 0, 1_000 + n, "2026-12-29");
        }
        assert!(a.outgoing(99).iter().all(|w| w.value.len() <= 6000));
        assert_eq!(a.days()["2026-12-29"].values().map(|w| w.ms).sum::<u64>(), (0..300u64).map(|n| 1_000 + n).sum::<u64>());
        assert!(a.days()["2026-12-29"].contains_key("b.example|299"));
        a.send_all();
        assert!(a.outgoing(999).iter().filter(|w| w.key.starts_with(DAY)).count() >= 3);
    }

    #[test]
    fn lists() {
        let mut l = fresh("lists");
        l.mark(&title(1), List::Later, true);
        assert!(l.entries()[0].entry.later > 0);
        l.mark(&title(1), List::Watched, true);
        assert!(l.entries()[0].entry.later == 0 && l.entries()[0].entry.watched > 0);
        l.mark(&title(1), List::Watched, false);
        assert!(l.entries().is_empty());
        assert_eq!(l.outgoing(9)[0].value, "", "the removal is passed on");
    }

    #[test]
    fn two_devices_end_up_the_same() {
        let (mut a, mut b) = (fresh("a"), fresh("b"));
        a.play(Some(&title(1)), 1000, 60 * 60_000, 20_000, "2026-12-28");
        b.mark(&Title { key: "b.example|film".into(), name: "Film".into(), url: "https://b.example/f".into(), ..Default::default() }, List::Watched, true);
        b.play(None, 0, 0, 7_000, "2026-12-28");
        let from_a = a.outgoing(99);
        a.sent(&from_a);
        assert!(a.outgoing(99).is_empty());
        assert!(b.incoming(from_a.clone()) && !b.incoming(from_a));
        let from_b = b.outgoing(99);
        assert_eq!(from_b.len(), 3, "only its own time, day and film");
        a.incoming(from_b);
        let names = |l: &Library| l.entries().iter().map(|s| s.entry.name.clone()).collect::<Vec<_>>();
        assert_eq!((names(&a), a.milliseconds()), (names(&b), b.milliseconds()));
        assert_eq!(a.milliseconds(), 27_000);
        // The newer change wins, whichever way round it arrives.
        a.mark(&title(1), List::Played, false);
        b.incoming(a.outgoing(99));
        assert_eq!(names(&b), ["Film"]);
        // A change made while the last ones were on their way is not forgotten.
        a.mark(&title(1), List::Later, true);
        let on_the_way = a.outgoing(99);
        a.mark(&title(1), List::Watched, true);
        a.sent(&on_the_way);
        assert_eq!(a.outgoing(99).len(), 1);
        a.clear("new");
        assert!(a.entries().is_empty() && a.milliseconds() == 0);
    }

    #[test]
    fn the_picture_travels_in_parts() {
        let (mut a, mut b) = (fresh("face-a"), fresh("face-b"));
        let picture = |c: &str, n: usize| "/9j/".to_owned() + &c.repeat(n);
        assert!(a.set_face(Some("iVBORw0K")).is_err() && a.set_face(Some("/9j/\"onload=")).is_err() && a.set_face(Some(&picture("A", 60_000))).is_err());
        assert!(a.face().is_none() && a.outgoing(99).is_empty());
        a.set_face(Some(&picture("A", 20_000))).unwrap();
        let mut parts = a.outgoing(99);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|w| w.value.len() <= 6000 && w.key.len() < 600));
        a.sent(&parts);
        assert!(a.outgoing(99).is_empty());
        // In any order, and not shown before it is complete.
        parts.reverse();
        let last = parts.split_off(3);
        assert!(!b.incoming(parts) && b.face().is_none());
        assert!(b.incoming(last.clone()) && !b.incoming(last));
        assert_eq!((b.face(), b.milliseconds()), (a.face(), 0));
        assert!(b.outgoing(99).is_empty(), "it came from there");
        // A smaller one replaces a bigger one, whose last parts stay on the server.
        let old = { let mut c = fresh("face-c"); c.saved.face = Face { sent: false, ..a.saved.face.clone() }; c.outgoing(99) };
        b.set_face(Some(&picture("B", 7_000))).unwrap();
        let new = b.outgoing(99);
        assert!(a.incoming(new.clone()));
        assert_eq!(a.face(), b.face());
        let mut c = fresh("face-c");
        c.incoming(new.into_iter().chain(old.into_iter().skip(2)).collect());
        assert_eq!(c.face(), b.face());
        a.set_face(None).unwrap();
        assert!(b.incoming(a.outgoing(99)) && b.face().is_none());
        c.send_all();
        assert!(c.face().is_none() && c.outgoing(99).is_empty(), "a new account brings its own");
    }
}
