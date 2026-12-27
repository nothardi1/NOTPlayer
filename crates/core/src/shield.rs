//! Ad and tracker blocking, built on the engine used by the Brave browser and
//! on the public EasyList / uBlock Origin filter lists. Those lists also carry
//! the community rules for "please turn off your ad blocker" walls.

use crate::{http, Result};
use adblock::{
    lists::{FilterSet, ParseOptions},
    request::Request,
    resources::{PermissionMask, Resource},
    Engine,
};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, RwLock,
    },
    time::{Duration, SystemTime},
};

const CDN: &str = "https://raw.githubusercontent.com/uBlockOrigin/uAssetsCDN/main/";

struct List {
    file: &'static str,
    url: &'static str,
    /// uBlock Origin's own lists may use its "trusted" page fixes.
    trusted: bool,
}

const LISTS: &[List] = &[
    List { file: "easylist.txt", url: "thirdparties/easylist.txt", trusted: false },
    List { file: "easyprivacy.txt", url: "thirdparties/easyprivacy.txt", trusted: false },
    List { file: "ublock.txt", url: "filters/filters.min.txt", trusted: true },
    List { file: "quick-fixes.txt", url: "filters/quick-fixes.min.txt", trusted: true },
    List { file: "unbreak.txt", url: "filters/unbreak.min.txt", trusted: true },
    List { file: "badware.txt", url: "filters/badware.min.txt", trusted: true },
    List {
        file: "arabic.txt",
        url: "https://raw.githubusercontent.com/easylist/listear/master/Liste_AR.txt",
        trusted: false,
    },
];
/// uBlock Origin's page fixes and stand-in files, converted by
/// `scripts/make-resources.mjs` before a new version.
const RESOURCES_FILE: &str = "fixes.json";
const RESOURCES_URL: &str =
    "https://raw.githubusercontent.com/nothardi1/NOTPlayer/main/data/ublock-resources.json";

/// Works before the first download, so the very first page is already covered.
const STARTER: &str = include_str!("../data/starter-filters.txt");

const REFRESH_AFTER: Duration = Duration::from_secs(24 * 3600);
const TRUSTED: PermissionMask = PermissionMask::from_bits(1);

const EMPTY_IMAGE: &str = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Block,
    /// Blocked, with a harmless stand-in (a base64 `data:` URL) to answer with.
    Replace(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    pub blocked: u64,
    pub rules_ready: bool,
    /// Unix seconds of the last successful list download.
    pub updated: Option<u64>,
}

pub struct Shield {
    engine: RwLock<Engine>,
    enabled: AtomicBool,
    /// Hosts where the user switched blocking off.
    paused: RwLock<HashSet<String>>,
    blocked: AtomicU64,
    full_rules: AtomicBool,
    dir: PathBuf,
    updating: Mutex<()>,
}

impl Shield {
    /// Starts with the built-in rules. Call [`Shield::load_cached`] and then
    /// [`Shield::update`] from a worker thread for the full lists.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            engine: RwLock::new(Engine::new_with_list_text(STARTER)),
            enabled: AtomicBool::new(true),
            paused: RwLock::default(),
            blocked: AtomicU64::new(0),
            full_rules: AtomicBool::new(false),
            dir: dir.into(),
            updating: Mutex::new(()),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn set_paused_hosts(&self, hosts: impl IntoIterator<Item = String>) {
        *self.paused.write().unwrap() = hosts.into_iter().collect();
    }

    pub fn status(&self) -> Status {
        Status {
            enabled: self.enabled.load(Ordering::Relaxed),
            blocked: self.blocked.load(Ordering::Relaxed),
            rules_ready: self.full_rules.load(Ordering::Relaxed),
            updated: modified(&self.dir.join(LISTS[0].file))
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
        }
    }

    fn active_for(&self, page_url: &str) -> bool {
        self.enabled.load(Ordering::Relaxed)
            && host_of(page_url).is_none_or(|h| !self.paused.read().unwrap().contains(&h))
    }

