package com.ytmrs.android.ui.car

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil.compose.AsyncImage
import com.ytmrs.android.R
import com.ytmrs.android.media.PlaybackState
import com.ytmrs.android.media.RepeatMode
import com.ytmrs.android.ui.AppRoute
import com.ytmrs.android.ui.DeviceDisplayProfile
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.UiState
import com.ytmrs.android.ui.components.KaraokeLyricsView
import com.ytmrs.android.ui.components.KeepScreenOnEffect
import com.ytmrs.android.ui.components.ScopedKaraokeLyricsView
import com.ytmrs.android.ui.components.UpNextJumpToCurrentButton
import com.ytmrs.android.ui.components.YtmAppBrandRow
import com.ytmrs.android.ui.components.YtmAppLogo
import com.ytmrs.android.ui.components.YtmSearchPill
import com.ytmrs.android.ui.components.YtmSeekTimelineStrip
import com.ytmrs.android.ui.components.YtmSideMenuContent
import com.ytmrs.android.ui.components.YtmSourceTogglePill
import com.ytmrs.android.ui.components.YtmTrackActionSheet
import com.ytmrs.android.ui.components.YtmVideoQualityDialog
import com.ytmrs.android.ui.components.YtmVideoSurface
import com.ytmrs.android.ui.components.formatDurationMs
import com.ytmrs.android.ui.components.formatVideoQualityLabel
import com.ytmrs.android.ui.components.rememberUpNextListController
import com.ytmrs.android.ui.screens.SharedRouteContent
import com.ytmrs.android.ui.theme.YtmTokens
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * Android Car Box / Head Unit UI preserving desktop `ytm-rs` chrome:
 * - Left glass sidebar (auto-collapses to 72dp rail on ultra-wide short displays like 1280x480)
 * - Top pill search bar + navigation
 * - Floating glass bottom player bar with driving-safe >=52dp hit targets
 * - Side-by-side Now Playing overlay (Cover + controls left, Karaoke Lyrics / Queue right)
 */
