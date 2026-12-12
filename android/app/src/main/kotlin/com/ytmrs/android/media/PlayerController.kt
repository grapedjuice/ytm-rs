package com.ytmrs.android.media

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import androidx.core.content.ContextCompat
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.ytmrs.android.core.YtmRepository
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import uniffi.ytm_android_ffi.FfiArtResult
import uniffi.ytm_android_ffi.FfiLyricsResult
import uniffi.ytm_android_ffi.FfiMusicVideo
import uniffi.ytm_android_ffi.FfiResolvedStream
import uniffi.ytm_android_ffi.FfiSongRating
import uniffi.ytm_android_ffi.FfiResolvedVideoStream
import uniffi.ytm_android_ffi.FfiTrack
import java.util.concurrent.ConcurrentHashMap

enum class RepeatMode {
    Off,
    All,
    One,
}

enum class MediaSourceMode {
    Song,
    Video,
}

data class PlaybackState(
    val queue: List<FfiTrack> = emptyList(),
    val currentIndex: Int = -1,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val durationMs: Long = 0L,
    val shuffle: Boolean = false,
    val repeatMode: RepeatMode = RepeatMode.Off,
    val sourceMode: MediaSourceMode = MediaSourceMode.Song,
    val preferredSourceMode: MediaSourceMode = MediaSourceMode.Song,
    val videoCounterpart: FfiMusicVideo? = null,
    val songCounterpart: FfiTrack? = null,
    val videoLookupDone: Boolean = false,
    val videoSwitching: Boolean = false,
    val videoAspectRatio: Float = 16f / 9f,
    val preferredVideoQuality: Int = 0,
    val currentVideoHeight: Int = 0,
    val availableVideoHeights: List<Int> = emptyList(),
    val activeMediaId: String? = null,
    val art: FfiArtResult? = null,
    val lyrics: FfiLyricsResult? = null,
    val lyricsLoading: Boolean = false,
    val error: String? = null,
) {
    val currentTrack: FfiTrack?
        get() = queue.getOrNull(currentIndex)

    val isShowingVideo: Boolean
        get() = sourceMode == MediaSourceMode.Video

    fun lyricsPositionFor(rawPositionMs: Long): Long =
        if (isShowingVideo && currentTrack?.hasVideo == false) {
            (rawPositionMs - (videoCounterpart?.offsetMs ?: 0L)).coerceAtLeast(0L)
        } else {
            rawPositionMs
        }

    val canSwitchSource: Boolean
        get() = currentTrack?.hasVideo == true ||
            videoCounterpart != null ||
            sourceMode == MediaSourceMode.Video
}

/**
 * Coordinates Media3 `MediaController`, queue management, Song/Video source switching,
 * stream resolution, prefetch, radio autofill, cover art processing, lyrics fetching,
 * and 30fps progress clock ticks.
 */
