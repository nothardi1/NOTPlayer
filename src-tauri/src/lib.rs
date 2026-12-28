//! NOTPlayer: an ad-free browser and player with Kurdish Sorani subtitles.

#[cfg(target_os = "android")]
#[path = "browser_android.rs"]
mod browser;
#[cfg(desktop)]
#[path = "browser_desktop.rs"]
mod browser;
mod settings;
#[cfg(windows)]
mod webview2;

use notplayer_core::{
    account::{self, Account},
    icons,
    library::{Library, List},
    opensubs, search,
    shield::{self, Shield},
    sites,
    subs::{self, Cue},
    titles::{self, Title},
    translate::{self, Ask, OnLine, Online, Translator, GEMINI_MODELS},
    update,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use settings::Settings;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc, Condvar, Mutex, OnceLock,
    },
};
use tauri::{ipc::InvokeBody, AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct App {
    pub shield: Arc<Shield>,
    settings: Mutex<Settings>,
    config_file: PathBuf,
    cache_dir: PathBuf,
    /// The newer version found by the last check.
    update: Mutex<Option<update::Release>>,
    #[cfg_attr(not(feature = "offline"), allow(dead_code))]
    model_dir: PathBuf,
    /// The newest translation; older ones see that they are outdated and stop.
    job: AtomicU64,
    /// The line being watched, as a place in the running translation.
    focus: AtomicUsize,
    /// What was watched, and what is waiting to be.
    library: Mutex<Library>,
    account: Mutex<Option<Account>>,
    /// One exchange with the server at a time.
    syncing: Mutex<()>,
    account_file: PathBuf,
    /// Numbers of the hidden pages that are free for searching.
    readers: (Mutex<Vec<u32>>, Condvar),
    /// The newest search; work for older ones stops.
    search: AtomicU64,
    /// Name of the hidden object `page.js` puts on each page. New every start.
    channel: String,
}

impl App {
    fn sites_file(&self) -> PathBuf {
        self.cache_dir.join("sites.json")
    }
    /// The project's own server, which translates and keeps accounts.
    fn server(&self) -> notplayer_core::Result<String> {
        sites::saved(&self.sites_file()).and_then(|l| l.translator).ok_or(notplayer_core::Error::Account("noAccounts"))
    }
    fn keep_account(&self, account: Option<Account>) -> Result<(), String> {
        match &account {
            Some(a) => settings::write(&self.account_file, a)?,
            None => drop(std::fs::remove_file(&self.account_file)),
        }
        *self.account.lock().unwrap() = account;
        Ok(())
    }
}

/// What the interface gets when something fails: a code it has a Kurdish
/// message for, and the technical detail for the log.
#[derive(Debug, Serialize)]
pub struct Failure {
    code: &'static str,
    detail: String,
}
impl From<notplayer_core::Error> for Failure {
    fn from(e: notplayer_core::Error) -> Self {
        Self { code: e.code(), detail: e.to_string() }
    }
}
impl From<String> for Failure {
    fn from(detail: String) -> Self {
        Self { code: "internal", detail }
    }
}
impl From<tauri::Error> for Failure {
    fn from(e: tauri::Error) -> Self {
        e.to_string().into()
    }
}
type Reply<T> = Result<T, Failure>;

/// Runs slow work, such as asking many sites at once, away from the threads
/// that answer the interface.
async fn aside<T: Send + 'static>(handle: AppHandle, work: impl FnOnce(&App) -> T + Send + 'static) -> Reply<T> {
    Ok(tauri::async_runtime::spawn_blocking(move || work(&handle.state::<App>())).await?)
}

pub fn send(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    let _ = app.emit_to("main", event, payload);
}

// ------------------------------------------------------------------- general

#[tauri::command]
fn app_info() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "offline": cfg!(feature = "offline"),
        "insets": browser::insets(),
    })
}