    /// Decides one network request. `kind` is a filter-list resource type such
    /// as `script`, `image`, `subdocument` or `popup`.
    pub fn check(&self, url: &str, page_url: &str, kind: &str) -> Verdict {
        if !url.starts_with("http") && !url.starts_with("ws") {
            return Verdict::Allow;
        }
        // Never block the page the user asked for.
        if kind == "document" || !self.active_for(page_url) {
            return Verdict::Allow;
        }
        let Ok(req) = Request::new(url, page_url, kind, "GET") else {
            return Verdict::Allow;
        };
        let res = self.engine.read().unwrap().check_network_request(&req);
        if !res.should_block() {
            return Verdict::Allow;
        }
        self.blocked.fetch_add(1, Ordering::Relaxed);
        // An empty picture leaves no broken-image icon on the page.
        match res.redirect.or_else(|| (kind == "image").then(|| EMPTY_IMAGE.into())) {
            Some(data) => Verdict::Replace(data),
            None => Verdict::Block,
        }
    }

    /// Should a new window or a sudden redirect be allowed? Same-site windows
    /// are fine; anything on a filter list is not.
    pub fn check_popup(&self, url: &str, page_url: &str) -> Verdict {
        if !self.active_for(page_url) {
            return Verdict::Allow;
        }
        if self.check(url, page_url, "popup") != Verdict::Allow
            || self.check(url, page_url, "subdocument") != Verdict::Allow
        {
            return Verdict::Block;
        }
        if same_site(url, page_url) {
            Verdict::Allow
        } else {
            self.blocked.fetch_add(1, Ordering::Relaxed);
            Verdict::Block
        }
    }

    /// Script to run at document start in every frame of `url`'s host. It hides
    /// ad containers and applies the lists' page fixes. Empty when not needed.
    pub fn page_script(&self, url: &str, top_url: &str) -> String {
        let Some(host) = host_of(url) else { return String::new() };
        if !self.active_for(top_url) {
            return String::new();
        }
        let res = self.engine.read().unwrap().url_cosmetic_resources(url);
        if res.hide_selectors.is_empty() && res.injected_script.is_empty() {
            return String::new();
        }
        let mut selectors: Vec<_> = res.hide_selectors.into_iter().collect();
        selectors.sort();
        format!(
            "(()=>{{if(location.hostname!=={host})return;\
             const k='__np_'+{host};if(window[k])return;\
             Object.defineProperty(window,k,{{value:1}});\n\
             {css}\ntry{{const scriptletGlobals={{}};\n{script}\n}}catch(e){{}}}})();",
            host = js_string(&host),
            css = hide_script(&selectors),
            script = res.injected_script,
        )
    }

    /// Generic hiding rules for the classes and ids that really occur on a page.
    pub fn generic_script(&self, url: &str, classes: &[String], ids: &[String]) -> String {
        if !self.active_for(url) {
            return String::new();
        }
        let engine = self.engine.read().unwrap();
        let res = engine.url_cosmetic_resources(url);
        if res.generichide {
            return String::new();
        }
        let found = engine.hidden_class_id_selectors(classes, ids, &res.exceptions);
        if found.is_empty() {
            String::new()
        } else {
            hide_script(&found)
        }
    }

    /// Loads lists saved by an earlier run. Returns whether the full rules are active.
    pub fn load_cached(&self) -> Result<bool> {
        if !self.dir.join(LISTS[0].file).exists() {
            return Ok(false);
        }
        self.rebuild();
        Ok(true)
    }

