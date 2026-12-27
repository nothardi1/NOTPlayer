//! The browser view on Windows: a second web view inside the main window,
//! placed exactly where the interface leaves room for it.

use crate::{page_script, send, tidy_page, App, Bounds};
use notplayer_core::{search::Page, shield::Verdict};
use serde_json::json;
use std::{
    fs,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, WebviewBuilder},
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Url, Webview, WebviewUrl, WindowEvent,
};

const LABEL: &str = "browser";

#[derive(Default)]
struct View {
    bounds: Option<Bounds>,
    /// A video on the page is full screen.
    full: bool,
    /// Address of the page being shown, for the ad filter and pop-up check.
    page: String,
}
pub struct Browser(Arc<Mutex<View>>);

/// Space taken by system bars. Only phones have them.
pub fn insets() -> serde_json::Value {
    serde_json::Value::Null
}

fn blank() -> Url {
    "about:blank".parse().unwrap()
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Browser(Arc::default()));
    let handle = app.clone();
    if let Some(window) = app.get_window("main") {
        window.on_window_event(move |e| {
            if matches!(e, WindowEvent::Resized(_)) && handle.state::<Browser>().0.lock().unwrap().full {
                fill_window(&handle);
            }
        });
    }
    Ok(())
}

fn view(app: &AppHandle) -> Option<Webview> {
    app.get_webview(LABEL)
}

pub fn open(app: &AppHandle, url: Url, bounds: Bounds) -> Result<(), String> {
    let text = |e: tauri::Error| e.to_string();
    app.state::<Browser>().0.lock().unwrap().bounds = Some(bounds);
    if let Some(v) = view(app) {
        place(&v, bounds)?;
        v.show().map_err(text)?;
        v.navigate(url).map_err(text)?;
        return v.set_focus().map_err(text);
    }
    let window = app.get_window("main").ok_or("no window")?;
    // Starts blank, so that the ad filter is in place before the first request.
    let v = window
        .add_child(
            build(app),
            LogicalPosition::new(bounds.x, bounds.y),
            LogicalSize::new(bounds.width, bounds.height),
        )
        .map_err(text)?;
    let pages = app.state::<Browser>().0.clone();
    filter(app, &v, Arc::new(move || pages.lock().unwrap().page.clone()), false)?;
    v.navigate(url).map_err(text)
}

/// Puts the ad filter in front of everything the view loads.
#[cfg_attr(not(windows), allow(unused_variables))]
fn filter(app: &AppHandle, v: &Webview, at: Arc<dyn Fn() -> String + Send + Sync>, hidden: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let (done, ready) = mpsc::channel();
        let handle = app.clone();
        v.with_webview(move |w| {
            let r = unsafe { crate::webview2::install(&handle, at, hidden, w.controller(), w.environment()) };
            let _ = done.send(r.map_err(|e| e.to_string()));
        })
        .map_err(|e| e.to_string())?;
        ready.recv_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())??;
    }
    Ok(())
}

/// A page nobody sees, in which the app searches a site. It goes away with this value.
pub struct Reader {
    app: AppHandle,
    label: String,
    page: Arc<Mutex<String>>,
}

impl Reader {
    pub fn new(app: &AppHandle, id: u32) -> Self {
        Self { app: app.clone(), label: format!("reader-{id}"), page: Arc::default() }
    }

    fn make(&self) -> Result<Webview, String> {
        let (page, shield) = (self.page.clone(), self.app.state::<App>().shield.clone());
        let builder = WebviewBuilder::new(&self.label, WebviewUrl::External(blank()))
            .focused(false)
            .on_navigation(move |url| {
                let mut at = page.lock().unwrap();
                let fine = matches!(url.scheme(), "http" | "https") && (at.is_empty() || shield.check(url.as_str(), &at, "popup") == Verdict::Allow);
                if fine {
                    *at = url.to_string();
                }
                fine || url.as_str() == "about:blank"
            })
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_permission_request(|_, _| PermissionResponse::Deny);
        let window = self.app.get_window("main").ok_or("no window")?;
        // Beside the window, not hidden: hidden pages are put to sleep.
        let v = window.add_child(builder, LogicalPosition::new(-6000.0, 0.0), LogicalSize::new(1280.0, 900.0)).map_err(|e| e.to_string())?;
        let page = self.page.clone();
        filter(&self.app, &v, Arc::new(move || page.lock().unwrap().clone()), true)?;
        Ok(v)
    }
}

impl Page for Reader {
    fn open(&mut self, url: &str) -> Result<(), String> {
        let url: Url = url.parse().map_err(|_| "not a web address")?;
        let v = match self.app.get_webview(&self.label) {
            Some(v) => v,
            None => self.make()?,
        };
        self.page.lock().unwrap().clear();
        v.navigate(url).map_err(|e| e.to_string())
    }
    fn run(&mut self, script: &str) -> Result<String, String> {
        run(&self.app.get_webview(&self.label).ok_or("no page")?, script)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        if let Some(v) = self.app.get_webview(&self.label) {
            let _ = v.close();
        }
    }
}

