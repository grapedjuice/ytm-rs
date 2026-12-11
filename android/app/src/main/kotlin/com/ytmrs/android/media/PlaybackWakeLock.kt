package com.ytmrs.android.media

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager

/**
 * Reference-counted CPU WakeLock + WifiLock for brief asynchronous track transitions
 * (stream resolution / radio autofill) when the screen is off. Steady-state playback
 * wake and Wi-Fi locks are handled automatically by ExoPlayer via `C.WAKE_MODE_NETWORK`.
 */
internal class PlaybackWakeLock(context: Context) {
    private val appContext = context.applicationContext
    private val lock = Any()
    private var activeHolders = 0

    private val wakeLock: PowerManager.WakeLock? by lazy {
        val pm = appContext.getSystemService(Context.POWER_SERVICE) as? PowerManager
        pm?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ytmrs:TrackTransitionWakeLock")?.apply {
            setReferenceCounted(false)
        }
    }

    private val wifiLock: WifiManager.WifiLock? by lazy {
        val wm = appContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
        val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            @Suppress("DEPRECATION")
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
        wm?.createWifiLock(mode, "ytmrs:TrackTransitionWifiLock")?.apply {
            setReferenceCounted(false)
        }
    }

    suspend fun <T> withLock(timeoutMs: Long = 45_000L, block: suspend () -> T): T {
        acquire(timeoutMs)
        return try {
            block()
        } finally {
            release()
        }
    }

    fun releaseAll() {
        synchronized(lock) {
            activeHolders = 0
            releaseInternal()
        }
    }

    private fun acquire(timeoutMs: Long) {
        synchronized(lock) {
            activeHolders += 1
            if (activeHolders == 1) {
                PlaybackService.isTrackTransitionInProgress = true
                runCatching {
                    wakeLock?.takeIf { !it.isHeld }?.acquire(timeoutMs)
                }
                runCatching {
                    wifiLock?.takeIf { !it.isHeld }?.acquire()
                }
            }
        }
    }

    private fun release() {
        synchronized(lock) {
            if (activeHolders > 0) {
                activeHolders -= 1
            }
            if (activeHolders == 0) {
                releaseInternal()
            }
        }
    }

    private fun releaseInternal() {
        PlaybackService.isTrackTransitionInProgress = false
        runCatching {
            wakeLock?.takeIf { it.isHeld }?.release()
        }
        runCatching {
            wifiLock?.takeIf { it.isHeld }?.release()
        }
    }
}
