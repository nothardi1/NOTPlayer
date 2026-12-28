package com.notplayer.browser

import android.annotation.SuppressLint
import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.PackageInstaller
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Message
import android.provider.MediaStore
import android.util.Base64
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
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

@InvokeArg
class ThemeArgs {
    var light: Boolean = false
}

@InvokeArg
class VisitArgs {
    lateinit var url: String
}

@InvokeArg
class ReaderArgs {
    var id: Int = 0
    var url: String = ""
    var script: String = ""
}

@InvokeArg
class InstallArgs {
    lateinit var path: String
}

/** Shows web pages in a second WebView, below the toolbar that the main interface draws. */
@TauriPlugin
class BrowserPlugin(first: Activity) : Plugin(first) {
    /**
     * The window on screen. Android replaces it while the app keeps running, for
     * example after a change of font size, and this plugin outlives the old one.
     */
    private var activity: Activity = first
    private var light = false
    private var sent = emptyList<Double>()
    private var web: WebView? = null
    private var events: Channel? = null
    private var pageScript = ""

    /** Address of the page being shown. Read from network threads too. */
    @Volatile private var page = ""
    /** How the web view introduces itself. */
    @Volatile private var agent = ""

    /** Sites whose fixes are already registered in this WebView. */
    private val fixed: MutableSet<String> = Collections.synchronizedSet(HashSet())

    private var fullView: View? = null
    private var fullDone: WebChromeClient.CustomViewCallback? = null

