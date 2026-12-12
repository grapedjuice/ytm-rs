package com.ytmrs.android.voice

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.os.Build
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

data class VoiceLanguageOption(
    val tag: String?,
    val label: String,
)

data class VoiceIntentConfig(
    val languageTag: String?,
    val enableLanguageDetection: Boolean,
)

val VOICE_LANGUAGE_PRESETS: List<VoiceLanguageOption> = listOf(
    VoiceLanguageOption("vi-VN", "Tiếng Việt"),
    VoiceLanguageOption("en-US", "English"),
    VoiceLanguageOption("ja-JP", "日本語"),
    VoiceLanguageOption("ko-KR", "한국어"),
    VoiceLanguageOption("zh-CN", "中文"),
    VoiceLanguageOption("es-ES", "Español"),
    VoiceLanguageOption("fr-FR", "Français"),
)

/**
 * Decides how [voiceSearchIntent] configures language handling:
 * - An explicit selection always pins that language tag.
 * - Otherwise ("Auto"), Android 14+ (API 34+) enables multi-language detection,
 *   while older releases fall back to the device's configured voice language(s).
 */
fun resolveVoiceIntentConfig(
    selectedLanguageTag: String?,
    sdkInt: Int = Build.VERSION.SDK_INT,
): VoiceIntentConfig {
    val normalized = selectedLanguageTag?.trim()?.takeIf { it.isNotEmpty() }
    if (normalized != null) {
        return VoiceIntentConfig(languageTag = normalized, enableLanguageDetection = false)
    }
    return VoiceIntentConfig(
        languageTag = null,
        enableLanguageDetection = sdkInt >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE,
    )
}

/** The recognizer's best guess, or null when it heard nothing usable. */
fun firstSpokenQuery(results: List<String>?): String? =
    results?.firstOrNull { it.isNotBlank() }?.trim()

@SuppressLint("InlinedApi")
fun voiceSearchIntent(
    prompt: String,
    languageTag: String? = null,
): Intent =
    Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        putExtra(RecognizerIntent.EXTRA_PROMPT, prompt)
        putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
        val config = resolveVoiceIntentConfig(languageTag)
        if (config.languageTag != null) {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, config.languageTag)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, config.languageTag)
        } else if (config.enableLanguageDetection) {
            putExtra(RecognizerIntent.EXTRA_ENABLE_LANGUAGE_DETECTION, true)
        }
    }

/** Head units and AOSP TV boxes often ship without a recognizer; the mic is hidden there. */
fun isVoiceSearchAvailable(context: Context): Boolean =
    SpeechRecognizer.isRecognitionAvailable(context) ||
        voiceSearchIntent("").resolveActivity(context.packageManager) != null
