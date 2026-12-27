package com.notplayer.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.content.ContentValues
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Message
import android.provider.MediaStore
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayInputStream
import java.io.File
import java.util.Collections

@InvokeArg
class Rect {
    var x: Double = 0.0
    var y: Double = 0.0
    var width: Double = 0.0
    var height: Double = 0.0
}

@InvokeArg
class AttachArgs {
    lateinit var pageScript: String
    lateinit var events: Channel
}

@InvokeArg
class OpenArgs {
    lateinit var url: String
    lateinit var bounds: Rect
}

@InvokeArg
class BoundsArgs {
    lateinit var bounds: Rect
}

@InvokeArg
class NavArgs {
    lateinit var action: String
}

@InvokeArg
class EvalArgs {
    lateinit var script: String
}

@InvokeArg
class SaveArgs {
    lateinit var name: String
    lateinit var text: String
}

/** Shows web pages in a second WebView, below the toolbar that the main interface draws. */
@TauriPlugin
class BrowserPlugin(private val activity: Activity) : Plugin(activity) {
    private var web: WebView? = null
    private var events: Channel? = null
    private var pageScript = ""

    /** Address of the page being shown. Read from network threads too. */
    @Volatile private var page = ""

    /** Sites whose fixes are already registered in this WebView. */
    private val fixed: MutableSet<String> = Collections.synchronizedSet(HashSet())

    private var fullView: View? = null
    private var fullDone: WebChromeClient.CustomViewCallback? = null

    private val back = object : OnBackPressedCallback(false) {
        override fun handleOnBackPressed() {
            val w = web
            when {
                fullView != null -> leaveFullscreen()
                w != null && w.canGoBack() -> w.goBack()
                else -> send("back")
            }
        }
    }

    // ------------------------------------------------------------- commands

    @Command
    fun attach(invoke: Invoke) {
        val args = invoke.parseArgs(AttachArgs::class.java)
        pageScript = args.pageScript
        events = args.events
        activity.runOnUiThread {
            (activity as AppCompatActivity).onBackPressedDispatcher.addCallback(activity, back)
            activity.window.decorView.post { sendInsets() }
            invoke.resolve()
        }
    }

    @Command
    fun open(invoke: Invoke) {
        val args = invoke.parseArgs(OpenArgs::class.java)
        activity.runOnUiThread {
            val w = web ?: create()
            place(w, args.bounds)
            w.visibility = View.VISIBLE
            back.isEnabled = true
            go(w, args.url)
            w.requestFocus()
            invoke.resolve()
        }
    }

    @Command
    fun bounds(invoke: Invoke) {
        val args = invoke.parseArgs(BoundsArgs::class.java)
        activity.runOnUiThread {
            web?.let { place(it, args.bounds) }
            invoke.resolve()
        }
    }

    @Command
    fun nav(invoke: Invoke) {
        val args = invoke.parseArgs(NavArgs::class.java)
        activity.runOnUiThread {
            val w = web
            when (args.action) {
                "back" -> if (w != null && w.canGoBack()) w.goBack()
                "forward" -> if (w != null && w.canGoForward()) w.goForward()
                "stop" -> w?.stopLoading()
                else -> w?.reload()
            }
            invoke.resolve()
        }
    }

    @Command
    fun close(invoke: Invoke) {
        activity.runOnUiThread {
            back.isEnabled = false
            leaveFullscreen()
            drop()
            invoke.resolve()
        }
    }

    @Command
    fun eval(invoke: Invoke) {
        val args = invoke.parseArgs(EvalArgs::class.java)
        activity.runOnUiThread {
            val w = web
            if (w == null) {
                invoke.reject("no page is open")
            } else {
                w.evaluateJavascript(args.script) { result ->
                    val answer = JSObject()
                    answer.put("value", result ?: "null")
                    invoke.resolve(answer)
                }
            }
        }
    }

