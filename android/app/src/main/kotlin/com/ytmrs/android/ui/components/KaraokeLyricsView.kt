package com.ytmrs.android.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ytmrs.android.ui.theme.InterFontFamily
import com.ytmrs.android.ui.theme.YtmTokens
import uniffi.ytm_android_ffi.FfiLyricsLine
import uniffi.ytm_android_ffi.FfiLyricsPart
import uniffi.ytm_android_ffi.FfiLyricsResult

private const val RICHSYNC_OFFSET_MS = 150L
private const val LINE_OFFSET_MS = 115L
private const val USER_SCROLL_PAUSE_MS = 6_000L
private val ScrollEasing = CubicBezierEasing(0.86f, 0f, 0.2f, 1f)

/**
 * Native Compose port of Better Lyrics / `src/ui/karaoke.rs` synced lyrics renderer:
 * word-by-word gradient reveal, active line lift & glow, auto-scroll, and tap/D-pad seek.
 */
@Composable
fun KaraokeLyricsView(
    lyrics: FfiLyricsResult?,
    loading: Boolean,
    positionMs: Long,
    accent: Color,
    isTvMode: Boolean = false,
    onSeekMs: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (loading && lyrics == null) {
        Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = "Loading lyrics...",
                style = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.TextDim),
            )
        }
        return
    }

    if (lyrics == null || lyrics.lines.isEmpty()) {
        Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = "No lyrics available for this song",
                style = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.TextDim),
            )
        }
        return
    }

    val isWordSynced = lyrics.syncKind == "syllable" || lyrics.syncKind == "word"
    val isPlain = lyrics.syncKind == "plain"
    val clockMs = positionMs + if (isWordSynced) RICHSYNC_OFFSET_MS else LINE_OFFSET_MS

    val activeIndex = remember(lyrics, clockMs, isPlain) {
        if (isPlain) -1
        else findActiveLineIndex(lyrics.lines, clockMs)
    }

    val listState = rememberLazyListState()
    var lastUserScrollAt by remember { mutableLongStateOf(0L) }
    var autoScrollPaused by remember { mutableStateOf(false) }
    var syncTrigger by remember { mutableIntStateOf(0) }

    // Distinguish genuine user drags/wheel gestures from programmatic `animateScrollToItem` calls.
    val userScrollConnection = remember(isPlain) {
        object : NestedScrollConnection {
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (!isPlain && source == NestedScrollSource.UserInput && available.y != 0f) {
                    lastUserScrollAt = System.currentTimeMillis()
                    autoScrollPaused = true
                }
                return Offset.Zero
            }
        }
    }

    LaunchedEffect(listState.interactionSource, isPlain) {
        listState.interactionSource.interactions.collect { interaction ->
            if (!isPlain && interaction is DragInteraction.Start) {
                lastUserScrollAt = System.currentTimeMillis()
                autoScrollPaused = true
            }
        }
    }

    // Reset pause state when switching tracks or receiving fresh lyrics.
    LaunchedEffect(lyrics) {
        autoScrollPaused = false
        lastUserScrollAt = 0L
        syncTrigger++
    }

    // Separate auto-resume timer so `activeIndex` ticks don't cancel or reset the countdown.
    LaunchedEffect(autoScrollPaused, lastUserScrollAt) {
        if (autoScrollPaused && lastUserScrollAt > 0L) {
            val remaining = USER_SCROLL_PAUSE_MS - (System.currentTimeMillis() - lastUserScrollAt)
            if (remaining > 0L) {
                kotlinx.coroutines.delay(remaining)
            }
            autoScrollPaused = false
        }
    }

    LaunchedEffect(lyrics, activeIndex, autoScrollPaused, syncTrigger) {
        if (activeIndex >= 0 && !isPlain && !autoScrollPaused) {
            val offset = computeLyricScrollOffset(listState.layoutInfo.viewportSize.height)
            listState.animateScrollToItem(index = activeIndex, scrollOffset = offset)
        }
    }

    Box(modifier = modifier.fillMaxSize()) {
        LazyColumn(
            state = listState,
            contentPadding = PaddingValues(
                top = if (isTvMode) 64.dp else 44.dp,
                bottom = if (isTvMode) 220.dp else 180.dp,
                start = if (isTvMode) 12.dp else 8.dp,
                end = if (isTvMode) 12.dp else 8.dp,
            ),
            verticalArrangement = Arrangement.spacedBy(if (isTvMode) 22.dp else 18.dp),
            modifier = Modifier
                .fillMaxSize()
                .nestedScroll(userScrollConnection),
        ) {
            itemsIndexed(lyrics.lines) { idx, line ->
                val isActive = idx == activeIndex
                KaraokeLineItem(
                    line = line,
                    isActive = isActive,
                    isPlain = isPlain,
                    clockMs = clockMs,
                    accent = accent,
                    isTvMode = isTvMode,
                    onClick = {
                        if (!isPlain) {
                            autoScrollPaused = false
                            syncTrigger++
                            onSeekMs(line.startMs.toLong().coerceAtLeast(0L))
                        }
                    },
                )
            }

            item {
                Spacer(modifier = Modifier.height(12.dp))
                Text(
                    text = "Source: ${lyrics.sourceName}",
                    style = MaterialTheme.typography.labelMedium.copy(color = YtmTokens.TextFaint),
                    modifier = Modifier.padding(horizontal = 8.dp),
                )
            }
        }

        AnimatedVisibility(
            visible = autoScrollPaused && activeIndex >= 0,
            enter = fadeIn(tween(180)),
            exit = fadeOut(tween(180)),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 12.dp),
        ) {
            Text(
                text = "Sync lyrics",
                style = MaterialTheme.typography.labelMedium.copy(
                    color = YtmTokens.Text,
                    fontWeight = FontWeight.SemiBold,
                ),
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(YtmTokens.GlassPanel)
                    .border(1.dp, accent.copy(alpha = 0.6f), RoundedCornerShape(20.dp))
                    .clickable {
                        autoScrollPaused = false
                        syncTrigger++
                    }
                    .padding(horizontal = 16.dp, vertical = 8.dp),
            )
        }
    }
}

