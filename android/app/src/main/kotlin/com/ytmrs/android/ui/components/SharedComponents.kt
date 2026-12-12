package com.ytmrs.android.ui.components

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.widget.Toast
import android.content.ContextWrapper
import android.view.SurfaceView
import android.view.TextureView
import android.view.WindowManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Forward10
import androidx.compose.material.icons.rounded.Fullscreen
import androidx.compose.material.icons.rounded.FullscreenExit
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.PlaylistPlay
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Replay10
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Videocam
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.media3.common.Player
import coil.compose.AsyncImage
import com.ytmrs.android.R
import com.ytmrs.android.media.MediaSourceMode
import com.ytmrs.android.media.PlaybackState
import com.ytmrs.android.media.RepeatMode
import com.ytmrs.android.ui.AppRoute
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.RecognizeState
import com.ytmrs.android.ui.isCurrentSong
import com.ytmrs.android.ui.theme.YtmTokens
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import uniffi.ytm_android_ffi.FfiCard
import uniffi.ytm_android_ffi.FfiChip
import uniffi.ytm_android_ffi.FfiPlaylistExport
import uniffi.ytm_android_ffi.FfiTrack
import kotlin.math.abs
import kotlin.math.sin

fun formatDurationSeconds(secs: UInt?): String {
    val total = secs?.toInt() ?: return ""
    val m = total / 60
    val s = total % 60
    return "%d:%02d".format(m, s)
}

fun formatDurationMs(ms: Long): String {
    val totalSec = (ms.coerceAtLeast(0L) / 1000L).toInt()
    val m = totalSec / 60
    val s = totalSec % 60
    return "%d:%02d".format(m, s)
}

/** App launcher logo (same treatment as the TV rail icon) for phone/tablet chrome. */
@Composable
fun YtmAppLogo(size: Dp, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(size / 4f))
            .background(Color.Black),
        contentAlignment = Alignment.Center,
    ) {
        Image(
            painter = painterResource(R.mipmap.ic_launcher_foreground),
            contentDescription = "Music",
            modifier = Modifier.fillMaxSize(),
        )
    }
}

/** Logo + "Music" brand shown in place of the old plain "YT Music" header text. */
@Composable
fun YtmAppBrandRow(modifier: Modifier = Modifier) {
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        YtmAppLogo(size = 32.dp)
        Spacer(modifier = Modifier.width(10.dp))
        Text(
            text = "Music",
            style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
            maxLines = 1,
        )
    }
}

/**
 * Thin seekable timeline for the sticky (mini/floating) now-playing bar.
 * Consumes its own tap/drag so seeking never expands the bar or skips tracks.
 */
