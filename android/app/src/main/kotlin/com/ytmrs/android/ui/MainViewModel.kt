package com.ytmrs.android.ui

import android.app.Application
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.ytmrs.android.R
import com.ytmrs.android.core.YtmRepository
import com.ytmrs.android.media.PlayerController
import com.ytmrs.android.ui.theme.YtmTokens
import com.ytmrs.android.voice.RecognizeCaptureUnavailableException
import com.ytmrs.android.voice.RecognizeSongCapture
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.ytm_android_ffi.AndroidCoreInfo
import uniffi.ytm_android_ffi.FfiAccountInfo
import uniffi.ytm_android_ffi.FfiArtistPage
import uniffi.ytm_android_ffi.FfiCard
import uniffi.ytm_android_ffi.FfiCollection
import uniffi.ytm_android_ffi.FfiExploreFeed
import uniffi.ytm_android_ffi.FfiHomeFeed
import uniffi.ytm_android_ffi.FfiLibrary
import uniffi.ytm_android_ffi.FfiPlaylistExport
import uniffi.ytm_android_ffi.FfiRecognizeProblem
import uniffi.ytm_android_ffi.FfiRecognizedSong
import uniffi.ytm_android_ffi.FfiSearchResults
import uniffi.ytm_android_ffi.FfiSearchSuggestions
import uniffi.ytm_android_ffi.FfiShelf
import uniffi.ytm_android_ffi.FfiTargetKind
import uniffi.ytm_android_ffi.FfiTrack

sealed interface AppRoute {
    data object Home : AppRoute
    data object Explore : AppRoute
    data class Mood(val title: String, val params: String) : AppRoute
    data object Search : AppRoute
    data object Library : AppRoute
    data class Collection(val id: String, val isAlbum: Boolean, val title: String) : AppRoute
    data class Artist(val id: String, val name: String) : AppRoute
    data object Settings : AppRoute
}

@Immutable
data class UiState(
    val routeStack: List<AppRoute> = listOf(AppRoute.Home),
    val nowPlayingOpen: Boolean = false,
    val videoFullscreen: Boolean = false,
    val queueDrawerOpen: Boolean = false,
    val homeFeed: FfiHomeFeed? = null,
    val homeLoading: Boolean = true,
    val homeError: String? = null,
    val homeLoadingMore: Boolean = false,
    val selectedMoodParams: String? = null,
    val exploreFeed: FfiExploreFeed? = null,
    val exploreLoading: Boolean = false,
    val moodShelves: List<FfiShelf> = emptyList(),
    val moodLoading: Boolean = false,
    val searchQuery: String = "",
    val recentSearches: List<String> = emptyList(),
    val searchFocused: Boolean = false,
    val suggestions: FfiSearchSuggestions? = null,
    val searchResults: FfiSearchResults? = null,
    val searchLoading: Boolean = false,
    val library: FfiLibrary? = null,
    val libraryLoading: Boolean = false,
    val collection: FfiCollection? = null,
    val collectionLoading: Boolean = false,
    val artist: FfiArtistPage? = null,
    val artistLoading: Boolean = false,
    val account: FfiAccountInfo = FfiAccountInfo(name = "", avatarUrl = null, signedIn = false),
    val highContrastCarMode: Boolean = false,
    val reduceMotion: Boolean = false,
    val voiceSearchLanguage: String? = null,
    val actionTrack: FfiTrack? = null,
    val toastMessage: String? = null,
    val coreInfo: AndroidCoreInfo? = null,
    val recognize: RecognizeState = RecognizeState.Hidden,
) {
    val currentRoute: AppRoute get() = routeStack.lastOrNull() ?: AppRoute.Home
    val canGoBack: Boolean get() = routeStack.size > 1
}

class MainViewModel(application: Application) : AndroidViewModel(application) {
    val repository = YtmRepository.get(application)
    val player = PlayerController.get(application)

    private val _ui = MutableStateFlow(
        UiState(
            recentSearches = repository.sessionStore.getRecentSearches(),
            highContrastCarMode = repository.sessionStore.getHighContrastCar(),
            reduceMotion = repository.sessionStore.getReduceMotion(),
            voiceSearchLanguage = repository.sessionStore.getVoiceSearchLanguage(),
            coreInfo = repository.coreInfo,
        ),
    )
    val ui: StateFlow<UiState> = _ui.asStateFlow()
    val playback = player.state
    val positionMs: StateFlow<Long> = player.positionMs

