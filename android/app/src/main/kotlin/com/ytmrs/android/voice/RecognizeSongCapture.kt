package com.ytmrs.android.voice

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlin.coroutines.coroutineContext
import kotlin.math.abs

/** Little-endian 16-bit mono PCM captured for song recognition, and the rate it ran at. */
data class RecordedClip(
    val pcm: ByteArray,
    val sampleRate: Int,
    /** False when the clip is only silence: nothing worth asking Shazam about. */
    val heard: Boolean,
)

/** The microphone couldn't be opened, or stopped returning audio. */
class RecognizeCaptureUnavailableException(cause: Throwable? = null) : Exception(cause)

/**
 * Records a short microphone clip for [com.ytmrs.android.ui.MainViewModel.recognizeSong].
 * The UI asks for `RECORD_AUDIO` before calling this.
 */
object RecognizeSongCapture {
    /** Shazam's own rate; phones that refuse it fall back to a rate they do support. */
    private val SAMPLE_RATES = intArrayOf(16_000, 44_100, 48_000)
    private const val DURATION_MS = 9_000
    private const val CHUNK_SHORTS = 1_024

    @SuppressLint("MissingPermission")
    suspend fun record(onLevel: (level: Float, hearing: Boolean) -> Unit): RecordedClip =
        withContext(Dispatchers.IO) {
            var last: RecognizeCaptureUnavailableException? = null
            for (rate in SAMPLE_RATES) {
                try {
                    return@withContext recordAt(rate, onLevel)
                } catch (e: RecognizeCaptureUnavailableException) {
                    last = e
                }
            }
            throw last ?: RecognizeCaptureUnavailableException()
        }

    @SuppressLint("MissingPermission")
    private suspend fun recordAt(rate: Int, onLevel: (Float, Boolean) -> Unit): RecordedClip {
        val minBuffer = AudioRecord.getMinBufferSize(
            rate,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
        )
        if (minBuffer <= 0) throw RecognizeCaptureUnavailableException()

        val recorder = try {
            AudioRecord(
                MediaRecorder.AudioSource.MIC,
                rate,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                maxOf(minBuffer, CHUNK_SHORTS * 2 * 4),
            )
        } catch (e: Exception) {
            throw RecognizeCaptureUnavailableException(e)
        }

        try {
            if (recorder.state != AudioRecord.STATE_INITIALIZED) throw RecognizeCaptureUnavailableException()
            recorder.startRecording()
            if (recorder.recordingState != AudioRecord.RECORDSTATE_RECORDING) throw RecognizeCaptureUnavailableException()

            val pcm = ShortArray(rate * DURATION_MS / 1000)
            val chunk = ShortArray(CHUNK_SHORTS)
            var frames = 0
            var heard = false
            while (frames < pcm.size) {
                coroutineContext.ensureActive()
                val read = recorder.read(chunk, 0, minOf(chunk.size, pcm.size - frames))
                if (read < 0) throw RecognizeCaptureUnavailableException()
                if (read == 0) continue
                var peak = 0f
                for (i in 0 until read) {
                    val sample = chunk[i]
                    val level = abs(sample.toInt()) / 32768f
                    if (!heard && level > 1e-4f) heard = true
                    if (level > peak) peak = level
                }
                System.arraycopy(chunk, 0, pcm, frames, read)
                frames += read
                onLevel(peak.coerceIn(0f, 1f), heard)
            }

            val bytes = ByteArray(frames * 2)
            for (i in 0 until frames) {
                val sample = pcm[i].toInt()
                bytes[i * 2] = (sample and 0xff).toByte()
                bytes[i * 2 + 1] = ((sample shr 8) and 0xff).toByte()
            }
            return RecordedClip(pcm = bytes, sampleRate = rate, heard = heard)
        } finally {
            runCatching { recorder.stop() }
            recorder.release()
        }
    }
}
