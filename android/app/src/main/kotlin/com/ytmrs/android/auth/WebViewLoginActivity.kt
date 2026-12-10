package com.ytmrs.android.auth

import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity

/**
 * Full-screen Google Sign-In WebView that extracts `music.youtube.com` session cookies
 * once `SAPISID` is present, stripping `; wv)` from the User-Agent so Google permits login.
 */
class WebViewLoginActivity : ComponentActivity() {

    private var webView: WebView? = null
    private var finished = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val cookieManager = CookieManager.getInstance()
        cookieManager.setAcceptCookie(true)

        val wv = WebView(this).apply {
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            setBackgroundColor(Color.parseColor("#0C0A0E"))
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.userAgentString = settings.userAgentString
                .replace("; wv)", ")")
                .replace("Version/4.0 ", "")
        }
        cookieManager.setAcceptThirdPartyCookies(wv, true)

        wv.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                checkCookies()
                return false
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                super.onPageFinished(view, url)
                checkCookies()
            }
        }

        webView = wv
        setContentView(wv)
        wv.loadUrl(START_URL)
    }

    private fun checkCookies() {
        if (finished) return
        val cm = CookieManager.getInstance()
        cm.flush()
        val ytMusicCookies = cm.getCookie("https://music.youtube.com").orEmpty()
        val ytCookies = cm.getCookie("https://www.youtube.com").orEmpty()
        val combined = mergeCookies(ytMusicCookies, ytCookies)
        if (combined.contains("SAPISID=")) {
            finished = true
            SessionStore(this).setGoogleCookie(combined)
            setResult(RESULT_OK, Intent().putExtra(EXTRA_COOKIE, combined))
            finish()
        }
    }

    private fun mergeCookies(primary: String, secondary: String): String {
        val jar = linkedMapOf<String, String>()
        for (raw in listOf(secondary, primary)) {
            for (part in raw.split(';')) {
                val eq = part.indexOf('=')
                if (eq > 0) {
                    val k = part.substring(0, eq).trim()
                    val v = part.substring(eq + 1).trim()
                    if (k.isNotEmpty()) jar[k] = v
                }
            }
        }
        return jar.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }

    override fun onDestroy() {
        webView?.destroy()
        webView = null
        super.onDestroy()
    }

    companion object {
        const val EXTRA_COOKIE = "google_cookie"
        private const val START_URL =
            "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F"
    }
}