@Composable
fun CarBoxApp(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    profile: DeviceDisplayProfile,
    accent: Color,
    onRequestSignIn: () -> Unit,
    onRequestVoiceSearch: (() -> Unit)? = null,
    onRequestRecognizeSong: (() -> Unit)? = null,
) {
    var railCollapsed by remember(profile.isUltraWideShort) { mutableStateOf(profile.isUltraWideShort) }
    val sidebarW by animateDpAsState(
        targetValue = if (railCollapsed) 72.dp else 216.dp,
        animationSpec = tween(220),
        label = "carSidebarW",
    )
    val glassAlpha = if (ui.highContrastCarMode) 0.84f else 0.56f
    val sidebarBg = Color(0xFF14101A).copy(alpha = if (ui.highContrastCarMode) 0.88f else 0.50f)
    val barBg = Color(0xFF18141E).copy(alpha = glassAlpha)
    val barHeight = if (profile.isUltraWideShort) 68.dp else 76.dp

    Box(
        modifier = Modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        Row(modifier = Modifier.fillMaxSize()) {
            // Left glass sidebar (desktop ytm-rs style). Auto-hidden in full-screen
            // Now Playing; the player header's menu button brings it back as a drawer.
            if (!ui.nowPlayingOpen) Column(
                modifier = Modifier
                    .width(sidebarW)
                    .fillMaxHeight()
                    .background(sidebarBg)
                    .border(width = 1.dp, color = YtmTokens.GlassBorder)
                    .padding(horizontal = 10.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .clip(YtmTokens.CardShape)
                        .clickable { railCollapsed = !railCollapsed }
                        .padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (railCollapsed) {
                        Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                            YtmAppLogo(size = 36.dp)
                        }
                    } else {
                        YtmAppBrandRow()
                    }
                }

                Spacer(modifier = Modifier.height(4.dp))

                CarNavItem(
                    icon = Icons.Rounded.Home,
                    label = "Home",
                    selected = ui.currentRoute == AppRoute.Home,
                    collapsed = railCollapsed,
                    accent = accent,
                    onClick = { vm.navigateTop(AppRoute.Home) },
                )
                CarNavItem(
                    icon = Icons.Rounded.Explore,
                    label = "Explore",
                    selected = ui.currentRoute == AppRoute.Explore,
                    collapsed = railCollapsed,
                    accent = accent,
                    onClick = { vm.navigateTop(AppRoute.Explore) },
                )
                CarNavItem(
                    icon = Icons.Rounded.LibraryMusic,
                    label = "Library",
                    selected = ui.currentRoute == AppRoute.Library,
                    collapsed = railCollapsed,
                    accent = accent,
                    onClick = { vm.navigateTop(AppRoute.Library) },
                )
                CarNavItem(
                    icon = Icons.Rounded.Search,
                    label = "Search",
                    selected = ui.currentRoute == AppRoute.Search,
                    collapsed = railCollapsed,
                    accent = accent,
                    onClick = { vm.navigateTop(AppRoute.Search) },
                )

                Spacer(modifier = Modifier.weight(1f))

                CarNavItem(
                    icon = Icons.Rounded.Settings,
                    label = if (ui.account.signedIn) ui.account.name else "Settings",
                    selected = ui.currentRoute == AppRoute.Settings,
                    collapsed = railCollapsed,
                    accent = accent,
                    onClick = { vm.navigateTop(AppRoute.Settings) },
                )
            }

            // Main content + top bar + floating bottom player bar
            Box(modifier = Modifier.weight(1f).fillMaxHeight()) {
                Column(modifier = Modifier.fillMaxSize()) {
                    // Top bar
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = if (profile.isUltraWideShort) 8.dp else 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (ui.canGoBack) {
                            IconButton(
                                onClick = { vm.popBack() },
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(CircleShape)
                                    .background(barBg),
                            ) {
                                Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = YtmTokens.Text)
                            }
                        }

                        YtmSearchPill(
                            query = ui.searchQuery,
                            onQueryChange = {
                                vm.updateSearchQuery(it)
                                if (ui.currentRoute != AppRoute.Search && it.isNotEmpty()) {
                                    vm.navigateTop(AppRoute.Search)
                                }
                            },
                            onSubmit = {
                                if (ui.currentRoute != AppRoute.Search) {
                                    vm.navigateTop(AppRoute.Search)
                                }
                                vm.submitSearch()
                            },
                            accent = accent,
                            onFocusChanged = { focused ->
                                vm.setSearchFocused(focused)
                                if (focused && ui.currentRoute != AppRoute.Search) {
                                    vm.navigateTop(AppRoute.Search)
                                }
                            },
                            onRequestVoiceSearch = onRequestVoiceSearch,
                            onRequestRecognizeSong = onRequestRecognizeSong,
                            modifier = Modifier.weight(1f),
                        )

                        if (onRequestRecognizeSong != null) {
                            IconButton(
                                onClick = onRequestRecognizeSong,
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(CircleShape)
                                    .background(barBg),
                            ) {
                                Icon(
                                    Icons.Rounded.Headphones,
                                    contentDescription = stringResource(R.string.recognize_song_label),
                                    tint = YtmTokens.Text,
                                )
                            }
                        }

                        IconButton(
                            onClick = { vm.setHighContrastCarMode(!ui.highContrastCarMode) },
                            modifier = Modifier
                                .size(48.dp)
                                .clip(CircleShape)
                                .background(if (ui.highContrastCarMode) accent.copy(alpha = 0.25f) else barBg),
                        ) {
                            Icon(
                                Icons.Rounded.Contrast,
                                contentDescription = "High contrast",
                                tint = if (ui.highContrastCarMode) accent else YtmTokens.Text,
                            )
                        }

                        IconButton(
                            onClick = vm::refreshCurrent,
                            modifier = Modifier
                                .size(48.dp)
                                .clip(CircleShape)
                                .background(barBg),
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = "Refresh", tint = YtmTokens.Text)
                        }
                    }

                    SharedRouteContent(
                        vm = vm,
                        ui = ui,
                        playback = playback,
                        accent = accent,
                        cardWidth = if (profile.isUltraWideShort) 144.dp else 168.dp,
                        bottomPadding = if (playback.currentTrack != null) barHeight + 28.dp else 24.dp,
                        showInlineSearchBar = false,
                        isCarBox = true,
                        onRequestSignIn = onRequestSignIn,
                        onRequestRecognizeSong = onRequestRecognizeSong,
                        modifier = Modifier.weight(1f),
                    )
                }

                // Floating glass player bar (hidden in full-screen Now Playing,
                // whose sticky bar carries the timeline and transport instead)
                val currentTrack = playback.currentTrack
                if (currentTrack != null && !ui.nowPlayingOpen) {
                    CarFloatingPlayerBar(
                        track = currentTrack,
                        playback = playback,
                        positionMsFlow = vm.positionMs,
                        accent = accent,
                        barBg = barBg,
                        barHeight = barHeight,
                        nowPlayingOpen = ui.nowPlayingOpen,
                        onToggleNowPlaying = { vm.setNowPlayingOpen(!ui.nowPlayingOpen) },
                        onPrev = vm.player::skipPrevious,
                        onPlayPause = vm.player::togglePlayPause,
                        onNext = vm.player::skipNext,
                        onLike = vm.player::toggleCurrentLike,
                        onSeek = vm.player::seekTo,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                    )
                }
            }
        }

        // Gesture blocker + full-screen Now Playing at the root, so neither the
        // sidebar nor the main section underneath can be swiped/scrolled through.
        if (ui.nowPlayingOpen) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        detectVerticalDragGestures { change, _ -> change.consume() }
                    }
                    .pointerInput(Unit) {
                        detectHorizontalDragGestures { change, _ -> change.consume() }
                    }
                    .clickable(
                        interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                        indication = null,
                    ) {},
            )
        }

        androidx.compose.animation.AnimatedVisibility(
            visible = ui.nowPlayingOpen && playback.currentTrack != null,
            enter = slideInVertically(tween(260)) { it } + fadeIn(tween(220)),
            exit = slideOutVertically(tween(240)) { it } + fadeOut(tween(180)),
            modifier = Modifier.fillMaxSize(),
        ) {
            CarNowPlayingOverlay(
                vm = vm,
                playback = playback,
                accent = accent,
                isUltraWideShort = profile.isUltraWideShort,
                videoFullscreen = ui.videoFullscreen,
                onEnterVideoFullscreen = { vm.setVideoFullscreen(true) },
                onClose = { vm.setNowPlayingOpen(false) },
            )
        }

        val menuTrack = ui.actionTrack
        if (menuTrack != null) {
            YtmTrackActionSheet(
                track = menuTrack,
                accent = accent,
                onDismiss = vm::dismissTrackMenu,
                onPlayNow = { vm.playTracksAndOpenNowPlaying(listOf(menuTrack), 0) },
                onPlayNext = { vm.player.playNext(menuTrack) },
                onAddToQueue = { vm.player.addToQueue(menuTrack) },
                onStartRadio = { vm.startRadio(menuTrack) },
                onOpenAlbum = { id, title -> vm.pushRoute(AppRoute.Collection(id, true, title)) },
                onOpenArtist = { id, name -> vm.pushRoute(AppRoute.Artist(id, name)) },
            )
        }
    }
}

