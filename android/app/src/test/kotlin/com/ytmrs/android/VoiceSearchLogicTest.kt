package com.ytmrs.android

import com.ytmrs.android.voice.firstSpokenQuery
import com.ytmrs.android.voice.resolveVoiceIntentConfig
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceSearchLogicTest {

    @Test
    fun firstSpokenQuery_nullOrEmpty_isNull() {
        assertNull(firstSpokenQuery(null))
        assertNull(firstSpokenQuery(emptyList()))
    }

    @Test
    fun firstSpokenQuery_skipsBlankAndTrims() {
        assertEquals("daft punk", firstSpokenQuery(listOf("  ", " daft punk ")))
    }

    @Test
    fun firstSpokenQuery_takesFirstNonBlank() {
        assertEquals("a", firstSpokenQuery(listOf("a", "b")))
    }

    @Test
    fun firstSpokenQuery_keepsVietnameseDiacritics() {
        assertEquals("Chúng Ta Của Hiện Tại", firstSpokenQuery(listOf(" Chúng Ta Của Hiện Tại ")))
    }

    @Test
    fun resolveVoiceIntentConfig_autoOnAndroid14Plus_enablesLanguageDetection() {
        val config = resolveVoiceIntentConfig(selectedLanguageTag = null, sdkInt = 34)
        assertNull(config.languageTag)
        assertTrue(config.enableLanguageDetection)
    }

    @Test
    fun resolveVoiceIntentConfig_autoOnAndroid13AndOlder_usesSystemDefault() {
        val config = resolveVoiceIntentConfig(selectedLanguageTag = null, sdkInt = 33)
        assertNull(config.languageTag)
        assertFalse(config.enableLanguageDetection)
    }

    @Test
    fun resolveVoiceIntentConfig_explicitLanguage_overridesAutoDetection() {
        val config = resolveVoiceIntentConfig(selectedLanguageTag = "vi-VN", sdkInt = 34)
        assertEquals("vi-VN", config.languageTag)
        assertFalse(config.enableLanguageDetection)
    }

    @Test
    fun resolveVoiceIntentConfig_blankLanguage_treatedAsAuto() {
        val config = resolveVoiceIntentConfig(selectedLanguageTag = "  ", sdkInt = 34)
        assertNull(config.languageTag)
        assertTrue(config.enableLanguageDetection)
    }
}