#[tauri::command]
fn settings_get(app: State<App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

#[tauri::command(async)]
fn settings_set(handle: AppHandle, app: State<App>, settings: Settings) -> Reply<()> {
    app.shield.set_enabled(settings.shield);
    app.shield.set_paused_hosts(settings.paused_hosts.iter().cloned());
    settings.save(&app.config_file)?;
    browser::set_light(&handle, settings.theme == "light");
    *app.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
fn shield_status(app: State<App>) -> shield::Status {
    app.shield.status()
}

#[tauri::command]
async fn shield_update(handle: AppHandle) -> Reply<shield::Status> {
    aside(handle, |app| Ok(app.shield.update(true)?)).await?
}

/// A website's own icon as a `data:` address, for its tile.
#[tauri::command]
async fn site_icon(handle: AppHandle, url: String) -> Reply<Option<String>> {
    aside(handle, move |app| icons::icon(&url, &app.cache_dir.join("icons"))).await
}

/// The home screen's sites: the copy on this device, or the current list.
#[tauri::command]
async fn sites_list(handle: AppHandle, fresh: bool) -> Reply<Option<sites::List>> {
    aside(handle, move |app| {
        let file = app.sites_file();
        if fresh {
            return Ok(Some(sites::load(sites::LIST, &file)?));
        }
        Ok(sites::saved(&file))
    }).await?
}

// ----------------------------------------------------------- lists and account

fn library_view(app: &App) -> Value {
    let account = app.account.lock().unwrap().as_ref().map(|a| a.name.clone());
    let library = app.library.lock().unwrap();
    json!({ "entries": library.entries(), "milliseconds": library.milliseconds(), "account": account, "picture": library.face().map(|d| format!("data:image/jpeg;base64,{d}")) })
}

#[tauri::command(async)]
fn library_get(app: State<App>) -> Value {
    library_view(&app)
}

/// Which film or episode the open page is about, if it is about one.
#[tauri::command(async)]
fn browser_about(handle: AppHandle) -> Reply<Option<Title>> {
    Ok(serde_json::from_value(ask_page(&handle, "about()")?).ok().and_then(|f| titles::understand(&f)))
}

/// Goes on where the viewer stopped, once the same video is there.
#[tauri::command(async)]
fn browser_resume(handle: AppHandle, position: u64, duration: u64) -> Reply<()> {
    ask_page(&handle, &format!("resume({position},{duration})")).map(drop)
}

/// A video has been playing. `added` is how long since the last call.
#[tauri::command(async)]
fn library_play(app: State<App>, title: Option<Title>, position: u64, duration: u64, added: u64, date: String) -> Reply<Value> {
    {
        let mut library = app.library.lock().unwrap();
        library.play(title.as_ref(), position, duration, added, &date);
        library.save(false)?;
    }
    Ok(library_view(&app))
}

/// What was watched on each day, for the diagrams.
#[tauri::command(async)]
fn library_days(app: State<App>) -> Value {
    json!(app.library.lock().unwrap().days())
}

#[tauri::command(async)]
fn library_mark(app: State<App>, title: Title, list: List, on: bool) -> Reply<Value> {
    {
        let mut library = app.library.lock().unwrap();
        library.mark(&title, list, on);
        library.save(true)?;
    }
    Ok(library_view(&app))
}

/// Name and picture for an address, without opening it.
#[tauri::command]
async fn library_link(handle: AppHandle, url: String) -> Reply<Option<Title>> {
    aside(handle, move |_| search::look_up(&url)).await
}

/// Writes what is still waiting. The interface calls this when a film is left.
#[tauri::command(async)]
fn library_save(app: State<App>) -> Reply<()> {
    Ok(app.library.lock().unwrap().save(true)?)
}

#[tauri::command]
async fn picture(handle: AppHandle, url: String, page: String) -> Reply<Option<String>> {
    aside(handle, move |app| icons::picture(&url, &page, &app.cache_dir.join("pictures"))).await
}

/// Looks for a name in one site. `turn` is a number that grows with every new
/// search, so that work for an old one can stop.
#[tauri::command]
async fn search_site(handle: AppHandle, url: String, hint: String, words: String, turn: u64) -> Reply<search::Answer> {
    let owner = handle.clone();
    aside(handle, move |app| {
        app.search.fetch_max(turn, Ordering::SeqCst);
        let go_on = || app.search.load(Ordering::SeqCst) == turn;
        let quick = search::search(&url, &hint, &words, &app.cache_dir);
        if !quick.found.is_empty() {
            return quick;
        }
        let (free, freed) = &app.readers;
        let mut ids = free.lock().unwrap();
        while ids.is_empty() {
            ids = freed.wait(ids).unwrap();
        }
        let id = ids.pop().unwrap_or_default();
        drop(ids);
        let answer = if go_on() {
            search::by_hand(&mut browser::Reader::new(&owner, id), &url, &quick.page, &words, &app.cache_dir, &go_on)
        } else {
            quick
        };
        free.lock().unwrap().push(id);
        freed.notify_one();
        answer
    }).await
}

#[tauri::command]
async fn account_in(handle: AppHandle, name: String, password: String) -> Reply<Value> {
    aside(handle, move |app| {
        let account = account::sign_in(&app.server()?, &name, &password)?;
        app.keep_account(Some(account))?;
        app.library.lock().unwrap().send_all();
        sync_now(app)?;
        Ok(library_view(app))
    }).await?
}

/// The lists go with the account, so that the next person starts empty. They
/// are handed in first; without a connection, nothing happens.
#[tauri::command]
async fn account_out(handle: AppHandle) -> Reply<Value> {
    aside(handle, move |app| {
        match sync_now(app) {
            Err(e) if e.code != "signedOut" => return Err(e),
            _ => {}
        }
        let account = app.account.lock().unwrap().clone();
        if let (Ok(server), Some(a)) = (app.server(), account) {
            let _ = account::sign_out(&server, &a);
        }
        app.keep_account(None)?;
        let mut library = app.library.lock().unwrap();
        library.clear(&uuid::Uuid::new_v4().simple().to_string());
        library.save(true)?;
        drop(library);
        Ok(library_view(app))
    }).await?
}

/// A new profile picture, or none. It goes to the server with the next exchange.
#[tauri::command(async)]
fn account_picture(app: State<App>, data: Option<String>) -> Reply<Value> {
    if app.account.lock().unwrap().is_none() {
        return Err(notplayer_core::Error::Account("signedOut").into());
    }
    {
        let mut library = app.library.lock().unwrap();
        library.set_face(data.as_deref())?;
        library.save(true)?;
    }
    Ok(library_view(&app))
}

/// Lets the viewer pick a photo with the phone's own picker, which returns it
/// small enough already. On computers the interface does this by itself.
#[tauri::command]
async fn account_photo(handle: AppHandle) -> Reply<Option<String>> {
    #[cfg(target_os = "android")]
    {
        let owner = handle.clone();
        return Ok(aside(handle, move |_| browser::photo(&owner)).await??);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = handle;
        Ok(None)
    }
}

#[tauri::command]
async fn account_sync(handle: AppHandle) -> Reply<Value> {
    aside(handle, move |app| sync_now(app).map(|_| library_view(app))).await?
}

fn sync_now(app: &App) -> Reply<()> {
    let _one = app.syncing.lock().unwrap();
    let Some(mut a) = app.account.lock().unwrap().clone() else { return Ok(()) };
    let result = account::sync(&app.server()?, &mut a, &app.library);
    match &result {
        // Removed, or given a new password. What is on this device stays.
        Err(e) if e.code() == "signedOut" => app.keep_account(None)?,
        _ => app.keep_account(Some(a))?,
    }
    app.library.lock().unwrap().save(true)?;
    result?;
    Ok(())
}

// ------------------------------------------------------------------- updates

#[tauri::command]
async fn update_check(handle: AppHandle) -> Reply<Option<update::Release>> {
    aside(handle, |app| {
        let found = update::check(env!("CARGO_PKG_VERSION"))?;
        *app.update.lock().unwrap() = found.clone();
        Ok(found)
    }).await?
}

/// Downloads the version found by `update_check` and starts installing it.
#[tauri::command(async)]
fn update_install(handle: AppHandle, app: State<App>) -> Reply<()> {
    let release = app.update.lock().unwrap().clone().ok_or_else(|| "nothing to install".to_string())?;
    let file = update::download(&release, &app.cache_dir.join("updates"), &mut |done, total| {
        send(&handle, "update", json!({ "done": done, "total": total }));
    })?;
    Ok(browser::install(&handle, &file)?)
}

// ------------------------------------------------------------------- browser

#[tauri::command(async)]
fn browser_open(handle: AppHandle, url: String, bounds: Bounds) -> Reply<()> {
    let parsed: tauri::Url = url.parse().map_err(|_| "not a web address".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("only web pages can be opened".to_string().into());
    }
    Ok(browser::open(&handle, parsed, bounds)?)
}

#[tauri::command(async)]
fn browser_bounds(handle: AppHandle, bounds: Bounds) -> Reply<()> {
    Ok(browser::set_bounds(&handle, bounds)?)
}

#[tauri::command(async)]
fn browser_nav(handle: AppHandle, action: String) -> Reply<()> {
    Ok(browser::nav(&handle, &action)?)
}

#[tauri::command(async)]
fn browser_close(handle: AppHandle) -> Reply<()> {
    Ok(browser::close(&handle)?)
}

/// Runs one `page.js` function and reads its answer. The page can only answer
/// questions; it has no way to call the app.
fn ask_page(handle: &AppHandle, call: &str) -> Reply<Value> {
    let ch = shield::js_string(&handle.state::<App>().channel);
    let raw = browser::eval(handle, &format!("(()=>{{const p=window[{ch}];return p?p.{call}:null}})()"))?;
    Ok(serde_json::from_str(&raw).unwrap_or(Value::Null))
}

#[tauri::command(async)]
fn browser_status(handle: AppHandle) -> Reply<Value> {
    ask_page(&handle, "status()")
}

#[tauri::command(async)]
fn browser_track(handle: AppHandle, id: String) -> Reply<Vec<Cue>> {
    let track = ask_page(&handle, &format!("track({})", shield::js_string(&id)))?;
    if let Some(raw) = track["raw"].as_str() {
        return Ok(subs::parse_text(raw)?);
    }
    serde_json::from_value(track["cues"].clone())
        .map_err(|_| notplayer_core::Error::Subtitle("track is gone".into()).into())
}

#[tauri::command(async)]
fn browser_show(handle: AppHandle, cues: Option<Vec<Cue>>, opts: Option<Value>, font: Option<String>) -> Reply<()> {
    let message = shield::js_string(&json!({ "cues": cues, "opts": opts, "font": font }).to_string());
    ask_page(&handle, &format!("show(JSON.parse({message}))")).map(drop)
}

/// Changes single lines of the subtitles on the page.
#[tauri::command(async)]
fn browser_patch(handle: AppHandle, lines: Vec<(usize, String)>) -> Reply<()> {
    let message = shield::js_string(&json!(lines).to_string());
    ask_page(&handle, &format!("patch(JSON.parse({message}))")).map(drop)
}

/// Hides leftovers such as empty ad boxes, once a page has loaded.
pub fn tidy_page(handle: AppHandle, url: String) {
    std::thread::spawn(move || {
        for delay in [300, 2500] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            let Ok(names) = ask_page(&handle, "names()") else { return };
            let list = |k: &str| -> Vec<String> { serde_json::from_value(names[k].clone()).unwrap_or_default() };
            let script = handle.state::<App>().shield.generic_script(&url, &list("classes"), &list("ids"));
            if !script.is_empty() {
                let _ = browser::eval(&handle, &script);
            }
        }
    });
}

// ----------------------------------------------------------------- subtitles

#[tauri::command(async)]
fn subs_parse(request: tauri::ipc::Request<'_>) -> Reply<Vec<Cue>> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected a file".to_string().into());
    };
    Ok(subs::parse_bytes(bytes)?)
}

