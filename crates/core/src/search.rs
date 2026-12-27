//! Looks for a film in one site by using the site's own search. First by asking
//! for its page of results, which is quick. Many sites only build that page with
//! scripts, so then a hidden web view opens the site and types into its search
//! box. If that finds nothing either, the viewer can open the site's search.

use crate::{http, titles::{plain, read, sel, text_of, understand, Facts, Title}};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

const LIMIT: Duration = Duration::from_secs(12);
const MAX_PAGE: u64 = 6 << 20;
const MOST: usize = 14;
const LIMIT_BY_HAND: Duration = Duration::from_secs(24);
/// How long a finished page may still take to show its first result.
const PATIENCE: Duration = Duration::from_secs(5);
/// Asks for a page the way a browser does, and still says who it is.
const HEADERS: &[(&str, &str)] = &[
    ("user-agent", concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36 NOTPlayer/", env!("CARGO_PKG_VERSION"))),
    ("accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8"),
    ("accept-language", "en,ckb;q=0.8,ku;q=0.7,ar;q=0.6"),
];

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Answer {
    /// The site's own page with the results, or empty if it has no search.
    pub page: String,
    pub found: Vec<Title>,
}

/// What is known about a site's search: an address with `{}` for the words,
/// or `{%}` and `{-}` where spaces are written as `%20` and `-`.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Known {
    address: String,
    at: u64,
}

/// A hidden web page that can be steered from here.
pub trait Page {
    fn open(&mut self, url: &str) -> std::result::Result<(), String>;
    /// Runs a script and returns its result as JSON.
    fn run(&mut self, script: &str) -> std::result::Result<String, String>;
}

fn ask<T: serde::de::DeserializeOwned>(page: &mut dyn Page, call: &str) -> Option<T> {
    // The page may have moved on, so what the call needs comes with it every time.
    let script = format!("(()=>{{{}\nreturn window[CH].{call}}})()", include_str!("reader.js"));
    serde_json::from_str(&page.run(&script).ok()?).ok()
}

#[derive(Default, Deserialize)]
struct Look {
    url: String,
    ready: bool,
    links: usize,
    hits: usize,
}

/// Searches in a hidden page. `known` is the address of the results, or empty if that is not known.
pub fn by_hand(page: &mut dyn Page, site: &str, known: &str, words: &str, cache: &Path, go_on: &dyn Fn() -> bool) -> Answer {
    let mut answer = Answer { page: known.into(), found: vec![] };
    let Ok(base) = Url::parse(site) else { return answer };
    let said = serde_json::Value::from(words.trim()).to_string();
    if page.open(if known.is_empty() { site } else { known }).is_err() {
        return answer;
    }
    let (begin, mut asked, mut typed) = (Instant::now(), (!known.is_empty()).then(Instant::now), false);
    let (mut before, mut steps, mut read_at) = (Look::default(), 0, 0);
    let (mut by_address, mut again) = (true, false);
    while begin.elapsed() < LIMIT_BY_HAND && go_on() {
        std::thread::sleep(Duration::from_millis(350));
        let Some(now) = ask::<Look>(page, &format!("look({said})")) else { continue };
        let Some(at) = Url::parse(&now.url).ok().filter(|u| u.scheme().starts_with("http")) else { continue };
        let calm = now.url == before.url && now.links == before.links;
        if let Some(since) = asked {
            // Read once it stands still, and again only if more has come.
            if now.hits > 0 && calm && now.hits != read_at {
                read_at = now.hits;
                let html: String = ask(page, "html()").unwrap_or_default();
                answer.found = results(&at, &at, &html, words);
                // Without pictures these may only be suggestions, shown until the real results come.
                let sure = answer.found.iter().any(|f| !f.image.is_empty());
                if !answer.found.is_empty() && !sure && since.elapsed() < PATIENCE {
                    read_at = 0;
                } else if !answer.found.is_empty() {
                    if typed {
                        learn(&base, &at, words, cache);
                        answer.page = at.into();
                    }
                    return answer;
                }
            }
            if calm && now.ready && since.elapsed() > PATIENCE {
                if typed {
                    if learn(&base, &at, words, cache) {
                        answer.page = at.into();
                    } else if !again {
                        // Typed into a page that was not awake yet.
                        again = true;
                        asked = Some(Instant::now());
                        let _: Option<String> = ask(page, &format!("ask({said})"));
                        continue;
                    }
                    break;
                }
                // Some sites ignore the address and only answer to typing.
                asked = None;
                by_address = false;
                let _ = page.open(site);
            }
        } else if (now.ready && calm) || (now.links > 10 && calm && begin.elapsed() > Duration::from_secs(5)) {
            let html: String = ask(page, "html()").unwrap_or_default();
            let pattern = by_address.then(|| discover(&at, &html, &mut |_| None)).flatten();
            if let Some(address) = pattern.and_then(|p| { let a = fill(&p, words); remember(&base, cache, &p); a }) {
                answer.page = address.to_string();
                asked = Some(Instant::now());
                let _ = page.open(address.as_str());
            } else {
                steps += 1;
                let step: String = if steps < 6 { ask(page, &format!("ask({said})")).unwrap_or_default() } else { String::new() };
                match step.as_str() {
                    "typed" => (asked, typed) = (Some(Instant::now()), true),
                    "opened" => {}
                    link if link.starts_with("http") => drop(page.open(link)),
                    // Perhaps it is still being built.
                    _ if steps < 4 => std::thread::sleep(Duration::from_millis(700)),
                    // No search at all. Smaller sites have everything on their first page.
                    _ => {
                        answer.found = results(&at, &at, &html, words);
                        answer.page = site.into();
                        break;
                    }
                }
            }
        }
        before = now;
    }
    answer
}

