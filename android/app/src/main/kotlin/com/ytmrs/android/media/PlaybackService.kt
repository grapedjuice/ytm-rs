package com.ytmrs.android.media

import android.app.ForegroundServiceStartNotAllowedException
import android.app.PendingIntent
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.KeyEvent
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.DeviceInfo
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Metadata
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.TrackSelectionParameters
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.Cue
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.drm.DrmSessionManagerProvider
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.MergingMediaSource
import androidx.media3.exoplayer.upstream.CmcdConfiguration
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import androidx.media3.extractor.text.SubtitleParser
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import com.ytmrs.android.MainActivity
import com.ytmrs.android.core.YtmRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import uniffi.ytm_android_ffi.FfiTrack

/**
 * Background playback, MediaSession, AudioFocus, and Android Auto MediaLibraryService.
 */
@OptIn(UnstableApi::class)
class PlaybackService : MediaLibraryService() {

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mainHandler = Handler(Looper.getMainLooper())
    private var player: ExoPlayer? = null
    private var mediaLibrarySession: MediaLibrarySession? = null
    private lateinit var repository: YtmRepository

    override fun onCreate() {
        super.onCreate()
        repository = YtmRepository.get(this)

        val httpFactory = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(12_000)
            .setReadTimeoutMs(15_000)

        val chunkedHttpFactory = GooglevideoRangeDataSource.Factory(httpFactory)
        val upstreamFactory = DefaultDataSource.Factory(this, chunkedHttpFactory)
        val resolvingFactory = ResolvingDataSource.Factory(upstreamFactory) { dataSpec: DataSpec ->
            val uriString = dataSpec.uri.toString()
            val ua = StreamHeaders.userAgentFor(uriString)
            if (ua != null) {
                dataSpec.buildUpon()
                    .setHttpRequestHeaders(mapOf("User-Agent" to ua))
                    .build()
            } else {
                dataSpec
            }
        }

        val audioAttributes = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(
                20_000, // minBufferMs
                60_000, // maxBufferMs
                1_200,  // bufferForPlaybackMs (fast startup)
                2_500,  // bufferForPlaybackAfterRebufferMs
            )
            .setPrioritizeTimeOverSizeThresholds(false)
            .build()

        val exoPlayer = ExoPlayer.Builder(this)
            .setMediaSourceFactory(MergingAwareMediaSourceFactory(DefaultMediaSourceFactory(resolvingFactory)))
            .setLoadControl(loadControl)
            .setAudioAttributes(audioAttributes, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()

        player = exoPlayer
        currentExoPlayer = exoPlayer
        val sessionActivityIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val sessionPlayer = QueueAwareForwardingPlayer(exoPlayer)
        mediaLibrarySession = MediaLibrarySession.Builder(
            this,
            sessionPlayer,
            LibraryCallback(),
        )
            .setSessionActivity(sessionActivityIntent)
            .build()
    }

    private fun dispatchSkipNext() {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            transportBridge?.onSkipNext()
        } else {
            mainHandler.post { transportBridge?.onSkipNext() }
        }
    }