internal fun computeLyricScrollOffset(viewportHeightPx: Int): Int =
    if (viewportHeightPx > 0) -(viewportHeightPx * 0.30f).toInt() else 0

internal fun findActiveLineIndex(lines: List<FfiLyricsLine>, clockMs: Long): Int {
    var best = -1
    for (i in lines.indices) {
        val line = lines[i]
        if (clockMs >= line.startMs) {
            best = i
        } else {
            break
        }
    }
    return best
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun KaraokeLineItem(
    line: FfiLyricsLine,
    isActive: Boolean,
    isPlain: Boolean,
    clockMs: Long,
    accent: Color,
    isTvMode: Boolean,
    onClick: () -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val targetScale = when {
        focused && isTvMode -> 1.03f
        isActive || isPlain -> 1.0f
        else -> 0.95f
    }
    val scale by animateFloatAsState(
        targetValue = targetScale,
        animationSpec = tween(durationMillis = 166, easing = ScrollEasing),
        label = "lineScale",
    )
    val baseAlpha by animateFloatAsState(
        targetValue = if (isActive || isPlain) 1.0f else 0.40f,
        animationSpec = tween(durationMillis = 220),
        label = "lineAlpha",
    )

    val mainFontSize = if (isTvMode) 28.sp else 23.sp
    val lineHeight = if (isTvMode) 36.sp else 30.sp
    val mainStyle = TextStyle(
        fontFamily = InterFontFamily,
        fontWeight = if (isActive || isPlain) FontWeight.Bold else FontWeight.SemiBold,
        fontSize = mainFontSize,
        lineHeight = lineHeight,
        color = YtmTokens.Text,
        shadow = if (isActive) Shadow(color = accent.copy(alpha = 0.45f), blurRadius = 14f) else null,
    )

    val rowShape = RoundedCornerShape(10.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0.5f)
            }
            .clip(rowShape)
            .then(
                if (isTvMode && focused) Modifier.border(2.dp, accent, rowShape)
                else Modifier,
            )
            .onFocusChanged { focused = it.isFocused }
            .focusable(enabled = isTvMode && !isPlain)
            .clickable(enabled = !isPlain, onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 4.dp)
            .alpha(baseAlpha),
    ) {
        if (line.instrumental && line.text.isBlank()) {
            Text(
                text = "• • •",
                style = mainStyle.copy(color = if (isActive) accent else YtmTokens.TextDim),
            )
        } else if (line.parts.isNotEmpty() && isActive && !isPlain) {
            FlowRow(
                horizontalArrangement = Arrangement.Start,
                verticalArrangement = Arrangement.Center,
            ) {
                line.parts.forEach { part ->
                    KaraokeWordToken(
                        part = part,
                        clockMs = clockMs,
                        style = mainStyle,
                    )
                }
            }
        } else {
            Text(
                text = line.text,
                style = mainStyle,
            )
        }

        if (!line.romanized.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(3.dp))
            Text(
                text = line.romanized!!,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontSize = if (isTvMode) 17.sp else 14.sp,
                    color = YtmTokens.TextDim,
                ),
            )
        }
        if (!line.translated.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = line.translated!!,
                style = MaterialTheme.typography.bodyMedium.copy(
                    fontSize = if (isTvMode) 16.sp else 13.sp,
                    color = YtmTokens.TextFaint,
                ),
            )
        }
    }
}

@Composable
private fun KaraokeWordToken(
    part: FfiLyricsPart,
    clockMs: Long,
    style: TextStyle,
) {
    val dur = (part.endMs - part.startMs).coerceAtLeast(1).toFloat()
    val rawProgress = ((clockMs - part.startMs).toFloat() / (dur * 1.15f)).coerceIn(0f, 1.15f)
    val litFraction = rawProgress.coerceIn(0f, 1f)
    val wordLift by animateFloatAsState(
        targetValue = if (rawProgress > 0.02f && rawProgress < 1.05f) -2.5f else 0f,
        animationSpec = tween(140),
        label = "wordLift",
    )

    Box(
        modifier = Modifier.graphicsLayer { translationY = wordLift },
    ) {
        // Dim unlit base word
        Text(
            text = part.text,
            style = style.copy(color = YtmTokens.Text.copy(alpha = 0.42f), shadow = null),
        )
        // Lit foreground clipped progressively with soft edge
        if (litFraction > 0f) {
            Text(
                text = part.text,
                style = style,
                modifier = Modifier.drawWithContent {
                    val splitX = size.width * litFraction
                    clipRect(right = splitX) {
                        this@drawWithContent.drawContent()
                    }
                    if (litFraction < 1f) {
                        val edgeW = (size.width * 0.12f).coerceAtLeast(4f)
                        drawRect(
                            brush = Brush.horizontalGradient(
                                colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.45f)),
                                startX = (splitX - edgeW).coerceAtLeast(0f),
                                endX = splitX,
                            ),
                            topLeft = Offset((splitX - edgeW).coerceAtLeast(0f), 0f),
                        )
                    }
                },
            )
        }
    }
}