    private var suggestJob: Job? = null
    private var recognizeJob: Job? = null

    init {
        viewModelScope.launch {
            val account = repository.ensureSessionRestored()
            if (account != null) {
                _ui.update { it.copy(account = account) }
            }
            loadHome(null)
        }
    }

    fun accentColor(): Color {
        val argb = playback.value.art?.accentArgb ?: return YtmTokens.AccentDefault
        return Color(argb.toInt())
    }

    fun navigateTop(route: AppRoute) {
        _ui.update { state ->
            state.copy(
                routeStack = listOf(route),
                nowPlayingOpen = false,
                videoFullscreen = false,
            )
        }
        when (route) {
            AppRoute.Home -> if (_ui.value.homeFeed == null) loadHome(_ui.value.selectedMoodParams)
            AppRoute.Explore -> if (_ui.value.exploreFeed == null) loadExplore()
            AppRoute.Library -> loadLibrary()
            else -> {}
        }
    }

    fun pushRoute(route: AppRoute) {
        _ui.update { state ->
            state.copy(
                routeStack = state.routeStack + route,
                nowPlayingOpen = false,
                videoFullscreen = false,
            )
        }
        when (route) {
            is AppRoute.Mood -> loadMood(route.params)
            is AppRoute.Collection -> loadCollection(route.id, route.isAlbum)
            is AppRoute.Artist -> loadArtist(route.id)
            AppRoute.Explore -> if (_ui.value.exploreFeed == null) loadExplore()
            AppRoute.Library -> loadLibrary()
            else -> {}
        }
    }

    fun popBack(): Boolean {
        val cur = _ui.value
        if (cur.videoFullscreen) {
            setVideoFullscreen(false)
            return true
        }
        if (cur.nowPlayingOpen) {
            setNowPlayingOpen(false)
            return true
        }
        if (cur.actionTrack != null) {
            dismissTrackMenu()
            return true
        }
        if (cur.routeStack.size > 1) {
            _ui.update { it.copy(routeStack = it.routeStack.dropLast(1)) }
            return true
        }
        return false
    }

    fun setNowPlayingOpen(open: Boolean) {
        _ui.update {
            it.copy(
                nowPlayingOpen = open,
                videoFullscreen = if (open) it.videoFullscreen else false,
            )
        }
    }

    fun setVideoFullscreen(open: Boolean) {
        _ui.update { it.copy(videoFullscreen = open) }
    }

    fun toggleQueueDrawer() {
        _ui.update { it.copy(queueDrawerOpen = !it.queueDrawerOpen) }
    }

    fun loadHome(moodParams: String?) {
        _ui.update { it.copy(homeLoading = true, homeError = null, selectedMoodParams = moodParams) }
        viewModelScope.launch {
            repository.fetchHome(moodParams).fold(
                onSuccess = { feed ->
                    _ui.update { it.copy(homeFeed = feed, homeLoading = false, homeError = null) }
                },
                onFailure = { err ->
                    _ui.update { it.copy(homeLoading = false, homeError = err.localizedMessage ?: "Failed to load Home") }
                },
            )
        }
    }

    fun loadMoreHome() {
        val cur = _ui.value
        val token = cur.homeFeed?.continuation ?: return
        if (cur.homeLoadingMore || cur.homeLoading) return
        _ui.update { it.copy(homeLoadingMore = true) }
        viewModelScope.launch {
            repository.fetchHomeMore(token).fold(
                onSuccess = { more ->
                    _ui.update { state ->
                        val prev = state.homeFeed
                        state.copy(
                            homeFeed = prev?.copy(
                                shelves = prev.shelves + more.shelves,
                                continuation = more.continuation,
                            ),
                            homeLoadingMore = false,
                        )
                    }
                },
                onFailure = {
                    _ui.update { it.copy(homeLoadingMore = false) }
                },
            )
        }
    }

    fun loadExplore() {
        _ui.update { it.copy(exploreLoading = true) }
        viewModelScope.launch {
            repository.fetchExplore().fold(
                onSuccess = { exp -> _ui.update { it.copy(exploreFeed = exp, exploreLoading = false) } },
                onFailure = { err ->
                    _ui.update { it.copy(exploreLoading = false) }
                    showToast(err.localizedMessage ?: "Failed to load Explore")
                },
            )
        }
    }

