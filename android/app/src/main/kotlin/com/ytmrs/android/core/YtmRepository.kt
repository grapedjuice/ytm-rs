package com.ytmrs.android.core

import android.content.Context
import com.ytmrs.android.auth.SessionStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.ytm_android_ffi.AndroidCoreInfo
import uniffi.ytm_android_ffi.FfiAccountInfo
import uniffi.ytm_android_ffi.FfiArtResult
import uniffi.ytm_android_ffi.FfiArtistPage
import uniffi.ytm_android_ffi.FfiChip
import uniffi.ytm_android_ffi.FfiCollection
import uniffi.ytm_android_ffi.FfiExploreFeed
import uniffi.ytm_android_ffi.FfiHomeFeed
import uniffi.ytm_android_ffi.FfiLibrary
import uniffi.ytm_android_ffi.FfiLyricsResult
import uniffi.ytm_android_ffi.FfiMusicVideo
import uniffi.ytm_android_ffi.FfiPlaylistExport
import uniffi.ytm_android_ffi.FfiRecognizedSong
import uniffi.ytm_android_ffi.FfiResolvedStream
import uniffi.ytm_android_ffi.FfiResolvedVideoStream
import uniffi.ytm_android_ffi.FfiSearchResults
import uniffi.ytm_android_ffi.FfiSearchSuggestions
import uniffi.ytm_android_ffi.FfiShelf
import uniffi.ytm_android_ffi.FfiSongRating
import uniffi.ytm_android_ffi.FfiTrack
import uniffi.ytm_android_ffi.corePing
import uniffi.ytm_android_ffi.exportPlaylist
import uniffi.ytm_android_ffi.fetchArtist
import uniffi.ytm_android_ffi.fetchCollection
import uniffi.ytm_android_ffi.fetchExplore
import uniffi.ytm_android_ffi.fetchHome
import uniffi.ytm_android_ffi.fetchHomeMore
import uniffi.ytm_android_ffi.fetchLibrary
import uniffi.ytm_android_ffi.fetchLyrics
import uniffi.ytm_android_ffi.fetchMood
import uniffi.ytm_android_ffi.fetchRadio
import uniffi.ytm_android_ffi.fetchSongRating
import uniffi.ytm_android_ffi.getAccountInfo
import uniffi.ytm_android_ffi.initCore
import uniffi.ytm_android_ffi.processCoverArt
import uniffi.ytm_android_ffi.rateTrack
import uniffi.ytm_android_ffi.resolveStream
import uniffi.ytm_android_ffi.search
import uniffi.ytm_android_ffi.searchSuggestions
import uniffi.ytm_android_ffi.signInWithCookie
import uniffi.ytm_android_ffi.signOut

/**
 * Thread-safe singleton repository wrapping `ytm-core` UniFFI exports on `Dispatchers.IO`.
 */
class YtmRepository private constructor(context: Context) {

    val sessionStore = SessionStore(context.applicationContext)
    val coreInfo: AndroidCoreInfo = initCore(
        context.filesDir.absolutePath,
        context.cacheDir.absolutePath,
    )

    suspend fun ensureSessionRestored(): FfiAccountInfo? = withContext(Dispatchers.IO) {
        val current = runCatching { getAccountInfo() }.getOrNull()
        if (current?.signedIn == true) return@withContext current
        val cookie = sessionStore.getGoogleCookie() ?: return@withContext current
        runCatching { signInWithCookie(cookie) }.getOrNull()
    }

    suspend fun ping(): String = withContext(Dispatchers.IO) { corePing() }

    suspend fun fetchHome(moodParams: String? = null): Result<FfiHomeFeed> =
        ioRun { uniffi.ytm_android_ffi.fetchHome(moodParams) }

    suspend fun fetchHomeMore(token: String): Result<FfiHomeFeed> =
        ioRun { uniffi.ytm_android_ffi.fetchHomeMore(token) }