class PlayerController private constructor(
    context: Context,
    private val repository: YtmRepository,
) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val hardwareProfile = detectVideoHardwareProfile(appContext)
    private val transitionWakeLock = PlaybackWakeLock(appContext)
    private val _state = MutableStateFlow(
        PlaybackState(
            preferredVideoQuality = repository.sessionStore.getVideoQuality(),
            preferredSourceMode = if (repository.sessionStore.getPreferVideoMode()) {
                MediaSourceMode.Video
            } else {
                MediaSourceMode.Song
            },
        ),
    )
    val state: StateFlow<PlaybackState> = _state.asStateFlow()

    private val _positionMs = MutableStateFlow(0L)
    val positionMs: StateFlow<Long> = _positionMs.asStateFlow()

    private var controller: MediaController? = null
    private var controllerFuture: ListenableFuture<MediaController>? = null
    private var controllerDeferred: CompletableDeferred<MediaController>? = null
    private var playJob: Job? = null
    private var switchJob: Job? = null
    private var radioJob: Job? = null
    private var prefetchJob: Job? = null
    private var tickerJob: Job? = null
    private var artLyricsJob: Job? = null
    private var lyricsJob: Job? = null
    private var lyricsTrackId: String? = null
    private val streamCache = ConcurrentHashMap<String, Pair<Long, FfiResolvedStream>>()
    private val videoStreamCache = ConcurrentHashMap<String, Pair<Long, FfiResolvedVideoStream>>()
    private var playGeneration: Long = 0L
    private var currentVideoIsHls: Boolean = false
    private var currentHlsHeights: Set<Int> = emptySet()
    private var lastPreviousPressAtMs: Long = 0L
    private var uiObservingPosition: Boolean = false
    private var queuedNextIndex: Int? = null
    private var queuedNextSourceMode: MediaSourceMode = MediaSourceMode.Song
    private var queuedNextVideoStream: FfiResolvedVideoStream? = null

    private val transportBridge = object : PlaybackService.TransportBridge {
        override fun onSkipNext() = skipNext()
        override fun onSkipPrevious() = skipPrevious()
    }

    private val controllerListener = object : MediaController.Listener {
        override fun onDisconnected(controller: MediaController) {
            controller.removeListener(playerListener)
            if (this@PlayerController.controller === controller) {
                this@PlayerController.controller = null
            }
            queuedNextIndex = null
            queuedNextVideoStream = null
            tickerJob?.cancel()
            _state.update { it.copy(isPlaying = false, isBuffering = false) }
        }
    }

    private val playerListener = object : Player.Listener {
        override fun onIsPlayingChanged(isPlaying: Boolean) {
            _state.update { it.copy(isPlaying = isPlaying) }
            syncTicker(isPlaying)
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            val buffering = playbackState == Player.STATE_BUFFERING
            val dur = controller?.duration?.takeIf { it > 0 }
            _state.update {
                it.copy(
                    isBuffering = buffering,
                    durationMs = dur ?: it.durationMs,
                )
            }
            if (playbackState == Player.STATE_ENDED) {
                handleTrackEnded()
            }
        }

        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
            if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_REPEAT) {
                _positionMs.value = 0L
                return
            }
            if (reason != Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) return

            val nextIdx = queuedNextIndex ?: return
            queuedNextIndex = null
            val nextMode = queuedNextSourceMode
            val nextVideoStream = queuedNextVideoStream
            queuedNextVideoStream = null

            val nextTrack = _state.value.queue.getOrNull(nextIdx) ?: return
            val generation = ++playGeneration
            playJob?.cancel()
            switchJob?.cancel()
            radioJob?.cancel()
            artLyricsJob?.cancel()
            lastPreviousPressAtMs = 0L

            controller?.takeIf { it.isConnected }?.let { mc ->
                while (mc.currentMediaItemIndex > 0) {
                    mc.removeMediaItem(0)
                }
            }

            currentVideoIsHls = nextVideoStream?.isHls ?: false
            val streamHeights = nextVideoStream?.availableHeights
                ?.map { it.toInt() }
                ?.filter { it > 0 }
                ?.distinct()
                ?.sortedDescending()
                .orEmpty()
            currentHlsHeights = if (currentVideoIsHls) streamHeights.toSet() else emptySet()

            val cachedAudio = streamCache[nextTrack.id]?.second
            val durMs = when {
                nextVideoStream != null && nextVideoStream.durationMs > 0uL -> nextVideoStream.durationMs.toLong()
                cachedAudio != null && cachedAudio.durationMs > 0uL -> cachedAudio.durationMs.toLong()
                else -> (nextTrack.durationSecs ?: 0u).toLong() * 1000L
            }

            _state.update { state ->
                state.copy(
                    currentIndex = nextIdx,
                    durationMs = durMs,
                    sourceMode = nextMode,
                    videoCounterpart = null,
                    songCounterpart = null,
                    videoLookupDone = false,
                    videoSwitching = false,
                    videoAspectRatio = if (nextVideoStream != null) aspectOf(nextVideoStream, 16f / 9f) else 16f / 9f,
                    currentVideoHeight = nextVideoStream?.height?.toInt() ?: 0,
                    availableVideoHeights = streamHeights,
                    activeMediaId = nextTrack.id,
                    lyrics = null,
                    lyricsLoading = true,
                    error = null,
                )
            }
            _positionMs.value = 0L

            launchArtAndLyrics(generation, nextTrack)
            scheduleNextTrackPrequeue(generation)
        }

        override fun onVideoSizeChanged(videoSize: VideoSize) {
            if (videoSize.width > 0 && videoSize.height > 0) {
                val pixelRatio = if (videoSize.pixelWidthHeightRatio > 0f) videoSize.pixelWidthHeightRatio else 1f
                val ratio = (videoSize.width.toFloat() * pixelRatio) / videoSize.height.toFloat()
                _state.update {
                    it.copy(
                        videoAspectRatio = ratio,
                        currentVideoHeight = videoSize.height,
                    )
                }
            }
        }

        override fun onTracksChanged(tracks: Tracks) {
            val hlsHeights = mutableListOf<Int>()
            for (group in tracks.groups) {
                if (group.type == C.TRACK_TYPE_VIDEO) {
                    for (i in 0 until group.length) {
                        val h = group.getTrackFormat(i).height
                        if (h > 0) hlsHeights += h
                    }
                }
            }
            if (hlsHeights.isNotEmpty()) {
                if (currentVideoIsHls) {
                    currentHlsHeights = (currentHlsHeights + hlsHeights).toSet()
                }
                _state.update { cur ->
                    val merged = (cur.availableVideoHeights + hlsHeights)
                        .distinct()
                        .sortedDescending()
                    cur.copy(availableVideoHeights = merged)
                }
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            _state.update {
                it.copy(
                    isBuffering = false,
                    isPlaying = false,
                    videoSwitching = false,
                    error = error.localizedMessage ?: "Playback failed",
                )
            }
        }
    }

    init {
        PlaybackService.transportBridge = transportBridge
        connectController()
        scope.launch {
            _positionMs.subscriptionCount
                .map { it > 0 }
                .distinctUntilChanged()
                .collect { observing ->
                    uiObservingPosition = observing
                    if (observing) {
                        controller?.takeIf { it.isConnected }?.let { mc ->
                            _positionMs.value = mc.currentPosition.coerceAtLeast(0L)
                        }
                    }
                    syncTicker(_state.value.isPlaying)
                }
        }
    }

    private fun connectController(): CompletableDeferred<MediaController> {
        controller?.takeIf { it.isConnected }?.let { connected ->
            return CompletableDeferred(connected)
        }
        controllerDeferred?.takeIf { it.isActive }?.let { active ->
            return active
        }

        PlaybackService.transportBridge = transportBridge
        val deferred = CompletableDeferred<MediaController>()
        controllerDeferred = deferred

        val token = SessionToken(appContext, ComponentName(appContext, PlaybackService::class.java))
        val future = MediaController.Builder(appContext, token)
            .setListener(controllerListener)
            .buildAsync()
        controllerFuture = future

        future.addListener(
            {
                if (controllerFuture === future) {
                    controllerFuture = null
                }
                if (controllerDeferred === deferred) {
                    controllerDeferred = null
                }
                runCatching { future.get() }.fold(
                    onSuccess = { mc ->
                        controller = mc
                        mc.addListener(playerListener)
                        applyVideoTrackConstraints(mc, _state.value.preferredVideoQuality)
                        syncPlayerRepeatMode(mc, _state.value.repeatMode)
                        _state.update {
                            it.copy(
                                isPlaying = mc.isPlaying,
                                isBuffering = mc.playbackState == Player.STATE_BUFFERING,
                                durationMs = mc.duration.takeIf { dur -> dur > 0L } ?: it.durationMs,
                            )
                        }
                        syncTicker(mc.isPlaying)
                        deferred.complete(mc)
                    },
                    onFailure = { err ->
                        deferred.completeExceptionally(err)
                    },
                )
            },
            ContextCompat.getMainExecutor(appContext),
        )
        return deferred
    }

    private suspend fun awaitController(): MediaController? {
        controller?.takeIf { it.isConnected }?.let { return it }
        return runCatching { connectController().await() }.getOrNull()
    }

    private fun syncPlayerRepeatMode(player: Player, repeatMode: RepeatMode) {
        player.repeatMode = if (repeatMode == RepeatMode.One) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
    }

    private fun applyVideoTrackConstraints(player: Player, quality: Int) {
        val builder = player.trackSelectionParameters.buildUpon()
        if (quality <= 0) {
            builder
                .setMaxVideoSize(Int.MAX_VALUE, hardwareProfile.autoMaxHeight)
                .setMaxVideoFrameRate(hardwareProfile.autoMaxFps)
                .setForceHighestSupportedBitrate(false)
        } else {
            builder
                .setMaxVideoSize(Int.MAX_VALUE, quality)
                .setMaxVideoFrameRate(Int.MAX_VALUE)
                .setForceHighestSupportedBitrate(true)
        }
        player.trackSelectionParameters = builder.build()
    }

    private fun effectiveCapHeight(quality: Int = _state.value.preferredVideoQuality): UInt =
        if (quality <= 0) hardwareProfile.autoMaxHeight.toUInt() else quality.toUInt()

    fun setVideoQuality(height: Int) {
        val normalized = height.coerceAtLeast(0)
        repository.sessionStore.setVideoQuality(normalized)
        _state.update { it.copy(preferredVideoQuality = normalized) }

        val mc = controller?.takeIf { it.isConnected }
        if (mc == null) {
            scope.launch {
                awaitController()?.let { applyVideoTrackConstraints(it, normalized) }
            }
            return
        }
        applyVideoTrackConstraints(mc, normalized)

        val cur = _state.value
        val track = cur.currentTrack ?: return
        if (!cur.isShowingVideo) return

        val targetVideoId = cur.activeMediaId
            ?: if (track.hasVideo) track.id else cur.videoCounterpart?.video?.id
            ?: return

        if (currentVideoIsHls && (normalized == 0 || currentHlsHeights.isEmpty() || currentHlsHeights.any { it >= normalized })) {
            // Re-seek cleanly flushes lower-quality HLS buffer after TrackSelectionParameters change.
            val posMs = mc.currentPosition.coerceAtLeast(0L)
            mc.seekTo(posMs)
            return
        }

        val generation = playGeneration
        val posMs = mc.currentPosition.coerceAtLeast(0L)
        val wasPlaying = mc.isPlaying || cur.isPlaying
        switchJob?.cancel()
        _state.update { it.copy(videoSwitching = true, error = null) }

        switchJob = scope.launch {
            transitionWakeLock.withLock {
                val res = resolveVideoCachedOrFetch(targetVideoId, effectiveCapHeight(normalized))
                if (generation != playGeneration) return@withLock
                res.fold(
                    onSuccess = { stream ->
                        startResolvedVideo(mc, targetVideoId, track, stream, startPosMs = posMs, playNow = wasPlaying)
                        scheduleNextTrackPrequeue(generation)
                    },
                    onFailure = { err ->
                        _state.update {
                            it.copy(
                                videoSwitching = false,
                                error = err.localizedMessage ?: "Failed to switch video quality",
                            )
                        }
                    },
                )
            }
        }
    }

    fun getVideoPlayer(): Player? = PlaybackService.currentExoPlayer ?: controller

    fun playTracks(tracks: List<FfiTrack>, startIndex: Int = 0) {
        if (tracks.isEmpty()) return
        val index = startIndex.coerceIn(0, tracks.lastIndex)
        _state.update {
            it.copy(
                queue = tracks,
                currentIndex = index,
                error = null,
            )
        }
        startTrackAt(index)
    }

    fun playNext(track: FfiTrack) {
        val cur = _state.value
        if (cur.queue.isEmpty()) {
            playTracks(listOf(track), 0)
            return
        }
        val mutable = cur.queue.toMutableList()
        val insertAt = (cur.currentIndex + 1).coerceAtMost(mutable.size)
        mutable.add(insertAt, track)
        _state.update { it.copy(queue = mutable) }
        refreshPrequeuedNextTrack()
    }

    fun addToQueue(track: FfiTrack) {
        val cur = _state.value
        if (cur.queue.isEmpty()) {
            playTracks(listOf(track), 0)
            return
        }
        _state.update { it.copy(queue = cur.queue + track) }
        refreshPrequeuedNextTrack()
    }

    fun jumpToQueueIndex(index: Int) {
        val cur = _state.value
        if (index !in cur.queue.indices) return
        _state.update { it.copy(currentIndex = index, error = null) }
        startTrackAt(index)
    }

    fun removeFromQueue(index: Int) {
        val cur = _state.value
        if (index !in cur.queue.indices || index == cur.currentIndex) return
        val mutable = cur.queue.toMutableList()
        mutable.removeAt(index)
        val newCurrent = if (index < cur.currentIndex) cur.currentIndex - 1 else cur.currentIndex
        _state.update { it.copy(queue = mutable, currentIndex = newCurrent) }
        refreshPrequeuedNextTrack()
    }

    fun play() {
        val mc = controller?.takeIf { it.isConnected }
        if (mc == null) {
            if (_state.value.currentTrack != null) {
                startTrackAt(_state.value.currentIndex)
            } else {
                scope.launch { awaitController()?.play() }
            }
            return
        }
        if (mc.playbackState == Player.STATE_IDLE && _state.value.currentTrack != null) {
            startTrackAt(_state.value.currentIndex)
        } else {
            mc.play()
        }
    }

    fun pause() {
        controller?.pause()
    }

    fun togglePlayPause() {
        val mc = controller ?: return
        if (mc.isPlaying) {
            pause()
        } else {
            play()
        }
    }

    fun seekTo(positionMs: Long) {
        val clamped = positionMs.coerceAtLeast(0L)
        controller?.seekTo(clamped)
        _positionMs.value = clamped
    }

    fun seekBy(deltaMs: Long) {
        val cur = controller?.currentPosition ?: _positionMs.value
        seekTo(cur + deltaMs)
    }

    fun skipNext() {
        val cur = _state.value
        if (cur.queue.isEmpty()) return
        if (cur.shuffle && cur.queue.size > 1) {
            val candidates = cur.queue.indices.filter { it != cur.currentIndex }
            val nextIdx = candidates.random()
            _state.update { it.copy(currentIndex = nextIdx) }
            startTrackAt(nextIdx)
            return
        }
        val nextIdx = cur.currentIndex + 1
        if (nextIdx < cur.queue.size) {
            _state.update { it.copy(currentIndex = nextIdx) }
            startTrackAt(nextIdx)
        } else if (cur.repeatMode == RepeatMode.All) {
            _state.update { it.copy(currentIndex = 0) }
            startTrackAt(0)
        } else {
            val seed = cur.currentTrack ?: return
            if (radioJob?.isActive == true) return
            _state.update { it.copy(isBuffering = true) }
            radioJob = scope.launch {
                transitionWakeLock.withLock {
                    val radio = repository.fetchRadio(seed.id).getOrNull().orEmpty()
                    val latest = _state.value
                    val filtered = radio.filter { r -> latest.queue.none { q -> q.id == r.id } }
                    if (filtered.isNotEmpty()) {
                        val targetIdx = latest.queue.size
                        val newQueue = latest.queue + filtered
                        _state.update { it.copy(queue = newQueue, currentIndex = targetIdx) }
                        startTrackAt(targetIdx)
                    } else {
                        _state.update { it.copy(isBuffering = false) }
                    }
                }
            }
        }
    }

    fun skipPrevious() {
        val cur = _state.value
        if (cur.queue.isEmpty()) return
        val pos = controller?.currentPosition ?: _positionMs.value
        val now = SystemClock.elapsedRealtime()
        val elapsed = if (lastPreviousPressAtMs > 0L) (now - lastPreviousPressAtMs).coerceAtLeast(0L) else -1L

        when (decideSkipPreviousAction(pos, elapsed)) {
            SkipPreviousAction.RestartCurrent -> {
                lastPreviousPressAtMs = now
                seekTo(0L)
            }
            SkipPreviousAction.GoToPrevious -> {
                lastPreviousPressAtMs = 0L
                val prevIdx = when {
                    cur.currentIndex > 0 -> cur.currentIndex - 1
                    cur.repeatMode == RepeatMode.All -> cur.queue.lastIndex
                    else -> {
                        seekTo(0L)
                        return
                    }
                }
                _state.update { it.copy(currentIndex = prevIdx) }
                startTrackAt(prevIdx)
            }
        }
    }

    fun toggleShuffle() {
        _state.update { it.copy(shuffle = !it.shuffle) }
        refreshPrequeuedNextTrack()
    }

    fun cycleRepeatMode() {
        var updatedRepeat = RepeatMode.Off
        _state.update {
            updatedRepeat = when (it.repeatMode) {
                RepeatMode.Off -> RepeatMode.All
                RepeatMode.All -> RepeatMode.One
                RepeatMode.One -> RepeatMode.Off
            }
            it.copy(repeatMode = updatedRepeat)
        }
        controller?.takeIf { it.isConnected }?.let { syncPlayerRepeatMode(it, updatedRepeat) }
        refreshPrequeuedNextTrack()
    }

    fun toggleCurrentLike() {
        val track = _state.value.currentTrack ?: return
        val nextLiked = !track.liked
        updateTrackLiked(track.id, nextLiked)
        scope.launch {
            repository.rateTrack(track.id, nextLiked).onFailure {
                // The write didn't land: the heart goes back to how it was.
                updateTrackLiked(track.id, track.liked)
            }
        }
    }

    /**
     * The lyrics tab just became visible: ask for the current song's lyrics now instead
     * of waiting out the settle delay for rapid skips (desktop #954).
     */
    fun ensureLyricsNow() {
        val track = _state.value.currentTrack ?: return
        if (track.id != lyricsTrackId) return
        if (_state.value.lyrics != null || !_state.value.lyricsLoading) return
        if (lyricsJob?.isActive != true) return
        lyricsJob?.cancel()
        val generation = playGeneration
        lyricsJob = scope.launch {
            fetchLyricsIntoState(generation, track)
        }
    }

    private suspend fun fetchLyricsIntoState(generation: Long, track: FfiTrack) {
        val res = repository.fetchLyrics(track)
        if (generation == playGeneration) {
            _state.update {
                it.copy(
                    lyrics = res.getOrNull(),
                    lyricsLoading = false,
                )
            }
        }
    }

    fun updateTrackLiked(videoId: String, liked: Boolean) {
        _state.update { state ->
            state.copy(
                queue = state.queue.map {
                    if (it.id == videoId) it.copy(liked = liked) else it
                },
            )
        }
    }

    /**
     * Switches playback between audio-only Song and hardware-decoded Video at the
     * aligned playback timestamp (including any `MusicVideo.offsetMs` shift).
     */
    fun setSourceMode(mode: MediaSourceMode) {
        repository.sessionStore.setPreferVideoMode(mode == MediaSourceMode.Video)
        _state.update { it.copy(preferredSourceMode = mode) }

        val cur = _state.value
        val track = cur.currentTrack ?: return
        if (cur.sourceMode == mode || cur.videoSwitching) return

        val generation = playGeneration
        val existingMc = controller?.takeIf { it.isConnected }
        val posMs = existingMc?.currentPosition?.coerceAtLeast(0L) ?: _positionMs.value
        val wasPlaying = (existingMc?.isPlaying ?: false) || cur.isPlaying

        if (mode == MediaSourceMode.Video) {
            val targetVideoId: String
            val startPosMs: Long
            if (track.hasVideo) {
                targetVideoId = track.id
                startPosMs = posMs
            } else {
                val mv = cur.videoCounterpart ?: return
                targetVideoId = mv.video.id
                startPosMs = (posMs + mv.offsetMs).coerceAtLeast(0L)
            }

            playJob?.cancel()
            switchJob?.cancel()
            _state.update { it.copy(videoSwitching = true, error = null) }

            switchJob = scope.launch {
                transitionWakeLock.withLock {
                    val mc = existingMc ?: awaitController()
                    if (mc == null) {
                        if (generation == playGeneration) {
                            _state.update { it.copy(videoSwitching = false, error = "Audio service not ready") }
                        }
                        return@withLock
                    }
                    val res = resolveVideoCachedOrFetch(targetVideoId, effectiveCapHeight())
                    if (generation != playGeneration) return@withLock
                    res.fold(
                        onSuccess = { stream ->
                            startResolvedVideo(mc, targetVideoId, track, stream, startPosMs = startPosMs, playNow = wasPlaying)
                            scheduleNextTrackPrequeue(generation)
                        },
                        onFailure = { err ->
                            _state.update {
                                it.copy(
                                    videoSwitching = false,
                                    error = err.localizedMessage ?: "Failed to load video stream",
                                )
                            }
                        },
                    )
                }
            }
        } else {
            val targetSongId: String
            val startPosMs: Long
            if (!track.hasVideo) {
                targetSongId = track.id
                val offset = cur.videoCounterpart?.offsetMs ?: 0L
                startPosMs = (posMs - offset).coerceAtLeast(0L)
            } else if (cur.songCounterpart != null) {
                targetSongId = cur.songCounterpart.id
                startPosMs = posMs
            } else {
                // Plain video upload or song counterpart unavailable: switch to audio-only stream of same ID.
                targetSongId = track.id
                startPosMs = posMs
            }

            playJob?.cancel()
            switchJob?.cancel()
            _state.update { it.copy(videoSwitching = true, error = null) }

            switchJob = scope.launch {
                transitionWakeLock.withLock {
                    val mc = existingMc ?: awaitController()
                    if (mc == null) {
                        if (generation == playGeneration) {
                            _state.update { it.copy(videoSwitching = false, error = "Audio service not ready") }
                        }
                        return@withLock
                    }
                    val res = resolveCachedOrFetch(targetSongId)
                    if (generation != playGeneration) return@withLock
                    res.fold(
                        onSuccess = { stream ->
                            StreamHeaders.put(stream.url, stream.userAgent)
                            val item = buildAudioMediaItem(targetSongId, track, stream)
                            val durMs = if (stream.durationMs > 0uL) stream.durationMs.toLong() else cur.durationMs
                            _state.update {
                                it.copy(
                                    sourceMode = MediaSourceMode.Song,
                                    activeMediaId = targetSongId,
                                    durationMs = durMs,
                                    videoSwitching = false,
                                    error = null,
                                )
                            }
                            _positionMs.value = startPosMs
                            prefetchJob?.cancel()
                            queuedNextIndex = null
                            queuedNextVideoStream = null
                            mc.setMediaItem(item, startPosMs)
                            syncPlayerRepeatMode(mc, _state.value.repeatMode)
                            mc.prepare()
                            if (wasPlaying) mc.play()
                            scheduleNextTrackPrequeue(generation)
                        },
                        onFailure = { err ->
                            _state.update {
                                it.copy(
                                    videoSwitching = false,
                                    error = err.localizedMessage ?: "Failed to load song stream",
                                )
                            }
                        },
                    )
                }
            }
        }
    }

    private fun handleTrackEnded() {
        val cur = _state.value
        if (cur.repeatMode == RepeatMode.One) {
            seekTo(0L)
            controller?.play()
        } else {
            skipNext()
        }
    }

    private fun startTrackAt(index: Int) {
        val track = _state.value.queue.getOrNull(index) ?: return
        val generation = ++playGeneration
        playJob?.cancel()
        switchJob?.cancel()
        radioJob?.cancel()
        prefetchJob?.cancel()
        artLyricsJob?.cancel()
        queuedNextIndex = null
        queuedNextVideoStream = null
        lastPreviousPressAtMs = 0L

        val initialMode = decideInitialSourceMode(track.hasVideo, _state.value.preferredSourceMode)

        _state.update {
            it.copy(
                isBuffering = true,
                durationMs = (track.durationSecs ?: 0u).toLong() * 1000L,
                sourceMode = initialMode,
                videoCounterpart = null,
                songCounterpart = null,
                videoLookupDone = false,
                videoSwitching = false,
                videoAspectRatio = 16f / 9f,
                currentVideoHeight = 0,
                availableVideoHeights = emptyList(),
                activeMediaId = track.id,
                lyrics = null,
                lyricsLoading = true,
                error = null,
            )
        }
        _positionMs.value = 0L
        currentVideoIsHls = false
        currentHlsHeights = emptySet()

        launchArtAndLyrics(generation, track)

        playJob = scope.launch {
            transitionWakeLock.withLock {
                val mc = awaitController()
                if (mc == null) {
                    if (generation == playGeneration) {
                        _state.update { it.copy(isBuffering = false, error = "Audio service not ready") }
                    }
                    return@withLock
                }

                if (initialMode == MediaSourceMode.Video) {
                    val videoResult = resolveVideoCachedOrFetch(track.id, effectiveCapHeight())
                    if (generation != playGeneration) return@withLock
                    if (videoResult.isSuccess) {
                        val stream = videoResult.getOrThrow()
                        startResolvedVideo(mc, track.id, track, stream, startPosMs = 0L, playNow = true)
                        scheduleNextTrackPrequeue(generation)
                        return@withLock
                    }
                    // Fallback to audio-only if video stream resolution failed
                    if (generation == playGeneration) {
                        _state.update { it.copy(sourceMode = MediaSourceMode.Song) }
                    }
                }

                val streamResult = resolveCachedOrFetch(track.id)
                if (generation != playGeneration) return@withLock

                streamResult.fold(
                    onSuccess = { stream ->
                        StreamHeaders.put(stream.url, stream.userAgent)
                        val item = buildAudioMediaItem(track.id, track, stream)
                        val durMs = if (stream.durationMs > 0uL) stream.durationMs.toLong()
                        else (track.durationSecs ?: 0u).toLong() * 1000L
                        _state.update { it.copy(durationMs = durMs) }

                        mc.setMediaItem(item)
                        syncPlayerRepeatMode(mc, _state.value.repeatMode)
                        mc.prepare()
                        mc.play()
                        scheduleNextTrackPrequeue(generation)
                    },
                    onFailure = { err ->
                        _state.update {
                            it.copy(
                                isBuffering = false,
                                isPlaying = false,
                                error = err.localizedMessage ?: "Failed to resolve audio stream",
                            )
                        }
                    },
                )
            }
        }
    }

    private fun launchArtAndLyrics(generation: Long, track: FfiTrack) {
        artLyricsJob?.cancel()
        lyricsJob?.cancel()
        lyricsTrackId = track.id
        // Lyrics settle first (desktop #954): a song skipped within a couple of seconds
        // never asks the lyrics service for anything. Opening the lyrics tab asks at
        // once via ensureLyricsNow().
        lyricsJob = scope.launch {
            delay(LYRICS_SETTLE_MS)
            fetchLyricsIntoState(generation, track)
        }
        artLyricsJob = scope.launch {
            launch {
                val thumb = track.thumbUrl
                if (thumb != null) {
                    repository.processCoverArt(thumb).onSuccess { art ->
                        if (generation == playGeneration) {
                            _state.update { it.copy(art = art) }
                        }
                    }
                }
            }
            launch {
                // The heart state of a resumed/fresh track: FfiTrack.liked always arrives
                // false, so read the signed-in account's rating for this song (desktop
                // #939) and show it. Signed out: nothing to read.
                if (repository.sessionStore.getGoogleCookie() != null) {
                    repository.fetchSongRating(track.id).onSuccess { rating ->
                        if (generation == playGeneration && rating != null) {
                            updateTrackLiked(track.id, rating == FfiSongRating.LIKE)
                        }
                    }
                }
            }
            launch {
                if (!track.hasVideo) {
                    val mv = repository.findMusicVideo(track).getOrNull()
                    if (generation == playGeneration) {
                        _state.update { it.copy(videoCounterpart = mv, videoLookupDone = true) }
                    }
                } else if (track.musicVideo) {
                    val song = repository.findSongVersion(track).getOrNull()
                    if (generation == playGeneration) {
                        _state.update { it.copy(songCounterpart = song, videoLookupDone = true) }
                    }
                } else {
                    if (generation == playGeneration) {
                        _state.update { it.copy(videoLookupDone = true) }
                    }
                }
            }
        }
    }

    private fun trimTrailingMediaItems(mc: MediaController) {
        val keepUntil = (mc.currentMediaItemIndex + 1).coerceAtLeast(1)
        while (mc.mediaItemCount > keepUntil) {
            mc.removeMediaItem(mc.mediaItemCount - 1)
        }
    }

    private fun refreshPrequeuedNextTrack() {
        if (_state.value.currentTrack == null) return
        if (playJob?.isActive == true) return
        scheduleNextTrackPrequeue(playGeneration)
    }

    private fun scheduleNextTrackPrequeue(generation: Long) {
        prefetchJob?.cancel()
        queuedNextIndex = null
        queuedNextVideoStream = null
        controller?.takeIf { it.isConnected }?.let(::trimTrailingMediaItems)

        val snapshot = _state.value
        val currentTrack = snapshot.currentTrack ?: return
        if (snapshot.repeatMode == RepeatMode.One) return

        prefetchJob = scope.launch {
            val targetIdx: Int = if (snapshot.shuffle && snapshot.queue.size > 1) {
                snapshot.queue.indices.filter { it != snapshot.currentIndex }.random()
            } else {
                val sequentialIdx = decideNextPrequeueIndex(
                    queueSize = snapshot.queue.size,
                    currentIndex = snapshot.currentIndex,
                    repeatMode = snapshot.repeatMode,
                )
                if (sequentialIdx != null) {
                    sequentialIdx
                } else {
                    val radio = repository.fetchRadio(currentTrack.id).getOrNull().orEmpty()
                    if (generation != playGeneration) return@launch
                    val latest = _state.value
                    val filtered = radio.filter { r -> latest.queue.none { q -> q.id == r.id } }
                    if (filtered.isEmpty()) return@launch
                    val appendedIdx = latest.queue.size
                    _state.update { it.copy(queue = latest.queue + filtered) }
                    appendedIdx
                }
            }

            val nextTrack = _state.value.queue.getOrNull(targetIdx) ?: return@launch
            val desiredMode = decideInitialSourceMode(nextTrack.hasVideo, _state.value.preferredSourceMode)

            var actualMode = MediaSourceMode.Song
            var resolvedVideoStream: FfiResolvedVideoStream? = null
            val nextItem: MediaItem = if (desiredMode == MediaSourceMode.Video) {
                val videoResult = resolveVideoCachedOrFetch(nextTrack.id, effectiveCapHeight())
                if (generation != playGeneration) return@launch
                if (videoResult.isSuccess) {
                    val stream = videoResult.getOrThrow()
                    registerVideoHeaders(stream)
                    actualMode = MediaSourceMode.Video
                    resolvedVideoStream = stream
                    buildVideoMediaItem(nextTrack.id, nextTrack, stream)
                } else {
                    val audioStream = resolveCachedOrFetch(nextTrack.id).getOrNull() ?: return@launch
                    if (generation != playGeneration) return@launch
                    StreamHeaders.put(audioStream.url, audioStream.userAgent)
                    buildAudioMediaItem(nextTrack.id, nextTrack, audioStream)
                }
            } else {
                val audioStream = resolveCachedOrFetch(nextTrack.id).getOrNull() ?: return@launch
                if (generation != playGeneration) return@launch
                StreamHeaders.put(audioStream.url, audioStream.userAgent)
                buildAudioMediaItem(nextTrack.id, nextTrack, audioStream)
            }

            val mc = controller?.takeIf { it.isConnected } ?: return@launch
            if (generation != playGeneration || mc.mediaItemCount == 0) return@launch
            if (_state.value.queue.getOrNull(targetIdx)?.id != nextTrack.id) return@launch

            trimTrailingMediaItems(mc)
            queuedNextIndex = targetIdx
            queuedNextSourceMode = actualMode
            queuedNextVideoStream = resolvedVideoStream
            mc.addMediaItem(nextItem)
        }
    }

    private fun buildAudioMediaItem(mediaId: String, track: FfiTrack, stream: FfiResolvedStream): MediaItem =
        MediaItem.Builder()
            .setMediaId(mediaId)
            .setUri(stream.url)
            .apply {
                if (stream.isHls) setMimeType(MimeTypes.APPLICATION_M3U8)
            }
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(track.title)
                    .setArtist(track.artists)
                    .setAlbumTitle(track.album)
                    .setArtworkUri(track.thumbUrl?.let(Uri::parse))
                    .build(),
            )
            .build()

    private fun buildVideoMediaItem(mediaId: String, track: FfiTrack, stream: FfiResolvedVideoStream): MediaItem {
        val extras = Bundle().apply {
            stream.audioUrl?.let { putString(PlaybackService.EXTRA_MERGE_AUDIO_URL, it) }
        }
        return MediaItem.Builder()
            .setMediaId(mediaId)
            .setUri(stream.videoUrl)
            .apply {
                if (stream.isHls) setMimeType(MimeTypes.APPLICATION_M3U8)
            }
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(track.title)
                    .setArtist(track.artists)
                    .setAlbumTitle(track.album)
                    .setArtworkUri(track.thumbUrl?.let(Uri::parse))
                    .setExtras(extras)
                    .build(),
            )
            .build()
    }

    private fun registerVideoHeaders(stream: FfiResolvedVideoStream) {
        StreamHeaders.put(stream.videoUrl, stream.videoUserAgent)
        val audioUrl = stream.audioUrl
        val audioUa = stream.audioUserAgent
        if (audioUrl != null && audioUa != null) {
            StreamHeaders.put(audioUrl, audioUa)
        }
    }

    private fun startResolvedVideo(
        mc: MediaController,
        mediaId: String,
        track: FfiTrack,
        stream: FfiResolvedVideoStream,
        startPosMs: Long,
        playNow: Boolean,
    ) {
        currentVideoIsHls = stream.isHls
        registerVideoHeaders(stream)
        applyVideoTrackConstraints(mc, _state.value.preferredVideoQuality)
        val item = buildVideoMediaItem(mediaId, track, stream)
        val cur = _state.value
        val durMs = when {
            stream.durationMs > 0uL -> stream.durationMs.toLong()
            cur.durationMs > 0L -> cur.durationMs
            else -> (track.durationSecs ?: 0u).toLong() * 1000L
        }
        val streamHeights = stream.availableHeights.map { it.toInt() }.filter { it > 0 }.distinct().sortedDescending()
        currentHlsHeights = if (stream.isHls) streamHeights.toSet() else emptySet()
        _state.update { state ->
            state.copy(
                sourceMode = MediaSourceMode.Video,
                activeMediaId = mediaId,
                videoAspectRatio = aspectOf(stream, state.videoAspectRatio),
                currentVideoHeight = stream.height.toInt(),
                availableVideoHeights = if (streamHeights.isNotEmpty()) streamHeights else state.availableVideoHeights,
                durationMs = durMs,
                videoSwitching = false,
                error = null,
            )
        }
        _positionMs.value = startPosMs
        prefetchJob?.cancel()
        queuedNextIndex = null
        queuedNextVideoStream = null
        if (startPosMs > 0L) {
            mc.setMediaItem(item, startPosMs)
        } else {
            mc.setMediaItem(item)
        }
        syncPlayerRepeatMode(mc, _state.value.repeatMode)
        mc.prepare()
        if (playNow) mc.play()
    }

    private fun aspectOf(stream: FfiResolvedVideoStream, fallback: Float): Float =
        if (stream.width > 0u && stream.height > 0u) {
            stream.width.toFloat() / stream.height.toFloat()
        } else {
            fallback
        }

    private suspend fun resolveCachedOrFetch(videoId: String): Result<FfiResolvedStream> {
        val now = System.currentTimeMillis()
        val cached = streamCache[videoId]
        if (cached != null && now - cached.first < 20 * 60_000L) {
            return Result.success(cached.second)
        }
        return repository.resolveStream(videoId).onSuccess { resolved ->
            streamCache[videoId] = now to resolved
        }
    }

    private suspend fun resolveVideoCachedOrFetch(videoId: String, capHeight: UInt): Result<FfiResolvedVideoStream> {
        val key = "$videoId@$capHeight"
        val now = System.currentTimeMillis()
        val cached = videoStreamCache[key]
        if (cached != null && now - cached.first < 20 * 60_000L) {
            return Result.success(cached.second)
        }
        return repository.resolveVideoStream(videoId, capHeight).onSuccess { resolved ->
            videoStreamCache[key] = now to resolved
        }
    }

    private fun syncTicker(playing: Boolean) {
        tickerJob?.cancel()
        if (!playing || !uiObservingPosition) return
        tickerJob = scope.launch {
            while (isActive) {
                val mc = controller
                if (mc != null) {
                    val pos = mc.currentPosition.coerceAtLeast(0L)
                    _positionMs.value = pos
                    val dur = mc.duration.takeIf { it > 0L }
                    if (dur != null && dur != _state.value.durationMs) {
                        _state.update { state -> state.copy(durationMs = dur) }
                    }
                }
                delay(33L) // ~30fps smooth progress & karaoke lyrics clock
            }
        }
    }

    fun release() {
        if (PlaybackService.transportBridge === transportBridge) {
            PlaybackService.transportBridge = null
        }
        playJob?.cancel()
        switchJob?.cancel()
        radioJob?.cancel()
        prefetchJob?.cancel()
        tickerJob?.cancel()
        artLyricsJob?.cancel()
        lyricsJob?.cancel()
        queuedNextIndex = null
        queuedNextVideoStream = null
        transitionWakeLock.releaseAll()
        controller?.removeListener(playerListener)
        controller?.release()
        controller = null
        controllerFuture?.let { MediaController.releaseFuture(it) }
        controllerFuture = null
        controllerDeferred?.cancel()
        controllerDeferred = null
    }

    companion object {
        /** How long a song is heard, its lyrics nowhere on screen, before they're asked
         *  for anyway (desktop `lyrics_ask::SETTLE`, #954). */
        private const val LYRICS_SETTLE_MS = 2_500L

        @Volatile
        private var instance: PlayerController? = null

        fun get(context: Context): PlayerController =
            instance ?: synchronized(this) {
                val appCtx = context.applicationContext
                instance ?: PlayerController(appCtx, YtmRepository.get(appCtx)).also { instance = it }
            }
    }
}