    private fun loadMood(params: String) {
        _ui.update { it.copy(moodLoading = true, moodShelves = emptyList()) }
        viewModelScope.launch {
            repository.fetchMood(params).fold(
                onSuccess = { shelves -> _ui.update { it.copy(moodShelves = shelves, moodLoading = false) } },
                onFailure = { _ui.update { it.copy(moodLoading = false) } },
            )
        }
    }

    fun setSearchFocused(focused: Boolean) {
        _ui.update { it.copy(searchFocused = focused) }
    }

    fun removeRecentSearch(term: String) {
        val updated = repository.sessionStore.removeRecentSearch(term)
        _ui.update { it.copy(recentSearches = updated) }
    }

    fun clearRecentSearches() {
        repository.sessionStore.clearRecentSearches()
        _ui.update { it.copy(recentSearches = emptyList()) }
    }

    fun updateSearchQuery(query: String) {
        _ui.update { it.copy(searchQuery = query, searchFocused = true) }
        suggestJob?.cancel()
        if (query.isBlank()) {
            _ui.update { it.copy(suggestions = null) }
            return
        }
        suggestJob = viewModelScope.launch {
            delay(250L)
            repository.suggestions(query).onSuccess { sug ->
                _ui.update { it.copy(suggestions = sug) }
            }
        }
    }

    fun onSpokenQuery(text: String) {
        if (_ui.value.currentRoute != AppRoute.Search) {
            navigateTop(AppRoute.Search)
        }
        submitSearch(text)
    }

    fun submitSearch(query: String = _ui.value.searchQuery) {
        val trimmed = query.trim()
        if (trimmed.isEmpty()) return
        suggestJob?.cancel()
        val updatedHistory = repository.sessionStore.addRecentSearch(trimmed)
        _ui.update {
            it.copy(
                searchQuery = trimmed,
                recentSearches = updatedHistory,
                searchFocused = false,
                searchLoading = true,
                suggestions = null,
            )
        }
        viewModelScope.launch {
            repository.searchAll(trimmed).fold(
                onSuccess = { res -> _ui.update { it.copy(searchResults = res, searchLoading = false) } },
                onFailure = { err ->
                    _ui.update { it.copy(searchLoading = false) }
                    showToast(err.localizedMessage ?: "Search failed")
                },
            )
        }
    }

    fun loadLibrary() {
        _ui.update { it.copy(libraryLoading = true) }
        viewModelScope.launch {
            repository.fetchLibrary().fold(
                onSuccess = { lib -> _ui.update { it.copy(library = lib, libraryLoading = false) } },
                onFailure = { _ui.update { it.copy(libraryLoading = false) } },
            )
        }
    }

    private fun loadCollection(id: String, isAlbum: Boolean) {
        _ui.update { it.copy(collectionLoading = true, collection = null) }
        viewModelScope.launch {
            repository.fetchCollection(id, isAlbum).fold(
                onSuccess = { col -> _ui.update { it.copy(collection = col, collectionLoading = false) } },
                onFailure = { err ->
                    _ui.update { it.copy(collectionLoading = false) }
                    showToast(err.localizedMessage ?: "Failed to load collection")
                },
            )
        }
    }

    private fun loadArtist(id: String) {
        _ui.update { it.copy(artistLoading = true, artist = null) }
        viewModelScope.launch {
            repository.fetchArtist(id).fold(
                onSuccess = { page -> _ui.update { it.copy(artist = page, artistLoading = false) } },
                onFailure = { err ->
                    _ui.update { it.copy(artistLoading = false) }
                    showToast(err.localizedMessage ?: "Failed to load artist")
                },
            )
        }
    }

    /** Phone/tablet only: tapping a song starts it in the full-screen player. TV
     *  passes no flag (its D-pad flow stays on the shelf), so the default is closed. */
    fun playTracksAndOpenNowPlaying(tracks: List<FfiTrack>, index: Int) {
        if (tracks.isEmpty()) return
        player.playTracks(tracks, index.coerceIn(0, tracks.lastIndex))
        setNowPlayingOpen(true)
    }

