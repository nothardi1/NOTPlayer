//! Finds out which film or episode a page is about, from what the page says
//! about itself: its data for search engines, its preview for social networks,
//! its heading, and as a last resort its address.

use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};
use url::Url;

/// What `page.js` or `read` found on a page. Nothing in it is trusted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub url: String,
    pub title: String,
    pub heading: String,
    /// `og:title`, `og:image` and the like.
    pub meta: BTreeMap<String, String>,
    pub items: Vec<Item>,
    /// The still picture of the video.
    pub poster: String,
    /// The picture that looks most like a film poster.
    pub picture: String,
}

/// A film, series or episode in the page's schema.org data.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: String,
    pub name: String,
    pub image: String,
    pub series: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Title {
    /// The same for every episode of a series on one site.
    pub key: String,
    pub name: String,
    pub url: String,
    pub image: String,
    pub site: String,
    pub series: bool,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

macro_rules! regex {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).unwrap());
    };
}
regex!(BOTH, r"(?i)\bs(?:eason)?\s*(\d{1,2})\s*[.:,\-_ ]?\s*e(?:p|pisode)?\.?\s*(\d{1,4})\b|\b(\d{1,2})x(\d{1,3})\b");
regex!(SEASON, r"(?i)(?:\bseason|\bsezona?|وەرزی|وەرز|سیزنی|سیزن|الموسم|موسم|فصل)\s*[:#.\-]?\s*(\d{1,2})\b|\b(\d{1,2})\s*\.?\s*sezon\b");
regex!(EPISODE, r"(?i)(?:\bepisode|\bep\b|\bxeleka?|\bbölüm|ئەڵقەی|ئەڵقە|ئەلقەی|ئەلقە|خەلەکا|الحلقة|الحلقه|حلقة|قسمت)\s*[:#.\-]?\s*(\d{1,4})\b|\b(\d{1,4})\s*\.?\s*b[öo]l[üu]m\b");
regex!(PATH_TV, r"(?i)/(?:tv|series|show|serie|watch)/[^/]+/(\d{1,2})/(\d{1,3})/?$");
regex!(SPLIT, r"\s+[-–—•·»«:]+\s+|\s*[|｜]\s*");
regex!(LEAD, r"(?i)^(?:watch|stream|streaming|download|سەیرکردنی|سەیری|بینینی|مشاهدة|فيلم|فیلمی|فلیمی|فلمی|زنجیرەی|زنجیرە|درامای|مسلسل|سریال|دانلود)\s+");
regex!(TAIL, r"(?i)[\s,:–-]+(?:online|for free|free|full movie|full episode|full|movie|in hd|hd|4k|1080p|720p|streaming|with subtitles|eng(?:lish)? ?sub(?:titles|bed)?|بە ژێرنووسی کوردی|ژێرنووسی کوردی|ژێرنووسکراوی کوردی|ژێرنووسکراو|دۆبلاژکراوی کوردی|دۆبلاژکراو|دۆبلاژی کوردی|دۆبلاژ|مترجمة|مترجم|مدبلج|أون لاين|اون لاين|اونلاين)$");
regex!(PLAIN, r"(?i)^(?:home|homepage|watch|online|free|movies?|films?|series|tv shows?|episodes?|full hd|hd|سەرەکی|فیلم|زنجیرە|ماڵەوە)$");
regex!(YEAR, r"\s*[(\[](?:19|20)\d\d[)\]]\s*$");
regex!(SERIES, r"(?i)/(?:tv|tv-?shows?|series|serie|shows?|seasons?|zinjira|zncira)(?:/|-)");
regex!(NO_POSTER, r"(?i)logo|favicon|placeholder|(?:^|[/_-])default[-_.]|/icons?/|blank\.");