/// After typing, the address often shows how to ask next time.
fn learn(base: &Url, at: &Url, words: &str, cache: &Path) -> bool {
    let coded: String = url::form_urlencoded::byte_serialize(words.trim().as_bytes()).collect();
    let forms = [(coded.clone(), "{}"), (coded.replace('+', "%20"), "{%}"), (coded.replace('+', "-"), "{-}")];
    let Some((form, place)) = forms.iter().find(|f| at.as_str().contains(f.0.as_str())) else { return false };
    let mut address = at.clone();
    address.set_fragment(None);
    let pattern = address.as_str().replacen(form.as_str(), place, 1);
    if pattern.contains(place) {
        remember(base, cache, &pattern);
    }
    true
}

/// `hint` is the search address from the list of sites, if its owner gave one.
pub fn search(site: &str, hint: &str, words: &str, cache: &Path) -> Answer {
    let Ok(base) = Url::parse(site) else { return Answer::default() };
    let words = words.trim();
    let pattern = if hint.contains("{}") { Some(hint.to_owned()) } else { pattern_of(&base, cache) };
    let Some(address) = pattern.and_then(|p| fill(&p, words)) else { return Answer::default() };
    let found = http::get_page(address.as_str(), HEADERS, MAX_PAGE, LIMIT).map(|(at, html)| results(&at, &address, &html, words)).unwrap_or_default();
    Answer { page: address.into(), found }
}

fn fill(pattern: &str, words: &str) -> Option<Url> {
    let coded: String = url::form_urlencoded::byte_serialize(words.trim().as_bytes()).collect();
    // Learned from a site that writes spaces in its own way.
    let pattern = &pattern.replace("{%}", &coded.replace('+', "%20")).replace("{-}", &coded.replace('+', "-"));
    // A plus sign only means a space after the question mark.
    let coded = if pattern.find('?').is_some_and(|q| q < pattern.find("{}").unwrap_or(0)) { coded } else { coded.replace('+', "%20") };
    Url::parse(&pattern.replace("{}", &coded)).ok().filter(|u| matches!(u.scheme(), "http" | "https"))
}

/// Name and picture of the film at an address. If the page refuses, the address itself has to do.
pub fn look_up(address: &str) -> Option<Title> {
    let page = http::get_page(address, HEADERS, MAX_PAGE, LIMIT).ok().and_then(|(at, html)| understand(&read(at.as_str(), &Html::parse_document(&html))));
    page.or_else(|| {
        let url = Url::parse(address).ok()?;
        let last = url.path_segments()?.rfind(|s| s.chars().any(char::is_alphabetic))?.to_owned();
        let words = last.rsplit_once('.').map_or(last.as_str(), |l| l.0).replace(['-', '_', '+'], " ");
        understand(&Facts { url: address.into(), title: words, ..Default::default() })
    })
}

