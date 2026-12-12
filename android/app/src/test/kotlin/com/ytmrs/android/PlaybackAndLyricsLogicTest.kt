package com.ytmrs.android

import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import com.ytmrs.android.media.CommandAugmentedPlayerListener
import com.ytmrs.android.media.MediaSourceMode
import com.ytmrs.android.media.RepeatMode
import com.ytmrs.android.media.SkipPreviousAction
import com.ytmrs.android.media.appendRangeParam
import com.ytmrs.android.media.computeVideoHardwareProfile
import com.ytmrs.android.media.decideInitialSourceMode
import com.ytmrs.android.media.decideNextPrequeueIndex
import com.ytmrs.android.media.decideSkipPreviousAction
import com.ytmrs.android.media.parseContentLengthParam
import com.ytmrs.android.media.secondGoogleVideoHost
import com.ytmrs.android.media.shouldChunkGoogleVideo
import com.ytmrs.android.media.shouldKeepServiceAliveOnTaskRemoved
import com.ytmrs.android.ui.SearchSuggestionItem
import com.ytmrs.android.ui.components.computeContainedVideoSize
import com.ytmrs.android.ui.components.computeLyricScrollOffset
import com.ytmrs.android.ui.components.findActiveLineIndex
import com.ytmrs.android.ui.components.isUpNextIndexVisible
import com.ytmrs.android.ui.components.upNextInitialIndex
import com.ytmrs.android.ui.components.upNextShouldAnimateScroll
import com.ytmrs.android.ui.components.sanitizeVideoAspectRatio
import com.ytmrs.android.ui.components.shouldStackFullscreenTopHud
import com.ytmrs.android.ui.mergeSearchSuggestions
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.ytm_android_ffi.FfiLyricsLine

class PlaybackAndLyricsLogicTest {

    @Test
    fun skipPrevious_restartsOnFirstPressMidSong_andGoesPreviousOnDoublePressOrNearStart() {
        // First press mid-song restarts current song
        assertEquals(
            SkipPreviousAction.RestartCurrent,
            decideSkipPreviousAction(positionMs = 45_000L, elapsedSinceLastPressMs = -1L),
        )
        // Quick second press within 3.5s goes to previous song even if ExoPlayer position hasn't caught up yet
        assertEquals(
            SkipPreviousAction.GoToPrevious,
            decideSkipPreviousAction(positionMs = 45_000L, elapsedSinceLastPressMs = 600L),
        )
        // Press within first 3s of a song goes straight to previous song
        assertEquals(
            SkipPreviousAction.GoToPrevious,
            decideSkipPreviousAction(positionMs = 2_200L, elapsedSinceLastPressMs = -1L),
        )
        // Press after double-press window expires mid-song restarts current song again
        assertEquals(
            SkipPreviousAction.RestartCurrent,
            decideSkipPreviousAction(positionMs = 15_000L, elapsedSinceLastPressMs = 4_200L),
        )
    }

    @Test
    fun findActiveLineIndex_tracksCurrentTimestampAccurately() {
        val lines = listOf(
            FfiLyricsLine(startMs = 2_000, endMs = 5_000, text = "Line 1", parts = emptyList(), romanized = null, translated = null, instrumental = false),
            FfiLyricsLine(startMs = 5_500, endMs = 9_000, text = "Line 2", parts = emptyList(), romanized = null, translated = null, instrumental = false),
            FfiLyricsLine(startMs = 10_000, endMs = 14_000, text = "Line 3", parts = emptyList(), romanized = null, translated = null, instrumental = false),
        )

        assertEquals(-1, findActiveLineIndex(lines, 1_000L))
        assertEquals(0, findActiveLineIndex(lines, 2_000L))
        assertEquals(0, findActiveLineIndex(lines, 5_200L))
        assertEquals(1, findActiveLineIndex(lines, 5_500L))
        assertEquals(1, findActiveLineIndex(lines, 9_800L))
        assertEquals(2, findActiveLineIndex(lines, 12_000L))
        assertEquals(2, findActiveLineIndex(lines, 90_000L))
    }