/// Saves next to the user's other downloads and returns where.
#[tauri::command(async)]
fn subs_save(handle: AppHandle, cues: Vec<Cue>, name: String) -> Reply<String> {
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || " ._-()[]".contains(c) { c } else { ' ' })
        .take(120)
        .collect();
    let safe = safe.trim().trim_start_matches('.');
    let file = format!("{}.ckb.srt", if safe.is_empty() { "NOTPlayer" } else { safe });
    Ok(browser::save_text(&handle, &file, &subs::to_srt(&cues))?)
}

#[tauri::command]
async fn subs_search(handle: AppHandle, query: String) -> Reply<Vec<opensubs::Found>> {
    aside(handle, move |app| {
        let key = app.settings.lock().unwrap().open_subs_key.clone();
        Ok(opensubs::search(&key, &query)?)
    }).await?
}

#[tauri::command]
async fn subs_download(handle: AppHandle, file_id: u64) -> Reply<Vec<Cue>> {
    aside(handle, move |app| {
        let key = app.settings.lock().unwrap().open_subs_key.clone();
        Ok(opensubs::download(&key, file_id)?)
    }).await?
}

// --------------------------------------------------------------- translation

/// The viewer's own key goes first. Without one, the project's server does the work.
fn online_engines(s: &Settings, shared: Option<String>) -> Vec<Online> {
    let gemini = |model: &str| Online::Gemini { key: s.gemini_key.clone(), model: model.into() };
    match s.engine.as_str() {
        "gemini" => {
            // A chosen model comes first; the others only step in for it.
            let chosen = Some(s.gemini_model.trim()).filter(|m| !m.is_empty());
            let others = GEMINI_MODELS.into_iter().filter(|m| Some(*m) != chosen);
            let own = chosen.into_iter().chain(others).map(gemini).filter(|_| !s.gemini_key.trim().is_empty());
            let mut all: Vec<_> = own.chain(shared.map(|address| Online::Shared { address })).collect();
            if all.is_empty() {
                // Answers that a key is missing.
                all.push(gemini(GEMINI_MODELS[0]));
            }
            all
        }
        "compatible" => vec![Online::Compatible {
            base_url: s.base_url.clone(),
            key: s.api_key.clone(),
            model: s.model.clone(),
        }],
        _ => vec![],
    }
}