// ------------------------------------------------------ finding a site's search
static FILE: Mutex<()> = Mutex::new(());

fn stored(cache: &Path) -> BTreeMap<String, Known> {
    fs::read(cache.join("search.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// `pattern` is empty for a site where none was found.
fn remember(base: &Url, cache: &Path, pattern: &str) {
    let Some(host) = base.host_str() else { return };
    let _one = FILE.lock();
    let mut all = stored(cache);
    all.insert(host.into(), Known { address: pattern.into(), at: today() });
    let _ = fs::create_dir_all(cache);
    let _ = fs::write(cache.join("search.json"), serde_json::to_vec(&all).unwrap_or_default());
}

fn pattern_of(base: &Url, cache: &Path) -> Option<String> {
    let host = base.host_str()?.to_owned();
    let day = 24 * 3600;
    let known = { let _one = FILE.lock(); stored(cache).remove(&host) };
    if let Some(k) = known.filter(|k| today().saturating_sub(k.at) < if k.address.is_empty() { day } else { 14 * day }) {
        return Some(k.address).filter(|a| !a.is_empty());
    }
    // Being offline says nothing about the site, so it is not remembered.
    let (at, html) = http::get_page(base.as_str(), HEADERS, MAX_PAGE, LIMIT).ok()?;
    let found = discover(&at, &html, &mut |u| http::get_page(u, HEADERS, 200_000, LIMIT).ok().map(|p| p.1));
    remember(base, cache, found.as_deref().unwrap_or_default());
    found
}

/// Its search form, what it tells search engines, what it tells browsers, or WordPress' habit.
fn discover(at: &Url, html: &str, get: &mut dyn FnMut(&str) -> Option<String>) -> Option<String> {
    let doc = Html::parse_document(html);
    let field = sel("input");
    for form in doc.select(&sel("form")) {
        if form.attr("method").is_some_and(|m| m.eq_ignore_ascii_case("post")) {
            continue;
        }
        let about = format!("{} {} {}", form.attr("role").unwrap_or(""), form.attr("class").unwrap_or(""), form.attr("id").unwrap_or("")).to_lowercase();
        let is_words = |i: &ElementRef| {
            let (kind, name) = (i.attr("type").unwrap_or("text").to_lowercase(), i.attr("name").unwrap_or("").to_lowercase());
            !name.is_empty() && (kind == "search" || (kind == "text" && (about.contains("search") || ["s", "q", "query", "search", "keyword", "keywords", "k", "term", "story"].contains(&name.as_str()))))
        };
        let Some(words) = form.select(&field).find(is_words) else { continue };
        let Ok(mut address) = at.join(form.attr("action").unwrap_or("")) else { continue };
        address.set_fragment(None);
        address.set_query(None);
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        for i in form.select(&field).filter(|i| i.attr("type") == Some("hidden")) {
            if let Some(n) = i.attr("name").filter(|n| !n.is_empty()) {
                query.append_pair(n, i.attr("value").unwrap_or(""));
            }
        }
        let rest = query.finish();
        let name: String = url::form_urlencoded::byte_serialize(words.attr("name")?.as_bytes()).collect();
        return Some(format!("{address}?{rest}{}{name}={{}}", if rest.is_empty() { "" } else { "&" }));
    }
    static ACTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""(?:urlTemplate|target)"\s*:\s*"([^"]{1,400}\{\s*search_term[^}]*\}[^"]{0,200})""#).unwrap());
    static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\s*search_?[tT]erm[^}]*\}").unwrap());
    if let Some(c) = ACTION.captures(html) {
        let address = WORDS.replace(&c[1].replace("\\/", "/"), "{}").into_owned();
        if address.starts_with("http") {
            return Some(address);
        }
    }
    if let Some(link) = doc.select(&sel("link[rel='search'][href]")).next().and_then(|l| at.join(l.attr("href")?).ok()) {
        static TEMPLATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"template="(https?://[^"]{1,400}\{searchTerms\}[^"]{0,200})""#).unwrap());
        if let Some(c) = get(link.as_str()).as_deref().and_then(|t| TEMPLATE.captures(t)) {
            // Parts with a question mark may be left out.
            static OPTIONAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?&][^&{}=]+=\{[^}]*\?\}").unwrap());
            return Some(OPTIONAL.replace_all(&c[1].replace("&amp;", "&").replace("{searchTerms}", "{}"), "").into_owned());
        }
    }
    html.contains("/wp-content/").then(|| at.join("/").ok()).flatten().map(|h| format!("{h}?s={{}}"))
}

