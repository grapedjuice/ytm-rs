package com.ytmrs.android

import com.ytmrs.android.voice.firstSpokenQuery
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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
}