#[cfg(feature = "offline")]
fn offline_engine(handle: &AppHandle) -> notplayer_core::Result<Box<dyn Translator>> {
    let runtime = handle.path().resource_dir().ok().map(|d| d.join("onnxruntime.dll")).filter(|f| f.exists());
    let model = &handle.state::<App>().model_dir;
    Ok(Box::new(notplayer_core::offline::Nllb::load(model, runtime.as_deref())?))
}
#[cfg(not(feature = "offline"))]
fn offline_engine(_: &AppHandle) -> notplayer_core::Result<Box<dyn Translator>> {
    Err(notplayer_core::Error::Offline("not available in this build".into()))
}

/// Loads the offline model only at the moment it is really needed.
struct LazyOffline(AppHandle, OnceLock<Result<Box<dyn Translator>, String>>);
impl Translator for LazyOffline {
    fn translate(&self, ask: &Ask, done: OnLine) -> notplayer_core::Result<()> {
        self.1
            .get_or_init(|| offline_engine(&self.0).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|e| notplayer_core::Error::Offline(e.clone()))?
            .translate(ask, done)
    }
    fn family(&self) -> &'static str {
        "offline"
    }
    fn id(&self) -> String {
        "nllb-600m".into()
    }
    fn batch_size(&self) -> usize {
        8
    }
}