@Composable
private fun CarNavItem(
    icon: ImageVector,
    label: String,
    selected: Boolean,
    collapsed: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    val bg = if (selected) Color.White.copy(alpha = 0.12f) else Color.Transparent
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(50.dp)
            .clip(YtmTokens.CardShape)
            .background(bg)
            .clickable(onClick = onClick)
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
        if (!collapsed) {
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

@Composable
private fun CarFloatingPlayerBar(
    track: uniffi.ytm_android_ffi.FfiTrack,
    playback: PlaybackState,
    positionMsFlow: StateFlow<Long>,
    accent: Color,
    barBg: Color,
    barHeight: androidx.compose.ui.unit.Dp,
    nowPlayingOpen: Boolean,
    onToggleNowPlaying: () -> Unit,
    onPrev: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onLike: () -> Unit,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .height(barHeight)
            .clip(YtmTokens.PlayerBarShape)
            .background(barBg)
            .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PlayerBarShape)
            .clickable(onClick = onToggleNowPlaying),
    ) {
        // Seekable timeline along the top of the floating bar
        YtmSeekTimelineStrip(
            positionMsFlow = positionMsFlow,
            durationMs = playback.durationMs,
            accent = accent,
            onSeek = onSeek,
        )

        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AsyncImage(
                model = track.thumbUrl,
                contentDescription = track.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(50.dp)
                    .clip(YtmTokens.ThumbShape)
                    .background(YtmTokens.GlassPanel),
            )
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium.copy(fontSize = 15.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                CarFloatingTimestampText(
                    artists = track.artists,
                    positionMsFlow = positionMsFlow,
                    durationMs = playback.durationMs,
                )
            }

            IconButton(onClick = onLike, modifier = Modifier.size(52.dp)) {
                Icon(
                    imageVector = if (track.liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = "Like",
                    tint = if (track.liked) accent else YtmTokens.TextDim,
                )
            }
            IconButton(onClick = onPrev, modifier = Modifier.size(54.dp)) {
                Icon(Icons.Rounded.SkipPrevious, contentDescription = "Previous", tint = YtmTokens.Text, modifier = Modifier.size(30.dp))
            }
            IconButton(
                onClick = onPlayPause,
                modifier = Modifier
                    .size(54.dp)
                    .clip(CircleShape)
                    .background(YtmTokens.Text),
            ) {
                Icon(
                    imageVector = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = "Play/Pause",
                    tint = YtmTokens.Bg,
                    modifier = Modifier.size(30.dp),
                )
            }
            IconButton(onClick = onNext, modifier = Modifier.size(54.dp)) {
                Icon(Icons.Rounded.SkipNext, contentDescription = "Next", tint = YtmTokens.Text, modifier = Modifier.size(30.dp))
            }
            IconButton(onClick = onToggleNowPlaying, modifier = Modifier.size(50.dp)) {
                Icon(
                    imageVector = if (nowPlayingOpen) Icons.Rounded.KeyboardArrowDown else Icons.Rounded.KeyboardArrowUp,
                    contentDescription = "Expand",
                    tint = YtmTokens.TextDim,
                )
            }
        }
    }
}

