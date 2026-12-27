//! English -> Kurdish Sorani translation of whole subtitle files, fast enough
//! to follow a film that is already playing.
//!
//! Several requests run at once. They start at the line being watched, move
//! along when the viewer jumps, and get larger further away from it.

use crate::{
    http,
    subs::{tidy_sorani, Cue},
    Error, Result,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

/// Tried in this order. The first is the quickest to start and to write, which
/// matters most while a film plays. Google counts the free requests of each
/// model separately, so when one is used up or busy the next can go on.
pub const GEMINI_MODELS: [&str; 4] =
    ["gemini-3.5-flash-lite", "gemini-3.1-flash-lite", "gemini-3.8-flash", "gemini-3.6-flash"];
const GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta/models/";

/// Lines this close to the one being watched are asked for in small portions,
/// because a small answer is there sooner: (how close, how many).
const NEAR: [(usize, usize); 2] = [(10, 10), (40, 30)];
const BATCH: usize = 120;

/// Takes one finished line, by its place in the batch. Returns whether to go on.
pub type OnLine<'a> = &'a mut dyn FnMut(usize, String) -> bool;

pub struct Ask<'a> {
    /// The same for everyone who watches with the same English subtitles.
    pub film: &'a str,
    /// Where the lines are in the film.
    pub at: &'a [usize],
    pub lines: &'a [String],
    /// The lines just before these, for meaning only.
    pub context: &'a [String],
}

/// Turns English lines into Sorani lines, one for one.
pub trait Translator: Send + Sync {
    /// Lines that come out unusable are left out, and asked for again.
    fn translate(&self, ask: &Ask, done: OnLine) -> Result<()>;
    /// What others have had translated of this film already.
    fn remembered(&self, _film: &str, _cues: &[Cue]) -> Done {
        vec![]
    }
    /// Identifies the engine in the cache, so switching engines re-translates.
    fn id(&self) -> String;
    /// Engines behind the same account. If a key is refused, all of them fail.
    fn family(&self) -> &'static str;
    fn batch_size(&self) -> usize {
        BATCH
    }
    /// How many requests it can work on at the same time.
    fn parallel(&self) -> usize {
        1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Online {
    Gemini { key: String, model: String },
    /// Any service with an OpenAI-style `/chat/completions` endpoint.
    Compatible { base_url: String, key: String, model: String },
    /// The project's own server (see `server/`). It has the key, so viewers need none.
    Shared { address: String },
}

/// Shared with the server in `server/`, so both translate alike.
const INSTRUCTIONS: &str = include_str!("../../../server/src/instructions.txt");

fn user_message(lines: &[String], context: &[String]) -> String {
    let flat = |t: &String| t.replace('\n', "<br>");
    let mut out = String::new();
    if !context.is_empty() {
        out += "Earlier lines:\n";
        context.iter().for_each(|c| out += &format!("{}\n", flat(c)));
        out += "\nTranslate:\n";
    }
    lines.iter().enumerate().for_each(|(i, t)| out += &format!("{i}|{}\n", flat(t)));
    out
}

/// Finds finished lines in an answer that is still being written.
#[derive(Default)]
struct Answer(String);

impl Answer {
    fn push(&mut self, more: &str, count: usize, done: OnLine) -> Result<()> {
        self.0.push_str(more);
        while let Some(end) = self.0.find('\n') {
            let line: String = self.0.drain(..=end).collect();
            Self::read(&line, count, done)?;
        }
        Ok(())
    }

    /// The last line has no line break after it.
    fn finish(self, count: usize, done: OnLine) -> Result<()> {
        Self::read(&self.0, count, done)
    }

    fn read(line: &str, count: usize, done: OnLine) -> Result<()> {
        let go_on = numbered(line).filter(|l| l.0 < count).is_none_or(|(i, text)| done(i, text));
        if go_on { Ok(()) } else { Err(Error::Cancelled) }
    }
}

/// Reads "12|text". Some models write the number in Kurdish digits.
fn numbered(line: &str) -> Option<(usize, String)> {
    let digit = |c: char| match c {
        '0'..='9' => Some(c as usize - '0' as usize),
        '٠'..='٩' => Some(c as usize - '٠' as usize),
        '۰'..='۹' => Some(c as usize - '۰' as usize),
        _ => None,
    };
    let line = line.trim_start_matches(|c: char| digit(c).is_none() && c != '|');
    let (number, text) = line.split_once('|')?;
    let number = number.trim();
    if number.is_empty() || number.len() > 12 {
        return None;
    }
    let i = number.chars().try_fold(0, |n, c| Some(n * 10 + digit(c)?))?;
    let text = tidy_sorani(&text.replace("<br/>", "<br>").replace("<br />", "<br>").replace("<br>", "\n"));
    let text = text.trim();
    (!text.is_empty()).then(|| (i, text.to_owned()))
}

/// The least thinking each model allows, because the viewer is waiting.
fn thinking(model: &str) -> Option<&'static str> {
    match model {
        "gemini-3.8-flash" => Some("low"),
        m if GEMINI_MODELS.contains(&m) => Some("minimal"),
        _ => None,
    }
}

impl Translator for Online {
    fn translate(&self, ask: &Ask, done: OnLine) -> Result<()> {
        let lines = ask.lines;
        let user = user_message(lines, ask.context);
        let mut answer = Answer::default();
        match self {
            Online::Gemini { key, model } => {
                if key.trim().is_empty() {
                    return Err(Error::MissingKey);
                }
                let mut body = json!({
                    "systemInstruction": { "parts": [{ "text": INSTRUCTIONS }] },
                    "contents": [{ "role": "user", "parts": [{ "text": user }] }],
                });
                if let Some(level) = thinking(model) {
                    body["generationConfig"] = json!({ "thinkingConfig": { "thinkingLevel": level } });
                }
                http::post_stream(
                    &format!("{}{model}:streamGenerateContent?alt=sse", gemini_address()),
                    &[("x-goog-api-key", key.trim())],
                    &body,
                    &mut |v| gemini_part(v, &mut answer, lines.len(), done),
                )?;
            }
            Online::Compatible { base_url, key, model } => {
                let auth = format!("Bearer {}", key.trim());
                let v = http::post_json(
                    &format!("{}/chat/completions", base_url.trim().trim_end_matches('/')),
                    &[("authorization", &auth)],
                    &json!({
                        "model": model.trim(),
                        "messages": [
                            { "role": "system", "content": INSTRUCTIONS },
                            { "role": "user", "content": user },
                        ],
                    }),
                )?;
                let text = v.pointer("/choices/0/message/content").and_then(Value::as_str).unwrap_or_default();
                answer.push(text, lines.len(), done)?;
            }
            Online::Shared { address } => http::post_stream(
                &format!("{address}/translate"),
                &[],
                &json!({ "film": ask.film, "at": ask.at, "lines": lines, "context": ask.context }),
                &mut |v| gemini_part(v, &mut answer, lines.len(), done),
            )?,
        }
        answer.finish(lines.len(), done)
    }

