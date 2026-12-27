package com.notplayer.browser

/** The Rust ad filter. The functions live in `src-tauri/src/browser_android.rs`. */
internal object Shield {
    /** Null lets a request through, "" stops it, and a base64 `data:` URL is what to answer instead. */
    @JvmStatic external fun instead(url: String, page: String, kind: String): String?
    @JvmStatic external fun blocksPopup(url: String, page: String): Boolean
    @JvmStatic external fun pageScript(url: String, page: String): String
}