    private fun dispatchSkipPrevious() {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            transportBridge?.onSkipPrevious()
        } else {
            mainHandler.post { transportBridge?.onSkipPrevious() }
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? =
        mediaLibrarySession

    override fun onUpdateNotification(session: MediaSession, startInForegroundRequired: Boolean) {
        try {
            super.onUpdateNotification(session, startInForegroundRequired)
        } catch (e: IllegalStateException) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && e is ForegroundServiceStartNotAllowedException) {
                Log.w(TAG, "Foreground service start blocked while app is backgrounded", e)
            } else {
                throw e
            }
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        val exo = player
        val keepAlive = exo != null && shouldKeepServiceAliveOnTaskRemoved(
            playWhenReady = exo.playWhenReady,
            playbackState = exo.playbackState,
            mediaItemCount = exo.mediaItemCount,
            trackTransitionInProgress = isTrackTransitionInProgress,
        )
        if (!keepAlive) {
            stopSelf()
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        isTrackTransitionInProgress = false
        serviceScope.cancel()
        currentExoPlayer = null
        mediaLibrarySession?.run {
            player.release()
            release()
            mediaLibrarySession = null
        }
        player = null
        super.onDestroy()
    }

    private inner class LibraryCallback : MediaLibrarySession.Callback {

        override fun onGetLibraryRoot(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<MediaItem>> {
            val root = MediaItem.Builder()
                .setMediaId(ROOT_ID)
                .setMediaMetadata(
                    MediaMetadata.Builder()
                        .setTitle("YT Music")
                        .setIsBrowsable(true)
                        .setIsPlayable(false)
                        .build(),
                )
                .build()
            return Futures.immediateFuture(LibraryResult.ofItem(root, params))
        }

        override fun onGetChildren(
            session: MediaLibrarySession,
            browser: MediaSession.ControllerInfo,
            parentId: String,
            page: Int,
            pageSize: Int,
            params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> {
            if (parentId == ROOT_ID) {
                val nodes = ImmutableList.of(
                    browsableItem(HOME_ID, "Home"),
                    browsableItem(LIBRARY_ID, "Library History"),
                )
                return Futures.immediateFuture(LibraryResult.ofItemList(nodes, params))
            }

            val future = SettableFuture.create<LibraryResult<ImmutableList<MediaItem>>>()
            serviceScope.launch {
                val items = when (parentId) {
                    HOME_ID -> {
                        val home = repository.fetchHome().getOrNull()
                        val tracks = home?.shelves?.flatMap { shelf ->
                            shelf.tracks + shelf.cards.mapNotNull { it.songTrack }
                        }.orEmpty().distinctBy { it.id }.take(25)
                        tracks.map { it.toBrowseMediaItem() }
                    }
                    LIBRARY_ID -> {
                        val lib = repository.fetchLibrary().getOrNull()
                        lib?.history?.take(25)?.map { it.toBrowseMediaItem() }.orEmpty()
                    }
                    else -> emptyList()
                }
                future.set(LibraryResult.ofItemList(ImmutableList.copyOf(items), params))
            }
            return future
        }

        override fun onAddMediaItems(
            mediaSession: MediaSession,
            controller: MediaSession.ControllerInfo,
            mediaItems: MutableList<MediaItem>,
        ): ListenableFuture<MutableList<MediaItem>> {
            val future = SettableFuture.create<MutableList<MediaItem>>()
            serviceScope.launch {
                val resolved = mediaItems.map { item ->
                    val localUri = item.localConfiguration?.uri
                    if (localUri != null && localUri != Uri.EMPTY) {
                        item
                    } else {
                        val stream = repository.resolveStream(item.mediaId).getOrNull()
                        if (stream != null) {
                            StreamHeaders.put(stream.url, stream.userAgent)
                            item.buildUpon()
                                .setUri(stream.url)
                                .apply {
                                    if (stream.isHls) setMimeType(MimeTypes.APPLICATION_M3U8)
                                }
                                .build()
                        } else {
                            item
                        }
                    }
                }.toMutableList()
                future.set(resolved)
            }
            return future
        }

        override fun onMediaButtonEvent(
            mediaSession: MediaSession,
            controllerInfo: MediaSession.ControllerInfo,
            intent: Intent,
        ): Boolean {
            val keyEvent: KeyEvent? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT)
            }
            if (keyEvent != null) {
                when (keyEvent.keyCode) {
                    KeyEvent.KEYCODE_MEDIA_NEXT -> {
                        if (keyEvent.action == KeyEvent.ACTION_DOWN && keyEvent.repeatCount == 0) {
                            dispatchSkipNext()
                        }
                        return true
                    }
                    KeyEvent.KEYCODE_MEDIA_PREVIOUS -> {
                        if (keyEvent.action == KeyEvent.ACTION_DOWN && keyEvent.repeatCount == 0) {
                            dispatchSkipPrevious()
                        }
                        return true
                    }
                }
            }
            return super.onMediaButtonEvent(mediaSession, controllerInfo, intent)
        }
    }

    private fun browsableItem(id: String, title: String): MediaItem =
        MediaItem.Builder()
            .setMediaId(id)
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(title)
                    .setIsBrowsable(true)
                    .setIsPlayable(false)
                    .build(),
            )
            .build()