    fun openCard(card: FfiCard, openNowPlaying: Boolean = false) {
        when (card.targetKind) {
            FfiTargetKind.SONG -> {
                val track = card.songTrack ?: FfiTrack(
                    id = card.targetId,
                    title = card.title,
                    artists = card.subtitle,
                    artistId = null,
                    album = null,
                    albumId = null,
                    durationSecs = null,
                    thumbUrl = card.thumbUrl,
                    explicit = card.explicit,
                    liked = false,
                    hasVideo = false,
                    musicVideo = false,
                    standsFor = null,
                )
                player.playTracks(listOf(track), 0)
                if (openNowPlaying) setNowPlayingOpen(true)
            }
            FfiTargetKind.ALBUM -> pushRoute(AppRoute.Collection(card.targetId, isAlbum = true, title = card.title))
            FfiTargetKind.PLAYLIST -> pushRoute(AppRoute.Collection(card.targetId, isAlbum = false, title = card.title))
            FfiTargetKind.ARTIST -> pushRoute(AppRoute.Artist(card.targetId, name = card.title))
            FfiTargetKind.MOOD -> pushRoute(AppRoute.Mood(title = card.title, params = card.targetId))
        }
    }

    fun startRadio(track: FfiTrack) {
        showToast("Starting radio from ${track.title}...")
        viewModelScope.launch {
            repository.fetchRadio(track.id).fold(
                onSuccess = { radio ->
                    val list = if (radio.any { it.id == track.id }) radio else listOf(track) + radio
                    player.playTracks(list, 0)
                },
                onFailure = { err -> showToast(err.localizedMessage ?: "Radio failed") },
            )
        }
    }

    fun onSignedInCookie(cookie: String) {
        viewModelScope.launch {
            repository.signIn(cookie).fold(
                onSuccess = { acc ->
                    _ui.update { it.copy(account = acc) }
                    showToast("Signed in as ${acc.name}")
                    loadHome(null)
                    if (_ui.value.currentRoute == AppRoute.Library) loadLibrary()
                },
                onFailure = { err ->
                    showToast(err.localizedMessage ?: "Sign-in failed")
                },
            )
        }
    }

    fun signOut() {
        viewModelScope.launch {
            repository.signOutAccount()
            _ui.update {
                it.copy(
                    account = FfiAccountInfo(name = "", avatarUrl = null, signedIn = false),
                    library = null,
                )
            }
            showToast("Signed out")
            loadHome(null)
        }
    }

    fun setHighContrastCarMode(enabled: Boolean) {
        repository.sessionStore.setHighContrastCar(enabled)
        _ui.update { it.copy(highContrastCarMode = enabled) }
    }

    fun setReduceMotion(enabled: Boolean) {
        repository.sessionStore.setReduceMotion(enabled)
        _ui.update { it.copy(reduceMotion = enabled) }
    }

    fun setVideoQuality(height: Int) {
        player.setVideoQuality(height)
    }

    fun setVoiceSearchLanguage(languageTag: String?) {
        val normalized = languageTag?.trim()?.takeIf { it.isNotEmpty() }
        repository.sessionStore.setVoiceSearchLanguage(normalized)
        _ui.update { it.copy(voiceSearchLanguage = normalized) }
    }

    /** Records a clip from the microphone and asks Shazam, then YouTube Music. */
    fun recognizeSong() {
        if (recognizeJob?.isActive == true) return
        _ui.update { it.copy(recognize = RecognizeState.Listening(level = 0f, hearing = false)) }
        recognizeJob = viewModelScope.launch {
            try {
                val clip = RecognizeSongCapture.record { level, hearing ->
                    _ui.update { state ->
                        if (state.recognize is RecognizeState.Listening) {
                            state.copy(recognize = RecognizeState.Listening(level, hearing))
                        } else {
                            state
                        }
                    }
                }
                _ui.update { state ->
                    if (state.recognize is RecognizeState.Listening) {
                        state.copy(recognize = if (clip.heard) RecognizeState.Identifying else RecognizeState.NothingHeard)
                    } else {
                        state
                    }
                }
                if (!clip.heard) return@launch
                repository.recognizeSong(clip.pcm, clip.sampleRate).fold(
                    onSuccess = { result -> _ui.update { it.copy(recognize = result.toState()) } },
                    onFailure = { err ->
                        _ui.update {
                            it.copy(recognize = RecognizeState.Failed(err.localizedMessage ?: getString(R.string.recognize_failed)))
                        }
                    },
                )
            } catch (e: CancellationException) {
                throw e
            } catch (_: RecognizeCaptureUnavailableException) {
                _ui.update { it.copy(recognize = RecognizeState.Failed(getString(R.string.recognize_unavailable))) }
            } catch (e: Exception) {
                _ui.update { it.copy(recognize = RecognizeState.Failed(e.localizedMessage ?: getString(R.string.recognize_failed))) }
            }
        }
    }