    @Command
    fun save(invoke: Invoke) {
        val args = invoke.parseArgs(SaveArgs::class.java)
        try {
            val bytes = args.text.toByteArray(Charsets.UTF_8)
            if (Build.VERSION.SDK_INT >= 29) {
                val values = ContentValues()
                values.put(MediaStore.MediaColumns.DISPLAY_NAME, args.name)
                values.put(MediaStore.MediaColumns.MIME_TYPE, "application/x-subrip")
                values.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/NOTPlayer")
                val resolver = activity.contentResolver
                val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    ?: throw IllegalStateException("could not create the file")
                val stream = resolver.openOutputStream(uri)
                    ?: throw IllegalStateException("could not write the file")
                stream.use { it.write(bytes) }
            } else {
                val dir = activity.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)
                File(dir, args.name).writeBytes(bytes)
            }
            val answer = JSObject()
            answer.put("value", "Downloads/NOTPlayer/" + args.name)
            invoke.resolve(answer)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "could not save")
        }
    }

    // ------------------------------------------------------------ lifecycle

    override fun onPause(activity: AppCompatActivity) {
        web?.onPause()
    }

    override fun onResume(activity: AppCompatActivity) {
        web?.onResume()
    }

    override fun onDestroy(activity: AppCompatActivity) {
        drop()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        activity.window.decorView.post { sendInsets() }
    }

    /** The app draws behind the system bars, so the interface must know their size. */
    private fun sendInsets() {
        val all = ViewCompat.getRootWindowInsets(activity.window.decorView) ?: return
        val bars = all.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val d = activity.resources.displayMetrics.density.toDouble()
        send("insets", "top" to bars.top / d, "bottom" to bars.bottom / d, "left" to bars.left / d, "right" to bars.right / d)
    }

    private fun drop() {
        val w = web ?: return
        web = null
        page = ""
        fixed.clear()
        w.stopLoading()
        (w.parent as? ViewGroup)?.removeView(w)
        w.destroy()
    }

    // ----------------------------------------------------------- the WebView

    private fun send(type: String, vararg values: Pair<String, Any>) {
        val event = JSObject()
        event.put("type", type)
        for (v in values) event.put(v.first, v.second)
        events?.send(event)
    }

    private fun place(w: WebView, r: Rect) {
        val d = activity.resources.displayMetrics.density
        val p = FrameLayout.LayoutParams((r.width * d).toInt(), (r.height * d).toInt())
        p.gravity = Gravity.TOP or Gravity.LEFT
        p.leftMargin = (r.x * d).toInt()
        p.topMargin = (r.y * d).toInt()
        w.layoutParams = p
    }

    private fun go(w: WebView, url: String) {
        page = url
        addFixes(w, url)
        w.loadUrl(url)
    }

    /** Adds the filter lists' fixes for a site before its page starts. UI thread only. */
    private fun addFixes(w: WebView, url: String) {
        val host = Uri.parse(url).host ?: return
        if (fixed.contains(host) || !WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return
        val script = Shield.pageScript(url, page)
        if (script.isNotEmpty() && fixed.add(host)) {
            WebViewCompat.addDocumentStartJavaScript(w, script, setOf("*"))
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun create(): WebView {
        val w = WebView(activity)
        w.setBackgroundColor(Color.BLACK)
        w.keepScreenOn = true
        with(w.settings) {
            javaScriptEnabled = true
            domStorageEnabled = true
            mediaPlaybackRequiresUserGesture = false
            useWideViewPort = true
            loadWithOverviewMode = true
            builtInZoomControls = true
            displayZoomControls = false
            setSupportMultipleWindows(true)
            javaScriptCanOpenWindowsAutomatically = false
            allowFileAccess = false
            allowContentAccess = false
        }
        // Players embedded from another site keep their session in cookies.
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, true)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(w, pageScript, setOf("*"))
        }
        w.webViewClient = Client()
        w.webChromeClient = Chrome()
        activity.findViewById<ViewGroup>(android.R.id.content).addView(w)
        web = w
        return w
    }

    /** Returns true when the address must not open in the current page. */
    private fun refuse(url: Uri): Boolean {
        val scheme = url.scheme
        // `intent:` and `market:` links try to push the user into other apps.
        if (scheme != "http" && scheme != "https") return true
        if (Shield.blocks(url.toString(), page, "popup")) {
            send("popup", "url" to url.toString())
            return true
        }
        return false
    }

    private inner class Client : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val url = request.url
            if (!request.isForMainFrame) return url.scheme != "http" && url.scheme != "https"
            if (refuse(url)) return true
            page = url.toString()
            addFixes(view, page)
            return false
        }

        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            val url = request.url.toString()
            val kind = kindOf(request)
            if (kind == "subdocument") activity.runOnUiThread { web?.let { addFixes(it, url) } }
            if (!Shield.blocks(url, page, kind)) return null
            return WebResourceResponse("text/plain", "utf-8", 403, "Blocked", emptyMap(), ByteArrayInputStream(ByteArray(0)))
        }

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            page = url
            send("page", "url" to url, "loading" to true)
        }

        override fun onPageFinished(view: WebView, url: String) {
            send("page", "url" to url, "loading" to false)
        }

        /** Without this, a page that uses too much memory would close the whole app. */
        override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
            val url = page
            leaveFullscreen()
            drop()
            send("crashed", "url" to url)
            return true
        }
    }

    private fun kindOf(request: WebResourceRequest): String {
        if (request.isForMainFrame) return "document"
        val accept = request.requestHeaders["Accept"] ?: ""
        val path = (request.url.path ?: "").lowercase()
        return when {
            accept.startsWith("text/html") -> "subdocument"
            accept.startsWith("image/") || path.endsWith(".png") || path.endsWith(".jpg") || path.endsWith(".gif") || path.endsWith(".webp") || path.endsWith(".svg") -> "image"
            accept.startsWith("text/css") || path.endsWith(".css") -> "stylesheet"
            path.endsWith(".js") || path.endsWith(".mjs") -> "script"
            path.endsWith(".m3u8") || path.endsWith(".ts") || path.endsWith(".mp4") || path.endsWith(".webm") -> "media"
            path.endsWith(".woff") || path.endsWith(".woff2") -> "font"
            request.requestHeaders.containsKey("X-Requested-With") -> "xmlhttprequest"
            else -> "other"
        }
    }

    private inner class Chrome : WebChromeClient() {
        override fun onReceivedTitle(view: WebView, title: String?) {
            send("title", "title" to (title ?: ""))
        }

        /** Only protected playback is allowed. Camera, microphone and the rest are refused. */
        override fun onPermissionRequest(request: PermissionRequest) {
            val drm = PermissionRequest.RESOURCE_PROTECTED_MEDIA_ID
            activity.runOnUiThread {
                if (request.resources.contains(drm)) request.grant(arrayOf(drm)) else request.deny()
            }
        }

        /** A pop-up's address is only known once a WebView is asked to load it. */
        override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
            val probe = WebView(activity)
            probe.webViewClient = object : WebViewClient() {
                private var handled = false

                override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                    decide(v, request.url.toString())
                    return true
                }

                override fun onPageStarted(v: WebView, url: String, favicon: Bitmap?) {
                    if (url != "about:blank") decide(v, url)
                }

                private fun decide(v: WebView, url: String) {
                    if (handled) return
                    handled = true
                    v.stopLoading()
                    v.post { v.destroy() }
                    val target = web
                    if (!isUserGesture || Shield.blocksPopup(url, page)) {
                        send("popup", "url" to url)
                    } else if (target != null && !refuse(Uri.parse(url))) {
                        go(target, url)
                    }
                }
            }
            (resultMsg.obj as WebView.WebViewTransport).webView = probe
            resultMsg.sendToTarget()
            return true
        }

        override fun onShowCustomView(view: View, callback: CustomViewCallback) {
            if (fullView != null) {
                callback.onCustomViewHidden()
                return
            }
            fullView = view
            fullDone = callback
            view.setBackgroundColor(Color.BLACK)
            view.keepScreenOn = true
            val decor = activity.window.decorView as ViewGroup
            decor.addView(view, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            val bars = WindowCompat.getInsetsController(activity.window, decor)
            bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            bars.hide(WindowInsetsCompat.Type.systemBars())
            send("fullscreen", "on" to true)
        }

        override fun onHideCustomView() = leaveFullscreen()
    }

    private fun leaveFullscreen() {
        val view = fullView ?: return
        fullView = null
        (view.parent as? ViewGroup)?.removeView(view)
        fullDone?.onCustomViewHidden()
        fullDone = null
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        WindowCompat.getInsetsController(activity.window, activity.window.decorView)
            .show(WindowInsetsCompat.Type.systemBars())
        send("fullscreen", "on" to false)
    }
}