    private fun FfiTrack.toBrowseMediaItem(): MediaItem =
        MediaItem.Builder()
            .setMediaId(id)
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(title)
                    .setArtist(artists)
                    .setAlbumTitle(album)
                    .setArtworkUri(thumbUrl?.let(Uri::parse))
                    .setIsBrowsable(false)
                    .setIsPlayable(true)
                    .setExtras(Bundle())
                    .build(),
            )
            .build()

    private inner class QueueAwareForwardingPlayer(
        delegate: ExoPlayer,
    ) : ForwardingPlayer(delegate) {
        private val listenerWrappers = mutableMapOf<Player.Listener, Player.Listener>()

        override fun getAvailableCommands(): Player.Commands =
            super.getAvailableCommands()
                .buildUpon()
                .addAll(
                    COMMAND_SEEK_TO_NEXT,
                    COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    COMMAND_SEEK_TO_PREVIOUS,
                    COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                )
                .build()

        override fun isCommandAvailable(command: Int): Boolean =
            when (command) {
                COMMAND_SEEK_TO_NEXT,
                COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                COMMAND_SEEK_TO_PREVIOUS,
                COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> true
                else -> super.isCommandAvailable(command)
            }

        override fun hasNextMediaItem(): Boolean = true

        override fun hasPreviousMediaItem(): Boolean = true

        override fun addListener(listener: Player.Listener) {
            val wrapped = CommandAugmentedPlayerListener(listener) {
                this@QueueAwareForwardingPlayer.availableCommands
            }
            synchronized(listenerWrappers) {
                listenerWrappers[listener] = wrapped
            }
            super.addListener(wrapped)
        }

        override fun removeListener(listener: Player.Listener) {
            val wrapped = synchronized(listenerWrappers) {
                listenerWrappers.remove(listener)
            }
            super.removeListener(wrapped ?: listener)
        }

        override fun seekToNext() {
            dispatchSkipNext()
        }

        override fun seekToNextMediaItem() {
            dispatchSkipNext()
        }

        override fun seekToPrevious() {
            dispatchSkipPrevious()
        }

        override fun seekToPreviousMediaItem() {
            dispatchSkipPrevious()
        }
    }

    private class MergingAwareMediaSourceFactory(
        private val delegate: DefaultMediaSourceFactory,
    ) : MediaSource.Factory {
        override fun setCmcdConfigurationFactory(cmcdConfigurationFactory: CmcdConfiguration.Factory): MediaSource.Factory {
            delegate.setCmcdConfigurationFactory(cmcdConfigurationFactory)
            return this
        }

        override fun setDrmSessionManagerProvider(drmSessionManagerProvider: DrmSessionManagerProvider): MediaSource.Factory {
            delegate.setDrmSessionManagerProvider(drmSessionManagerProvider)
            return this
        }

        override fun setLoadErrorHandlingPolicy(loadErrorHandlingPolicy: LoadErrorHandlingPolicy): MediaSource.Factory {
            delegate.setLoadErrorHandlingPolicy(loadErrorHandlingPolicy)
            return this
        }

        override fun experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction: Boolean): MediaSource.Factory {
            delegate.experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction)
            return this
        }

        override fun setSubtitleParserFactory(subtitleParserFactory: SubtitleParser.Factory): MediaSource.Factory {
            delegate.setSubtitleParserFactory(subtitleParserFactory)
            return this
        }

        override fun getSupportedTypes(): IntArray = delegate.supportedTypes

        override fun createMediaSource(mediaItem: MediaItem): MediaSource {
            val mergeAudioUrl = mediaItem.mediaMetadata.extras?.getString(EXTRA_MERGE_AUDIO_URL)
            val primary = delegate.createMediaSource(mediaItem)
            if (mergeAudioUrl.isNullOrBlank()) {
                return primary
            }
            val audioItem = MediaItem.Builder()
                .setUri(mergeAudioUrl)
                .build()
            val audioSource = delegate.createMediaSource(audioItem)
            return MergingMediaSource(true, true, primary, audioSource)
        }
    }

    interface TransportBridge {
        fun onSkipNext()
        fun onSkipPrevious()
    }

    companion object {
        const val EXTRA_MERGE_AUDIO_URL = "com.ytmrs.android.EXTRA_MERGE_AUDIO_URL"

        @Volatile
        var currentExoPlayer: ExoPlayer? = null
            private set

        @Volatile
        var transportBridge: TransportBridge? = null

        @Volatile
        var isTrackTransitionInProgress: Boolean = false

        private const val TAG = "PlaybackService"
        private const val ROOT_ID = "ytmrs_root"
        private const val HOME_ID = "ytmrs_home"
        private const val LIBRARY_ID = "ytmrs_library"
    }
}

/**
 * Explicit `Player.Listener` forwarder that injects custom available commands without
 * Kotlin `by` delegation dropping Java 8 `default` interface methods.
 */
