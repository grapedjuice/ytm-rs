package com.ytmrs.android.auth

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import org.json.JSONArray

/**
 * Persists the Google session cookie in Keystore-backed EncryptedSharedPreferences,
 * falling back to app-private SharedPreferences if Keystore fails on budget TV/Car boxes.
 */
class SessionStore(context: Context) {

    private val prefs: SharedPreferences = createPrefs(context.applicationContext)

    fun getGoogleCookie(): String? = prefs.getString(KEY_GOOGLE_COOKIE, null)?.takeIf { it.isNotBlank() }

    fun setGoogleCookie(cookie: String?) {
        prefs.edit().apply {
            if (cookie.isNullOrBlank()) remove(KEY_GOOGLE_COOKIE)
            else putString(KEY_GOOGLE_COOKIE, cookie)
        }.apply()
    }

    fun getHighContrastCar(): Boolean = prefs.getBoolean(KEY_CAR_HIGH_CONTRAST, false)

    fun setHighContrastCar(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_CAR_HIGH_CONTRAST, enabled).apply()
    }

    fun getReduceMotion(): Boolean = prefs.getBoolean(KEY_REDUCE_MOTION, false)

    fun setReduceMotion(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_REDUCE_MOTION, enabled).apply()
    }

    fun getVideoQuality(): Int = prefs.getInt(KEY_VIDEO_QUALITY, 0)

    fun setVideoQuality(height: Int) {
        prefs.edit().putInt(KEY_VIDEO_QUALITY, height.coerceAtLeast(0)).apply()
    }

    fun getPreferVideoMode(): Boolean = prefs.getBoolean(KEY_PREFER_VIDEO_MODE, false)

    fun setPreferVideoMode(preferVideo: Boolean) {
        prefs.edit().putBoolean(KEY_PREFER_VIDEO_MODE, preferVideo).apply()
    }

    fun getVoiceSearchLanguage(): String? =
        prefs.getString(KEY_VOICE_SEARCH_LANGUAGE, null)?.trim()?.takeIf { it.isNotEmpty() }

    fun setVoiceSearchLanguage(languageTag: String?) {
        val normalized = languageTag?.trim()?.takeIf { it.isNotEmpty() }
        prefs.edit().apply {
            if (normalized == null) remove(KEY_VOICE_SEARCH_LANGUAGE)
            else putString(KEY_VOICE_SEARCH_LANGUAGE, normalized)
        }.apply()
    }

    fun getRecentSearches(): List<String> {
        val raw = prefs.getString(KEY_RECENT_SEARCHES, null) ?: return emptyList()
        return try {
            val arr = JSONArray(raw)
            buildList(arr.length()) {
                for (i in 0 until arr.length()) {
                    val item = arr.optString(i).trim()
                    if (item.isNotEmpty()) add(item)
                }
            }
        } catch (_: Throwable) {
            emptyList()
        }
    }

    fun addRecentSearch(query: String): List<String> {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return getRecentSearches()
        val updated = (listOf(trimmed) + getRecentSearches().filterNot { it.equals(trimmed, ignoreCase = true) })
            .take(MAX_RECENT_SEARCHES)
        saveRecentSearches(updated)
        return updated
    }

    fun removeRecentSearch(query: String): List<String> {
        val trimmed = query.trim()
        val updated = getRecentSearches().filterNot { it.equals(trimmed, ignoreCase = true) }
        saveRecentSearches(updated)
        return updated
    }

    fun clearRecentSearches() {
        prefs.edit().remove(KEY_RECENT_SEARCHES).apply()
    }

    private fun saveRecentSearches(items: List<String>) {
        val arr = JSONArray()
        items.forEach { arr.put(it) }
        prefs.edit().putString(KEY_RECENT_SEARCHES, arr.toString()).apply()
    }

    private companion object {
        const val FILE_NAME = "ytmrs_secure_store"
        const val FALLBACK_NAME = "ytmrs_store"
        const val KEY_GOOGLE_COOKIE = "google_cookie"
        const val KEY_CAR_HIGH_CONTRAST = "car_high_contrast"
        const val KEY_REDUCE_MOTION = "reduce_motion"
        const val KEY_VIDEO_QUALITY = "video_quality"
        const val KEY_PREFER_VIDEO_MODE = "prefer_video_mode"
        const val KEY_VOICE_SEARCH_LANGUAGE = "voice_search_language"
        const val KEY_RECENT_SEARCHES = "recent_searches"
        const val MAX_RECENT_SEARCHES = 20

        fun createPrefs(context: Context): SharedPreferences =
            try {
                val masterKey = MasterKey.Builder(context)
                    .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                    .build()
                EncryptedSharedPreferences.create(
                    context,
                    FILE_NAME,
                    masterKey,
                    EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                    EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
                )
            } catch (_: Throwable) {
                context.getSharedPreferences(FALLBACK_NAME, Context.MODE_PRIVATE)
            }
    }
}