@Composable
fun YtmSeekTimelineStrip(
    positionMsFlow: kotlinx.coroutines.flow.StateFlow<Long>,
    durationMs: Long,
    accent: Color,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    val positionMs by positionMsFlow.collectAsStateWithLifecycle()
    val dur = durationMs.coerceAtLeast(1L)
    val progress = (positionMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f)
    var widthPx by remember { mutableFloatStateOf(1f) }
    fun seekAt(x: Float) {
        if (widthPx > 0f) onSeek(((x / widthPx).coerceIn(0f, 1f) * dur).toLong())
    }
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(16.dp)
            .onSizeChanged { widthPx = it.width.toFloat() }
            .pointerInput(durationMs) {
                detectTapGestures { offset -> seekAt(offset.x) }
            }
            .pointerInput(durationMs) {
                detectHorizontalDragGestures { change, _ ->
                    change.consume()
                    seekAt(change.position.x)
                }
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(3.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(Color.White.copy(alpha = 0.14f)),
        )
        Box(
            modifier = Modifier
                .fillMaxWidth(progress)
                .height(3.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(accent),
        )
        Box(
            modifier = Modifier
                .fillMaxWidth(progress)
                .padding(end = 0.dp),
            contentAlignment = Alignment.CenterEnd,
        ) {
            Box(
                modifier = Modifier
                    .size(10.dp)
                    .clip(CircleShape)
                    .background(accent),
            )
        }
    }
}

/** Side-menu body used as the bring-up drawer inside full-screen Now Playing (non-TV). */
@Composable
fun YtmSideMenuContent(
    current: AppRoute,
    accent: Color,
    accountLabel: String,
    onNavigate: (AppRoute) -> Unit,
    modifier: Modifier = Modifier,
) {
    val items = listOf(
        Triple(AppRoute.Home, "Home", Icons.Rounded.Home),
        Triple(AppRoute.Explore, "Explore", Icons.Rounded.Explore),
        Triple(AppRoute.Library, "Library", Icons.Rounded.LibraryMusic),
        Triple(AppRoute.Search, "Search", Icons.Rounded.Search),
        Triple(AppRoute.Settings, accountLabel, Icons.Rounded.Settings),
    )
    Column(
        modifier = modifier
            .width(248.dp)
            .fillMaxSize()
            .background(Color(0xFF17131F))
            .padding(horizontal = 12.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        YtmAppBrandRow(modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp))
        Spacer(modifier = Modifier.height(8.dp))
        items.forEach { (route, label, icon) ->
            val selected = current == route
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .clip(YtmTokens.CardShape)
                    .background(if (selected) Color.White.copy(alpha = 0.12f) else Color.Transparent)
                    .clickable { onNavigate(route) }
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (selected) {
                    Box(
                        modifier = Modifier
                            .width(3.dp)
                            .height(22.dp)
                            .clip(CircleShape)
                            .background(accent),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                }
                Icon(
                    imageVector = icon,
                    contentDescription = label,
                    tint = if (selected) YtmTokens.Text else YtmTokens.TextDim,
                    modifier = Modifier.size(22.dp),
                )
                Spacer(modifier = Modifier.width(12.dp))
                Text(
                    text = label,
                    style = MaterialTheme.typography.titleMedium.copy(
                        color = if (selected) YtmTokens.Text else YtmTokens.TextDim,
                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
fun YtmMediaCard(
    card: FfiCard,
    cardWidth: Dp,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = if (card.isRound) CircleShape else YtmTokens.CardShape
    Column(
        modifier = modifier
            .width(cardWidth)
            .clip(YtmTokens.CardShape)
            .clickable(onClick = onClick)
            .padding(4.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(shape)
                .background(YtmTokens.GlassPanel),
        ) {
            AsyncImage(
                model = card.thumbUrl,
                contentDescription = card.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            if (card.explicit) {
                ExplicitBadge(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(6.dp),
                )
            }
        }
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = card.title,
            style = MaterialTheme.typography.titleMedium.copy(fontSize = 14.sp),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (card.subtitle.isNotBlank()) {
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = card.subtitle,
                style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun YtmTrackRow(
    track: FfiTrack,
    isPlayingThis: Boolean,
    accent: Color,
    rowColor: Color = Color.Transparent,
    minHeight: Dp = 60.dp,
    indexNumber: Int? = null,
    onClick: () -> Unit,
    onMoreClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val bg by animateColorAsState(
        targetValue = if (isPlayingThis) accent.copy(alpha = 0.16f) else rowColor,
        animationSpec = tween(180),
        label = "rowBg",
    )
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(YtmTokens.CardShape)
            .background(bg)
            .combinedClickable(
                onClick = onClick,
                onLongClick = onMoreClick,
            )
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (indexNumber != null) {
            Box(
                modifier = Modifier.width(28.dp),
                contentAlignment = Alignment.Center,
            ) {
                if (isPlayingThis) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = null,
                        tint = accent,
                        modifier = Modifier.size(18.dp),
                    )
                } else {
                    Text(
                        text = indexNumber.toString(),
                        style = MaterialTheme.typography.labelMedium.copy(color = YtmTokens.TextDim),
                    )
                }
            }
            Spacer(modifier = Modifier.width(8.dp))
        }

        Box(
            modifier = Modifier
                .size(46.dp)
                .clip(YtmTokens.ThumbShape)
                .background(YtmTokens.GlassPanel),
            contentAlignment = Alignment.Center,
        ) {
            AsyncImage(
                model = track.thumbUrl,
                contentDescription = track.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
            if (isPlayingThis && indexNumber == null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.48f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = null,
                        tint = accent,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }

        Spacer(modifier = Modifier.width(12.dp))

        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontSize = 15.sp,
                        color = if (isPlayingThis) accent else YtmTokens.Text,
                        fontWeight = if (isPlayingThis) FontWeight.SemiBold else FontWeight.Medium,
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (track.explicit) {
                    Spacer(modifier = Modifier.width(6.dp))
                    ExplicitBadge()
                }
            }
            if (track.artists.isNotBlank()) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = track.artists,
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 13.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        val durText = formatDurationSeconds(track.durationSecs)
        if (durText.isNotEmpty()) {
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = durText,
                style = MaterialTheme.typography.labelMedium,
            )
        }

        IconButton(
            onClick = onMoreClick,
            modifier = Modifier.size(44.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.MoreVert,
                contentDescription = "Track options",
                tint = YtmTokens.TextDim,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
fun ExplicitBadge(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(3.dp))
            .background(YtmTokens.TextDim.copy(alpha = 0.24f))
            .padding(horizontal = 4.dp, vertical = 1.dp),
    ) {
        Text(
            text = "E",
            style = MaterialTheme.typography.labelMedium.copy(
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                color = YtmTokens.Text,
            ),
        )
    }
}

@Composable
fun YtmMoodChipsRow(
    chips: List<FfiChip>,
    accent: Color,
    onChipClick: (FfiChip) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (chips.isEmpty()) return
    LazyRow(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(chips) { chip ->
            val bg = if (chip.selected) YtmTokens.Text else YtmTokens.GlassBar
            val fg = if (chip.selected) YtmTokens.Bg else YtmTokens.Text
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(18.dp))
                    .background(bg)
                    .border(
                        1.dp,
                        if (chip.selected) accent else YtmTokens.GlassBorder,
                        RoundedCornerShape(18.dp),
                    )
                    .clickable { onChipClick(chip) }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = chip.title,
                    style = MaterialTheme.typography.bodyMedium.copy(
                        color = fg,
                        fontWeight = FontWeight.Medium,
                    ),
                )
            }
        }
    }
}

class SearchBarBoundsHolder {
    var boundsInRoot: Rect = Rect.Zero
}

val LocalSearchBarBounds = staticCompositionLocalOf<SearchBarBoundsHolder?> { null }

@Composable
fun YtmSearchPill(
    query: String,
    onQueryChange: (String) -> Unit,
    onSubmit: () -> Unit,
    accent: Color,
    placeholder: String = "Search songs, albums, artists...",
    onFocusChanged: ((Boolean) -> Unit)? = null,
    onRequestVoiceSearch: (() -> Unit)? = null,
    onRequestRecognizeSong: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val boundsHolder = LocalSearchBarBounds.current
    val doSubmit = {
        focusManager.clearFocus(force = true)
        keyboard?.hide()
        onSubmit()
    }

    DisposableEffect(boundsHolder) {
        onDispose { boundsHolder?.boundsInRoot = Rect.Zero }
    }

    Row(
        modifier = modifier
            .onGloballyPositioned { boundsHolder?.boundsInRoot = it.boundsInRoot() }
            .height(44.dp)
            .clip(YtmTokens.SearchPillShape)
            .background(YtmTokens.GlassBar)
            .border(1.dp, YtmTokens.GlassBorder, YtmTokens.SearchPillShape)
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Rounded.Search,
            contentDescription = "Search",
            tint = YtmTokens.TextDim,
            modifier = Modifier
                .size(20.dp)
                .clickable(enabled = query.isNotBlank(), onClick = doSubmit),
        )
        Spacer(modifier = Modifier.width(10.dp))
        Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (query.isEmpty()) {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyMedium.copy(color = YtmTokens.TextFaint),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.Text),
                cursorBrush = SolidColor(accent),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(
                    onSearch = { doSubmit() },
                    onDone = { doSubmit() },
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { onFocusChanged?.invoke(it.isFocused) },
            )
        }
        if (query.isNotEmpty()) {
            IconButton(
                onClick = { onQueryChange("") },
                modifier = Modifier.size(32.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Clear",
                    tint = YtmTokens.TextDim,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        if (onRequestRecognizeSong != null) {
            IconButton(
                onClick = {
                    focusManager.clearFocus(force = true)
                    keyboard?.hide()
                    onRequestRecognizeSong()
                },
                modifier = Modifier.size(32.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Headphones,
                    contentDescription = stringResource(R.string.recognize_song_label),
                    tint = YtmTokens.TextDim,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        if (onRequestVoiceSearch != null) {
            IconButton(
                onClick = {
                    focusManager.clearFocus(force = true)
                    keyboard?.hide()
                    onRequestVoiceSearch()
                },
                modifier = Modifier.size(32.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Mic,
                    contentDescription = stringResource(R.string.voice_search_label),
                    tint = YtmTokens.TextDim,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YtmTrackActionSheet(
    track: FfiTrack,
    accent: Color,
    onDismiss: () -> Unit,
    onPlayNow: () -> Unit,
    onPlayNext: () -> Unit,
    onAddToQueue: () -> Unit,
    onStartRadio: () -> Unit,
    onOpenAlbum: ((String, String) -> Unit)? = null,
    onOpenArtist: ((String, String) -> Unit)? = null,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = Color(0xFF1A1622),
        contentColor = YtmTokens.Text,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                AsyncImage(
                    model = track.thumbUrl,
                    contentDescription = track.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(52.dp)
                        .clip(YtmTokens.ThumbShape)
                        .background(YtmTokens.GlassBar),
                )
                Spacer(modifier = Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = track.artists,
                        style = MaterialTheme.typography.bodyMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Spacer(modifier = Modifier.height(16.dp))
            SheetActionRow(Icons.Rounded.PlayArrow, "Play now", accent) {
                onPlayNow(); onDismiss()
            }
            SheetActionRow(Icons.Rounded.PlaylistPlay, "Play next", YtmTokens.Text) {
                onPlayNext(); onDismiss()
            }
            SheetActionRow(Icons.Rounded.PlaylistAdd, "Add to queue", YtmTokens.Text) {
                onAddToQueue(); onDismiss()
            }
            SheetActionRow(Icons.Rounded.Radio, "Start radio", YtmTokens.Text) {
                onStartRadio(); onDismiss()
            }
            val albumId = track.albumId
            val albumName = track.album
            if (!albumId.isNullOrBlank() && !albumName.isNullOrBlank() && onOpenAlbum != null) {
                SheetActionRow(Icons.Rounded.Album, "Go to album", YtmTokens.Text) {
                    onOpenAlbum(albumId, albumName); onDismiss()
                }
            }
            val artistId = track.artistId
            if (!artistId.isNullOrBlank() && onOpenArtist != null) {
                SheetActionRow(Icons.Rounded.Person, "Go to artist", YtmTokens.Text) {
                    onOpenArtist(artistId, track.artists); onDismiss()
                }
            }
        }
    }
}

@Composable
private fun SheetActionRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(YtmTokens.CardShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(imageVector = icon, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
        Spacer(modifier = Modifier.width(14.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge.copy(color = tint),
        )
    }
}

@Composable
fun YtmLoadingCenter(accent: Color, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = accent)
    }
}

@Composable
fun YtmErrorRetry(
    message: String,
    accent: Color,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(24.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = message,
            style = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.TextDim),
        )
        Spacer(modifier = Modifier.height(14.dp))
        Button(
            onClick = onRetry,
            colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = YtmTokens.Text),
        ) {
            Text("Retry")
        }
    }
}

@Composable
fun KeepScreenOnEffect(enabled: Boolean) {
    val context = LocalContext.current
    DisposableEffect(context, enabled) {
        val window = context.findActivity()?.window
        if (enabled) {
            window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        onDispose {
            if (enabled) {
                window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

/**
 * Song / Video segmented glass pill matching the desktop Now Playing switcher.
 */
@Composable
fun YtmSourceTogglePill(
    mode: MediaSourceMode,
    loading: Boolean,
    accent: Color,
    onSelect: (MediaSourceMode) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(999.dp))
            .background(YtmTokens.GlassBar)
            .border(1.dp, YtmTokens.GlassBorder, RoundedCornerShape(999.dp))
            .padding(3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        listOf(
            Triple(MediaSourceMode.Song, "Song", Icons.Rounded.MusicNote),
            Triple(MediaSourceMode.Video, "Video", Icons.Rounded.Videocam),
        ).forEach { (itemMode, label, icon) ->
            val selected = mode == itemMode
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(if (selected) accent else Color.Transparent)
                    .clickable(enabled = !loading) { onSelect(itemMode) }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = label,
                    tint = if (selected) Color.Black else YtmTokens.TextDim,
                    modifier = Modifier.size(15.dp),
                )
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium.copy(
                        color = if (selected) Color.Black else YtmTokens.TextDim,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    maxLines = 1,
                    softWrap = false,
                )
            }
        }
        if (loading) {
            Spacer(Modifier.width(4.dp))
            CircularProgressIndicator(
                color = accent,
                strokeWidth = 2.dp,
                modifier = Modifier
                    .padding(end = 6.dp)
                    .size(14.dp),
            )
        }
    }
}

/**
 * Formats the current or preferred video resolution label (`Auto (1080p)`, `2160p (4K)`, etc.).
 */
fun formatVideoQualityLabel(preferredQuality: Int, currentHeight: Int): String = when {
    preferredQuality <= 0 && currentHeight > 0 -> "Auto (${currentHeight}p)"
    preferredQuality <= 0 -> "Auto"
    preferredQuality >= 2160 -> "2160p (4K)"
    preferredQuality >= 1440 -> "1440p (2K)"
    else -> "${preferredQuality}p"
}

/**
 * Modal video quality selector listing Auto (up to 1080p) and all detected stream resolutions.
 */
@Composable
fun YtmVideoQualityDialog(
    selectedQuality: Int,
    currentHeight: Int,
    availableHeights: List<Int>,
    accent: Color,
    onSelect: (Int) -> Unit,
    onDismiss: () -> Unit,
) {
    val heights = (availableHeights.ifEmpty { listOf(1080, 720, 480, 360) })
        .filter { it > 0 }
        .distinct()
        .sortedDescending()

    Dialog(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF515121A))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = "Video Quality",
                style = MaterialTheme.typography.titleMedium,
                color = YtmTokens.Text,
                fontWeight = FontWeight.Bold,
            )
            if (currentHeight > 0) {
                Text(
                    text = "Playing at ${currentHeight}p",
                    style = MaterialTheme.typography.bodySmall,
                    color = YtmTokens.TextDim,
                )
            }
            Spacer(Modifier.height(4.dp))

            val autoSelected = selectedQuality <= 0
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(YtmTokens.CardShape)
                    .background(if (autoSelected) accent.copy(alpha = 0.22f) else Color.White.copy(alpha = 0.05f))
                    .clickable {
                        onSelect(0)
                        onDismiss()
                    }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = if (currentHeight > 0) "Auto (up to 1080p • ${currentHeight}p)" else "Auto (up to 1080p)",
                    style = MaterialTheme.typography.bodyMedium,
                    color = YtmTokens.Text,
                    fontWeight = if (autoSelected) FontWeight.SemiBold else FontWeight.Normal,
                )
                if (autoSelected) {
                    Icon(Icons.Rounded.Check, contentDescription = null, tint = accent, modifier = Modifier.size(18.dp))
                }
            }

            heights.forEach { h ->
                val sel = selectedQuality == h
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(YtmTokens.CardShape)
                        .background(if (sel) accent.copy(alpha = 0.22f) else Color.White.copy(alpha = 0.05f))
                        .clickable {
                            onSelect(h)
                            onDismiss()
                        }
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = formatVideoQualityLabel(h, h),
                        style = MaterialTheme.typography.bodyMedium,
                        color = YtmTokens.Text,
                        fontWeight = if (sel) FontWeight.SemiBold else FontWeight.Normal,
                    )
                    if (sel) {
                        Icon(Icons.Rounded.Check, contentDescription = null, tint = accent, modifier = Modifier.size(18.dp))
                    }
                }
            }
        }
    }
}

internal fun sanitizeVideoAspectRatio(aspectRatio: Float): Float =
    if (aspectRatio.isFinite() && aspectRatio > 0f) aspectRatio.coerceIn(0.4f, 3.0f) else 16f / 9f

internal fun computeContainedVideoSize(
    maxWidth: Float,
    maxHeight: Float,
    videoAspectRatio: Float,
): Pair<Float, Float> {
    if (maxWidth <= 0f || maxHeight <= 0f) return 0f to 0f
    val ratio = sanitizeVideoAspectRatio(videoAspectRatio)
    val boxRatio = maxWidth / maxHeight
    return if (boxRatio > ratio) {
        (maxHeight * ratio).coerceAtMost(maxWidth) to maxHeight
    } else {
        maxWidth to (maxWidth / ratio).coerceAtMost(maxHeight)
    }
}

/**
 * Hardware-accelerated video surface bound to ExoPlayer's `SurfaceView` (zero-copy overlay,
 * ideal for fullscreen) or `TextureView` (clipped safely inside rounded/animated containers).
 */
@Composable
fun YtmVideoSurface(
    player: Player?,
    aspectRatio: Float,
    modifier: Modifier = Modifier,
    cornerShape: Shape = YtmTokens.CoverShape,
    isFullscreen: Boolean = false,
    useSurfaceView: Boolean = isFullscreen,
    qualityLabel: String? = null,
    onClickQuality: (() -> Unit)? = null,
    onToggleFullscreen: (() -> Unit)? = null,
) {
    var surfaceViewRef by remember { mutableStateOf<SurfaceView?>(null) }
    var textureViewRef by remember { mutableStateOf<TextureView?>(null) }

    DisposableEffect(player, useSurfaceView, surfaceViewRef, textureViewRef) {
        val sv = surfaceViewRef
        val tv = textureViewRef
        if (player != null) {
            if (useSurfaceView && sv != null) {
                player.setVideoSurfaceView(sv)
            } else if (!useSurfaceView && tv != null) {
                player.setVideoTextureView(tv)
            }
        }
        onDispose {
            if (player != null) {
                if (useSurfaceView && sv != null) {
                    player.clearVideoSurfaceView(sv)
                } else if (!useSurfaceView && tv != null) {
                    player.clearVideoTextureView(tv)
                }
            }
        }
    }

    BoxWithConstraints(
        modifier = modifier.clipToBounds(),
        contentAlignment = Alignment.Center,
    ) {
        val safeRatio = sanitizeVideoAspectRatio(aspectRatio)
        val maxW = maxWidth.value
        val maxH = if (constraints.hasBoundedHeight) maxHeight.value else maxW / safeRatio
        val (fitW, fitH) = computeContainedVideoSize(maxW, maxH, safeRatio)

        Box(
            modifier = Modifier
                .size(fitW.dp, fitH.dp)
                .clip(cornerShape)
                .clipToBounds()
                .background(Color.Black),
            contentAlignment = Alignment.Center,
        ) {
            if (useSurfaceView) {
                AndroidView(
                    factory = { ctx ->
                        SurfaceView(ctx).also { sv -> surfaceViewRef = sv }
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                AndroidView(
                    factory = { ctx ->
                        TextureView(ctx).also { tv -> textureViewRef = tv }
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
            if (qualityLabel != null && onClickQuality != null) {
                Row(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .padding(10.dp)
                        .clip(RoundedCornerShape(999.dp))
                        .background(Color(0xA6000000))
                        .border(1.dp, YtmTokens.GlassBorder, RoundedCornerShape(999.dp))
                        .clickable(onClick = onClickQuality)
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.HighQuality,
                        contentDescription = "Video quality",
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                    Text(
                        text = qualityLabel,
                        style = MaterialTheme.typography.labelSmall.copy(
                            color = Color.White,
                            fontWeight = FontWeight.SemiBold,
                        ),
                    )
                }
            }
            if (onToggleFullscreen != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(10.dp)
                        .clip(CircleShape)
                        .background(Color(0xA6000000))
                        .border(1.dp, YtmTokens.GlassBorder, CircleShape)
                        .clickable(onClick = onToggleFullscreen)
                        .padding(8.dp),
                ) {
                    Icon(
                        imageVector = if (isFullscreen) Icons.Rounded.FullscreenExit else Icons.Rounded.Fullscreen,
                        contentDescription = if (isFullscreen) "Exit fullscreen" else "Fullscreen video",
                        tint = Color.White,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }
}

internal fun shouldStackFullscreenTopHud(widthDp: Float): Boolean = widthDp < 600f

/**
 * Full-screen video player overlay with tap-to-toggle transport HUD, Quality selector, and Song/Video switcher.
 */
@Composable
fun YtmFullscreenVideoOverlay(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    KeepScreenOnEffect(enabled = true)
    var showHud by remember { mutableStateOf(true) }
    var showQualityDialog by remember { mutableStateOf(false) }
    val track = playback.currentTrack
    val qualityLabel = formatVideoQualityLabel(playback.preferredVideoQuality, playback.currentVideoHeight)

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black)
            .pointerInput(Unit) {
                detectTapGestures { showHud = !showHud }
            }
            .pointerInput(Unit) {
                detectVerticalDragGestures { change, _ -> change.consume() }
            },
        contentAlignment = Alignment.Center,
    ) {
        val stackTopHud = shouldStackFullscreenTopHud(maxWidth.value)

        YtmVideoSurface(
            player = vm.player.getVideoPlayer(),
            aspectRatio = playback.videoAspectRatio,
            cornerShape = RoundedCornerShape(0.dp),
            isFullscreen = true,
            modifier = Modifier.fillMaxSize(),
        )

        if (showHud) {
            Column(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .fillMaxWidth()
                    .background(Color(0x99000000))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) {}
                    .windowInsetsPadding(
                        WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal),
                    )
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                if (stackTopHud) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FullscreenTrackTitle(
                            title = track?.title.orEmpty(),
                            artists = track?.artists.orEmpty(),
                            modifier = Modifier.weight(1f),
                        )
                        if (track != null) {
                            FullscreenLikeButton(
                                liked = track.liked,
                                accent = accent,
                                onClick = vm.player::toggleCurrentLike,
                            )
                        }
                        IconButton(onClick = onDismiss) {
                            Icon(
                                imageVector = Icons.Rounded.FullscreenExit,
                                contentDescription = "Exit fullscreen",
                                tint = Color.White,
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FullscreenQualityChip(
                            label = qualityLabel,
                            onClick = { showQualityDialog = true },
                        )
                        if (playback.canSwitchSource) {
                            YtmSourceTogglePill(
                                mode = playback.sourceMode,
                                loading = playback.videoSwitching,
                                accent = accent,
                                onSelect = { mode ->
                                    vm.player.setSourceMode(mode)
                                    if (mode == MediaSourceMode.Song) onDismiss()
                                },
                            )
                        }
                    }
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FullscreenTrackTitle(
                            title = track?.title.orEmpty(),
                            artists = track?.artists.orEmpty(),
                            modifier = Modifier.weight(1f),
                        )
                        if (track != null) {
                            FullscreenLikeButton(
                                liked = track.liked,
                                accent = accent,
                                onClick = vm.player::toggleCurrentLike,
                            )
                        }
                        FullscreenQualityChip(
                            label = qualityLabel,
                            onClick = { showQualityDialog = true },
                        )
                        if (playback.canSwitchSource) {
                            YtmSourceTogglePill(
                                mode = playback.sourceMode,
                                loading = playback.videoSwitching,
                                accent = accent,
                                onSelect = { mode ->
                                    vm.player.setSourceMode(mode)
                                    if (mode == MediaSourceMode.Song) onDismiss()
                                },
                            )
                        }
                        IconButton(onClick = onDismiss) {
                            Icon(
                                imageVector = Icons.Rounded.FullscreenExit,
                                contentDescription = "Exit fullscreen",
                                tint = Color.White,
                            )
                        }
                    }
                }
            }

            Column(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .background(Color(0xAA000000))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) {}
                    .windowInsetsPadding(
                        WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal),
                    )
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                FullscreenProgressBar(
                    vm = vm,
                    playback = playback,
                    accent = accent,
                )
            }
        }

        if (showQualityDialog) {
            YtmVideoQualityDialog(
                selectedQuality = playback.preferredVideoQuality,
                currentHeight = playback.currentVideoHeight,
                availableHeights = playback.availableVideoHeights,
                accent = accent,
                onSelect = vm.player::setVideoQuality,
                onDismiss = { showQualityDialog = false },
            )
        }
    }
}

@Composable
private fun FullscreenTrackTitle(
    title: String,
    artists: String,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = Color.White,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = artists,
            style = MaterialTheme.typography.bodySmall,
            color = Color.White.copy(alpha = 0.72f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun FullscreenLikeButton(
    liked: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    IconButton(onClick = onClick, modifier = Modifier.size(40.dp)) {
        Icon(
            imageVector = if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
            contentDescription = "Like",
            tint = if (liked) accent else Color.White.copy(alpha = 0.78f),
            modifier = Modifier.size(22.dp),
        )
    }
}

@Composable
private fun FullscreenQualityChip(
    label: String,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .background(YtmTokens.GlassBar)
            .border(1.dp, YtmTokens.GlassBorder, RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(Icons.Rounded.HighQuality, contentDescription = "Quality", tint = Color.White, modifier = Modifier.size(16.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(color = Color.White, fontWeight = FontWeight.SemiBold),
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
fun ScopedKaraokeLyricsView(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    isTvMode: Boolean,
    modifier: Modifier = Modifier,
) {
    // The player publishes a position tick every ~33ms. Collecting it raw here
    // recomposes this whole screen (and the lyrics tree) at ~30fps even though
    // KaraokeLyricsView already quantizes its own clock on TV. Quantize the
    // flow itself so no frame above the list is scheduled for an unchanged step.
    val positionFlow = remember(isTvMode, vm) {
        if (isTvMode) {
            vm.positionMs
                .map { (it / TV_POSITION_STEP_MS) * TV_POSITION_STEP_MS }
                .distinctUntilChanged()
        } else {
            vm.positionMs
        }
    }
    val rawPositionMs by positionFlow.collectAsStateWithLifecycle(initialValue = 0L)
    // The lyrics are on screen: don't wait out the rapid-skip settle delay (#954).
    LaunchedEffect(playback.currentTrack?.id) {
        vm.player.ensureLyricsNow()
    }
    KaraokeLyricsView(
        lyrics = playback.lyrics,
        loading = playback.lyricsLoading,
        positionMs = playback.lyricsPositionFor(rawPositionMs),
        accent = accent,
        isTvMode = isTvMode,
        onSeekMs = vm.player::seekTo,
        modifier = modifier,
    )
}

/**
 * Follow state for the Up Next lists (Phone pager, TV panel, Car panel).
 *
 * The list opens on the playing song instead of the top of the queue, and the
 * playing song stays in view as playback advances. A hand scroll through the
 * queue (touch or wheel) stops the following until [jumpToCurrent] is tapped, so
 * browsing or removing songs is not yanked away on the next track change;
 * re-entering Up Next resumes it. This mirrors the desktop queue, which
 * re-centers on the current song whenever it changes.
 */
class UpNextListController internal constructor(
    val listState: LazyListState,
) {
    /** Whether the list still follows the playing song (see the class note). */
    var followingCurrent by mutableStateOf(true)
        private set

    /** The playing index [currentVisible] is reported for; set by the remember hook. */
    internal var trackedCurrentIndex by mutableIntStateOf(-1)

    internal var hasPositioned by mutableStateOf(false)
        private set

    internal var jumpRequest by mutableIntStateOf(0)
        private set

    /** Whether the playing song is on screen right now. */
    val currentVisible: Boolean by derivedStateOf {
        isUpNextIndexVisible(
            visibleIndices = listState.layoutInfo.visibleItemsInfo.map { it.index },
            currentIndex = trackedCurrentIndex,
        )
    }

    /**
     * Attach to the list with `Modifier.nestedScroll(...)`: any hand scroll marks
     * the queue as being browsed, so the following stops (see [followingCurrent]).
     * The TV list does not attach it — D-pad navigation should keep following.
     */
    val userScrollConnection = object : NestedScrollConnection {
        override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
            if (source == NestedScrollSource.UserInput && available.y != 0f) {
                followingCurrent = false
            }
            return Offset.Zero
        }
    }

    /** Resume following and scroll back to the playing song. */
    fun jumpToCurrent() {
        followingCurrent = true
        jumpRequest++
    }

    internal fun onUserDragStart() {
        followingCurrent = false
    }

    internal fun resetFollowing() {
        followingCurrent = true
        hasPositioned = false
    }

    internal fun markPositioned() {
        hasPositioned = true
    }
}

/**
 * Owns the [LazyListState] for an Up Next list and keeps it on the playing song
 * (see [UpNextListController]). `visible` is whether Up Next is the page or
 * panel on screen: becoming visible re-centers on the playing song, so a list
 * composed off-screen (the Phone pager pre-composes its pages) still lands on
 * the song playing when the listener actually gets there.
 */
@Composable
fun rememberUpNextListController(
    currentIndex: Int,
    currentTrackId: String?,
    queueSize: Int,
    visible: Boolean,
): UpNextListController {
    // Start on the playing song rather than the top of the queue, so the first
    // frame is already in place; the effect below corrects for anything that
    // moved while this list was composed off-screen.
    val listState = rememberLazyListState(
        initialFirstVisibleItemIndex = upNextInitialIndex(currentIndex, queueSize),
    )
    val controller = remember(listState) { UpNextListController(listState) }
    SideEffect { controller.trackedCurrentIndex = currentIndex }

    // Re-entering Up Next re-centers on the playing song and resumes following,
    // even if the list was scrolled away from it last time.
    LaunchedEffect(visible) {
        if (visible) controller.resetFollowing()
    }

    // A hand drag through the queue stops the following. Programmatic scrolls
    // and TV D-pad focus scrolling emit no drag interaction, so the TV list
    // keeps following the playing song.
    LaunchedEffect(listState.interactionSource) {
        listState.interactionSource.interactions.collect { interaction ->
            if (interaction is DragInteraction.Start) controller.onUserDragStart()
        }
    }

    LaunchedEffect(
        visible,
        currentIndex,
        currentTrackId,
        queueSize,
        controller.followingCurrent,
        controller.hasPositioned,
        controller.jumpRequest,
    ) {
        if (!visible || !controller.followingCurrent) return@LaunchedEffect
        if (currentIndex !in 0 until queueSize) return@LaunchedEffect
        val visibleIndices = listState.layoutInfo.visibleItemsInfo.map { it.index }
        if (controller.hasPositioned && isUpNextIndexVisible(visibleIndices, currentIndex)) {
            return@LaunchedEffect
        }
        // First placement and long jumps land instantly; following playback to
        // the next song animates the short hop instead of jumping rows.
        val animate = controller.hasPositioned && upNextShouldAnimateScroll(
            currentIndex = currentIndex,
            firstVisibleIndex = listState.firstVisibleItemIndex,
            visibleItemCount = visibleIndices.size,
        )
        if (animate) {
            listState.animateScrollToItem(currentIndex)
        } else {
            listState.scrollToItem(currentIndex)
        }
        // A jump to an item that was not laid out yet is estimated from the
        // measured items and can land a few rows short of it, and repeating
        // scrollToItem only repeats the same estimate. Instead correct with
        // an exact pixel scroll: the laid-out target's offset says precisely
        // how far it is from the top of the viewport (bounded loops: near
        // the end of the queue the target can never become first, as the
        // scroll position clamps at the last screenful).
        for (attempt in 0 until 4) {
            if (listState.firstVisibleItemIndex == currentIndex) break
            val infos = listState.layoutInfo.visibleItemsInfo
            val firstInfo = infos.firstOrNull() ?: break
            val topOffset = firstInfo.offset + listState.firstVisibleItemScrollOffset
            val targetInfo = infos.firstOrNull { it.index == currentIndex }
            val deltaPx = if (targetInfo != null) {
                targetInfo.offset - topOffset
            } else {
                // Overshot (target above the viewport) or not laid out yet:
                // estimate from the laid-out items' average step.
                val lastInfo = infos.last()
                val step = if (infos.size > 1 && lastInfo.index > firstInfo.index) {
                    (lastInfo.offset - firstInfo.offset) / (lastInfo.index - firstInfo.index)
                } else {
                    lastInfo.size
                }
                (currentIndex - firstInfo.index) * step - listState.firstVisibleItemScrollOffset
            }
            if (deltaPx == 0) break
            val consumed = if (animate) {
                listState.animateScrollBy(deltaPx.toFloat())
            } else {
                listState.scrollBy(deltaPx.toFloat())
            }
            if (kotlin.math.abs(consumed) < 1f) break
        }
        controller.markPositioned()
    }
    return controller
}

internal fun upNextInitialIndex(currentIndex: Int, queueSize: Int): Int =
    if (queueSize <= 0) 0 else currentIndex.coerceIn(0, queueSize - 1)

internal fun isUpNextIndexVisible(visibleIndices: List<Int>, currentIndex: Int): Boolean =
    currentIndex >= 0 && visibleIndices.contains(currentIndex)

internal fun upNextShouldAnimateScroll(
    currentIndex: Int,
    firstVisibleIndex: Int,
    visibleItemCount: Int,
): Boolean {
    if (currentIndex < 0 || visibleItemCount <= 0) return false
    return abs(currentIndex - firstVisibleIndex) <= visibleItemCount
}

/**
 * "Jump to current" pill for a scrolled-away Up Next list (Phone and Car, where
 * the listener browses by touch). Mirrors the lyrics "Sync lyrics" pill.
 */
@Composable
fun UpNextJumpToCurrentButton(
    visible: Boolean,
    accent: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    AnimatedVisibility(
        visible = visible,
        enter = fadeIn(tween(180)),
        exit = fadeOut(tween(180)),
        modifier = modifier,
    ) {
        Text(
            text = "Jump to current",
            style = MaterialTheme.typography.labelMedium.copy(
                color = YtmTokens.Text,
                fontWeight = FontWeight.SemiBold,
            ),
            modifier = Modifier
                .clip(RoundedCornerShape(20.dp))
                .background(YtmTokens.GlassPanel)
                .border(1.dp, accent.copy(alpha = 0.6f), RoundedCornerShape(20.dp))
                .clickable(onClick = onClick)
                .padding(horizontal = 16.dp, vertical = 8.dp),
        )
    }
}

/**
 * Hand a rendered playlist export (desktop #882) to the user's apps: the share sheet
 * where one exists, the clipboard where it doesn't (e.g. a TV with no handler).
 */
fun sharePlaylistExport(context: Context, export: FfiPlaylistExport) {
    val fileName = "${export.title}.${export.extension}"
    val mime = if (export.extension == "csv") "text/csv" else "application/json"
    val send = Intent(Intent.ACTION_SEND).apply {
        type = mime
        putExtra(Intent.EXTRA_SUBJECT, fileName)
        putExtra(Intent.EXTRA_TEXT, export.contents)
    }
    // A TV may "resolve" ACTION_SEND only to its framework stub, which just says there
    // is no app for this: that is no handler. The clipboard still hands the export over.
    @Suppress("DEPRECATION")
    val handlers = context.packageManager.queryIntentActivities(send, 0)
        .filter { it.activityInfo.packageName != "com.android.tv.frameworkpackagestubs" }
    val shared = handlers.isNotEmpty() && runCatching {
        context.startActivity(Intent.createChooser(send, "Export playlist").apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        })
    }.isSuccess
    if (!shared) {
        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText(fileName, export.contents))
        Toast.makeText(context, "Export copied to clipboard", Toast.LENGTH_LONG).show()
    }
}

/** Pick a playlist export's format (desktop #882): CSV for a spreadsheet, JSON for data. */
@Composable
fun YtmExportDialog(
    title: String,
    onSelect: (csv: Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF515121A))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = "Export playlist",
                style = MaterialTheme.typography.titleMedium,
                color = YtmTokens.Text,
                fontWeight = FontWeight.Bold,
            )
            Text(
                text = title,
                style = MaterialTheme.typography.bodySmall,
                color = YtmTokens.TextDim,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(4.dp))
            for ((label, csv) in listOf("Export as CSV" to true, "Export as JSON" to false)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(YtmTokens.CardShape)
                        .background(Color.White.copy(alpha = 0.05f))
                        .clickable { onSelect(csv) }
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.bodyMedium,
                        color = YtmTokens.Text,
                    )
                }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(YtmTokens.CardShape)
                    .clickable { onDismiss() }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Cancel",
                    style = MaterialTheme.typography.bodyMedium,
                    color = YtmTokens.TextDim,
                )
            }
        }
    }
}

/** TV karaoke clock granularity: 50ms keeps the highlight smooth without a 30fps tree. */
private const val TV_POSITION_STEP_MS = 50L

@Composable
private fun FullscreenProgressBar(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
) {
    val positionMs by vm.positionMs.collectAsStateWithLifecycle()
    val dur = playback.durationMs.coerceAtLeast(1L).toFloat()
    Slider(
        value = (positionMs.toFloat() / dur).coerceIn(0f, 1f),
        onValueChange = { frac -> vm.player.seekTo((frac * dur).toLong()) },
        colors = SliderDefaults.colors(thumbColor = accent, activeTrackColor = accent),
        modifier = Modifier.fillMaxWidth(),
    )
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = formatDurationMs(positionMs),
            style = MaterialTheme.typography.labelMedium,
            color = Color.White.copy(alpha = 0.85f),
            maxLines = 1,
        )
        Text(
            text = formatDurationMs(playback.durationMs),
            style = MaterialTheme.typography.labelMedium,
            color = Color.White.copy(alpha = 0.85f),
            maxLines = 1,
        )
    }
    Spacer(modifier = Modifier.height(6.dp))
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .widthIn(max = 520.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = vm.player::toggleShuffle, modifier = Modifier.size(38.dp)) {
            Icon(
                imageVector = Icons.Rounded.Shuffle,
                contentDescription = "Shuffle",
                tint = if (playback.shuffle) accent else Color.White.copy(alpha = 0.72f),
                modifier = Modifier.size(20.dp),
            )
        }
        IconButton(onClick = vm.player::skipPrevious, modifier = Modifier.size(42.dp)) {
            Icon(
                imageVector = Icons.Rounded.SkipPrevious,
                contentDescription = "Previous",
                tint = Color.White,
                modifier = Modifier.size(28.dp),
            )
        }
        IconButton(onClick = { vm.player.seekBy(-10_000L) }, modifier = Modifier.size(40.dp)) {
            Icon(
                imageVector = Icons.Rounded.Replay10,
                contentDescription = "Rewind 10 seconds",
                tint = Color.White,
                modifier = Modifier.size(24.dp),
            )
        }
        IconButton(
            onClick = vm.player::togglePlayPause,
            modifier = Modifier
                .size(50.dp)
                .clip(CircleShape)
                .background(Color.White),
        ) {
            Icon(
                imageVector = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                contentDescription = "Play/Pause",
                tint = Color.Black,
                modifier = Modifier.size(30.dp),
            )
        }
        IconButton(onClick = { vm.player.seekBy(10_000L) }, modifier = Modifier.size(40.dp)) {
            Icon(
                imageVector = Icons.Rounded.Forward10,
                contentDescription = "Forward 10 seconds",
                tint = Color.White,
                modifier = Modifier.size(24.dp),
            )
        }
        IconButton(onClick = vm.player::skipNext, modifier = Modifier.size(42.dp)) {
            Icon(
                imageVector = Icons.Rounded.SkipNext,
                contentDescription = "Next",
                tint = Color.White,
                modifier = Modifier.size(28.dp),
            )
        }
        IconButton(onClick = vm.player::cycleRepeatMode, modifier = Modifier.size(38.dp)) {
            val icon = if (playback.repeatMode == RepeatMode.One) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat
            Icon(
                imageVector = icon,
                contentDescription = "Repeat",
                tint = if (playback.repeatMode != RepeatMode.Off) accent else Color.White.copy(alpha = 0.72f),
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

/**
 * The "recognize song" card: it listens, says it is asking Shazam, then shows the song with
 * Play and Add to queue. The microphone is captured by the view model, so this only draws
 * [state].
 */
@Composable
fun YtmRecognizeSongDialog(
    state: RecognizeState,
    playback: PlaybackState,
    accent: Color,
    onDismiss: () -> Unit,
    onPlay: (FfiTrack) -> Unit,
    onQueue: (FfiTrack) -> Unit,
    onSearch: (String) -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        val phase by rememberInfiniteTransition(label = "recognize").animateFloat(
            initialValue = 0f,
            targetValue = (Math.PI * 2).toFloat(),
            animationSpec = infiniteRepeatable(tween(durationMillis = 1300, easing = LinearEasing)),
            label = "recognize-phase",
        )
        val found = state as? RecognizeState.Found
        val track = found?.track
        val busy = state is RecognizeState.Listening || state is RecognizeState.Identifying
        val failed = state is RecognizeState.Failed || state is RecognizeState.NoMatch
        val title = when (state) {
            is RecognizeState.Found -> state.track.title
            is RecognizeState.Unsure -> state.title
            is RecognizeState.Listening -> stringResource(if (state.hearing) R.string.recognize_listening else R.string.recognize_waiting)
            RecognizeState.Identifying -> stringResource(R.string.recognize_identifying)
            RecognizeState.NothingHeard -> stringResource(R.string.recognize_nothing_heard)
            RecognizeState.NoMatch -> stringResource(R.string.recognize_no_match)
            is RecognizeState.Failed -> stringResource(R.string.recognize_failed)
            RecognizeState.Hidden -> return@Dialog
        }
        val line = when (state) {
            is RecognizeState.Found -> state.track.artists
            is RecognizeState.Unsure -> listOf(state.artist, stringResource(R.string.recognize_unsure_line)).filter { it.isNotBlank() }.joinToString(" · ")
            is RecognizeState.Listening -> stringResource(if (state.hearing) R.string.recognize_listening_line else R.string.recognize_waiting_line)
            RecognizeState.Identifying -> stringResource(R.string.recognize_identifying_line)
            RecognizeState.NothingHeard -> stringResource(R.string.recognize_nothing_heard_line)
            RecognizeState.NoMatch -> stringResource(R.string.recognize_no_match_line)
            is RecognizeState.Failed -> state.message
            RecognizeState.Hidden -> ""
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .widthIn(max = 420.dp)
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF515121A))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (track != null && track.thumbUrl != null) {
                    AsyncImage(
                        model = track.thumbUrl,
                        contentDescription = track.title,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .size(54.dp)
                            .clip(YtmTokens.CoverShape)
                            .background(YtmTokens.GlassBar),
                    )
                } else {
                    Box(
                        modifier = Modifier
                            .size(54.dp)
                            .clip(CircleShape)
                            .background(accent.copy(alpha = if (busy) 0.22f else 0.12f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (state is RecognizeState.Identifying) {
                            CircularProgressIndicator(color = accent, strokeWidth = 2.dp, modifier = Modifier.size(24.dp))
                        } else {
                            Icon(
                                imageVector = if (failed) Icons.Rounded.Close else Icons.Rounded.Headphones,
                                contentDescription = null,
                                tint = if (failed) YtmTokens.TextDim else accent,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        color = YtmTokens.Text,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = line,
                        style = MaterialTheme.typography.bodySmall,
                        color = YtmTokens.TextDim,
                        maxLines = if (track != null) 2 else 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(34.dp)) {
                    Icon(Icons.Rounded.Close, contentDescription = stringResource(if (busy) R.string.recognize_cancel else R.string.recognize_dismiss), tint = YtmTokens.TextDim, modifier = Modifier.size(18.dp))
                }
            }

            if (state is RecognizeState.Listening) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(24.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    verticalAlignment = Alignment.Bottom,
                ) {
                    repeat(24) { i ->
                        val wave = 0.35f + 0.65f * abs(sin(phase + i * 0.6f))
                        val height = 3f + 20f * state.level * if (state.hearing) wave else 0f
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(height.dp)
                                .clip(RoundedCornerShape(2.dp))
                                .background(if (state.hearing) accent else YtmTokens.GlassBorder),
                        )
                    }
                }
            }

            when (state) {
                is RecognizeState.Found -> {
                    val current = state.isCurrentSong(playback)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (!current) {
                            Button(
                                onClick = { onPlay(state.track) },
                                colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = Color.Black),
                            ) {
                                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(stringResource(R.string.recognize_play))
                            }
                        }
                        Button(
                            onClick = { onQueue(state.track) },
                            colors = ButtonDefaults.buttonColors(containerColor = Color.White.copy(alpha = 0.08f), contentColor = YtmTokens.Text),
                        ) {
                            Icon(Icons.Rounded.PlaylistAdd, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(stringResource(R.string.recognize_queue))
                        }
                        Button(
                            onClick = { onSearch("${state.track.title} ${state.track.artists}".trim()) },
                            colors = ButtonDefaults.buttonColors(containerColor = Color.White.copy(alpha = 0.08f), contentColor = YtmTokens.Text),
                        ) {
                            Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(18.dp))
                        }
                    }
                }
                is RecognizeState.Unsure -> {
                    Button(
                        onClick = { onSearch("${state.title} ${state.artist}".trim()) },
                        colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = Color.Black),
                    ) {
                        Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(stringResource(R.string.recognize_search))
                    }
                }
                else -> {
                    Button(
                        onClick = onDismiss,
                        colors = ButtonDefaults.buttonColors(containerColor = Color.White.copy(alpha = 0.08f), contentColor = YtmTokens.Text),
                    ) {
                        Text(stringResource(if (busy) R.string.recognize_cancel else R.string.recognize_dismiss))
                    }
                }
            }
        }
    }
}
