package com.ytmrs.android.ui.car

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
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
import com.ytmrs.android.ui.components.YtmSearchPill
import com.ytmrs.android.ui.components.YtmSourceTogglePill
import com.ytmrs.android.ui.components.YtmTrackActionSheet
import com.ytmrs.android.ui.components.YtmVideoQualityDialog
import com.ytmrs.android.ui.components.YtmVideoSurface
import com.ytmrs.android.ui.components.formatDurationMs
import com.ytmrs.android.ui.components.formatVideoQualityLabel
import com.ytmrs.android.ui.screens.SharedRouteContent
import com.ytmrs.android.ui.theme.YtmTokens
import kotlinx.coroutines.flow.StateFlow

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
    val barHeight = if (profile.isUltraWideShort) 72.dp else 84.dp

    Box(
        modifier = Modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        Row(modifier = Modifier.fillMaxSize()) {
            // Left glass sidebar (desktop ytm-rs style)
            Column(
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
                    Icon(Icons.Rounded.Menu, contentDescription = "Toggle sidebar", tint = YtmTokens.Text)
                    if (!railCollapsed) {
                        Spacer(modifier = Modifier.width(12.dp))
                        Text(
                            text = "YT Music",
                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                            maxLines = 1,
                        )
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

                // Side-by-side Now Playing overlay (slides up behind/above floating player bar)
                androidx.compose.animation.AnimatedVisibility(
                    visible = ui.nowPlayingOpen && playback.currentTrack != null,
                    enter = slideInVertically(tween(260)) { it } + fadeIn(tween(220)),
                    exit = slideOutVertically(tween(240)) { it } + fadeOut(tween(180)),
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(bottom = barHeight + 16.dp),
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

                // Floating glass player bar
                val currentTrack = playback.currentTrack
                if (currentTrack != null) {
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

        val menuTrack = ui.actionTrack
        if (menuTrack != null) {
            YtmTrackActionSheet(
                track = menuTrack,
                accent = accent,
                onDismiss = vm::dismissTrackMenu,
                onPlayNow = { vm.player.playTracks(listOf(menuTrack), 0) },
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
        // Driving-safe progress line along the top of the floating bar
        CarFloatingProgressLine(
            positionMsFlow = positionMsFlow,
            durationMs = playback.durationMs,
            accent = accent,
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

    KeepScreenOnEffect(enabled = playback.isShowingVideo)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(YtmTokens.Bg.copy(alpha = 0.88f))
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxSize(),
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
                Spacer(modifier = Modifier.height(8.dp))
                CarNowPlayingSeekBar(
                    positionMsFlow = vm.positionMs,
                    durationMs = playback.durationMs,
                    accent = accent,
                    onSeek = vm.player::seekTo,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = vm.player::toggleShuffle, modifier = Modifier.size(48.dp)) {
                        Icon(Icons.Rounded.Shuffle, null, tint = if (playback.shuffle) accent else YtmTokens.TextDim)
                    }
                    IconButton(onClick = vm.player::skipPrevious, modifier = Modifier.size(56.dp)) {
                        Icon(Icons.Rounded.SkipPrevious, null, tint = YtmTokens.Text, modifier = Modifier.size(32.dp))
                    }
                    IconButton(
                        onClick = vm.player::togglePlayPause,
                        modifier = Modifier
                            .size(62.dp)
                            .clip(CircleShape)
                            .background(YtmTokens.Text),
                    ) {
                        Icon(
                            if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            null,
                            tint = YtmTokens.Bg,
                            modifier = Modifier.size(34.dp),
                        )
                    }
                    IconButton(onClick = vm.player::skipNext, modifier = Modifier.size(56.dp)) {
                        Icon(Icons.Rounded.SkipNext, null, tint = YtmTokens.Text, modifier = Modifier.size(32.dp))
                    }
                    IconButton(onClick = vm.player::cycleRepeatMode, modifier = Modifier.size(48.dp)) {
                        val icon = if (playback.repeatMode == RepeatMode.One) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat
                        Icon(icon, null, tint = if (playback.repeatMode != RepeatMode.Off) accent else YtmTokens.TextDim)
                    }
                }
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
                    IconButton(onClick = onClose, modifier = Modifier.size(48.dp)) {
                        Icon(Icons.Rounded.Close, contentDescription = "Close Now Playing", tint = YtmTokens.Text)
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
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        itemsIndexed(playback.queue) { idx, qTrack ->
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
private fun CarFloatingProgressLine(
    positionMsFlow: StateFlow<Long>,
    durationMs: Long,
    accent: Color,
) {
    val positionMs by positionMsFlow.collectAsStateWithLifecycle()
    val progress = if (durationMs > 0L) {
        (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(3.dp)
            .background(Color.White.copy(alpha = 0.10f)),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth(progress)
                .fillMaxHeight()
                .background(accent),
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
private fun CarNowPlayingSeekBar(
    positionMsFlow: StateFlow<Long>,
    durationMs: Long,
    accent: Color,
    onSeek: (Long) -> Unit,
) {
    val positionMs by positionMsFlow.collectAsStateWithLifecycle()
    val dur = durationMs.coerceAtLeast(1L).toFloat()
    Slider(
        value = (positionMs.toFloat() / dur).coerceIn(0f, 1f),
        onValueChange = { frac -> onSeek((frac * dur).toLong()) },
        colors = SliderDefaults.colors(thumbColor = accent, activeTrackColor = accent),
        modifier = Modifier.fillMaxWidth(),
    )
}
