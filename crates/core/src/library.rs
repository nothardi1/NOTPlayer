//! What someone watched, wants to watch, and how long they have been watching.
//! It lives on this device and, for those with an account, also on the server.

use crate::{titles::Title, Result};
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    device: String,
    records: BTreeMap<String, Record>,
    /// Milliseconds of watching for each device of the same person.
    times: BTreeMap<String, u64>,
    time_changed: u64,
    time_sent: bool,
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

    /// Called every few seconds while a video plays. `added` is the time since the last call.
    pub fn play(&mut self, title: Option<&Title>, position: u64, duration: u64, added: u64) {
        let added = added.min(10 * 60_000);
        if added > 0 {
            *self.saved.times.entry(self.saved.device.clone()).or_default() += added;
            (self.saved.time_changed, self.saved.time_sent) = (now(), false);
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
        time.into_iter().chain(records).take(most).collect()
    }

    /// Marks what has arrived. Anything changed since then goes again next time.
    pub fn sent(&mut self, records: &[Wire]) {
        for w in records {
            if w.key.starts_with("time:") {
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

    /// A new account does not know anything of this device yet.
    pub fn send_all(&mut self) {
        self.saved.records.values_mut().for_each(|r| r.sent = false);
        self.saved.time_sent = false;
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
        l.play(Some(&title(1)), 5_000, 45 * 60_000, 5_000);
        assert!(l.entries().is_empty(), "a few seconds are only a look");
        l.play(Some(&title(1)), 20_000, 45 * 60_000, 15_000);
        l.play(Some(&title(2)), 15_000, 45 * 60_000, 15_000);
        l.play(Some(&title(3)), 60_000, 90_000, 60_000);
        l.play(None, 0, 0, 5_000);
        let e = l.entries()[0].entry.clone();
        assert_eq!((l.entries().len(), e.episode, e.position), (1, Some(2), 15_000));
        assert_eq!(l.milliseconds(), 100_000);
        l.save(true).unwrap();
        let again = Library::open(&l.file, "other");
        assert_eq!((again.milliseconds(), again.entries()[0].entry), (100_000, &e));
        let _ = fs::remove_file(&l.file);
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
        a.play(Some(&title(1)), 1000, 60 * 60_000, 20_000);
        b.mark(&Title { key: "b.example|film".into(), name: "Film".into(), url: "https://b.example/f".into(), ..Default::default() }, List::Watched, true);
        b.play(None, 0, 0, 7_000);
        let from_a = a.outgoing(99);
        a.sent(&from_a);
        assert!(a.outgoing(99).is_empty());
        assert!(b.incoming(from_a.clone()) && !b.incoming(from_a));
        let from_b = b.outgoing(99);
        assert_eq!(from_b.len(), 2, "only its own");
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
}