    fn remembered(&self, film: &str, cues: &[Cue]) -> Done {
        let Online::Shared { address } = self else { return vec![] };
        // Not worth waiting long for: the translation itself starts within a second.
        let Ok(body) = http::get_within(&format!("{address}/film/{film}"), &[], 4 << 20, Duration::from_secs(5)) else {
            return vec![];
        };
        let v: Value = serde_json::from_slice(&body).unwrap_or_default();
        let mut lines = HashMap::new();
        for l in v["lines"].as_array().into_iter().flatten() {
            let (Some(i), Some(check), Some(text)) = (l[0].as_u64(), l[1].as_str(), l[2].as_str()) else { continue };
            let i = i as usize;
            if cues.get(i).is_some_and(|c| mark(&c.text) == check) && !text.trim().is_empty() {
                lines.insert(i, tidy_sorani(text.trim()));
            }
        }
        lines.into_iter().collect()
    }

    fn id(&self) -> String {
        match self {
            Online::Gemini { model, .. } => format!("gemini/{model}"),
            Online::Compatible { base_url, model, .. } => format!("{base_url}/{model}"),
            Online::Shared { .. } => "shared".into(),
        }
    }

    fn family(&self) -> &'static str {
        match self {
            Online::Gemini { .. } => "gemini",
            Online::Compatible { .. } => "compatible",
            Online::Shared { .. } => "shared",
        }
    }

    fn batch_size(&self) -> usize {
        match self {
            Online::Gemini { .. } | Online::Shared { .. } => BATCH,
            // Its answer comes in one piece, and small models lose count of long lists.
            Online::Compatible { .. } => 40,
        }
    }

    fn parallel(&self) -> usize {
        match self {
            Online::Gemini { .. } | Online::Shared { .. } => 4,
            Online::Compatible { .. } => 2,
        }
    }
}

#[cfg(not(test))]
fn gemini_address() -> &'static str {
    GEMINI
}
#[cfg(test)]
static TEST_ADDRESS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
#[cfg(test)]
fn gemini_address() -> &'static str {
    TEST_ADDRESS.get().map_or(GEMINI, String::as_str)
}

/// One message of Gemini's answer. Its thoughts are not part of the text.
fn gemini_part(v: &Value, answer: &mut Answer, count: usize, done: OnLine) -> Result<()> {
    let parts = v.pointer("/candidates/0/content/parts").and_then(Value::as_array);
    for p in parts.into_iter().flatten().filter(|p| p["thought"] != true) {
        answer.push(p["text"].as_str().unwrap_or_default(), count, done)?;
    }
    Ok(())
}

/// Finished lines: the position of each in the file and its Sorani text.
pub type Done = Vec<(usize, String)>;

pub enum Event<'a> {
    Lines(Done),
    /// Everything is paused, but will go on by itself.
    Waiting { why: &'a str, seconds: u32 },
}

fn seconds(n: u32) -> Duration {
    if cfg!(test) { Duration::from_millis(n as u64 * 4) } else { Duration::from_secs(n as u64) }
}
/// How often a worker without work looks again, and how often lines are passed on.
fn moment() -> Duration {
    if cfg!(test) { Duration::from_millis(2) } else { Duration::from_millis(100) }
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Open,
    Taken,
    Done,
}