// ---------------------------------------------------------- reading the results
struct Found {
    name: String,
    url: String,
    image: String,
}

fn results(at: &Url, asked: &Url, html: &str, words: &str) -> Vec<Title> {
    let doc = Html::parse_document(html);
    let words = plain(words);
    let words: Vec<&str> = words.split(' ').filter(|w| !matches!(*w, "" | "the" | "a" | "of")).collect();
    if words.is_empty() {
        return vec![];
    }
    // Two words must both be there; of more, one may be spelled differently.
    let enough = if words.len() < 3 { words.len() } else { words.len() - 1 };
    let score = |t: &str| words.iter().filter(|w| t.contains(**w)).count();

    // With a single result, some sites go straight to it.
    if at.path() != asked.path() && at.path().len() > 1 {
        if let Some(t) = understand(&read(at.as_str(), &doc)).filter(|t| score(&plain(&t.name)) >= enough) {
            return vec![t];
        }
    }
    static NOT_FILMS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)/(?:tags?|categor(?:y|ies)|genres?|authors?|page|login|register|sign-?(?:in|up)|wp-[a-z]+|feed|years?|countr(?:y|ies)|actors?|directors?|cast|persons?|people|search|results|channel|user)(?:/|$)|/@").unwrap());
    let (img, heading, link) = (sel("img, source, [style*='url(']"), sel("h1, h2, h3, h4, h5, h6"), sel("a[href]"));
    let site = |u: &Url| u.host_str().map(|h| h.trim_start_matches("www.").to_owned()).unwrap_or_default();
    let home = site(at);
    let mut order: Vec<String> = vec![];
    let mut all: BTreeMap<String, (Found, usize)> = BTreeMap::new();
    for a in doc.select(&link) {
        let Some(mut url) = a.attr("href").and_then(|h| at.join(h.trim()).ok()) else { continue };
        url.set_fragment(None);
        let host = site(&url);
        let ours = host == home || host.ends_with(&format!(".{home}")) || home.ends_with(&format!(".{host}"));
        if !ours || !matches!(url.scheme(), "http" | "https") || (url.path().len() < 2 && url.query().is_none()) || NOT_FILMS.is_match(url.path()) || url == *at {
            continue;
        }
        let inside = a.select(&img).find_map(|i| Some((i, picture(&i, at)?)));
        let alt = a.select(&img).find_map(|i| i.attr("alt")).unwrap_or("");
        let head = a.select(&heading).next().map(text_of).unwrap_or_default();
        let whole = text_of(a);
        // Written for screen readers: "View Night Train".
        static SPOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:view|open|play|go to|link to)\s+").unwrap());
        let label = a.attr("aria-label").unwrap_or("");
        let names = [head.as_str(), a.attr("title").unwrap_or(""), alt, SPOKEN.find(label).map_or(label, |m| &label[m.end()..]), whole.as_str()];
        let slug = plain(&url.path().replace(['-', '_', '/', '.'], " "));
        let Some((name, points)) = names.iter().map(|n| n.trim()).filter(|n| (2..160).contains(&n.chars().count())).map(|n| (n, score(&plain(n)))).reduce(|a, b| if b.1 > a.1 { b } else { a }) else {
            // A bare picture: its name may come from another link to the same page.
            if let Some((_, image)) = inside {
                all.entry(url.to_string()).and_modify(|f| if f.0.image.is_empty() { f.0.image = image.clone() }).or_insert_with(|| (Found { name: String::new(), url: url.to_string(), image }, 0));
            }
            continue;
        };
        let image = inside.map(|i| i.1).or_else(|| nearby(a, at, &img, &link)).unwrap_or_default();
        // A name in another language still counts, but not links that only repeat the words, such as other kinds of search.
        let points = points.max(if score(&slug) >= enough && !image.is_empty() { enough } else { 0 });
        let key = url.to_string();
        let entry = all.entry(key.clone()).or_insert_with(|| (Found { name: String::new(), url: key.clone(), image: String::new() }, 0));
        if entry.0.name.is_empty() || points > entry.1 {
            entry.0.name = name.to_owned();
        }
        if entry.0.image.is_empty() {
            entry.0.image = image;
        }
        if points >= enough && entry.1 < enough {
            order.push(key);
        }
        entry.1 = entry.1.max(points);
    }
    let mut out: Vec<(Found, usize)> = order.into_iter().filter_map(|k| all.remove(&k)).filter(|f| f.1 >= enough).collect();
    // Results have pictures; menus and lists at the side usually do not.
    if out.iter().any(|f| !f.0.image.is_empty()) {
        out.retain(|f| !f.0.image.is_empty());
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.1));
    let mut names = HashSet::new();
    out.into_iter()
        .map(|f| f.0)
        .filter(|f| names.insert((plain(&f.name), f.image.clone())))
        .filter_map(|f| understand(&Facts { url: f.url, title: f.name, poster: f.image, ..Default::default() }))
        .take(MOST)
        .collect()
}