    /// Downloads lists older than a day, then swaps in the new rules. One list
    /// failing does not stop the others.
    pub fn update(&self, force: bool) -> Result<Status> {
        let _one_at_a_time = self.updating.lock().unwrap();
        fs::create_dir_all(&self.dir)?;
        let mut changed = false;
        let mut last_error = None;
        for (file, url) in LISTS
            .iter()
            .map(|l| (l.file, if l.url.starts_with("http") { l.url.into() } else { format!("{CDN}{}", l.url) }))
            .chain([(RESOURCES_FILE, RESOURCES_URL.to_string())])
        {
            let path = self.dir.join(file);
            let fresh = modified(&path)
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age < REFRESH_AFTER);
            if fresh && !force {
                continue;
            }
            match http::get_bytes(&url, &[], 40 << 20) {
                Ok(body) if looks_valid(file, &body) => {
                    let tmp = path.with_extension("part");
                    fs::write(&tmp, &body)?;
                    fs::rename(&tmp, &path)?;
                    changed = true;
                }
                Ok(_) => {}
                Err(e) => last_error = Some(e),
            }
        }
        if changed || !self.full_rules.load(Ordering::Relaxed) {
            self.rebuild();
        }
        match last_error {
            Some(e) if !self.full_rules.load(Ordering::Relaxed) => Err(e),
            _ => Ok(self.status()),
        }
    }

    fn rebuild(&self) {
        let mut set = FilterSet::new(false);
        set.add_filter_list(STARTER.to_string(), ParseOptions::default());
        let mut any = false;
        for list in LISTS {
            if let Ok(text) = fs::read_to_string(self.dir.join(list.file)) {
                let mut opts = ParseOptions::default();
                if list.trusted {
                    opts.permissions = TRUSTED;
                }
                set.add_filter_list(only_redirects(&text), opts);
                any = true;
            }
        }
        let mut engine = Engine::new_with_filter_set(set);
        if let Ok(raw) = fs::read(self.dir.join(RESOURCES_FILE)) {
            if let Ok(resources) = serde_json::from_slice::<Vec<Resource>>(&raw) {
                engine.use_resources(resources);
            }
        }
        *self.engine.write().unwrap() = engine;
        self.full_rules.store(any, Ordering::Relaxed);
    }
}

/// `redirect-rule` only says what to answer *if* another rule blocks. The engine
/// blocks by itself when such a rule is also `important`, which took the photos
/// off news sites, so that word is dropped from those rules.
fn only_redirects(list: &str) -> String {
    let fix = |line: &str| match line.rsplit_once('$') {
        Some((pattern, options)) if options.contains("redirect-rule=") => {
            let kept: Vec<_> = options.split(',').filter(|o| *o != "important").collect();
            format!("{pattern}${}", kept.join(","))
        }
        _ => line.to_owned(),
    };
    list.lines().map(fix).collect::<Vec<_>>().join("\n")
}

/// Splits a base64 `data:` URL into its type and content.
pub fn data_parts(url: &str) -> Option<(&str, Vec<u8>)> {
    let (mime, body) = url.strip_prefix("data:")?.split_once(";base64,")?;
    Some((mime, base64::Engine::decode(&base64::engine::general_purpose::STANDARD, body).ok()?))
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Guards against saving an error page or a captive-portal login as a list.
fn looks_valid(file: &str, body: &[u8]) -> bool {
    if file.ends_with(".json") {
        body.starts_with(b"[") && body.len() > 10_000
    } else {
        body.len() > 5_000 && !body.trim_ascii_start().starts_with(b"<")
    }
}

/// Uses constructed style sheets first, because a page's own security policy
/// can forbid inline `<style>` elements.
fn hide_script(selectors: &[String]) -> String {
    if selectors.is_empty() {
        return String::new();
    }
    let list = serde_json::to_string(selectors).unwrap_or_else(|_| "[]".into());
    format!(
        "(()=>{{const css={list}.map(s=>s+'{{display:none!important}}').join('\\n');\
         try{{const s=new CSSStyleSheet();s.replaceSync(css);\
         document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}}\
         catch(e){{const s=document.createElement('style');s.textContent=css;\
         (document.head||document.documentElement).append(s)}}}})();"
    )
}

pub fn js_string(s: &str) -> String {
    serde_json::to_string(s)
        .unwrap_or_else(|_| "\"\"".into())
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

pub fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url).ok()?.host_str().map(str::to_lowercase)
}

