package com.ytmrs.android.ui

import com.ytmrs.android.media.PlaybackState
import uniffi.ytm_android_ffi.FfiTrack

/** The "recognize song" card's state, from listening to the answer. */
sealed interface RecognizeState {
    data object Hidden : RecognizeState

    /** Recording; `hearing` turns true once something besides silence comes in. */
    data class Listening(val level: Float, val hearing: Boolean) : RecognizeState

    data object Identifying : RecognizeState

    /** The whole clip was silence, so there was nothing to ask Shazam about. */
    data object NothingHeard : RecognizeState

    /** A sure YouTube Music match. */
    data class Found(val track: FfiTrack) : RecognizeState

    /** Shazam knew it, but YouTube Music had no sure match; `topHit` is its best guess. */
    data class Unsure(val title: String, val artist: String, val topHit: FfiTrack?) : RecognizeState

    data object NoMatch : RecognizeState

    data class Failed(val message: String) : RecognizeState
}

/** The song is already the one in the player: don't offer Play again. */
fun RecognizeState.Found.isCurrentSong(playback: PlaybackState): Boolean =
    playback.currentTrack?.id == track.id
