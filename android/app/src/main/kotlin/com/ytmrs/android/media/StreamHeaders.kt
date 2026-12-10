package com.ytmrs.android.media

import java.util.concurrent.ConcurrentHashMap

/**
 * Per-stream HTTP User-Agent registry shared between `PlayerController` and `PlaybackService`
 * so ExoPlayer requests googlevideo/feed URLs with the exact client User-Agent used at resolve time.
 */
object StreamHeaders {
    private val userAgents = ConcurrentHashMap<String, String>()

    @Volatile
    private var lastGoogleVideoUa: String? = null

    fun put(url: String, userAgent: String) {
        if (userAgents.size > 128) {
            userAgents.clear()
        }
        userAgents[url] = userAgent
        if (url.contains("googlevideo.com", ignoreCase = true)) {
            lastGoogleVideoUa = userAgent
        }
    }

    fun userAgentFor(url: String): String? {
        userAgents[url]?.let { return it }
        if (url.contains("googlevideo.com", ignoreCase = true)) {
            return lastGoogleVideoUa
        }
        return null
    }
}