/// The interface chooses the number of the job. If it had to wait for one from
/// here, the first messages could arrive before it knows that they are its own.
#[tauri::command]
fn translate_start(handle: AppHandle, app: State<App>, job: u64, cues: Vec<Cue>, from: usize) {
    app.job.store(job, Ordering::SeqCst);
    app.focus.store(from, Ordering::SeqCst);
    let settings = app.settings.lock().unwrap().clone();
    let cache = app.cache_dir.join("translations");
    std::thread::spawn(move || {
        let app = handle.state::<App>();
        let shared = sites::saved(&app.sites_file()).and_then(|l| l.translator);
        let online = online_engines(&settings, shared);
        let offline = LazyOffline(handle.clone(), OnceLock::new());
        let mut engines: Vec<&dyn Translator> = online.iter().map(|o| o as &dyn Translator).collect();
        if engines.is_empty() || (settings.offline_backup && offline_ready(&app)) {
            engines.push(&offline);
        }
        let outdated = || app.job.load(Ordering::SeqCst) != job;
        let focus = || app.focus.load(Ordering::SeqCst);
        let result = translate::run(&engines, &cues, &focus, Some(&cache), &outdated, &mut |event| {
            if !outdated() {
                let message = match event {
                    translate::Event::Lines(lines) => json!({ "job": job, "type": "lines", "lines": lines }),
                    translate::Event::Waiting { why, seconds } => {
                        json!({ "job": job, "type": "waiting", "code": why, "seconds": seconds })
                    }
                };
                send(&handle, "translate", message);
            }
        });
        if outdated() {
            return;
        }
        let last = match result {
            Ok(()) => json!({ "job": job, "type": "done" }),
            Err(e) => json!({ "job": job, "type": "error", "error": Failure::from(e) }),
        };
        send(&handle, "translate", last);
    });
}

