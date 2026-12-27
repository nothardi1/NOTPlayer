package com.notplayer.browser

/** The Rust ad filter. The functions live in `src-tauri/src/browser_android.rs`. */
internal object Shield {
    @JvmStatic external fun blocks(url: String, page: String, kind: String): Boolean
    @JvmStatic external fun blocksPopup(url: String, page: String): Boolean
    @JvmStatic external fun pageScript(url: String, page: String): String
}