#[derive(Clone, Copy)]
enum Health {
    Ready,
    Resting(Instant),
    Gone,
}

/// What the workers share: who does which line, and which engine is well.
struct Board<'a> {
    engines: &'a [&'a dyn Translator],
    health: Vec<Health>,
    /// Failures in a row of each engine.
    fails: Vec<u32>,
    lines: Vec<Line>,
    /// The largest portion a line may still be part of, after it caused trouble.
    limit: Vec<usize>,
    left: usize,
    translated: usize,
    active: usize,
    /// Connection failures in a row. All workers pause, whatever the engine.
    drops: u32,
    pause: Option<Instant>,
    /// Portions that came back empty.
    refused: u32,
    reason: &'static str,
    failure: Option<Error>,
}

enum Next {
    Work { engine: usize, lines: Vec<usize> },
    Idle,
    Finished,
}

impl<'a> Board<'a> {
    fn new(engines: &'a [&'a dyn Translator], lines: Vec<Line>) -> Self {
        Self {
            health: vec![Health::Ready; engines.len()],
            fails: vec![0; engines.len()],
            limit: vec![usize::MAX; lines.len()],
            left: lines.iter().filter(|l| **l != Line::Done).count(),
            engines,
            lines,
            translated: 0,
            active: 0,
            drops: 0,
            pause: None,
            refused: 0,
            reason: "server",
            failure: None,
        }
    }

    /// `urgent` workers only take lines the viewer is about to see. One is kept
    /// free for that, so a jump to another scene never has to queue.
    fn next(&mut self, focus: usize, urgent: bool) -> Next {
        if self.left == 0 || self.failure.is_some() {
            return Next::Finished;
        }
        let now = Instant::now();
        if self.pause.is_some_and(|t| t > now) {
            return Next::Idle;
        }
        let ready = |h: &Health| matches!(h, Health::Ready) || matches!(h, Health::Resting(t) if *t <= now);
        let Some(engine) = self.health.iter().position(ready) else { return Next::Idle };

        let focus = focus.min(self.lines.len());
        let open = |i: &usize| self.lines[*i] == Line::Open;
        let Some(first) = (focus..self.lines.len()).chain(0..focus).find(open) else { return Next::Idle };
        let ahead = if first >= focus { first - focus } else { usize::MAX };
        if urgent && ahead >= NEAR[1].0 {
            return Next::Idle;
        }
        let near = NEAR.iter().find(|(close, _)| ahead < *close).map_or(usize::MAX, |n| n.1);
        let mut size = near.min(self.engines[engine].batch_size()).max(1);
        let end = if first < focus { focus } else { self.lines.len() };
        let mut lines = Vec::new();
        for i in (first..end).filter(open) {
            size = size.min(self.limit[i]);
            // Lines from another scene would only confuse the translation.
            if lines.len() >= size || lines.last().is_some_and(|l| i - l > 40) {
                break;
            }
            lines.push(i);
        }
        lines.iter().for_each(|i| self.lines[*i] = Line::Taken);
        self.active += 1;
        Next::Work { engine, lines }
    }

    fn done(&mut self, i: usize) {
        self.lines[i] = Line::Done;
        self.left -= 1;
    }

    /// Returns the lines that are given up and stay in English.
    fn finish(&mut self, engine: usize, part: &[usize], got: &HashMap<usize, String>, result: Result<()>) -> Vec<usize> {
        self.active -= 1;
        let missing: Vec<usize> = part.iter().copied().filter(|i| !got.contains_key(i)).collect();
        got.keys().for_each(|i| self.done(*i));
        missing.iter().for_each(|i| self.lines[*i] = Line::Open);
        self.translated += got.len();
        if !got.is_empty() {
            (self.drops, self.fails[engine]) = (0, 0);
        }
        let error = match result {
            Ok(()) if missing.is_empty() => return vec![],
            Ok(()) => return self.missed(part, missing, got.is_empty()),
            Err(Error::Status { status, message }) if matches!(status, 413 | 422) || (status == 400 && is_refusal(&message)) => {
                return self.missed(part, missing, got.is_empty());
            }
            Err(Error::Cancelled) => return vec![],
            Err(e) => e,
        };

        self.fails[engine] += 1;
        let rest = |n: u32| Health::Resting(Instant::now() + seconds(n));
        let family = self.engines[engine].family();
        let other = self.engines.iter().any(|e| e.family() != family);
        self.reason = error.code();
        match &error {
            Error::Status { status: 429, message } => self.health[engine] = rest(retry_after(message).unwrap_or(15)),
            Error::MissingKey | Error::Status { status: 401 | 403 | 501, .. } => self.leave(family),
            Error::Status { status: 500..=599, .. } | Error::Translate(_) => {
                self.health[engine] = rest((3 * self.fails[engine]).min(15));
            }
            // It does not answer in time, but another may.
            Error::Network(m) if m.contains("timeout") && self.engines.len() > 1 && self.fails[engine] < 3 => {
                self.health[engine] = rest(20);
            }
            Error::Network(_) => {
                self.drops += 1;
                if self.drops >= 3 && other {
                    self.leave(family);
                } else {
                    self.pause = Some(Instant::now() + seconds((1 << self.drops.min(4)) / 2));
                }
            }
            e if matches!(e.code(), "badKey" | "region") => self.leave(family),
            _ => self.health[engine] = Health::Gone,
        }
        if self.health.iter().all(|h| matches!(h, Health::Gone)) {
            self.failure = Some(error);
        }
        vec![]
    }

    /// Something in these lines is not answered, usually because a filter at the
    /// service stops the whole answer. Smaller portions find the line it is about.
    fn missed(&mut self, part: &[usize], missing: Vec<usize>, empty: bool) -> Vec<usize> {
        self.refused += 1;
        if self.translated == 0 && self.refused >= 6 {
            self.failure = Some(Error::Translate("the answers had no usable lines".into()));
            return vec![];
        }
        if part.len() == 1 || self.refused > 40 {
            missing.iter().for_each(|i| self.done(*i));
            return missing;
        }
        let limit = if empty { part.len().div_ceil(3) } else { missing.len().min(part.len() / 2).max(1) };
        missing.iter().for_each(|i| self.limit[*i] = limit);
        vec![]
    }

    fn leave(&mut self, family: &str) {
        for (h, e) in self.health.iter_mut().zip(self.engines) {
            if e.family() == family {
                *h = Health::Gone;
            }
        }
    }

    /// When nothing at all is happening: until when.
    fn standstill(&self) -> Option<Instant> {
        if self.active > 0 || self.left == 0 {
            return None;
        }
        let now = Instant::now();
        let engine = self
            .health
            .iter()
            .filter_map(|h| match h {
                Health::Ready => Some(now),
                Health::Resting(t) => Some(*t),
                Health::Gone => None,
            })
            .min()?;
        let until = self.pause.map_or(engine, |p| p.max(engine));
        (until > now).then_some(until)
    }
}