fn build(app: &AppHandle) -> WebviewBuilder<tauri::Wry> {
    let state = app.state::<App>();
    let script = page_script(&state);
    let shield = state.shield.clone();
    let shield2 = shield.clone();
    let (nav_view, win_view) = (app.state::<Browser>().0.clone(), app.state::<Browser>().0.clone());
    let (nav_app, win_app, title_app) = (app.clone(), app.clone(), app.clone());

    WebviewBuilder::new(LABEL, WebviewUrl::External(blank()))
        .initialization_script_for_all_frames(script)
        .on_navigation(move |url| {
            if url.as_str() == "about:blank" {
                return true;
            }
            // Links that try to start other programs are not web pages.
            if !matches!(url.scheme(), "http" | "https") {
                return false;
            }
            let page = nav_view.lock().unwrap().page.clone();
            if !page.is_empty() && shield.check(url.as_str(), &page, "popup") != Verdict::Allow {
                send(&nav_app, "browser", json!({ "type": "popup", "url": url.as_str() }));
                return false;
            }
            nav_view.lock().unwrap().page = url.to_string();
            true
        })
        .on_new_window(move |url, _| {
            let page = win_view.lock().unwrap().page.clone();
            if shield2.check_popup(url.as_str(), &page) != Verdict::Allow {
                send(&win_app, "browser", json!({ "type": "popup", "url": url.as_str() }));
            } else {
                // Same-site windows open in place: there are no tabs to lose.
                let app = win_app.clone();
                std::thread::spawn(move || view(&app).map(|v| v.navigate(url)));
            }
            NewWindowResponse::Deny
        })
        .on_page_load(|v, load| {
            let url = load.url().to_string();
            if url == "about:blank" {
                return;
            }
            let app = v.app_handle();
            let loading = matches!(load.event(), PageLoadEvent::Started);
            send(app, "browser", json!({ "type": "page", "url": url, "loading": loading }));
            if !loading {
                tidy_page(app.clone(), url);
            }
        })
        .on_document_title_changed(move |_, title| {
            send(&title_app, "browser", json!({ "type": "title", "title": title }));
        })
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Geolocation
            | PermissionKind::Notifications
            | PermissionKind::Microphone
            | PermissionKind::Camera => PermissionResponse::Deny,
            _ => PermissionResponse::Default,
        })
}

fn place(v: &Webview, b: Bounds) -> Result<(), String> {
    v.set_position(LogicalPosition::new(b.x, b.y))
        .and_then(|_| v.set_size(LogicalSize::new(b.width, b.height)))
        .map_err(|e| e.to_string())
}

fn fill_window(app: &AppHandle) {
    if let (Some(v), Some(w)) = (view(app), app.get_window("main")) {
        if let Ok(size) = w.inner_size() {
            let _ = v.set_position(PhysicalPosition::new(0, 0));
            let _ = v.set_size(size);
        }
    }
}

/// Called when a video on the page enters or leaves full screen.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn on_fullscreen(app: &AppHandle, full: bool) {
    let bounds = {
        let state = app.state::<Browser>();
        let mut v = state.0.lock().unwrap();
        v.full = full;
        v.bounds
    };
    if let Some(w) = app.get_window("main") {
        let _ = w.set_fullscreen(full);
    }
    if full {
        fill_window(app);
    } else if let (Some(v), Some(b)) = (view(app), bounds) {
        let _ = place(&v, b);
    }
    send(app, "browser", json!({ "type": "fullscreen", "on": full }));
}

pub fn set_bounds(app: &AppHandle, bounds: Bounds) -> Result<(), String> {
    let full = {
        let state = app.state::<Browser>();
        let mut v = state.0.lock().unwrap();
        v.bounds = Some(bounds);
        v.full
    };
    match view(app) {
        Some(v) if !full => place(&v, bounds),
        _ => Ok(()),
    }
}

pub fn nav(app: &AppHandle, action: &str) -> Result<(), String> {
    let Some(v) = view(app) else { return Ok(()) };
    match action {
        "back" => v.eval("history.back()"),
        "forward" => v.eval("history.forward()"),
        "stop" => v.eval("window.stop()"),
        _ => v.reload(),
    }
    .map_err(|e| e.to_string())
}

/// Hides the view and unloads the page, so nothing keeps playing.
pub fn close(app: &AppHandle) -> Result<(), String> {
    app.state::<Browser>().0.lock().unwrap().page.clear();
    let Some(v) = view(app) else { return Ok(()) };
    v.navigate(blank()).and_then(|_| v.hide()).map_err(|e| e.to_string())
}

pub fn eval(app: &AppHandle, script: &str) -> Result<String, String> {
    run(&view(app).ok_or("no page is open")?, script)
}

fn run(v: &Webview, script: &str) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    v.eval_with_callback(script, move |r| {
        let _ = tx.send(r);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(4)).map_err(|_| "the page did not answer".into())
}

/// Only phones draw the app behind the system's own icons.
pub fn set_light(_app: &AppHandle, _light: bool) {}

/// Starts the installer and closes the app, because Windows cannot replace a
/// running program. The installer opens the new version when it is done.
pub fn install(app: &AppHandle, file: &std::path::Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("updates are only made for Windows and Android".into());
    }
    std::process::Command::new(file).args(["/P", "/R", "/UPDATE"]).spawn().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

/// Opens an address in the user's own browser.
pub fn visit(_: &AppHandle, url: &str) -> Result<(), String> {
    let (program, first) = if cfg!(windows) { ("rundll32", Some("url.dll,FileProtocolHandler")) } else { ("xdg-open", None) };
    std::process::Command::new(program).args(first).arg(url).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn save_text(app: &AppHandle, name: &str, text: &str) -> Result<String, String> {
    let downloads = app.path().download_dir().or_else(|_| app.path().home_dir().map(|h| h.join("Downloads")));
    let dir = downloads.map_err(|e| e.to_string())?.join("NOTPlayer");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(name);
    fs::write(&file, text).map_err(|e| e.to_string())?;
    Ok(file.display().to_string())
}