    @Test
    fun computeLyricScrollOffset_positionsActiveLineAtThirtyPercentDownViewport() {
        assertEquals(-300, computeLyricScrollOffset(1_000))
        assertEquals(0, computeLyricScrollOffset(0))
        assertEquals(0, computeLyricScrollOffset(-100))
    }

    @Test
    fun upNextInitialIndex_startsUpNextOnThePlayingSongWithinBounds() {
        // Opening Up Next lands on the playing song, wherever it sits.
        assertEquals(0, upNextInitialIndex(currentIndex = 0, queueSize = 10))
        assertEquals(7, upNextInitialIndex(currentIndex = 7, queueSize = 10))
        assertEquals(9, upNextInitialIndex(currentIndex = 9, queueSize = 10))
        // No song playing (or an empty queue) starts at the top.
        assertEquals(0, upNextInitialIndex(currentIndex = -1, queueSize = 10))
        assertEquals(0, upNextInitialIndex(currentIndex = 3, queueSize = 0))
        // A stale index past a shrunk queue clamps to the last song.
        assertEquals(2, upNextInitialIndex(currentIndex = 99, queueSize = 3))
    }

    @Test
    fun isUpNextIndexVisible_reportsWhetherThePlayingSongIsOnScreen() {
        val visible = listOf(4, 5, 6)
        assertTrue(isUpNextIndexVisible(visible, currentIndex = 4))
        assertTrue(isUpNextIndexVisible(visible, currentIndex = 6))
        assertFalse(isUpNextIndexVisible(visible, currentIndex = 3))
        assertFalse(isUpNextIndexVisible(visible, currentIndex = 7))
        assertFalse(isUpNextIndexVisible(visible, currentIndex = -1))
        assertFalse(isUpNextIndexVisible(emptyList(), currentIndex = 0))
    }

    @Test
    fun upNextShouldAnimateScroll_onlyAnimatesShortFollowingSteps() {
        // Advancing one song while the list is open is a short hop: animate it.
        assertTrue(upNextShouldAnimateScroll(currentIndex = 6, firstVisibleIndex = 5, visibleItemCount = 10))
        assertTrue(upNextShouldAnimateScroll(currentIndex = 15, firstVisibleIndex = 5, visibleItemCount = 10))
        // Long jumps (opening the list, tapping "Jump to current") land instantly.
        assertFalse(upNextShouldAnimateScroll(currentIndex = 16, firstVisibleIndex = 5, visibleItemCount = 10))
        assertFalse(upNextShouldAnimateScroll(currentIndex = 0, firstVisibleIndex = 20, visibleItemCount = 10))
        // Unknown viewport or no playing song: never animate.
        assertFalse(upNextShouldAnimateScroll(currentIndex = 6, firstVisibleIndex = 5, visibleItemCount = 0))
        assertFalse(upNextShouldAnimateScroll(currentIndex = -1, firstVisibleIndex = 0, visibleItemCount = 10))
    }

