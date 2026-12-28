//! Android half of the in-app browser. Tauri cannot place a second web view in
//! the same window on Android, so a small Kotlin plugin does it. On other
//! systems this crate is empty.
#![cfg(target_os = "android")]

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tauri::{
    ipc::{Channel, InvokeResponseBody},
    plugin::{Builder, PluginHandle, TauriPlugin},
    Manager, Runtime,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub struct AndroidBrowser<R: Runtime>(PluginHandle<R>);

#[derive(Deserialize)]
struct Value {
    value: Option<String>,
}

impl<R: Runtime> AndroidBrowser<R> {
    fn call<T: DeserializeOwned>(&self, name: &str, args: impl Serialize) -> Result<T, String> {
        self.0.run_mobile_plugin(name, args).map_err(|e| e.to_string())
    }

    /// Page changes, blocked pop-ups and the back button are sent to `on_event`.
    pub fn attach(
        &self,
        page_script: String,
        on_event: impl Fn(serde_json::Value) + Send + Sync + 'static,
    ) -> Result<(), String> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            page_script: String,
            events: Channel<serde_json::Value>,
        }
        let events = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body {
                if let Ok(v) = serde_json::from_str(&json) {
                    on_event(v);
                }
            }
            Ok(())
        });
        self.call::<serde_json::Value>("attach", Args { page_script, events }).map(drop)
    }

    pub fn open(&self, url: &str, bounds: Bounds) -> Result<(), String> {
        self.call::<serde_json::Value>("open", serde_json::json!({ "url": url, "bounds": bounds })).map(drop)
    }

    pub fn set_bounds(&self, bounds: Bounds) -> Result<(), String> {
        self.call::<serde_json::Value>("bounds", serde_json::json!({ "bounds": bounds })).map(drop)
    }

    pub fn nav(&self, action: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("nav", serde_json::json!({ "action": action })).map(drop)
    }

    pub fn close(&self) -> Result<(), String> {
        self.call::<serde_json::Value>("close", serde_json::json!({})).map(drop)
    }

    /// Runs a script in the page and returns its result as JSON text.
    pub fn eval(&self, script: &str) -> Result<String, String> {
        let v: Value = self.call("eval", serde_json::json!({ "script": script }))?;
        Ok(v.value.unwrap_or_else(|| "null".into()))
    }

    /// Hidden pages for searching sites, each with a number.
    pub fn reader_open(&self, id: u32, url: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("readerOpen", serde_json::json!({ "id": id, "url": url })).map(drop)
    }

    pub fn reader_run(&self, id: u32, script: &str) -> Result<String, String> {
        let v: Value = self.call("readerRun", serde_json::json!({ "id": id, "script": script }))?;
        Ok(v.value.unwrap_or_else(|| "null".into()))
    }

    pub fn reader_close(&self, id: u32) -> Result<(), String> {
        self.call::<serde_json::Value>("readerClose", serde_json::json!({ "id": id })).map(drop)
    }

    pub fn set_light(&self, light: bool) -> Result<(), String> {
        self.call::<serde_json::Value>("theme", serde_json::json!({ "light": light })).map(drop)
    }

    /// Opens an address in the phone's own browser.
    pub fn visit(&self, url: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("visit", serde_json::json!({ "url": url })).map(drop)
    }

    /// Opens Android's own installer for an APK file.
    pub fn install(&self, path: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("install", serde_json::json!({ "path": path })).map(drop)
    }

    /// Lets the viewer pick a photo. Returns a small square JPEG in base64, or nothing.
    pub fn photo(&self) -> Result<Option<String>, String> {
        let v: Value = self.call("photo", ())?;
        Ok(v.value)
    }

    /// Saves a text file to the phone's Downloads folder and returns its name.
    pub fn save_text(&self, name: &str, text: &str) -> Result<String, String> {
        let v: Value = self.call("save", serde_json::json!({ "name": name, "text": text }))?;
        Ok(v.value.unwrap_or_default())
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("npbrowser")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.notplayer.browser", "BrowserPlugin")?;
            app.manage(AndroidBrowser(handle));
            Ok(())
        })
        .build()
}