/// The picture of the same card, when it is not inside the link itself.
fn nearby(a: ElementRef, at: &Url, img: &Selector, link: &Selector) -> Option<String> {
    for card in a.ancestors().filter_map(ElementRef::wrap).take(4) {
        let targets: HashSet<&str> = card.select(link).filter_map(|l| l.attr("href")).take(8).collect();
        // One picture in several sizes sits in one `<picture>`.
        let frame = |i: &ElementRef| i.parent().filter(|p| p.value().as_element().is_some_and(|e| e.name() == "picture")).map_or(i.id(), |p| p.id());
        let mut frames = HashSet::new();
        let pictures: HashSet<String> = card.select(img).filter_map(|i| Some((frame(&i), picture(&i, at)?))).filter(|p| frames.insert(p.0)).map(|p| p.1).collect();
        // With several, this is no longer one card but a group of them.
        if targets.len() > 4 || pictures.len() > 1 {
            return None;
        }
        if !pictures.is_empty() {
            return pictures.into_iter().next();
        }
    }
    None
}

/// Pictures that load late keep their real address in another attribute.
fn picture(i: &ElementRef, at: &Url) -> Option<String> {
    static BACKGROUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"url\(\s*["']?([^"')]+)"#).unwrap());
    if let Some(c) = i.attr("style").and_then(|s| BACKGROUND.captures(s)) {
        return at.join(&c[1]).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.as_str().len() < 1500).map(String::from);
    }
    ["data-src", "data-lazy-src", "data-original", "data-srcset", "data-lazy-srcset", "src", "srcset"].iter().find_map(|k| {
        let first = i.attr(k)?.trim().split([' ', ',']).next()?;
        let low = first.to_lowercase();
        if first.is_empty() || low.starts_with("data:") || ["placeholder", "blank.", "spacer", "lazy", "loading", "/logo", "avatar"].iter().any(|w| low.contains(w)) {
            return None;
        }
        at.join(first).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.as_str().len() < 1500).map(String::from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }
    fn found(html: &str, words: &str) -> Vec<(String, String, String)> {
        let at = Url::parse("https://films.example/?s=x").unwrap();
        results(&at, &at, html, words).into_iter().map(|f| (f.name, f.url.replace("https://films.example", ""), f.image.replace("https://films.example", ""))).collect()
    }

    #[test]
    fn finds_a_sites_search() {
        let at = Url::parse("https://films.example/home/").unwrap();
        let of = |html: &str| discover(&at, html, &mut none);
        assert_eq!(of(r#"<form method=post><input type=search name=x></form><form action="/find" method="GET"><input type=hidden name=type value="film b"><input name="q" type="text"></form>"#).unwrap(), "https://films.example/find?type=film+b&q={}");
        assert_eq!(of(r#"<form class="newsletter"><input type=text name=email></form><script type="application/ld+json">{"potentialAction":{"target":{"@type":"EntryPoint","urlTemplate":"https:\/\/films.example\/search\/{search_term_string}"}}}</script>"#).unwrap(), "https://films.example/search/{}");
        assert_eq!(of(r#"<link href="/wp-content/a.css">"#).unwrap(), "https://films.example/?s={}");
        assert_eq!(discover(&at, r#"<link rel="search" href="/os.xml">"#, &mut |u| (u == "https://films.example/os.xml").then(|| r#"<Url type="text/html" template="https://films.example/r?a=1&amp;q={searchTerms}&amp;page={startPage?}"/>"#.into())).unwrap(), "https://films.example/r?a=1&q={}");
        assert_eq!(of("<p>nothing</p>"), None);
        assert_eq!(fill("https://a.example/s/{}", "night train").unwrap().as_str(), "https://a.example/s/night%20train");
        assert_eq!(fill("https://a.example/?q={}", "شەو & x").unwrap().query().unwrap(), "q=%D8%B4%DB%95%D9%88+%26+x");
        assert_eq!(fill("https://a.example/?q={%}", "night train").unwrap().query().unwrap(), "q=night%20train");
        assert_eq!(fill("https://a.example/find-{-}", "night train").unwrap().path(), "/find-night-train");
        assert_eq!(fill("javascript:{}", "x"), None);
    }

    #[test]
    fn reads_result_pages() {
        // Picture and name in one link, with the real picture loaded late.
        let one = r#"<nav><a href="/genre/night-train">Night train films</a><a href="/">Night Train home</a></nav>
            <article><a href="/night-train/"><img src="data:image/gif;base64,x" data-src="/p/1.jpg" alt="Night Train"><h2>Night Train (2020)</h2></a></article>
            <article><a href="/other/"><img src="/p/2.jpg"><h2>Another film</h2></a></article>
            <a href="https://ads.example/night-train">Night Train</a>"#;
        assert_eq!(found(one, "night train"), [("Night Train (2020)".into(), "/night-train/".into(), "/p/1.jpg".into())]);
        // Separate links for picture and name, and the picture beside the link.
        let two = r#"<div class=item><a href="/m/7"><img src="/p/7.jpg"></a><h3><a href="/m/7">THE NIGHT TRAIN</a></h3></div>
            <li><img src="/p/8.jpg"><div><a href="/m/8" title="Night Train 2">more</a></div></li><a href="/m/9">Night train news</a>"#;
        assert_eq!(found(two, "Night Train"), [("THE NIGHT TRAIN".into(), "/m/7".into(), "/p/7.jpg".into()), ("Night Train 2".into(), "/m/8".into(), "/p/8.jpg".into())]);
        // The name can be in Kurdish while the address has the English one.
        assert_eq!(found(r#"<a href="/film/night-train"><img src="/p/3.jpg"><b>شەمەندەفەری شەو</b></a>"#, "night train")[0].0, "شەمەندەفەری شەو");
        assert_eq!(found(r#"<a href="/film/3"><img src="/p/3.jpg" alt="شەوي درێژ"></a>"#, "شەوی").len(), 1);
        // The link is empty and lies beside the picture, which comes in two sizes.
        let sizes = r#"<div><div><picture><source srcset="/p/5.jpg?s=600"><source srcset="/p/5.jpg?s=480"><img src="data:image/png;base64,x" alt="Night"></picture></div><a href="/f/5" aria-label="View Night"></a></div>"#;
        assert_eq!(found(&format!("{sizes}{}", sizes.replace('5', "6")), "night"), [("Night".into(), "/f/5".into(), "/p/5.jpg?s=600".into()), ("Night".into(), "/f/6".into(), "/p/6.jpg?s=600".into())]);
        assert_eq!(found(r#"<a href="/f/4"><i style="background-image: url('/p/4.jpg')"></i>Night</a>"#, "night")[0].2, "/p/4.jpg");
        assert!(found("<a href=/x>something</a><a href='/web/*/night'>Web Sites</a>", "night").is_empty());
        assert!(found("", "the").is_empty());
    }

    /// A site that only works with scripts: a button shows the search box, and typing changes the page.
    struct Scripted { step: usize, looks: usize, opened: Vec<String> }
    impl Page for Scripted {
        fn open(&mut self, url: &str) -> std::result::Result<(), String> {
            self.opened.push(url.into());
            (self.step, self.looks) = (if url.contains("find=") { 2 } else { 0 }, 0);
            Ok(())
        }
        fn run(&mut self, script: &str) -> std::result::Result<String, String> {
            let call = script.rsplit("window[CH].").next().unwrap();
            let url = if self.step == 2 { "https://js.example/r?find=night+train#top" } else { "https://js.example/" };
            Ok(if call.starts_with("look(\"night train\")") {
                self.looks += 1;
                format!(r#"{{"url":"{url}","ready":true,"links":9,"hits":{}}}"#, if self.step == 2 && self.looks > 1 { 1 } else { 0 })
            } else if call.starts_with("ask(") {
                (self.step, self.looks) = (self.step + 1, 0);
                if self.step == 1 { "\"opened\"".into() } else { "\"typed\"".into() }
            } else {
                serde_json::json!(if self.step == 2 { "<a href='/f/1'><img src='/1.jpg' alt='Night Train'></a>" } else { "<p>start" }).to_string()
            })
        }
    }

    #[test]
    fn searches_by_hand_and_learns_the_address() {
        let dir = std::env::temp_dir().join(format!("np-hand-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut page = Scripted { step: 0, looks: 0, opened: vec![] };
        let a = by_hand(&mut page, "https://js.example/", "", " night train", &dir, &|| true);
        assert_eq!((a.found.len(), a.found[0].url.as_str(), a.page.as_str()), (1, "https://js.example/f/1", "https://js.example/r?find=night+train#top"));
        let known = pattern_of(&Url::parse("https://js.example/").unwrap(), &dir).unwrap();
        assert_eq!(known, "https://js.example/r?find={}");
        let a = by_hand(&mut page, "https://js.example/", fill(&known, "night train").unwrap().as_str(), "night train", &dir, &|| true);
        assert_eq!((a.found.len(), page.opened.last().unwrap().as_str()), (1, "https://js.example/r?find=night+train"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn asks_the_site_and_remembers_how() {
        use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
        let starts = Arc::new(AtomicUsize::new(0));
        let count = starts.clone();
        let at = http::tests::serve(move |path, _| {
            let (head, body) = match path {
                "/" => { count.fetch_add(1, Ordering::SeqCst); ("200 OK", "<form action=/find><input type=search name=q></form>") }
                "/find?q=night+train" => ("200 OK", "<a href=/f/1><img src=/1.jpg alt='Night Train'></a>"),
                "/find?q=single" => ("302 Found\r\nlocation: /f/single", ""),
                "/f/single" => ("200 OK", "<title>Single</title><meta property=og:image content=/s.jpg>"),
                _ => ("403 Forbidden", "no"),
            };
            format!("HTTP/1.1 {head}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).into_bytes()
        });
        let dir = std::env::temp_dir().join(format!("np-search-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let a = search(&at, "", "night train", &dir);
        assert_eq!((a.page, a.found.len(), a.found[0].image.clone()), (format!("{at}/find?q=night+train"), 1, format!("{at}/1.jpg")));
        let one = search(&at, "", "single", &dir).found.remove(0);
        assert_eq!((one.name, one.url, one.image), ("Single".into(), format!("{at}/f/single"), format!("{at}/s.jpg")));
        // A page that refuses can still be opened by hand.
        assert_eq!(search(&at, "", "blocked", &dir), Answer { page: format!("{at}/find?q=blocked"), found: vec![] });
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert_eq!(search(&at, &format!("{at}/find?q={{}}"), "night train", &dir).found.len(), 1);
        let t = look_up(&format!("{at}/f/single")).unwrap();
        assert_eq!((t.name, t.image), ("Single".into(), format!("{at}/s.jpg")));
        assert_eq!(look_up(&format!("{at}/gone/night-train-s01e02.html")).map(|t| (t.name, t.episode)), Some(("night train".into(), Some(2))));
        assert_eq!(look_up("not an address"), None);
        let _ = fs::remove_dir_all(dir);
    }
}