    fun dismissRecognize() {
        recognizeJob?.cancel()
        recognizeJob = null
        _ui.update { it.copy(recognize = RecognizeState.Hidden) }
    }

    private fun FfiRecognizedSong.toState(): RecognizeState {
        when (problem) {
            FfiRecognizeProblem.OFFLINE -> return RecognizeState.Failed(getString(R.string.recognize_offline))
            FfiRecognizeProblem.NO_ANSWER -> return RecognizeState.Failed(getString(R.string.recognize_no_answer))
            FfiRecognizeProblem.RATE_LIMITED ->
                return RecognizeState.Failed(getString(R.string.recognize_rate_limited, (rateLimitedSeconds ?: 60uL).toLong()))
            null -> {}
        }
        val title = heardTitle
        if (title.isNullOrBlank()) return RecognizeState.NoMatch
        val match = track
        return if (sure && match != null) RecognizeState.Found(match) else RecognizeState.Unsure(title, heardArtist.orEmpty(), match)
    }

    private fun getString(id: Int, vararg args: Any): String = getApplication<Application>().getString(id, *args)

    fun openTrackMenu(track: FfiTrack) {
        _ui.update { it.copy(actionTrack = track) }
    }

    fun dismissTrackMenu() {
        _ui.update { it.copy(actionTrack = null) }
    }

    /** Fetch a playlist's whole track list as CSV or JSON (desktop #882), for the
     *  caller to share or save. Runs on the ViewModel scope; result on the main thread. */
    fun exportCollection(id: String, csv: Boolean, onDone: (Result<FfiPlaylistExport>) -> Unit) {
        viewModelScope.launch {
            onDone(repository.exportPlaylist(id, csv))
        }
    }

    fun showToast(msg: String) {
        _ui.update { it.copy(toastMessage = msg) }
        viewModelScope.launch {
            delay(2_800L)
            _ui.update { state -> if (state.toastMessage == msg) state.copy(toastMessage = null) else state }
        }
    }

    fun refreshCurrent() {
        when (val r = _ui.value.currentRoute) {
            AppRoute.Home -> loadHome(_ui.value.selectedMoodParams)
            AppRoute.Explore -> loadExplore()
            AppRoute.Library -> loadLibrary()
            is AppRoute.Mood -> loadMood(r.params)
            is AppRoute.Collection -> loadCollection(r.id, r.isAlbum)
            is AppRoute.Artist -> loadArtist(r.id)
            AppRoute.Search -> submitSearch()
            AppRoute.Settings -> {}
        }
    }

    override fun onCleared() {
        recognizeJob?.cancel()
        super.onCleared()
    }
}

data class SearchSuggestionItem(
    val text: String,
    val isHistory: Boolean,
)

internal fun mergeSearchSuggestions(
    query: String,
    recentSearches: List<String>,
    remoteTerms: List<String>,
): List<SearchSuggestionItem> {
    val trimmed = query.trim()
    if (trimmed.isEmpty()) {
        return recentSearches.map { SearchSuggestionItem(text = it, isHistory = true) }
    }
    val qLower = trimmed.lowercase()
    val matchingHistory = recentSearches
        .filter { it.lowercase().contains(qLower) }
        .sortedBy { if (it.lowercase().startsWith(qLower)) 0 else 1 }

    val seen = HashSet<String>(matchingHistory.size + remoteTerms.size)
    val result = ArrayList<SearchSuggestionItem>(matchingHistory.size + remoteTerms.size)
    matchingHistory.forEach { term ->
        val key = term.trim().lowercase()
        if (key.isNotEmpty() && seen.add(key)) {
            result.add(SearchSuggestionItem(text = term, isHistory = true))
        }
    }
    remoteTerms.forEach { term ->
        val key = term.trim().lowercase()
        if (key.isNotEmpty() && seen.add(key)) {
            result.add(SearchSuggestionItem(text = term, isHistory = false))
        }
    }
    return result
}