    @Test
    fun commandAugmentedPlayerListener_forwardsPlaybackCallbacksAndOverridesCommands() {
        val called = mutableListOf<String>()
        var providerInvoked = false
        var receivedCommands: Player.Commands? = null

        val inner = object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                called += "state:$playbackState"
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                called += "playing:$isPlaying"
            }

            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                called += "ready:$playWhenReady"
            }

            override fun onTimelineChanged(timeline: Timeline, reason: Int) {
                called += "timeline"
            }

            override fun onTracksChanged(tracks: Tracks) {
                called += "tracks"
            }

            override fun onVideoSizeChanged(videoSize: VideoSize) {
                called += "video:${videoSize.width}x${videoSize.height}"
            }

            override fun onRepeatModeChanged(repeatMode: Int) {
                called += "repeat:$repeatMode"
            }

            override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) {
                called += "shuffle:$shuffleModeEnabled"
            }

            override fun onAvailableCommandsChanged(availableCommands: Player.Commands) {
                receivedCommands = availableCommands
            }
        }

        val listener = CommandAugmentedPlayerListener(inner) {
            providerInvoked = true
            Player.Commands.EMPTY
        }

        listener.onPlaybackStateChanged(Player.STATE_READY)
        listener.onIsPlayingChanged(true)
        listener.onPlayWhenReadyChanged(true, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
        listener.onTimelineChanged(Timeline.EMPTY, Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED)
        listener.onTracksChanged(Tracks.EMPTY)
        listener.onVideoSizeChanged(VideoSize(1920, 1080))
        listener.onRepeatModeChanged(Player.REPEAT_MODE_ALL)
        listener.onShuffleModeEnabledChanged(true)
        listener.onAvailableCommandsChanged(Player.Commands.EMPTY)

        assertEquals(
            listOf(
                "state:${Player.STATE_READY}",
                "playing:true",
                "ready:true",
                "timeline",
                "tracks",
                "video:1920x1080",
                "repeat:${Player.REPEAT_MODE_ALL}",
                "shuffle:true",
            ),
            called,
        )
        assertTrue(providerInvoked)
        assertSame(Player.Commands.EMPTY, receivedCommands)

        val declared = CommandAugmentedPlayerListener::class.java.declaredMethods.map { it.name }.toSet()
        val required = setOf(
            "onEvents",
            "onTimelineChanged",
            "onPlaybackStateChanged",
            "onPlayWhenReadyChanged",
            "onIsPlayingChanged",
            "onPlayerError",
            "onPlayerErrorChanged",
            "onTracksChanged",
            "onVideoSizeChanged",
            "onAvailableCommandsChanged",
        )
        assertTrue("Missing delegated Player.Listener methods: ${required - declared}", declared.containsAll(required))
    }

    @Test
    fun decideInitialSourceMode_respectsRememberedPreference() {
        // Default or remembered Song mode stays in Song mode even for video tracks
        assertEquals(MediaSourceMode.Song, decideInitialSourceMode(trackHasVideo = true, preferredSourceMode = MediaSourceMode.Song))
        assertEquals(MediaSourceMode.Song, decideInitialSourceMode(trackHasVideo = false, preferredSourceMode = MediaSourceMode.Song))

        // Remembered Video mode starts in Video when the track has video, and Song otherwise
        assertEquals(MediaSourceMode.Video, decideInitialSourceMode(trackHasVideo = true, preferredSourceMode = MediaSourceMode.Video))
        assertEquals(MediaSourceMode.Song, decideInitialSourceMode(trackHasVideo = false, preferredSourceMode = MediaSourceMode.Video))
    }

    @Test
    fun mergeSearchSuggestions_prioritizesMatchingHistoryBeforeRemoteSuggestions() {
        val recent = listOf("Linkin Park", "Chill Beats", "In The End", "linkin park live")

        // Empty query returns recent searches in order
        assertEquals(
            recent.map { SearchSuggestionItem(it, isHistory = true) },
            mergeSearchSuggestions("", recent, listOf("Should Not Appear")),
        )

        // Typing shows prefix history first, then contains history, then deduplicated remote terms
        val merged = mergeSearchSuggestions(
            query = "linkin",
            recentSearches = recent,
            remoteTerms = listOf("Linkin Park", "Linkin Park Numb", "Linkin Park Hybrid Theory"),
        )
        assertEquals(
            listOf(
                SearchSuggestionItem("Linkin Park", isHistory = true),
                SearchSuggestionItem("linkin park live", isHistory = true),
                SearchSuggestionItem("Linkin Park Numb", isHistory = false),
                SearchSuggestionItem("Linkin Park Hybrid Theory", isHistory = false),
            ),
            merged,
        )
    }

    @Test
    fun googlevideoRangeHelpers_chunkAndRewriteHostsCorrectly() {
        val adaptive = "https://rr1---sn-a5mekn6s.googlevideo.com/videoplayback?expire=1700000000&itag=136&clen=12345678&mn=sn-a5mekn6s%2Csn-a5msen7l&fvip=3"
        assertTrue(shouldChunkGoogleVideo(adaptive))
        assertEquals(12345678L, parseContentLengthParam(adaptive))
        assertEquals(
            "$adaptive&range=0-524287",
            appendRangeParam(adaptive, 0L, 524287L),
        )

        // Already ranged, HLS playlists/segments, and non-googlevideo hosts are not chunked.
        assertFalse(shouldChunkGoogleVideo("$adaptive&range=0-100"))
        assertFalse(shouldChunkGoogleVideo("https://rr1---sn-a5mekn6s.googlevideo.com/videoplayback/id/1/range/0-100"))
        assertFalse(shouldChunkGoogleVideo("https://manifest.googlevideo.com/api/manifest/hls_variant/file/index.m3u8"))
        assertFalse(shouldChunkGoogleVideo("https://rr1---sn-a5mekn6s.googlevideo.com/videoplayback/seg.ts"))
        assertFalse(shouldChunkGoogleVideo("https://example.com/videoplayback?clen=100"))

        // Secondary host failover handles query mn, %2C, path /mn/.../, and already-switched URLs.
        assertEquals(
            "https://rr3---sn-a5msen7l.googlevideo.com/videoplayback?expire=1700000000&itag=136&clen=12345678&mn=sn-a5mekn6s%2Csn-a5msen7l&fvip=3",
            secondGoogleVideoHost(adaptive),
        )
        val pathUrl = "https://rr2---sn-4g5e6ns7.googlevideo.com/videoplayback/mn/sn-4g5e6ns7,sn-4g5ednzz/fvip/5/seg.ts"
        assertEquals(
            "https://rr5---sn-4g5ednzz.googlevideo.com/videoplayback/mn/sn-4g5e6ns7,sn-4g5ednzz/fvip/5/seg.ts",
            secondGoogleVideoHost(pathUrl),
        )
        assertNull(
            secondGoogleVideoHost("https://rr3---sn-a5msen7l.googlevideo.com/videoplayback?mn=sn-a5mekn6s,sn-a5msen7l&fvip=3"),
        )
        assertNull(secondGoogleVideoHost("https://example.com/videoplayback?mn=sn-a,sn-b&fvip=1"))
    }

    @Test
    fun computeVideoHardwareProfile_capsLegacyAndLowRamDevicesAt720p30() {
        val oldApi = computeVideoHardwareProfile(sdkInt = 26, isLowRamDevice = false, cpuCores = 8, maxDisplayShortSidePx = 1080)
        assertTrue(oldApi.isLegacyOrLowRam)
        assertEquals(720, oldApi.autoMaxHeight)
        assertEquals(30, oldApi.autoMaxFps)

        val lowRam = computeVideoHardwareProfile(sdkInt = 33, isLowRamDevice = true, cpuCores = 8, maxDisplayShortSidePx = 1080)
        assertTrue(lowRam.isLegacyOrLowRam)
        assertEquals(720, lowRam.autoMaxHeight)
        assertEquals(30, lowRam.autoMaxFps)

        val quadCoreBox = computeVideoHardwareProfile(sdkInt = 31, isLowRamDevice = false, cpuCores = 4, maxDisplayShortSidePx = 1080)
        assertTrue(quadCoreBox.isLegacyOrLowRam)
        assertEquals(720, quadCoreBox.autoMaxHeight)
        assertEquals(30, quadCoreBox.autoMaxFps)

        val modernPhone = computeVideoHardwareProfile(sdkInt = 34, isLowRamDevice = false, cpuCores = 8, maxDisplayShortSidePx = 1080)
        assertFalse(modernPhone.isLegacyOrLowRam)
        assertEquals(1080, modernPhone.autoMaxHeight)
        assertEquals(60, modernPhone.autoMaxFps)
    }

    @Test
    fun computeContainedVideoSize_alwaysFitsWithinBoxForAllAspectRatios() {
        // 16:9 video inside wide/short CarBox container (340 x 238) fits width
        val (w169, h169) = computeContainedVideoSize(340f, 238f, 16f / 9f)
        assertEquals(340f, w169, 0.01f)
        assertEquals(191.25f, h169, 0.01f)
        assertTrue(w169 <= 340f && h169 <= 238f)

        // 1:1 square video inside CarBox container (340 x 238) fits height without overflowing
        val (wSquare, hSquare) = computeContainedVideoSize(340f, 238f, 1f)
        assertEquals(238f, wSquare, 0.01f)
        assertEquals(238f, hSquare, 0.01f)

        // 9:16 portrait video inside CarBox/TV container (340 x 238) fits height
        val (wPort, hPort) = computeContainedVideoSize(340f, 238f, 9f / 16f)
        assertEquals(238f * (9f / 16f), wPort, 0.05f)
        assertEquals(238f, hPort, 0.01f)

        // 16:9 video inside portrait Phone container (360 x 420) fits width
        val (wPhone, hPhone) = computeContainedVideoSize(360f, 420f, 16f / 9f)
        assertEquals(360f, wPhone, 0.01f)
        assertEquals(202.5f, hPhone, 0.01f)

        // Invalid/NaN/zero aspect ratios fall back safely to 16:9
        assertEquals(16f / 9f, sanitizeVideoAspectRatio(Float.NaN), 0.001f)
        assertEquals(16f / 9f, sanitizeVideoAspectRatio(0f), 0.001f)
        assertEquals(16f / 9f, sanitizeVideoAspectRatio(-1f), 0.001f)
    }

    @Test
    fun shouldStackFullscreenTopHud_stacksOnCompactWidthsOnly() {
        assertTrue(shouldStackFullscreenTopHud(360f))
        assertTrue(shouldStackFullscreenTopHud(412f))
        assertTrue(shouldStackFullscreenTopHud(599f))
        assertFalse(shouldStackFullscreenTopHud(600f))
        assertFalse(shouldStackFullscreenTopHud(800f))
        assertFalse(shouldStackFullscreenTopHud(1280f))
    }

    @Test
    fun shouldKeepServiceAliveOnTaskRemoved_guardsActivePlaybackAndTransitions() {
        // Playing or buffering with items stays alive
        assertTrue(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = true,
                playbackState = Player.STATE_READY,
                mediaItemCount = 1,
                trackTransitionInProgress = false,
            ),
        )
        assertTrue(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = true,
                playbackState = Player.STATE_BUFFERING,
                mediaItemCount = 1,
                trackTransitionInProgress = false,
            ),
        )
        // Brief STATE_ENDED window during async track transition stays alive
        assertTrue(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = true,
                playbackState = Player.STATE_ENDED,
                mediaItemCount = 1,
                trackTransitionInProgress = true,
            ),
        )
        // Paused, ended without transition, or empty playlist stops cleanly
        assertFalse(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = false,
                playbackState = Player.STATE_READY,
                mediaItemCount = 1,
                trackTransitionInProgress = false,
            ),
        )
        assertFalse(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = true,
                playbackState = Player.STATE_ENDED,
                mediaItemCount = 1,
                trackTransitionInProgress = false,
            ),
        )
        assertFalse(
            shouldKeepServiceAliveOnTaskRemoved(
                playWhenReady = true,
                playbackState = Player.STATE_READY,
                mediaItemCount = 0,
                trackTransitionInProgress = false,
            ),
        )
    }

    @Test
    fun decideNextPrequeueIndex_handlesRepeatModesAndBounds() {
        assertEquals(1, decideNextPrequeueIndex(queueSize = 3, currentIndex = 0, repeatMode = RepeatMode.Off))
        assertNull(decideNextPrequeueIndex(queueSize = 3, currentIndex = 2, repeatMode = RepeatMode.Off))
        assertEquals(0, decideNextPrequeueIndex(queueSize = 3, currentIndex = 2, repeatMode = RepeatMode.All))
        assertNull(decideNextPrequeueIndex(queueSize = 3, currentIndex = 0, repeatMode = RepeatMode.One))
        assertNull(decideNextPrequeueIndex(queueSize = 0, currentIndex = 0, repeatMode = RepeatMode.All))
        assertNull(decideNextPrequeueIndex(queueSize = 3, currentIndex = -1, repeatMode = RepeatMode.Off))
    }
}