internal fun decideNextPrequeueIndex(
    queueSize: Int,
    currentIndex: Int,
    repeatMode: RepeatMode,
): Int? = when {
    queueSize <= 0 || currentIndex !in 0 until queueSize -> null
    repeatMode == RepeatMode.One -> null
    currentIndex + 1 < queueSize -> currentIndex + 1
    repeatMode == RepeatMode.All -> 0
    else -> null
}

internal enum class SkipPreviousAction {
    RestartCurrent,
    GoToPrevious,
}

internal fun decideSkipPreviousAction(
    positionMs: Long,
    elapsedSinceLastPressMs: Long,
    doublePressWindowMs: Long = 3_500L,
    restartThresholdMs: Long = 3_000L,
): SkipPreviousAction = when {
    elapsedSinceLastPressMs in 0L..doublePressWindowMs -> SkipPreviousAction.GoToPrevious
    positionMs <= restartThresholdMs -> SkipPreviousAction.GoToPrevious
    else -> SkipPreviousAction.RestartCurrent
}

internal fun decideInitialSourceMode(
    trackHasVideo: Boolean,
    preferredSourceMode: MediaSourceMode,
): MediaSourceMode =
    if (trackHasVideo && preferredSourceMode == MediaSourceMode.Video) MediaSourceMode.Video
    else MediaSourceMode.Song