fn is_refusal(message: &str) -> bool {
    let m = message.to_lowercase();
    ["blocked", "prohibited", "safety"].iter().any(|w| m.contains(w))
}

/// Translates all cues, nearest to `focus` first, and passes lines on as they
/// come. A busy service or a lost connection only makes it wait. Finished lines
/// are cached on disk, so a film is only ever translated once.
pub fn run(
    engines: &[&dyn Translator],
    cues: &[Cue],
    focus: &(dyn Fn() -> usize + Sync),
    cache_dir: Option<&Path>,
    cancelled: &(dyn Fn() -> bool + Sync),
    on_event: &mut dyn FnMut(Event),
) -> Result<()> {
    let mut cache = Cache::open(cache_dir, engines[0], cues);
    let film = film_id(cues);
    if cache.lines.len() < cues.len() {
        for (i, text) in engines.iter().flat_map(|e| e.remembered(&film, cues)) {
            cache.lines.entry(i).or_insert(text);
        }
    }
    let known: Done = cache.lines.iter().filter(|(i, _)| **i < cues.len()).map(|(i, t)| (*i, t.clone())).collect();
    let mut lines = vec![Line::Open; cues.len()];
    known.iter().for_each(|(i, _)| lines[*i] = Line::Done);
    if !known.is_empty() {
        on_event(Event::Lines(known));
    }
    let board = Mutex::new(Board::new(engines, lines));
    let (tell, news) = mpsc::channel::<(usize, String, bool)>();
    let home = engines[0].family();

    let work = |urgent: bool, tell: mpsc::Sender<(usize, String, bool)>| loop {
        if cancelled() {
            return;
        }
        let next = board.lock().unwrap().next(focus(), urgent);
        let (engine, part) = match next {
            Next::Finished => return,
            Next::Idle => {
                std::thread::sleep(moment() / 2);
                continue;
            }
            Next::Work { engine, lines } => (engine, lines),
        };
        let text: Vec<String> = part.iter().map(|i| cues[*i].text.clone()).collect();
        let context: Vec<String> = cues[part[0].saturating_sub(4)..part[0]].iter().map(|c| c.text.clone()).collect();
        let keep = engines[engine].family() == home;
        let mut got: HashMap<usize, String> = HashMap::new();
        let ask = Ask { film: &film, at: &part, lines: &text, context: &context };
        let result = engines[engine].translate(&ask, &mut |i, t| {
            if got.insert(part[i], t.clone()).is_none() {
                let _ = tell.send((part[i], t, keep));
            }
            !cancelled()
        });
        for i in board.lock().unwrap().finish(engine, &part, &got, result) {
            let _ = tell.send((i, cues[i].text.clone(), false));
        }
    };

    std::thread::scope(|s| {
        let parallel = engines[0].parallel();
        for n in 0..parallel {
            let (work, tell) = (&work, tell.clone());
            s.spawn(move || work(n > 0 && n == parallel - 1, tell));
        }
        drop(tell);
        let mut announced = None;
        let mut saved = Instant::now();
        loop {
            // Lines are collected for a moment: passing on each by itself would
            // keep the interface and the page busy.
            let first = news.recv_timeout(moment());
            if matches!(first, Err(mpsc::RecvTimeoutError::Disconnected)) {
                break;
            }
            if let Ok(first) = first {
                std::thread::sleep(moment());
                let lines: Vec<_> = std::iter::once(first).chain(news.try_iter()).collect();
                cache.lines.extend(lines.iter().filter(|l| l.2).map(|l| (l.0, l.1.clone())));
                on_event(Event::Lines(lines.into_iter().map(|l| (l.0, l.1)).collect()));
                if saved.elapsed() > seconds(3) {
                    cache.save();
                    saved = Instant::now();
                }
            }
            let board = board.lock().unwrap();
            let still = board.standstill();
            if let (Some(until), true) = (still, still != announced) {
                let left = until.saturating_duration_since(Instant::now()).as_millis();
                on_event(Event::Waiting { why: board.reason, seconds: left.div_ceil(1000) as u32 });
                announced = still;
            }
        }
    });
    cache.save();
    if cancelled() {
        return Err(Error::Cancelled);
    }
    board.into_inner().unwrap().failure.map_or(Ok(()), Err)
}

