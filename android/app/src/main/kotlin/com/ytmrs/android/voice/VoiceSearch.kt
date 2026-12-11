package com.ytmrs.android.voice

import android.content.Context
import android.content.Intent
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

/** The recognizer's best guess, or null when it heard nothing usable. */
fun firstSpokenQuery(results: List<String>?): String? =
    results?.firstOrNull { it.isNotBlank() }?.trim()

/**
 * No EXTRA_LANGUAGE: the recognizer uses the language(s) the person picked for voice input,
 * so Vietnamese, English or a mix of both work without an app setting.
 */
fun voiceSearchIntent(prompt: String): Intent =
    Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        putExtra(RecognizerIntent.EXTRA_PROMPT, prompt)
        putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
    }

/** Head units and AOSP TV boxes often ship without a recognizer; the mic is hidden there. */
fun isVoiceSearchAvailable(context: Context): Boolean =
    SpeechRecognizer.isRecognitionAvailable(context) ||
        voiceSearchIntent("").resolveActivity(context.packageManager) != null