    suspend fun fetchExplore(): Result<FfiExploreFeed> =
        ioRun { uniffi.ytm_android_ffi.fetchExplore() }

    suspend fun fetchMood(params: String): Result<List<FfiShelf>> =
        ioRun { uniffi.ytm_android_ffi.fetchMood(params) }

    suspend fun searchAll(query: String): Result<FfiSearchResults> =
        ioRun { search(query) }

    suspend fun recognizeSong(pcm: ByteArray, sampleRate: Int): Result<FfiRecognizedSong> =
        ioRun { uniffi.ytm_android_ffi.recognizeSong(pcm, sampleRate.toUInt()) }

    suspend fun suggestions(query: String): Result<FfiSearchSuggestions> =
        ioRun { searchSuggestions(query) }

    suspend fun fetchCollection(id: String, isAlbum: Boolean): Result<FfiCollection> =
        ioRun { uniffi.ytm_android_ffi.fetchCollection(id, isAlbum) }

    suspend fun fetchArtist(id: String): Result<FfiArtistPage> =
        ioRun { uniffi.ytm_android_ffi.fetchArtist(id) }

    suspend fun fetchLibrary(): Result<FfiLibrary> =
        ioRun { uniffi.ytm_android_ffi.fetchLibrary() }

    suspend fun fetchRadio(videoId: String, mixId: String? = null): Result<List<FfiTrack>> =
        ioRun { uniffi.ytm_android_ffi.fetchRadio(videoId, mixId) }

    suspend fun resolveStream(videoId: String): Result<FfiResolvedStream> =
        ioRun { uniffi.ytm_android_ffi.resolveStream(videoId) }

    suspend fun resolveVideoStream(videoId: String, maxHeight: UInt = 720u): Result<FfiResolvedVideoStream> =
        ioRun { uniffi.ytm_android_ffi.resolveVideoStream(videoId, maxHeight) }

    suspend fun findMusicVideo(song: FfiTrack): Result<FfiMusicVideo?> =
        ioRun { uniffi.ytm_android_ffi.findMusicVideo(song) }

    suspend fun findSongVersion(video: FfiTrack): Result<FfiTrack?> =
        ioRun { uniffi.ytm_android_ffi.findSongVersion(video) }

    suspend fun fetchLyrics(track: FfiTrack): Result<FfiLyricsResult?> =
        ioRun { uniffi.ytm_android_ffi.fetchLyrics(track) }

    suspend fun processCoverArt(url: String): Result<FfiArtResult> =
        ioRun { uniffi.ytm_android_ffi.processCoverArt(url) }

    suspend fun signIn(cookie: String): Result<FfiAccountInfo> =
        ioRun {
            val info = signInWithCookie(cookie)
            sessionStore.setGoogleCookie(cookie)
            info
        }

    suspend fun signOutAccount(): Result<Unit> =
        ioRun {
            signOut()
            sessionStore.setGoogleCookie(null)
        }

    suspend fun accountInfo(): Result<FfiAccountInfo> =
        ioRun { getAccountInfo() }

    suspend fun rateTrack(videoId: String, liked: Boolean): Result<Unit> =
        ioRun { uniffi.ytm_android_ffi.rateTrack(videoId, liked) }

    suspend fun fetchSongRating(videoId: String): Result<FfiSongRating?> =
        ioRun { uniffi.ytm_android_ffi.fetchSongRating(videoId) }

    suspend fun exportPlaylist(id: String, csv: Boolean): Result<FfiPlaylistExport> =
        ioRun { uniffi.ytm_android_ffi.exportPlaylist(id, csv) }

    private suspend inline fun <T> ioRun(crossinline block: () -> T): Result<T> =
        withContext(Dispatchers.IO) { runCatching(block) }

    companion object {
        @Volatile
        private var instance: YtmRepository? = null

        fun get(context: Context): YtmRepository =
            instance ?: synchronized(this) {
                instance ?: YtmRepository(context.applicationContext).also { instance = it }
            }
    }
}