@Suppress("OVERRIDE_DEPRECATION")
internal class CommandAugmentedPlayerListener(
    private val delegate: Player.Listener,
    private val commandsProvider: () -> Player.Commands,
) : Player.Listener {
    override fun onEvents(player: Player, events: Player.Events) =
        delegate.onEvents(player, events)

    override fun onTimelineChanged(timeline: Timeline, reason: Int) =
        delegate.onTimelineChanged(timeline, reason)

    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) =
        delegate.onMediaItemTransition(mediaItem, reason)

    override fun onTracksChanged(tracks: Tracks) =
        delegate.onTracksChanged(tracks)

    override fun onMediaMetadataChanged(mediaMetadata: MediaMetadata) =
        delegate.onMediaMetadataChanged(mediaMetadata)

    override fun onPlaylistMetadataChanged(mediaMetadata: MediaMetadata) =
        delegate.onPlaylistMetadataChanged(mediaMetadata)

    override fun onIsLoadingChanged(isLoading: Boolean) =
        delegate.onIsLoadingChanged(isLoading)

    @Deprecated("Deprecated in Java")
    override fun onLoadingChanged(isLoading: Boolean) =
        delegate.onLoadingChanged(isLoading)

    override fun onAvailableCommandsChanged(availableCommands: Player.Commands) =
        delegate.onAvailableCommandsChanged(commandsProvider())

    override fun onTrackSelectionParametersChanged(parameters: TrackSelectionParameters) =
        delegate.onTrackSelectionParametersChanged(parameters)

    @Deprecated("Deprecated in Java")
    override fun onPlayerStateChanged(playWhenReady: Boolean, playbackState: Int) =
        delegate.onPlayerStateChanged(playWhenReady, playbackState)

    override fun onPlaybackStateChanged(playbackState: Int) =
        delegate.onPlaybackStateChanged(playbackState)

    override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) =
        delegate.onPlayWhenReadyChanged(playWhenReady, reason)

    override fun onPlaybackSuppressionReasonChanged(playbackSuppressionReason: Int) =
        delegate.onPlaybackSuppressionReasonChanged(playbackSuppressionReason)

    override fun onIsPlayingChanged(isPlaying: Boolean) =
        delegate.onIsPlayingChanged(isPlaying)

    override fun onRepeatModeChanged(repeatMode: Int) =
        delegate.onRepeatModeChanged(repeatMode)

    override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) =
        delegate.onShuffleModeEnabledChanged(shuffleModeEnabled)

    override fun onPlayerError(error: PlaybackException) =
        delegate.onPlayerError(error)

    override fun onPlayerErrorChanged(error: PlaybackException?) =
        delegate.onPlayerErrorChanged(error)

    @Deprecated("Deprecated in Java")
    override fun onPositionDiscontinuity(reason: Int) =
        delegate.onPositionDiscontinuity(reason)

    override fun onPositionDiscontinuity(
        oldPosition: Player.PositionInfo,
        newPosition: Player.PositionInfo,
        reason: Int,
    ) = delegate.onPositionDiscontinuity(oldPosition, newPosition, reason)

    override fun onPlaybackParametersChanged(playbackParameters: PlaybackParameters) =
        delegate.onPlaybackParametersChanged(playbackParameters)

    override fun onSeekBackIncrementChanged(seekBackIncrementMs: Long) =
        delegate.onSeekBackIncrementChanged(seekBackIncrementMs)

    override fun onSeekForwardIncrementChanged(seekForwardIncrementMs: Long) =
        delegate.onSeekForwardIncrementChanged(seekForwardIncrementMs)

    override fun onMaxSeekToPreviousPositionChanged(maxSeekToPreviousPositionMs: Long) =
        delegate.onMaxSeekToPreviousPositionChanged(maxSeekToPreviousPositionMs)

    override fun onAudioSessionIdChanged(audioSessionId: Int) =
        delegate.onAudioSessionIdChanged(audioSessionId)

    override fun onAudioAttributesChanged(audioAttributes: AudioAttributes) =
        delegate.onAudioAttributesChanged(audioAttributes)

    override fun onVolumeChanged(volume: Float) =
        delegate.onVolumeChanged(volume)

    override fun onSkipSilenceEnabledChanged(skipSilenceEnabled: Boolean) =
        delegate.onSkipSilenceEnabledChanged(skipSilenceEnabled)

    override fun onDeviceInfoChanged(deviceInfo: DeviceInfo) =
        delegate.onDeviceInfoChanged(deviceInfo)

    override fun onDeviceVolumeChanged(volume: Int, muted: Boolean) =
        delegate.onDeviceVolumeChanged(volume, muted)

    override fun onVideoSizeChanged(videoSize: VideoSize) =
        delegate.onVideoSizeChanged(videoSize)

    override fun onSurfaceSizeChanged(width: Int, height: Int) =
        delegate.onSurfaceSizeChanged(width, height)

    override fun onRenderedFirstFrame() =
        delegate.onRenderedFirstFrame()

    @Deprecated("Deprecated in Java")
    override fun onCues(cues: MutableList<Cue>) =
        delegate.onCues(cues)

    override fun onCues(cueGroup: CueGroup) =
        delegate.onCues(cueGroup)

    override fun onMetadata(metadata: Metadata) =
        delegate.onMetadata(metadata)
}

internal fun shouldKeepServiceAliveOnTaskRemoved(
    playWhenReady: Boolean,
    playbackState: Int,
    mediaItemCount: Int,
    trackTransitionInProgress: Boolean,
): Boolean {
    if (trackTransitionInProgress) return true
    if (!playWhenReady || mediaItemCount <= 0) return false
    return playbackState == Player.STATE_READY || playbackState == Player.STATE_BUFFERING
}
