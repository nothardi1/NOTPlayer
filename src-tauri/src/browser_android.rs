//! The browser view on Android. Kotlin owns the web view (see
//! `plugins/browser`) and asks the same Rust ad filter through JNI.

use crate::{page_script, send, tidy_page, App, Bounds};
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jstring},
    JNIEnv,
};
use notplayer_core::{
    search::Page,
    shield::{Shield, Verdict},
};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Manager, Url, Wry};
use tauri_plugin_npbrowser::AndroidBrowser;

static SHIELD: OnceLock<Arc<Shield>> = OnceLock::new();
static INSETS: Mutex<serde_json::Value> = Mutex::new(serde_json::Value::Null);

/// Space taken by the status and navigation bars, as last reported by Kotlin.
pub fn insets() -> serde_json::Value {
    INSETS.lock().unwrap().clone()
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<App>();
    let _ = SHIELD.set(state.shield.clone());
    let script = page_script(&state);
    let light = state.settings.lock().unwrap().theme == "light";
    let handle = app.clone();
    // Not on the main thread: the plugin answers from there.
    let app = app.clone();
    std::thread::spawn(move || {
        let result = app.state::<AndroidBrowser<Wry>>().attach(script, move |event| {
            if event["type"] == "insets" {
                *INSETS.lock().unwrap() = event.clone();
            }
            if event["type"] == "page" && event["loading"] == false {
                if let Some(url) = event["url"].as_str() {
                    tidy_page(handle.clone(), url.to_owned());
                }
            }
            send(&handle, "browser", event);
        });
        if let Err(e) = result {
            eprintln!("browser view: {e}");
        }
        set_light(&app, light);
    });
    Ok(())
}

fn inner(app: &AppHandle) -> tauri::State<'_, AndroidBrowser<Wry>> {
    app.state()
}

fn convert(b: Bounds) -> tauri_plugin_npbrowser::Bounds {
    tauri_plugin_npbrowser::Bounds { x: b.x, y: b.y, width: b.width, height: b.height }
}

pub fn open(app: &AppHandle, url: Url, bounds: Bounds) -> Result<(), String> {
    inner(app).open(url.as_str(), convert(bounds))
}
pub fn set_bounds(app: &AppHandle, bounds: Bounds) -> Result<(), String> {
    inner(app).set_bounds(convert(bounds))
}
pub fn nav(app: &AppHandle, action: &str) -> Result<(), String> {
    inner(app).nav(action)
}
pub fn close(app: &AppHandle) -> Result<(), String> {
    inner(app).close()
}
pub fn eval(app: &AppHandle, script: &str) -> Result<String, String> {
    inner(app).eval(script)
}
pub fn photo(app: &AppHandle) -> Result<Option<String>, notplayer_core::Error> {
    inner(app).photo().map_err(|_| notplayer_core::Error::Account("badPicture"))
}
pub fn save_text(app: &AppHandle, name: &str, text: &str) -> Result<String, String> {
    inner(app).save_text(name, text)
}

/// A page nobody sees, in which the app searches a site. It goes away with this value.
pub struct Reader(AppHandle, u32);
impl Reader {
    pub fn new(app: &AppHandle, id: u32) -> Self {
        Self(app.clone(), id)
    }
}
impl Page for Reader {
    fn open(&mut self, url: &str) -> Result<(), String> {
        inner(&self.0).reader_open(self.1, url)
    }
    fn run(&mut self, script: &str) -> Result<String, String> {
        inner(&self.0).reader_run(self.1, script)
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = inner(&self.0).reader_close(self.1);
    }
}

/// Dark or light clock and battery icons, to match the theme behind them.
pub fn set_light(app: &AppHandle, light: bool) {
    let _ = inner(app).set_light(light);
}

/// Opens an address in the user's own browser.
pub fn visit(app: &AppHandle, url: &str) -> Result<(), String> {
    inner(app).visit(url)
}

/// Hands the APK to Android, which asks the user before installing it.
pub fn install(app: &AppHandle, file: &std::path::Path) -> Result<(), String> {
    inner(app).install(&file.display().to_string())
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}
fn answer(env: &JNIEnv, s: String) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Null lets the request through, an empty text stops it, and a `data:` URL is
/// what to answer instead.
#[no_mangle]
pub extern "system" fn Java_com_notplayer_browser_Shield_instead(
    mut env: JNIEnv, _: JClass, url: JString, page: JString, kind: JString,
) -> jstring {
    let (url, page, kind) = (text(&mut env, &url), text(&mut env, &page), text(&mut env, &kind));
    match SHIELD.get().map_or(Verdict::Allow, |s| s.check(&url, &page, &kind)) {
        Verdict::Allow => std::ptr::null_mut(),
        Verdict::Block => answer(&env, String::new()),
        Verdict::Replace(data) => answer(&env, data),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_notplayer_browser_Shield_blocksPopup(
    mut env: JNIEnv, _: JClass, url: JString, page: JString,
) -> jboolean {
    let (url, page) = (text(&mut env, &url), text(&mut env, &page));
    SHIELD.get().is_some_and(|s| s.check_popup(&url, &page) != Verdict::Allow) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_com_notplayer_browser_Shield_pageScript(
    mut env: JNIEnv, _: JClass, url: JString, page: JString,
) -> jstring {
    let (url, page) = (text(&mut env, &url), text(&mut env, &page));
    let script = SHIELD.get().map(|s| s.page_script(&url, &page)).unwrap_or_default();
    answer(&env, script)
}