@Composable
private fun CarNowPlayingOverlay(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    isUltraWideShort: Boolean,
    videoFullscreen: Boolean,
    onEnterVideoFullscreen: () -> Unit,
    onClose: () -> Unit,
) {
    val track = playback.currentTrack ?: return
    var rightTab by remember { mutableIntStateOf(0) } // 0 = Lyrics, 1 = Up Next
    var showQualityDialog by remember { mutableStateOf(false) }
    var dragTotal by remember { mutableFloatStateOf(0f) }
    val sheetOffset = remember { Animatable(0f) }
    val coroutineScope = rememberCoroutineScope()
    var sideMenuOpen by remember { mutableStateOf(false) }

    KeepScreenOnEffect(enabled = playback.isShowingVideo)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF14101B))
            .offset { IntOffset(0, sheetOffset.value.roundToInt()) }
            .pointerInput(Unit) {
                val threshold = 140.dp.toPx()
                detectVerticalDragGestures(
                    onDragStart = { dragTotal = 0f },
                    onVerticalDrag = { change, amount ->
                        dragTotal += amount
                        if (dragTotal > 0f) {
                            change.consume()
                            coroutineScope.launch { sheetOffset.snapTo(dragTotal) }
                        }
                    },
                    onDragEnd = {
                        if (dragTotal > threshold) {
                            onClose()
                        } else {
                            dragTotal = 0f
                            coroutineScope.launch { sheetOffset.animateTo(0f, spring()) }
                        }
                    },
                    onDragCancel = {
                        dragTotal = 0f
                        coroutineScope.launch { sheetOffset.animateTo(0f, spring()) }
                    },
                )
            },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 24.dp, vertical = 16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = { sideMenuOpen = true }, modifier = Modifier.size(48.dp)) {
                    Icon(Icons.Rounded.Menu, contentDescription = "Menu", tint = YtmTokens.Text)
                }
                Text(
                    text = "Now Playing",
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 1,
                )
                Spacer(modifier = Modifier.weight(1f))
                IconButton(onClick = onClose, modifier = Modifier.size(48.dp)) {
                    Icon(Icons.Rounded.KeyboardArrowDown, contentDescription = "Close Now Playing", tint = YtmTokens.Text)
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
        Row(
            modifier = Modifier.weight(1f),
            horizontalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            // Left column: cover or video + title + seek + driving-safe controls
            Column(
                modifier = Modifier
                    .weight(0.44f)
                    .fillMaxHeight(),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (playback.canSwitchSource) {
                    YtmSourceTogglePill(
                        mode = playback.sourceMode,
                        loading = playback.videoSwitching,
                        accent = accent,
                        onSelect = vm.player::setSourceMode,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                }
                val artSize = if (isUltraWideShort) 140.dp else 220.dp
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentAlignment = Alignment.Center,
                ) {
                    if (playback.isShowingVideo && !videoFullscreen) {
                        YtmVideoSurface(
                            player = vm.player.getVideoPlayer(),
                            aspectRatio = playback.videoAspectRatio,
                            useSurfaceView = false,
                            qualityLabel = formatVideoQualityLabel(playback.preferredVideoQuality, playback.currentVideoHeight),
                            onClickQuality = { showQualityDialog = true },
                            onToggleFullscreen = onEnterVideoFullscreen,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        BoxWithConstraints(
                            modifier = Modifier.fillMaxSize(),
                            contentAlignment = Alignment.Center,
                        ) {
                            val coverSide = minOf(maxWidth, maxHeight, artSize)
                            AsyncImage(
                                model = track.thumbUrl,
                                contentDescription = track.title,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier
                                    .size(coverSide)
                                    .clip(YtmTokens.CoverShape)
                                    .background(YtmTokens.GlassPanel),
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(12.dp))
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleLarge,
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

            // Right column: Karaoke Lyrics / Up Next toggle
            Column(
                modifier = Modifier
                    .weight(0.56f)
                    .fillMaxHeight(),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("Lyrics", "Up Next").forEachIndexed { idx, label ->
                            val sel = rightTab == idx
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(18.dp))
                                    .background(if (sel) YtmTokens.Text else YtmTokens.GlassBar)
                                    .clickable { rightTab = idx }
                                    .padding(horizontal = 16.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = label,
                                    style = MaterialTheme.typography.bodyMedium.copy(
                                        color = if (sel) YtmTokens.Bg else YtmTokens.Text,
                                        fontWeight = FontWeight.SemiBold,
                                    ),
                                )
                            }
                        }
                    }
                }

                Spacer(modifier = Modifier.height(8.dp))
                if (rightTab == 0) {
                    ScopedKaraokeLyricsView(
                        vm = vm,
                        playback = playback,
                        accent = accent,
                        isTvMode = false,
                        modifier = Modifier.weight(1f),
                    )
                } else {
                    // Opens on the playing song and follows it as playback
                    // advances, until it is scrolled away to browse.
                    val upNext = rememberUpNextListController(
                        currentIndex = playback.currentIndex,
                        currentTrackId = playback.currentTrack?.id,
                        queueSize = playback.queue.size,
                        visible = true,
                    )
                    Box(modifier = Modifier.weight(1f)) {
                        LazyColumn(
                            state = upNext.listState,
                            modifier = Modifier
                                .fillMaxSize()
                                .nestedScroll(upNext.userScrollConnection),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            itemsIndexed(
                                items = playback.queue,
                                key = { idx, qTrack -> "queue-${qTrack.id}-$idx" },
                                contentType = { _, _ -> "track-row" },
                            ) { idx, qTrack ->
                                val isCurrent = idx == playback.currentIndex
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(YtmTokens.CardShape)
                                        .background(if (isCurrent) accent.copy(alpha = 0.18f) else Color.Transparent)
                                        .clickable { vm.player.jumpToQueueIndex(idx) }
                                        .padding(horizontal = 10.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    AsyncImage(
                                        model = qTrack.thumbUrl,
                                        contentDescription = qTrack.title,
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier
                                            .size(48.dp)
                                            .clip(YtmTokens.ThumbShape)
                                            .background(YtmTokens.GlassPanel),
                                    )
                                    Spacer(modifier = Modifier.width(12.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            qTrack.title,
                                            style = MaterialTheme.typography.titleMedium.copy(
                                                color = if (isCurrent) accent else YtmTokens.Text,
                                            ),
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            qTrack.artists,
                                            style = MaterialTheme.typography.bodyMedium,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    if (!isCurrent) {
                                        IconButton(onClick = { vm.player.removeFromQueue(idx) }) {
                                            Icon(Icons.Rounded.Delete, contentDescription = "Remove", tint = YtmTokens.TextDim)
                                        }
                                    }
                                }
                            }
                        }
                        UpNextJumpToCurrentButton(
                            visible = !upNext.followingCurrent && !upNext.currentVisible &&
                                playback.currentIndex in playback.queue.indices,
                            accent = accent,
                            onClick = upNext::jumpToCurrent,
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .padding(bottom = 12.dp),
                        )
                    }
                }
            }
        }

            Spacer(modifier = Modifier.height(10.dp))
            CarStickyPlayerBar(vm = vm, playback = playback, accent = accent)
        }

        if (sideMenuOpen) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.55f))
                    .clickable(
                        interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                        indication = null,
                    ) { sideMenuOpen = false },
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .fillMaxHeight()
                        .clickable(
                            interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                            indication = null,
                        ) {},
                ) {
                    YtmSideMenuContent(
                        current = vm.ui.value.currentRoute,
                        accent = accent,
                        accountLabel = if (vm.ui.value.account.signedIn && vm.ui.value.account.name.isNotBlank()) {
                            vm.ui.value.account.name
                        } else {
                            "Settings"
                        },
                        onNavigate = { route ->
                            sideMenuOpen = false
                            vm.navigateTop(route)
                        },
                    )
                }
            }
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