fn film_id(cues: &[Cue]) -> String {
    let mut hash = Sha256::new();
    for c in cues {
        hash.update(c.text.as_bytes());
        hash.update([1]);
    }
    hash.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Belongs to an English line. The server sends it along with a remembered
/// translation, which is only used if it was made for the very same text.
fn mark(line: &str) -> String {
    let h = line.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    format!("{h:08x}")
}

/// Google says how long to wait: "Please retry in 34.07s."
fn retry_after(message: &str) -> Option<u32> {
    let rest = message.split("retry in ").nth(1)?;
    let number: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let unit = rest[number.len()..].trim_start();
    let seconds: f64 = number.trim_end_matches('.').parse().ok()?;
    (unit.starts_with('s') && seconds <= 90.0).then(|| seconds.ceil() as u32 + 1)
}

struct Cache {
    file: Option<PathBuf>,
    lines: HashMap<usize, String>,
}

impl Cache {
    fn open(dir: Option<&Path>, engine: &dyn Translator, cues: &[Cue]) -> Self {
        let file = dir.map(|d| {
            let text = cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\u{1}");
            d.join(format!("{:016x}.json", fnv(&format!("{}\u{2}{text}", engine.id()))))
        });
        let lines = file
            .as_ref()
            .and_then(|f| fs::read(f).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self { file, lines }
    }

    fn save(&self) {
        let Some(file) = self.file.as_ref().filter(|_| !self.lines.is_empty()) else { return };
        let _ = file.parent().map(fs::create_dir_all);
        if let Ok(json) = serde_json::to_vec(&self.lines) {
            let _ = fs::write(file, json);
        }
    }
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    /// Answers through a function that gets the lines and the number of the call.
    struct Fake<F> {
        name: &'static str,
        calls: AtomicU32,
        wide: usize,
        answer: F,
    }
    impl<F: Fn(&[String], u32, OnLine) -> Result<()> + Send + Sync> Translator for Fake<F> {
        fn translate(&self, ask: &Ask, done: OnLine) -> Result<()> {
            (self.answer)(ask.lines, self.calls.fetch_add(1, Ordering::SeqCst), done)
        }
        fn id(&self) -> String {
            self.name.into()
        }
        fn family(&self) -> &'static str {
            self.name.split('-').next().unwrap()
        }
        fn parallel(&self) -> usize {
            self.wide
        }
    }
    impl<F> Fake<F> {
        fn calls(&self) -> u32 {
            self.calls.load(Ordering::SeqCst)
        }
    }
    fn fake<F: Fn(&[String], u32, OnLine) -> Result<()> + Send + Sync>(name: &'static str, wide: usize, answer: F) -> Fake<F> {
        Fake { name, calls: AtomicU32::new(0), wide, answer }
    }
    fn good(name: &'static str) -> impl Fn(&[String], u32, OnLine) -> Result<()> + Send + Sync {
        move |lines, _, done| {
            for (i, l) in lines.iter().enumerate() {
                if !done(i, format!("{name}:{l}")) {
                    return Err(Error::Cancelled);
                }
            }
            Ok(())
        }
    }
    fn cues(n: usize) -> Vec<Cue> {
        (0..n).map(|i| Cue { start: i as i64 * 1000, end: i as i64 * 1000 + 900, text: format!("line {i}") }).collect()
    }
    struct Outcome {
        result: Result<()>,
        lines: Done,
        waits: Vec<String>,
    }
    fn collect(engines: &[&dyn Translator], n: usize, from: usize, dir: Option<&Path>) -> Outcome {
        let (mut lines, mut waits) = (Vec::new(), Vec::new());
        let result = run(engines, &cues(n), &|| from, dir, &|| false, &mut |e| match e {
            Event::Lines(d) => lines.extend(d),
            Event::Waiting { why, .. } => waits.push(why.to_owned()),
        });
        Outcome { result, lines, waits }
    }
    fn status(status: u16, message: &str) -> Error {
        Error::Status { status, message: message.into() }
    }
    fn complete(lines: &Done, n: usize) {
        let mut all: Vec<usize> = lines.iter().map(|d| d.0).collect();
        all.sort();
        assert_eq!(all, (0..n).collect::<Vec<_>>(), "each line exactly once");
    }

    #[test]
    fn starts_at_the_line_being_watched_and_covers_everything_once() {
        let f = fake("ku", 4, good("ku"));
        let o = collect(&[&f], 1300, 500, None);
        o.result.unwrap();
        assert!(o.lines[..5].iter().all(|l| (500..540).contains(&l.0)), "{:?}", &o.lines[..5]);
        complete(&o.lines, 1300);
        // Free keys allow about ten requests a minute.
        assert!(f.calls() <= 15, "{}", f.calls());
    }

    #[test]
    fn portions_grow_with_the_distance() {
        let engine = fake("ku", 1, good("ku"));
        let engines: [&dyn Translator; 1] = [&engine];
        let mut b = Board::new(&engines, vec![Line::Open; 400]);
        let mut take = |focus, urgent| match b.next(focus, urgent) {
            Next::Work { lines, .. } => Some((lines[0], lines.len())),
            _ => None,
        };
        assert_eq!(take(100, false), Some((100, 10)));
        assert_eq!(take(100, true), Some((110, 30)));
        assert_eq!(take(100, true), None, "the urgent worker stays free");
        assert_eq!(take(100, false), Some((140, 120)));
        assert_eq!(take(100, false), Some((260, 120)));
        // The viewer jumps back: that scene comes first, in a small portion again.
        assert_eq!(take(20, true), Some((20, 10)));
        assert_eq!(take(20, false), Some((30, 30)));
        assert_eq!(take(20, false), Some((60, 40)));
    }

    #[test]
    fn follows_the_viewer_to_another_scene() {
        let focus = AtomicUsize::new(0);
        let slow = fake("ku", 4, |lines: &[String], _, done: OnLine| {
            for (i, l) in lines.iter().enumerate() {
                std::thread::sleep(Duration::from_millis(2));
                done(i, l.clone());
            }
            Ok(())
        });
        let (mut order, mut jumped) = (Vec::new(), 0);
        run(&[&slow], &cues(1500), &|| focus.load(Ordering::SeqCst), None, &|| false, &mut |e| {
            if let Event::Lines(d) = e {
                order.extend(d.iter().map(|l| l.0));
                if jumped == 0 && order.len() > 60 {
                    focus.store(1200, Ordering::SeqCst);
                    jumped = order.len();
                }
            }
        })
        .unwrap();
        let after = order.iter().skip(jumped).position(|i| *i == 1200).unwrap();
        assert!(after < 120, "the new scene came after {after} other lines");
    }

    #[test]
    fn a_used_up_or_busy_model_hands_over_at_once() {
        for error in [|| status(429, ""), || Error::Daily("20 a day".into()), || status(404, ""), || status(503, "overloaded"), || Error::Network("timeout: receive response".into())] {
            let flash = fake("gemini-a", 1, move |_: &[String], _, _: OnLine| Err(error()));
            let o = collect(&[&flash, &fake("gemini-b", 1, good("b")), &fake("off", 1, good("off"))], 100, 0, None);
            o.result.unwrap();
            complete(&o.lines, 100);
            assert!(o.lines.iter().all(|d| d.1.starts_with("b:")), "{}", error());
            assert!(o.waits.is_empty());
        }
    }

    #[test]
    fn waits_for_a_busy_service_and_goes_on() {
        let f = fake("ku", 2, |lines: &[String], n, done: OnLine| if n < 5 { Err(status(429, "Please retry in 3.2s.")) } else { good("ku")(lines, n, done) });
        let o = collect(&[&f], 50, 0, None);
        o.result.unwrap();
        complete(&o.lines, 50);
        assert!(o.waits.iter().all(|w| w == "rateLimit") && !o.waits.is_empty());
        assert_eq!(retry_after("Please retry in 11.2s."), Some(13));
        assert_eq!(retry_after("Please retry in 20h3m."), None);
        assert_eq!(retry_after("busy"), None);
    }

    #[test]
    fn a_lost_connection_does_not_end_the_job() {
        // Every third request breaks, half of them in the middle of the answer.
        let f = fake("ku", 4, |lines: &[String], n, done: OnLine| {
            if n % 3 == 0 {
                if n % 2 == 0 {
                    done(0, "ku".into());
                }
                return Err(Error::Network("connection reset".into()));
            }
            good("ku")(lines, n, done)
        });
        let o = collect(&[&f], 700, 0, None);
        o.result.unwrap();
        complete(&o.lines, 700);
    }

    #[test]
    fn goes_offline_when_there_is_no_connection_at_all() {
        let dead = |name| fake(name, 1, |_: &[String], _, _: OnLine| Err(Error::Network("down".into())));
        let (a, b) = (dead("gemini-a"), dead("gemini-b"));
        let o = collect(&[&a, &b, &fake("off", 1, good("off"))], 60, 0, None);
        o.result.unwrap();
        assert!(o.lines.iter().all(|d| d.1.starts_with("off:")));
        assert_eq!(a.calls() + b.calls(), 3);
    }

    #[test]
    fn a_line_the_service_refuses_costs_only_that_line() {
        for quiet in [true, false] {
            let f = fake("ku", 4, move |lines: &[String], n, done: OnLine| {
                if lines.iter().any(|l| l == "line 77") {
                    return if quiet { Ok(()) } else { Err(status(400, "Input blocked: prohibited content")) };
                }
                good("ku")(lines, n, done)
            });
            let o = collect(&[&f], 400, 0, None);
            o.result.unwrap();
            complete(&o.lines, 400);
            let english: Vec<_> = o.lines.iter().filter(|l| !l.1.starts_with("ku:")).collect();
            assert_eq!(english, [&(77, "line 77".to_owned())]);
            assert!(f.calls() < 25, "{}", f.calls());
        }
    }

    #[test]
    fn useless_answers_are_reported() {
        let f = fake("ku", 4, |_: &[String], _, _: OnLine| Ok(()));
        assert_eq!(collect(&[&f], 300, 0, None).result.unwrap_err().code(), "translate");
        assert!(f.calls() < 12);
    }

    #[test]
    fn a_wrong_key_and_a_used_up_day_are_reported_at_once() {
        for (error, code, calls) in [(status(403, ""), "badKey", 1), (status(400, "API key not valid"), "badKey", 1), (Error::MissingKey, "missingKey", 1), (Error::Daily("20".into()), "dailyLimit", 2)] {
            let text = error.to_string();
            let make = |name, e: Error| fake(name, 1, move |_: &[String], _, _: OnLine| Err(match &e {
                Error::Status { status, message } => Error::Status { status: *status, message: message.clone() },
                Error::Daily(m) => Error::Daily(m.clone()),
                _ => Error::MissingKey,
            }));
            let again = match &error { Error::Status { status: s, message } => status(*s, message), Error::Daily(m) => Error::Daily(m.clone()), _ => Error::MissingKey };
            let (a, b) = (make("gemini-a", error), make("gemini-b", again));
            let o = collect(&[&a, &b], 30, 0, None);
            assert_eq!(o.result.unwrap_err().code(), code);
            assert_eq!(a.calls() + b.calls(), calls, "{text}");
            assert!(o.waits.is_empty());
        }
    }

    #[test]
    fn stops_when_asked() {
        let seen = AtomicU32::new(0);
        let f = fake("ku", 4, |lines: &[String], n, done: OnLine| { std::thread::sleep(Duration::from_millis(3)); good("ku")(lines, n, done) });
        let r = run(&[&f], &cues(5000), &|| 0, None, &|| seen.load(Ordering::SeqCst) > 0, &mut |_| { seen.fetch_add(1, Ordering::SeqCst); });
        assert_eq!(r.unwrap_err().code(), "cancelled");
        assert!(f.calls() < 20);
    }

    #[test]
    fn second_viewing_comes_from_the_cache() {
        let dir = std::env::temp_dir().join(format!("np-cache-{}", std::process::id()));
        // One line is refused, so it stays English and is not remembered.
        let first = fake("ku", 2, |lines: &[String], n, done: OnLine| if lines.iter().any(|l| l == "line 5") { Ok(()) } else { good("ku")(lines, n, done) });
        collect(&[&first], 80, 0, Some(&dir)).result.unwrap();
        let again = fake("ku", 2, good("ku"));
        let o = collect(&[&again], 80, 40, Some(&dir));
        o.result.unwrap();
        complete(&o.lines, 80);
        assert_eq!(again.calls(), 1, "only the missing line");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_answers_while_they_are_written() {
        let (mut a, mut got) = (Answer::default(), Vec::new());
        let mut after = Vec::new();
        for p in ["```\n0|سڵ", "او<br>هاوڕێ\n٣| باشە", "\n 2 | يەك|دوو\nno number\n99|x\n", "1|كۆتایی"] {
            a.push(p, 4, &mut |i, t| { got.push((i, t)); true }).unwrap();
            after.push(got.len());
        }
        a.finish(4, &mut |i, t| { got.push((i, t)); true }).unwrap();
        assert_eq!(after, [0, 1, 3, 3]);
        assert_eq!(got, [(0, "سڵاو\nهاوڕێ".to_owned()), (3, "باشە".into()), (2, "یەک|دوو".into()), (1, "کۆتایی".into())]);
        assert_eq!(user_message(&["Hi\nyou".into()], &["Before".into()]), "Earlier lines:\nBefore\n\nTranslate:\n0|Hi<br>you\n");
    }

    /// Run by tests/server.py, which starts the server first.
    #[test]
    #[ignore]
    fn shared_server() {
        let Ok(address) = std::env::var("NP_SERVER") else { return };
        let film: Vec<Cue> = (0..700).map(|i| Cue { start: i * 1000, end: i * 1000 + 900, text: format!("Line {i} of it\nor so") }).collect();
        let watch = |from: usize| {
            let (mut lines, begin) = (Vec::new(), Instant::now());
            let server = Online::Shared { address: address.clone() };
            run(&[&server], &film, &|| from, None, &|| false, &mut |e| if let Event::Lines(d) = e { lines.extend(d) }).unwrap();
            complete(&lines, film.len());
            assert!(lines.iter().all(|(i, t)| *t == format!("کوردی Line {i} of it\nor so")), "{:?}", &lines[..3]);
            begin.elapsed()
        };
        println!("first viewer: {:?}", watch(100));
        std::thread::sleep(Duration::from_millis(900));
        println!("second viewer: {:?}", watch(400));
        // One different line makes it another film.
        assert_ne!(film_id(&film), film_id(&film[1..]));
    }

    #[test]
    fn gemini_needs_a_key() {
        let g = Online::Gemini { key: " ".into(), model: String::new() };
        let ask = Ask { film: "", at: &[0], lines: &["a".into()], context: &[] };
        assert_eq!(g.translate(&ask, &mut |_, _| true).unwrap_err().code(), "missingKey");
    }
}

/// How it behaves against a server as fast, and as moody, as Google's is
/// reported to be. Run by hand: `cargo test --release -- --ignored speed --nocapture`
#[cfg(test)]
mod speed {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicU32, AtomicUsize, Ordering},
    };

    #[test]
    #[ignore]
    fn a_whole_film() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        TEST_ADDRESS.set(format!("http://{}/", l.local_addr().unwrap())).unwrap();
        static ASKED: AtomicU32 = AtomicU32::new(0);
        static CONNECTIONS: AtomicU32 = AtomicU32::new(0);
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                CONNECTIONS.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let mut r = BufReader::new(s.try_clone().unwrap());
                    let mut w = &s;
                    loop {
                        let mut size = 0;
                        let mut first = String::new();
                        if r.read_line(&mut first).unwrap_or(0) == 0 {
                            return;
                        }
                        loop {
                            let mut h = String::new();
                            r.read_line(&mut h).unwrap();
                            if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                                size = v.trim().parse().unwrap();
                            }
                            if h.len() < 3 {
                                break;
                            }
                        }
                        let mut body = vec![0; size];
                        r.read_exact(&mut body).unwrap();
                        let n = ASKED.fetch_add(1, Ordering::SeqCst);
                        if n % 7 == 3 {
                            let e = r#"{"error":{"code":503,"message":"The model is overloaded."}}"#;
                            let _ = write!(w, "HTTP/1.1 503 Busy\r\ncontent-length: {}\r\n\r\n{e}", e.len());
                            continue;
                        }
                        let v: Value = serde_json::from_slice(&body).unwrap();
                        let text = v["contents"][0]["parts"][0]["text"].as_str().unwrap().to_owned();
                        let ask = text.split("Translate:\n").last().unwrap().lines().map(str::to_owned).collect::<Vec<_>>();
                        std::thread::sleep(Duration::from_millis(700));
                        let _ = write!(w, "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n");
                        for (k, line) in ask.iter().enumerate() {
                            // 165 tokens a second, about 15 for a line.
                            std::thread::sleep(Duration::from_millis(90));
                            if n % 9 == 5 && k == 20 {
                                return;
                            }
                            let m = json!({"candidates":[{"content":{"parts":[{"text": format!("{line}\n")}]}}]});
                            let m = format!("data: {m}\r\n\r\n");
                            if write!(w, "{:x}\r\n{m}\r\n", m.len()).is_err() {
                                return;
                            }
                        }
                        let _ = write!(w, "0\r\n\r\n");
                    }
                });
            }
        });
        let cues: Vec<Cue> =
            (0..1200).map(|i| Cue { start: i * 5000, end: i * 5000 + 4000, text: format!("line {i}") }).collect();
        let engines: Vec<Online> =
            GEMINI_MODELS.iter().map(|m| Online::Gemini { key: "k".into(), model: (*m).into() }).collect();
        let engines: Vec<&dyn Translator> = engines.iter().map(|e| e as &dyn Translator).collect();
        let focus = AtomicUsize::new(0);
        let begin = Instant::now();
        let (mut count, mut jumped, mut pieces) = (0, None, 0);
        run(&engines, &cues, &|| focus.load(Ordering::SeqCst), None, &|| false, &mut |e| {
            let Event::Lines(d) = e else { return };
            pieces += 1;
            if count == 0 {
                println!("first line on screen after {:?}", begin.elapsed());
            }
            count += d.len();
            if jumped.is_none() && begin.elapsed() > Duration::from_secs(6) {
                println!("after 6 s: {count} lines = {} minutes of film; now jumping to minute 75", count * 5 / 60);
                focus.store(900, Ordering::SeqCst);
                jumped = Some(Instant::now());
            } else if jumped.is_some_and(|_| d.iter().any(|l| l.0 == 900)) {
                println!("that scene is there after {:?}", jumped.unwrap().elapsed());
            }
        })
        .unwrap();
        println!(
            "whole film: {count} lines in {:?}, {} requests, {} connections, {pieces} updates",
            begin.elapsed(),
            ASKED.load(Ordering::SeqCst),
            CONNECTIONS.load(Ordering::SeqCst)
        );
        assert_eq!(count, 1200);
    }
}