    /** The interface decides what "back" means when there is no page to go back to. */
    private val back = object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
            val w = web
            when {
                fullView != null -> leaveFullscreen()
                w != null && w.canGoBack() -> w.goBack()
                events != null -> send("back")
                else -> activity.moveTaskToBack(true)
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
            show(activity as AppCompatActivity)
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
                // Keeps the app ready in the background, like other players.
                "leave" -> activity.moveTaskToBack(true)
                else -> w?.reload()
            }
            invoke.resolve()
        }
    }

    @Command
    fun close(invoke: Invoke) {
        activity.runOnUiThread {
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

    /** Hidden pages in which the app searches sites. */
    private val readers = HashMap<Int, Reader>()
    private inner class Reader(val view: WebView, val client: ReaderClient)

    @Command
    fun readerOpen(invoke: Invoke) {
        val args = invoke.parseArgs(ReaderArgs::class.java)
        activity.runOnUiThread {
            val r = readers.getOrPut(args.id) { reader() }
            r.client.page = args.url
            r.view.loadUrl(args.url)
            invoke.resolve()
        }
    }

    @Command
    fun readerRun(invoke: Invoke) {
        val args = invoke.parseArgs(ReaderArgs::class.java)
        activity.runOnUiThread {
            val w = readers[args.id]?.view
            if (w == null) {
                invoke.reject("no page")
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
    fun readerClose(invoke: Invoke) {
        val args = invoke.parseArgs(ReaderArgs::class.java)
        activity.runOnUiThread {
            readers.remove(args.id)?.let { discard(it.view) }
            invoke.resolve()
        }
    }

    private fun discard(w: WebView) {
        w.stopLoading()
        (w.parent as? ViewGroup)?.removeView(w)
        w.destroy()
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun reader(): Reader {
        val w = WebView(activity)
        with(w.settings) {
            javaScriptEnabled = true
            domStorageEnabled = true
            // Nobody sees the pictures, and their addresses are known without them.
            blockNetworkImage = true
            mediaPlaybackRequiresUserGesture = true
            useWideViewPort = true
            loadWithOverviewMode = true
            allowFileAccess = false
            allowContentAccess = false
        }
        val client = ReaderClient()
        w.webViewClient = client
        w.webChromeClient = object : WebChromeClient() {
            override fun onPermissionRequest(request: PermissionRequest) = request.deny()
            override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult): Boolean { result.cancel(); return true }
            override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult): Boolean { result.cancel(); return true }
            override fun onJsBeforeUnload(view: WebView, url: String, message: String, result: JsResult): Boolean { result.confirm(); return true }
        }
        w.isFocusable = false
        // Below everything else. A view that is not in the window at all would not lay out its page.
        val d = activity.resources.displayMetrics.density
        activity.findViewById<ViewGroup>(android.R.id.content).addView(w, 0, FrameLayout.LayoutParams((412 * d).toInt(), (860 * d).toInt()))
        return Reader(w, client)
    }

    private inner class ReaderClient : WebViewClient() {
        @Volatile var page = ""

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val url = request.url
            if (url.scheme != "http" && url.scheme != "https") return true
            if (!request.isForMainFrame) return false
            if (Shield.instead(url.toString(), page, "popup") != null) return true
            page = url.toString()
            return false
        }

        override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
            val kind = kindOf(request)
            if (kind == "media" || kind == "font") return nothing()
            return filtered(request.url.toString(), page, kind)
        }

        override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
            readers.values.removeAll { it.view === view }
            discard(view)
            return true
        }
    }

    /**
     * Asks for a photo and returns it as a small square JPEG in base64, or nothing if
     * none was picked. The web view has a picker too, but on some versions of Android
     * it cannot read what was picked, and it does not know HEIC.
     */
    @Command
    fun photo(invoke: Invoke) {
        try {
            startActivityForResult(invoke, Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*"), "photoPicked")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "no app for pictures")
        }
    }

    @ActivityCallback
    fun photoPicked(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.resolve(JSObject())
            return
        }
        Thread {
            try {
                val answer = JSObject()
                answer.put("value", square(uri))
                invoke.resolve(answer)
            } catch (e: Throwable) {
                Log.w("notplayer", "reading a photo", e)
                invoke.reject("badPicture")
            }
        }.start()
    }

    private fun square(uri: Uri): String {
        val side = 288
        var turn = 0f
        val photo: Bitmap = if (Build.VERSION.SDK_INT >= 28) {
            // Turns the photo the way it was taken, and does not load more of it than needed.
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(activity.contentResolver, uri)) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                decoder.setTargetSampleSize(maxOf(1, minOf(info.size.width, info.size.height) / (side * 2)))
            }
        } else {
            val read = { activity.contentResolver.openInputStream(uri) ?: throw IllegalStateException("cannot be opened") }
            val size = BitmapFactory.Options()
            size.inJustDecodeBounds = true
            read().use { BitmapFactory.decodeStream(it, null, size) }
            val options = BitmapFactory.Options()
            options.inSampleSize = maxOf(1, Integer.highestOneBit(maxOf(1, minOf(size.outWidth, size.outHeight) / (side * 2))))
            turn = when (read().use { ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1) }) { 3 -> 180f; 6 -> 90f; 8 -> 270f; else -> 0f }
            read().use { BitmapFactory.decodeStream(it, null, options) } ?: throw IllegalStateException("no picture")
        }
        val out = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        canvas.drawColor(Color.WHITE)
        canvas.rotate(turn, side / 2f, side / 2f)
        val all = minOf(photo.width, photo.height)
        val from = android.graphics.Rect((photo.width - all) / 2, (photo.height - all) / 2, (photo.width + all) / 2, (photo.height + all) / 2)
        canvas.drawBitmap(photo, from, android.graphics.Rect(0, 0, side, side), Paint(Paint.FILTER_BITMAP_FLAG))
        for (quality in listOf(86, 72, 55, 35)) {
            val bytes = ByteArrayOutputStream()
            out.compress(Bitmap.CompressFormat.JPEG, quality, bytes)
            val text = Base64.encodeToString(bytes.toByteArray(), Base64.NO_WRAP)
            if (text.length <= 40_000) return text
        }
        throw IllegalStateException("too big")
    }

    private fun download(name: String, type: String, bytes: ByteArray): Boolean = try {
        val values = ContentValues()
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, name)
        values.put(MediaStore.MediaColumns.MIME_TYPE, type)
        values.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/NOTPlayer")
        val uri = activity.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
        val stream = uri?.let { activity.contentResolver.openOutputStream(it) }
        stream?.use { it.write(bytes) }
        stream != null
    } catch (e: Exception) {
        Log.w("notplayer", "saving as " + type, e)
        false
    }

    @Command
    fun save(invoke: Invoke) {
        val args = invoke.parseArgs(SaveArgs::class.java)
        try {
            val bytes = args.text.toByteArray(Charsets.UTF_8)
            // Some versions of Android refuse the proper type for this folder, but take the file without one.
            val saved = Build.VERSION.SDK_INT >= 29 && listOf("application/x-subrip", "application/octet-stream").any { download(args.name, it, bytes) }
            if (!saved) File(activity.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), args.name).writeBytes(bytes)
            val answer = JSObject()
            answer.put("value", (if (saved) "Downloads/NOTPlayer/" else "Android/data/" + activity.packageName + "/files/Download/") + args.name)
            invoke.resolve(answer)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "could not save")
        }
    }

    /** Dark icons in the status bar for the light theme, light ones for the dark theme. */
    @Command
    fun theme(invoke: Invoke) {
        val args = invoke.parseArgs(ThemeArgs::class.java)
        activity.runOnUiThread {
            light = args.light
            paintBars()
            invoke.resolve()
        }
    }

    private fun paintBars() {
        val bars = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
        bars.isAppearanceLightStatusBars = light
        bars.isAppearanceLightNavigationBars = light
        if (Build.VERSION.SDK_INT >= 29) activity.window.isNavigationBarContrastEnforced = false
    }

    @Command
    fun visit(invoke: Invoke) {
        val args = invoke.parseArgs(VisitArgs::class.java)
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(args.url)))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "no browser found")
        }
    }

    @Command
    fun install(invoke: Invoke) {
        val args = invoke.parseArgs(InstallArgs::class.java)
        try {
            val file = File(args.path)
            val installer = activity.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(activity.packageName)
            val id = installer.createSession(params)
            val session = installer.openSession(id)
            session.openWrite("app", 0, file.length()).use { out ->
                file.inputStream().use { it.copyTo(out) }
                session.fsync(out)
            }
            val action = activity.packageName + ".INSTALL"
            listenForInstall(action)
            val intent = Intent(action).setPackage(activity.packageName)
            // The system fills in the question to show, so the intent must be changeable.
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            session.commit(PendingIntent.getBroadcast(activity, id, intent, flags).intentSender)
            session.close()
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "could not install")
        }
    }

    private var installReceiver: BroadcastReceiver? = null

    private fun listenForInstall(action: String) {
        if (installReceiver != null) return
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                    PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                        @Suppress("DEPRECATION")
                        val question = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                        if (question != null) activity.startActivity(question)
                    }
                    PackageInstaller.STATUS_SUCCESS -> {}
                    PackageInstaller.STATUS_FAILURE_ABORTED -> send("install", "result" to "cancelled")
                    // The new file was signed with another key, so Android refuses to replace the app.
                    PackageInstaller.STATUS_FAILURE_CONFLICT, PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> send("install", "result" to "conflict")
                    else -> send("install", "result" to "failed", "detail" to (intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: ""))
                }
            }
        }
        installReceiver = receiver
        if (Build.VERSION.SDK_INT >= 33) {
            activity.registerReceiver(receiver, IntentFilter(action), Context.RECEIVER_NOT_EXPORTED)
        } else {
            activity.registerReceiver(receiver, IntentFilter(action))
        }
    }

    // ------------------------------------------------------------ lifecycle

    override fun onPause(activity: AppCompatActivity) {
        web?.onPause()
    }

    override fun onResume(activity: AppCompatActivity) {
        if (this.activity !== activity) {
            leaveFullscreen()
            dropAll()
            show(activity)
        }
        web?.onResume()
    }

    /** Starts using a window: its back button, its bars and their size. */
    private fun show(window: AppCompatActivity) {
        activity = window
        back.remove()
        window.onBackPressedDispatcher.addCallback(window, back)
        paintBars()
        sent = emptyList()
        // Their size is only right after Android has drawn them, and changes in full screen.
        ViewCompat.setOnApplyWindowInsetsListener(window.window.decorView) { v, all ->
            v.post { sendInsets() }
            ViewCompat.onApplyWindowInsets(v, all)
        }
        window.window.decorView.post { sendInsets() }
    }

    override fun onDestroy(activity: AppCompatActivity) {
        if (this.activity !== activity) return
        leaveFullscreen()
        installReceiver?.let { activity.unregisterReceiver(it) }
        installReceiver = null
        dropAll()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        activity.window.decorView.post { sendInsets() }
    }

    /** The app draws behind the system bars, so the interface must know their size. */
    private fun sendInsets() {
        val all = ViewCompat.getRootWindowInsets(activity.window.decorView) ?: return
        val bars = all.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
        val d = activity.resources.displayMetrics.density.toDouble()
        val now = listOf(bars.top / d, bars.bottom / d, bars.left / d, bars.right / d)
        if (now == sent) return
        sent = now
        send("insets", "top" to now[0], "bottom" to now[1], "left" to now[2], "right" to now[3])
    }

    /** The window goes away, and with it every page in it. */
    private fun dropAll() {
        readers.values.forEach { discard(it.view) }
        readers.clear()
        drop()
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

    /** Whether scripts can be set to run at the start of every frame. Old phones cannot do that. */
    private val early by lazy { WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT) }

    /** Adds the filter lists' fixes for a site before its page starts. UI thread only. */
    private fun addFixes(w: WebView, url: String) {
        val host = Uri.parse(url).host ?: return
        if (fixed.contains(host) || !early) return
        val script = Shield.pageScript(url, page)
        if (script.isNotEmpty() && fixed.add(host)) {
            WebViewCompat.addDocumentStartJavaScript(w, script, setOf("*"))
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun create(): WebView {
        val w = WebView(activity)
        // Pages that set no background expect white, like in any browser.
        w.setBackgroundColor(Color.WHITE)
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
        if (early) WebViewCompat.addDocumentStartJavaScript(w, pageScript, setOf("*"))
        agent = w.settings.userAgentString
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
        if (Shield.instead(url.toString(), page, "popup") != null) {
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
            return filtered(url, page, kind) ?: if (!early && kind == "subdocument") withScript(request) else null
        }

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            page = url
            help(view, url)
            send("page", "url" to url, "loading" to true)
        }

        override fun onPageFinished(view: WebView, url: String) {
            help(view, url)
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

    /** For old phones: the page itself gets its scripts by hand. They notice if they are there already. */
    private fun help(w: WebView, url: String) {
        if (early) return
        w.evaluateJavascript(pageScript, null)
        val fixes = Shield.pageScript(url, url)
        if (fixes.isNotEmpty()) w.evaluateJavascript("if(!window.__npf){window.__npf=1;$fixes}", null)
    }

    /**
     * For old phones: a frame, such as the player of another site, gets the script
     * as part of its page. Anything unusual is left for the web view to load as always.
     */
    private fun withScript(request: WebResourceRequest): WebResourceResponse? {
        val url = request.url.toString()
        if (request.method != "GET" || !url.startsWith("http")) return null
        return try {
            val c = URL(url).openConnection() as HttpURLConnection
            c.instanceFollowRedirects = false
            c.connectTimeout = 10_000
            c.readTimeout = 15_000
            for ((k, v) in request.requestHeaders) if (!k.equals("Accept-Encoding", true)) c.setRequestProperty(k, v)
            if (c.getRequestProperty("User-Agent") == null) c.setRequestProperty("User-Agent", agent)
            if (c.getRequestProperty("Referer") == null && page.startsWith("http")) c.setRequestProperty("Referer", page)
            CookieManager.getInstance().getCookie(url)?.let { c.setRequestProperty("Cookie", it) }
            val type = c.contentType ?: ""
            if (c.responseCode != 200 || !type.startsWith("text/html", true)) {
                c.disconnect()
                return null
            }
            // A page with rules about scripts keeps them, and does without ours.
            val rules = c.getHeaderField("Content-Security-Policy") != null
            // Byte for byte, whatever the page's alphabet. Ours is written in plain ASCII for that.
            val text = String(c.inputStream.use { it.readBytes() }, Charsets.ISO_8859_1)
            val at = Regex("<head(\\s[^>]*)?>|<html[^>]*>|<!doctype[^>]*>", RegexOption.IGNORE_CASE).findAll(text.take(4000)).lastOrNull()?.range?.last?.plus(1) ?: 0
            val ours = pageScript.replace("</", "<\\/").map { if (it.code < 128) it.toString() else "\\u%04x".format(it.code) }.joinToString("")
            val headers = HashMap<String, String>()
            for ((k, v) in c.headerFields) if (k != null && k.lowercase() !in setOf("content-type", "content-length", "content-encoding", "transfer-encoding", "set-cookie")) headers[k] = v.last()
            c.headerFields["Set-Cookie"]?.forEach { CookieManager.getInstance().setCookie(url, it) }
            val charset = Regex("charset=\"?([\\w-]+)", RegexOption.IGNORE_CASE).find(type)?.groupValues?.get(1)
            val whole = (if (rules) text else text.substring(0, at) + "<script>" + ours + "</script>" + text.substring(at)).toByteArray(Charsets.ISO_8859_1)
            WebResourceResponse("text/html", charset, 200, "OK", headers, ByteArrayInputStream(whole))
        } catch (e: Exception) {
            null
        }
    }

    private fun nothing() = WebResourceResponse("text/plain", "utf-8", 403, "Blocked", emptyMap(), ByteArrayInputStream(ByteArray(0)))

    /** Null lets the request through. */
    private fun filtered(url: String, page: String, kind: String): WebResourceResponse? {
        val instead = Shield.instead(url, page, kind) ?: return null
        if (instead.isEmpty()) return nothing()
        val body = Base64.decode(instead.substringAfter(";base64,"), Base64.DEFAULT)
        val open = mapOf("Access-Control-Allow-Origin" to "*")
        return WebResourceResponse(instead.substringAfter("data:").substringBefore(";"), "utf-8", 200, "OK", open, ByteArrayInputStream(body))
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
                    // Not `v.post`: that never runs for a view that is not on screen.
                    activity.window.decorView.post { v.destroy() }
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