@Composable
private fun CarFloatingTimestampText(
    artists: String,
    positionMsFlow: StateFlow<Long>,
    durationMs: Long,
) {
    val positionMs by positionMsFlow.collectAsStateWithLifecycle()
    Text(
        text = "$artists • ${formatDurationMs(positionMs)} / ${formatDurationMs(durationMs)}",
        style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
private fun CarStickyPlayerBar(vm: MainViewModel, playback: PlaybackState, accent: Color) {
    val positionMs by vm.positionMs.collectAsStateWithLifecycle()
    // Compact bar: thin timeline with inline times and smaller transports, so the
    // cover and lyrics keep as much vertical space as possible.
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(YtmTokens.PlayerBarShape)
            .background(Color(0xCC1B1624))
            .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PlayerBarShape)
            .padding(horizontal = 14.dp)
            .padding(top = 0.dp, bottom = 4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                formatDurationMs(positionMs),
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp, color = YtmTokens.TextDim),
            )
            Spacer(modifier = Modifier.width(8.dp))
            YtmSeekTimelineStrip(
                positionMsFlow = vm.positionMs,
                durationMs = playback.durationMs,
                accent = accent,
                onSeek = vm.player::seekTo,
                modifier = Modifier.weight(1f),
            )
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                formatDurationMs(playback.durationMs),
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 11.sp, color = YtmTokens.TextDim),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = vm.player::toggleShuffle, modifier = Modifier.size(44.dp)) {
                Icon(Icons.Rounded.Shuffle, "Shuffle", tint = if (playback.shuffle) accent else YtmTokens.TextDim, modifier = Modifier.size(20.dp))
            }
            IconButton(onClick = vm.player::skipPrevious, modifier = Modifier.size(48.dp)) {
                Icon(Icons.Rounded.SkipPrevious, "Previous", tint = YtmTokens.Text, modifier = Modifier.size(28.dp))
            }
            IconButton(
                onClick = vm.player::togglePlayPause,
                modifier = Modifier
                    .size(54.dp)
                    .clip(CircleShape)
                    .background(YtmTokens.Text),
            ) {
                Icon(
                    if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    "Play/Pause",
                    tint = YtmTokens.Bg,
                    modifier = Modifier.size(30.dp),
                )
            }
            IconButton(onClick = vm.player::skipNext, modifier = Modifier.size(48.dp)) {
                Icon(Icons.Rounded.SkipNext, "Next", tint = YtmTokens.Text, modifier = Modifier.size(28.dp))
            }
            IconButton(onClick = vm.player::cycleRepeatMode, modifier = Modifier.size(44.dp)) {
                val icon = if (playback.repeatMode == RepeatMode.One) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat
                Icon(icon, "Repeat", tint = if (playback.repeatMode != RepeatMode.Off) accent else YtmTokens.TextDim, modifier = Modifier.size(20.dp))
            }
        }
    }
}
