fn main() {
    // No commands are exposed to web pages: only the Rust side calls this plugin.
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
