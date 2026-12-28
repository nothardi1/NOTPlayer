fn main() {
    // Naming the commands makes Tauri check every call against
    // capabilities/main.json, which only allows the app's own interface.
    let commands = tauri_build::AppManifest::new().commands(&[
        "app_info", "settings_get", "settings_set",
        "shield_status", "shield_update", "site_icon", "update_check", "update_install",
        "browser_open", "browser_bounds", "browser_nav", "browser_close",
        "browser_status", "browser_track", "browser_show",
        "subs_parse", "subs_save", "subs_search", "subs_download",
        "translate_start", "translate_cancel",
        "offline_status", "offline_download", "offline_remove", "key_page", "sites_list", "translate_focus", "browser_patch",
        "library_get", "library_play", "library_days", "library_mark", "library_link", "library_save", "browser_about", "browser_resume",
        "picture", "search_site", "account_in", "account_out", "account_sync", "account_picture", "account_photo",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)).expect("tauri build");
}