/// Follows the video, so that a jump to another scene is translated first.
#[tauri::command]
fn translate_focus(app: State<App>, job: u64, at: usize) {
    if app.job.load(Ordering::SeqCst) == job {
        app.focus.store(at, Ordering::SeqCst);
    }
}

#[tauri::command]
fn translate_cancel(app: State<App>) {
    app.job.store(0, Ordering::SeqCst);
}

/// Google does not allow signing in inside an app's own web view, so the page
/// for making a key opens in the user's browser.
#[tauri::command(async)]
fn key_page(handle: AppHandle) -> Reply<()> {
    Ok(browser::visit(&handle, "https://aistudio.google.com/apikey")?)
}

#[cfg(feature = "offline")]
fn offline_ready(app: &App) -> bool {
    notplayer_core::offline::is_installed(&app.model_dir)
}
#[cfg(not(feature = "offline"))]
fn offline_ready(_: &App) -> bool {
    false
}

#[tauri::command(async)]
fn offline_status(app: State<App>) -> Value {
    json!({ "available": cfg!(feature = "offline"), "installed": offline_ready(&app) })
}

#[tauri::command(async)]
#[allow(unused_variables)]
fn offline_download(handle: AppHandle, app: State<App>) -> Reply<()> {
    #[cfg(feature = "offline")]
    notplayer_core::offline::install(&app.model_dir, &mut |done, total| {
        send(&handle, "offline", json!({ "done": done, "total": total }));
    })?;
    Ok(())
}

#[tauri::command(async)]
fn offline_remove(app: State<App>) -> Reply<()> {
    if app.model_dir.exists() {
        std::fs::remove_dir_all(&app.model_dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ------------------------------------------------------------------- startup

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_npbrowser::init());

    builder
        .setup(|app| {
            let paths = app.path();
            let config_file = paths.app_config_dir()?.join("settings.json");
            let account_file = config_file.with_file_name("account.json");
            let settings = Settings::load(&config_file);
            let data = paths.app_local_data_dir()?;
            let shield = Arc::new(Shield::new(data.join("filters")));
            shield.set_enabled(settings.shield);
            shield.set_paused_hosts(settings.paused_hosts.iter().cloned());

            app.manage(App {
                shield: shield.clone(),
                settings: Mutex::new(settings),
                config_file,
                cache_dir: paths.app_cache_dir()?,
                update: Mutex::new(None),
                model_dir: data.join("nllb-600m"),
                library: Mutex::new(Library::open(&data.join("library.json"), &uuid::Uuid::new_v4().simple().to_string())),
                account: Mutex::new(settings::read(&account_file)),
                syncing: Mutex::new(()),
                account_file,
                // Each is a whole web page in memory, and phones have less of it.
                readers: (Mutex::new(if cfg!(target_os = "android") { vec![0, 1] } else { vec![0, 1, 2, 3] }), Condvar::new()),
                search: AtomicU64::new(0),
                job: AtomicU64::new(0),
                focus: AtomicUsize::new(0),
                channel: format!("__np_{}", uuid::Uuid::new_v4().simple()),
            });
            browser::init(app.handle())?;

            // The window must not wait for the filter lists.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let _ = shield.load_cached();
                send(&handle, "shield", shield.status());
                let _ = shield.update(false);
                send(&handle, "shield", shield.status());
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info, settings_get, settings_set,
            shield_status, shield_update, site_icon, update_check, update_install,
            browser_open, browser_bounds, browser_nav, browser_close,
            browser_status, browser_track, browser_show,
            subs_parse, subs_save, subs_search, subs_download,
            translate_start, translate_cancel,
            offline_status, offline_download, offline_remove, key_page, sites_list, translate_focus, browser_patch,
            library_get, library_play, library_days, library_mark, library_link, library_save, browser_about, browser_resume,
            picture, search_site, account_in, account_out, account_sync, account_picture, account_photo,
        ])
        .build(tauri::generate_context!())
        .expect("NOTPlayer could not start")
        .run(|handle, event| {
            if let tauri::RunEvent::Exit = event {
                let _ = handle.state::<App>().library.lock().unwrap().save(true);
            }
        });
}

/// `page.js` with this session's channel name filled in.
pub fn page_script(app: &App) -> String {
    include_str!("../page/page.js").replace("__NP_CHANNEL__", &app.channel)
}