/// Search engines and the start pages of sites are not about one film.
pub fn understand(f: &Facts) -> Option<Title> {
    let url = Url::parse(&f.url).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let site = url.host_str()?.trim_start_matches("www.").to_owned();
    if (url.path().len() < 2 && url.query().is_none()) || site.starts_with("google.") || site.ends_with("duckduckgo.com") {
        return None;
    }
    let meta = |k: &str| f.meta.get(k).map(|v| v.trim()).unwrap_or_default();
    let of = |kinds: &[&str]| f.items.iter().find(|i| !i.name.trim().is_empty() && kinds.iter().any(|k| i.kind.contains(k)));
    let episode = of(&["Episode"]);
    let whole = of(&["TVSeries", "TVSeason", "Movie"]);
    let own = |s: &str| is_site(s, &site, meta("og:site_name"));

    // The page's data for search engines is the most exact, if it names a film at all.
    let named = episode.map(|i| if i.series.is_empty() { &i.name } else { &i.series }).or(whole.map(|i| &i.name)).map(|s| s.as_str());
    let texts = [named.unwrap_or_default(), meta("og:title"), meta("twitter:title"), &f.heading, &f.title];
    let mut name = texts.iter().filter(|t| !own(t)).map(|t| clean(t, &own)).find(|t| !t.is_empty())?;

    // The number of the episode can be in any of them, or only in the address.
    let path = percent_decode(url.path());
    let words = path.replace(['-', '_', '/', '+', '.'], " ");
    let mut season = episode.and_then(|i| i.season);
    let mut number = episode.and_then(|i| i.episode);
    let more = [episode.map(|i| i.name.as_str()).unwrap_or_default(), meta("og:title"), &f.heading, &f.title, words.as_str()];
    for t in more {
        let (s, e) = numbers(&digits(t));
        (season, number) = (season.or(s), number.or(e));
    }
    if number.is_none() {
        let ask = |names: [&str; 2]| url.query_pairs().find(|(k, _)| names.contains(&k.as_ref())).and_then(|(_, v)| v.parse().ok());
        number = ask(["e", "episode"]).or(ask(["ep", "ep"]));
        if let Some(c) = PATH_TV.captures(url.path()) {
            (season, number) = (season.or(c[1].parse().ok()), c[2].parse().ok());
        } else if number.is_some() {
            season = season.or(ask(["s", "season"]));
        }
    }
    name.truncate(name.char_indices().nth(120).map_or(name.len(), |c| c.0));
    // Some pages of a site add the year and others do not.
    let slug = Some(plain(&YEAR.replace(&name, "")).replace(' ', "")).filter(|s| !s.is_empty()).unwrap_or_else(|| plain(&name).replace(' ', ""));
    if slug.is_empty() {
        return None;
    }
    let good = |i: &&str| !i.is_empty() && !NO_POSTER.is_match(i);
    let ld = whole.or(episode).map(|i| i.image.as_str()).unwrap_or_default();
    let pictures = [ld, meta("og:image"), meta("twitter:image"), &f.picture, &f.poster];
    // YouTube goes from film to film without loading a page, but its pictures follow from the address.
    let still = url.query_pairs().find(|(k, v)| k == "v" && site == "youtube.com" && v.len() == 11).map(|(_, v)| format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg"));
    let image = still.as_deref().into_iter().chain(pictures).find(good).and_then(|i| url.join(i).ok());
    let kind = meta("og:type");
    Some(Title {
        key: format!("{site}|{slug}"),
        series: number.is_some() || season.is_some() || whole.is_some_and(|i| i.kind.starts_with("TV")) || SERIES.is_match(url.path()) || kind.contains("tv_show") || kind.contains("episode"),
        image: image.filter(|u| matches!(u.scheme(), "http" | "https") && u.as_str().len() < 1500).map(String::from).unwrap_or_default(),
        url: url.into(),
        name,
        site,
        season,
        episode: number,
    })
}

/// "Name - S01E02 | Site" becomes "Name".
fn clean(text: &str, own: &dyn Fn(&str) -> bool) -> String {
    let text = digits(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    let first = [&*BOTH, &*SEASON, &*EPISODE].iter().filter_map(|r| r.find(&text)).map(|m| (m.start(), m.end())).min();
    let tidy = |part: &str| -> String {
        let mut out: Vec<String> = vec![];
        for piece in SPLIT.split(part) {
            let mut p = piece.trim_matches(|c: char| c.is_whitespace() || "-–—|:,.،([{".contains(c)).to_owned();
            loop {
                let shorter = TAIL.replace(&LEAD.replace(&p, ""), "").trim().to_owned();
                if shorter == p || shorter.is_empty() {
                    break;
                }
                p = shorter;
            }
            if !p.is_empty() && !own(&p) && !PLAIN.is_match(&p) {
                out.push(p);
            }
        }
        out.join(" - ")
    };
    let Some((start, end)) = first else { return tidy(&text) };
    // Usually the series comes before the number, sometimes after it.
    let before = tidy(&text[..start]);
    if !before.is_empty() {
        return before;
    }
    let rest = [&*BOTH, &*SEASON, &*EPISODE].iter().fold(text[end..].to_owned(), |t, r| r.replace_all(&t, "").into_owned());
    let after = tidy(&rest);
    after.split(" - ").next().unwrap_or_default().to_owned()
}

fn numbers(text: &str) -> (Option<u32>, Option<u32>) {
    let get = |c: &regex::Captures, a: usize, b: usize| c.get(a).or(c.get(b)).and_then(|m| m.as_str().parse().ok());
    if let Some(c) = BOTH.captures(text) {
        return (get(&c, 1, 3), get(&c, 2, 4));
    }
    (SEASON.captures(text).and_then(|c| get(&c, 1, 2)), EPISODE.captures(text).and_then(|c| get(&c, 1, 2)))
}

fn is_site(text: &str, host: &str, named: &str) -> bool {
    let bare = |s: &str| plain(s).replace(' ', "");
    let (t, label) = (bare(text), bare(host.rsplit('.').nth(1).unwrap_or(host)));
    !t.is_empty() && (t == bare(host) || t == label || (!named.is_empty() && t == bare(named)))
}

/// Arabic and Persian digits as 0-9.
fn digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect()
}

/// Small letters and spaces only, with letters unified that look the same.
pub fn plain(text: &str) -> String {
    let same: String = digits(&text.to_lowercase())
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\'' | '’' | '\u{64b}'..='\u{652}'))
        .map(|c| match c {
            'ك' => 'ک',
            'ي' | 'ى' => 'ی',
            'é' | 'è' | 'ê' => 'e',
            _ if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    same.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={}", s.replace('&', "%26").replace('+', "%2B")).as_bytes()).next().map(|p| p.1.into_owned()).unwrap_or_default()
}

// ---------------------------------------------------------------- reading HTML

pub(crate) fn sel(s: &'static str) -> Selector {
    Selector::parse(s).unwrap()
}
pub(crate) fn text_of(e: ElementRef) -> String {
    e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The same facts that `page.js` gathers, for a page that is not open.
pub fn read(url: &str, doc: &Html) -> Facts {
    let mut f = Facts { url: url.into(), ..Default::default() };
    f.title = doc.select(&sel("title")).next().map(text_of).unwrap_or_default();
    f.heading = doc.select(&sel("h1")).next().map(text_of).unwrap_or_default();
    for m in doc.select(&sel("meta[content]")) {
        if let (Some(k), Some(v)) = (m.attr("property").or(m.attr("name")), m.attr("content")) {
            if k.starts_with("og:") || k.starts_with("twitter:") {
                f.meta.entry(k.to_lowercase()).or_insert_with(|| v.to_owned());
            }
        }
    }
    for s in doc.select(&sel("script[type='application/ld+json']")) {
        if let Ok(v) = serde_json::from_str(&s.text().collect::<String>()) {
            gather(&v, &mut f.items, 0);
        }
    }
    f
}

fn gather(v: &serde_json::Value, out: &mut Vec<Item>, depth: u8) {
    use serde_json::Value;
    if depth > 4 || out.len() > 20 {
        return;
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| gather(x, out, depth + 1)),
        Value::Object(o) => {
            let kind = match &o.get("@type") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "),
                _ => String::new(),
            };
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let number = |v: &Value| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()).and_then(|n| u32::try_from(n).ok());
            if ["Movie", "TVSeries", "TVSeason", "Episode"].iter().any(|k| kind.contains(k)) {
                let mut image = &v["image"];
                if let Some(first) = image.get(0) {
                    image = first;
                }
                out.push(Item {
                    kind,
                    name: text(&v["name"]),
                    image: if image.is_object() { text(&image["url"]) } else { text(image) },
                    series: text(&v["partOfSeries"]["name"]),
                    season: number(&v["partOfSeason"]["seasonNumber"]).or(number(&v["seasonNumber"])),
                    episode: number(&v["episodeNumber"]),
                });
            }
            for k in ["@graph", "mainEntity", "itemReviewed"] {
                gather(&v[k], out, depth + 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(url: &str, title: &str) -> Title {
        understand(&Facts { url: url.into(), title: title.into(), ..Default::default() }).unwrap()
    }
    fn short(t: &Title) -> (&str, Option<u32>, Option<u32>) {
        (&t.name, t.season, t.episode)
    }

    #[test]
    fn names_and_numbers() {
        for (title, name, season, episode) in [
            ("Watch Night Train S02E05 Online Free | Films", "Night Train", Some(2), Some(5)),
            ("Night Train - Season 2 Episode 5 - The Bridge - Films", "Night Train", Some(2), Some(5)),
            ("Night Train 2x05", "Night Train", Some(2), Some(5)),
            ("Episode 7 - Night Train", "Night Train", None, Some(7)),
            ("Season 1 Episode 7: Night Train", "Night Train", Some(1), Some(7)),
            ("زنجیرەی شەوی درێژ وەرزی ٢ ئەڵقەی ١٢ ژێرنووسی کوردی", "شەوی درێژ", Some(2), Some(12)),
            ("مسلسل الليل الموسم 1 الحلقة 30 مترجمة", "الليل", Some(1), Some(30)),
            ("Gece Treni 12. Bölüm", "Gece Treni", None, Some(12)),
            ("Spider-Man: No Way Home (2021) Full Movie HD", "Spider-Man: No Way Home (2021)", None, None),
            ("فیلمی شەو | Films", "شەو", None, None),
            ("The 100", "The 100", None, None),
        ] {
            let t = page("https://www.films.example/x", title);
            assert_eq!(short(&t), (name, season, episode), "{title}");
            assert_eq!((t.site.as_str(), t.series), ("films.example", episode.is_some()));
        }
        // The number can also be only in the address.
        for url in ["https://a.example/night-train-season-2-episode-5/", "https://a.example/tv/1399/2/5", "https://a.example/watch?id=7&s=2&e=5", "https://a.example/night-train/s2-e5"] {
            assert_eq!(short(&page(url, "Night Train")), ("Night Train", Some(2), Some(5)), "{url}");
        }
    }

    #[test]
    fn episodes_belong_together() {
        let a = page("https://a.example/1", "Night Train S01E01");
        assert_eq!(a.key, page("https://www.a.example/2", "Watch NIGHT TRAIN - S01E02 - Full Episode").key);
        assert_eq!(a.key, page("https://a.example/series/night-train", "Night Train | A").key);
        assert_ne!(a.key, page("https://b.example/1", "Night Train S01E01").key);
        assert_eq!(a.key, page("https://a.example/m", "Night Train (2020)").key);
        assert_eq!(page("https://www.youtube.com/watch?v=abcdefghijk", "Night Train - YouTube").image, "https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg");
    }

    #[test]
    fn start_and_search_pages_are_no_films() {
        for url in ["https://films.example/", "https://www.google.com/search?q=x", "about:blank", "https://duckduckgo.com/?q=x"] {
            assert_eq!(understand(&Facts { url: url.into(), title: "Films".into(), ..Default::default() }), None, "{url}");
        }
        assert_eq!(understand(&Facts { url: "https://films.example/x".into(), title: "Films".into(), ..Default::default() }), None);
    }

    #[test]
    fn reads_what_the_page_says_about_itself() {
        let html = r#"<title>Films - best site</title><h1>Now playing</h1><meta property="og:image" content="/img/logo.png">
            <meta property="og:site_name" content="Best Films"><script type="application/ld+json">{"@graph":[{"@type":"WebSite","name":"Films"},
            {"@type":"TVEpisode","name":"The Bridge","episodeNumber":"5","partOfSeason":{"seasonNumber":2},"partOfSeries":{"name":"Night Train"},"image":[{"url":"/p/still.jpg"}]}]}</script>"#;
        let t = understand(&read("https://films.example/w/9", &Html::parse_document(html))).unwrap();
        assert_eq!(short(&t), ("Night Train", Some(2), Some(5)));
        assert_eq!(t.image, "https://films.example/p/still.jpg");
        let odd = r#"<meta property="og:title" content="Night Train | Best Films"><meta property="og:site_name" content="Best Films"><meta property="og:image" content="//cdn.example/a.jpg"><script type="application/ld+json">{broken</script>"#;
        let t = understand(&read("https://films.example/m/night-train", &Html::parse_document(odd))).unwrap();
        assert_eq!((t.name.as_str(), t.image.as_str(), t.series), ("Night Train", "https://cdn.example/a.jpg", false));
    }
}