/// True when both addresses belong to the same registrable domain.
pub fn same_site(a: &str, b: &str) -> bool {
    Request::new(a, b, "other", "GET").is_ok_and(|r| !r.is_third_party)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shield() -> Shield {
        Shield::new(std::env::temp_dir().join("np-shield-none"))
    }

    #[test]
    fn starter_rules_block_ads_but_not_video() {
        let s = shield();
        let page = "https://movies.example/watch";
        assert_eq!(s.check("https://securepubads.g.doubleclick.net/tag/js/gpt.js", page, "script"), Verdict::Block);
        assert_eq!(s.check("https://cdn.movies.example/film/index.m3u8", page, "xmlhttprequest"), Verdict::Allow);
        assert_eq!(s.status().blocked, 1);
    }

    #[test]
    fn never_blocks_the_page_itself() {
        let s = shield();
        assert_eq!(s.check("https://doubleclick.net/", "https://doubleclick.net/", "document"), Verdict::Allow);
    }

    #[test]
    fn pausing_works_per_host() {
        let s = shield();
        s.set_paused_hosts(["movies.example".to_string()]);
        let ad = "https://securepubads.g.doubleclick.net/tag/js/gpt.js";
        assert_eq!(s.check(ad, "https://movies.example/watch", "script"), Verdict::Allow);
        assert_eq!(s.check(ad, "https://other.example/watch", "script"), Verdict::Block);
        s.set_enabled(false);
        assert_eq!(s.check(ad, "https://other.example/watch", "script"), Verdict::Allow);
    }

    #[test]
    fn popups_only_open_on_the_same_site() {
        let s = shield();
        let page = "https://www.movies.example/watch";
        assert_eq!(s.check_popup("https://player.movies.example/ep2", page), Verdict::Allow);
        assert_eq!(s.check_popup("https://win-a-prize.example.org/", page), Verdict::Block);
    }

    #[test]
    fn redirect_rules_do_not_block_by_themselves() {
        let list = "||news.example/images/$image,1p,redirect-rule=1x1.gif,important\n||ads.example^$important\n##.ad";
        assert_eq!(only_redirects(list), "||news.example/images/$image,1p,redirect-rule=1x1.gif\n||ads.example^$important\n##.ad");
        assert_eq!(only_redirects(&only_redirects(list)), only_redirects(list));
    }

    #[test]
    fn blocked_pictures_become_empty_ones() {
        let s = shield();
        let v = s.check("https://securepubads.g.doubleclick.net/banner.gif", "https://movies.example/", "image");
        assert!(matches!(v, Verdict::Replace(d) if data_parts(&d).unwrap().1.starts_with(b"GIF89a")));
    }

    #[test]
    fn strings_cannot_break_out_of_scripts() {
        assert_eq!(js_string("a\"</script>"), "\"a\\\"\\u003c/script>\"");
    }

    #[test]
    fn error_pages_are_not_saved_as_lists() {
        let html = format!("<!doctype html>{}", "x".repeat(9000));
        assert!(!looks_valid("easylist.txt", html.as_bytes()));
        assert!(!looks_valid("fixes.json", b"{}"));
    }

    /// Needs the network: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn full_lists_download_and_apply() {
        let dir = std::env::temp_dir().join(format!("np-shield-{}", std::process::id()));
        let s = Shield::new(&dir);
        let t = std::time::Instant::now();
        let status = s.update(true).unwrap();
        println!("download + build: {:?}", t.elapsed());
        assert!(status.rules_ready);

        let t = std::time::Instant::now();
        let again = Shield::new(&dir);
        assert!(again.load_cached().unwrap());
        println!("start from cache: {:?}", t.elapsed());

        let page = "https://movies.example/watch";
        // Answered with a stand-in, so pages that look for the ad code do not complain.
        let ad = again.check("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", page, "script");
        assert!(matches!(&ad, Verdict::Replace(d) if data_parts(d).is_some_and(|(m, b)| m.contains("javascript") && b.len() > 500)), "{ad:?}");
        assert_eq!(again.check("https://movies.example/app.js", page, "script"), Verdict::Allow);
        let photo = "https://images.rudaw.net/images/asset/news/20261227195543_photo.jpg?width=1080";
        assert_eq!(again.check(photo, "https://www.rudaw.net/sorani", "image"), Verdict::Allow);
        let yt = again.page_script("https://www.youtube.com/watch?v=x", "https://www.youtube.com/watch?v=x");
        println!("youtube page script: {} bytes", yt.len());
        assert!(yt.contains("www.youtube.com") && yt.contains("function safeSelf"), "page fixes are missing");

        let t = std::time::Instant::now();
        for i in 0..10_000 {
            again.check(&format!("https://cdn{i}.example.net/a/{i}.js"), page, "script");
        }
        println!("10,000 checks: {:?}", t.elapsed());
        let _ = fs::remove_dir_all(dir);
    }
}
