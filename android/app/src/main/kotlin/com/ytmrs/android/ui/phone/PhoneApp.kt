package com.ytmrs.android.ui.phone

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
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
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.UiState
import com.ytmrs.android.ui.components.KaraokeLyricsView
import com.ytmrs.android.ui.components.KeepScreenOnEffect
import com.ytmrs.android.ui.components.ScopedKaraokeLyricsView
import com.ytmrs.android.ui.components.YtmSourceTogglePill
import com.ytmrs.android.ui.components.YtmTrackActionSheet
import com.ytmrs.android.ui.components.YtmVideoQualityDialog
import com.ytmrs.android.ui.components.YtmVideoSurface
import com.ytmrs.android.ui.components.formatDurationMs
import com.ytmrs.android.ui.components.formatVideoQualityLabel
import com.ytmrs.android.ui.screens.SharedRouteContent
import com.ytmrs.android.ui.theme.YtmTokens
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/**
 * Android Phone portrait UI:
 * - Edge-to-edge layout
 * - Glass bottom navigation bar (Home, Explore, Library, Search)
 * - Floating swipe-up / horizontal-skip Mini Player
 * - Full-screen swipe-down Now Playing sheet with 3-page HorizontalPager (Player / Lyrics / Up Next)
 */
@Composable
fun PhoneApp(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestSignIn: () -> Unit,
    onRequestVoiceSearch: (() -> Unit)? = null,
    onRequestRecognizeSong: (() -> Unit)? = null,
) {
    val hasTrack = playback.currentTrack != null
    val bottomClearance = if (hasTrack) 154.dp else 88.dp

    Box(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding(),
        ) {
            // Compact phone top bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (ui.canGoBack) {
                        IconButton(onClick = { vm.popBack() }, modifier = Modifier.size(40.dp)) {
                            Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = YtmTokens.Text)
                        }
                        Spacer(modifier = Modifier.width(4.dp))
                    }
                    Text(
                        text = when (val r = ui.currentRoute) {
                            AppRoute.Home -> "YT Music"
                            AppRoute.Explore -> "Explore"
                            is AppRoute.Mood -> r.title
                            AppRoute.Search -> "Search"
                            AppRoute.Library -> "Library"
                            is AppRoute.Collection -> r.title
                            is AppRoute.Artist -> r.name
                            AppRoute.Settings -> "Settings"
                        },
                        style = MaterialTheme.typography.titleLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (onRequestRecognizeSong != null) {
                        IconButton(
                            onClick = onRequestRecognizeSong,
                            modifier = Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .background(YtmTokens.GlassBar),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Headphones,
                                contentDescription = stringResource(R.string.recognize_song_label),
                                tint = YtmTokens.Text,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                        Spacer(modifier = Modifier.width(8.dp))
                    }
                    IconButton(
                        onClick = { vm.pushRoute(AppRoute.Settings) },
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .background(YtmTokens.GlassBar),
                    ) {
                        if (ui.account.signedIn && !ui.account.avatarUrl.isNullOrBlank()) {
                            AsyncImage(
                                model = ui.account.avatarUrl,
                                contentDescription = "Account",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize(),
                            )
                        } else {
                            Icon(
                                imageVector = if (ui.account.signedIn) Icons.Rounded.Person else Icons.Rounded.Settings,
                                contentDescription = "Settings",
                                tint = YtmTokens.Text,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                }
            }

            SharedRouteContent(
                vm = vm,
                ui = ui,
                playback = playback,
                accent = accent,
                cardWidth = 148.dp,
                bottomPadding = bottomClearance,
                showInlineSearchBar = true,
                isCarBox = false,
                onRequestSignIn = onRequestSignIn,
                modifier = Modifier.weight(1f),
                onRequestVoiceSearch = onRequestVoiceSearch,
                onRequestRecognizeSong = onRequestRecognizeSong,
            )
        }

        // Bottom Chrome: Floating Mini Player + Glass Bottom Navigation
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .navigationBarsPadding(),
        ) {
            val track = playback.currentTrack
            if (track != null) {
                PhoneMiniPlayer(
                    track = track,
                    playback = playback,
                    positionMsFlow = vm.positionMs,
                    accent = accent,
                    onExpand = { vm.setNowPlayingOpen(true) },
                    onPlayPause = vm.player::togglePlayPause,
                    onNext = vm.player::skipNext,
                    onPrev = vm.player::skipPrevious,
                    onLike = vm.player::toggleCurrentLike,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                )
            }

            PhoneBottomNav(
                current = ui.currentRoute,
                accent = accent,
                onNavigate = vm::navigateTop,
            )
        }

        // Full-Screen Now Playing Sheet
        AnimatedVisibility(
            visible = ui.nowPlayingOpen && playback.currentTrack != null,
            enter = slideInVertically(tween(280)) { it } + fadeIn(tween(220)),
            exit = slideOutVertically(tween(240)) { it } + fadeOut(tween(180)),
            modifier = Modifier.fillMaxSize(),
        ) {
            PhoneNowPlayingSheet(
                vm = vm,
                playback = playback,
                accent = accent,
                videoFullscreen = ui.videoFullscreen,
                onEnterVideoFullscreen = { vm.setVideoFullscreen(true) },
                onDismiss = { vm.setNowPlayingOpen(false) },
            )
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
private fun PhoneBottomNav(
    current: AppRoute,
    accent: Color,
    onNavigate: (AppRoute) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(64.dp)
            .background(Color(0xD916121C))
            .border(width = 0.5.dp, color = YtmTokens.GlassBorder),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        PhoneNavButton(Icons.Rounded.Home, "Home", current == AppRoute.Home, accent) { onNavigate(AppRoute.Home) }
        PhoneNavButton(Icons.Rounded.Explore, "Explore", current == AppRoute.Explore, accent) { onNavigate(AppRoute.Explore) }
        PhoneNavButton(Icons.Rounded.LibraryMusic, "Library", current == AppRoute.Library, accent) { onNavigate(AppRoute.Library) }
        PhoneNavButton(Icons.Rounded.Search, "Search", current == AppRoute.Search, accent) { onNavigate(AppRoute.Search) }
    }
}

@Composable
private fun PhoneNavButton(
    icon: ImageVector,
    label: String,
    selected: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .clip(YtmTokens.CardShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = if (selected) accent else YtmTokens.TextDim,
            modifier = Modifier.size(22.dp),
        )
        Spacer(modifier = Modifier.height(2.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                color = if (selected) YtmTokens.Text else YtmTokens.TextDim,
                fontSize = 11.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            ),
        )
    }
}

@Composable
private fun PhoneMiniPlayer(
    track: uniffi.ytm_android_ffi.FfiTrack,
    playback: PlaybackState,
    positionMsFlow: StateFlow<Long>,
    accent: Color,
    onExpand: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onLike: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var dragY by remember { mutableFloatStateOf(0f) }
    var dragX by remember { mutableFloatStateOf(0f) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .height(64.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(Color(0xCC1B1624))
            .border(1.dp, YtmTokens.GlassBorder, RoundedCornerShape(16.dp))
            .pointerInput(Unit) {
                detectVerticalDragGestures(
                    onDragStart = { dragY = 0f },
                    onVerticalDrag = { _, amount -> dragY += amount },
                    onDragEnd = { if (dragY < -50f) onExpand() },
                )
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { dragX = 0f },
                    onHorizontalDrag = { _, amount -> dragX += amount },
                    onDragEnd = {
                        if (dragX < -90f) onNext()
                        else if (dragX > 90f) onPrev()
                    },
                )
            }
            .clickable(onClick = onExpand),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AsyncImage(
                model = track.thumbUrl,
                contentDescription = track.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(44.dp)
                    .clip(YtmTokens.ThumbShape)
                    .background(YtmTokens.GlassPanel),
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium.copy(fontSize = 14.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = track.artists,
                    style = MaterialTheme.typography.bodyMedium.copy(fontSize = 12.sp),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            IconButton(onClick = onLike, modifier = Modifier.size(44.dp)) {
                Icon(
                    imageVector = if (track.liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = "Like",
                    tint = if (track.liked) accent else YtmTokens.TextDim,
                    modifier = Modifier.size(20.dp),
                )
            }
            IconButton(onClick = onPlayPause, modifier = Modifier.size(46.dp)) {
                Icon(
                    imageVector = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = "Play/Pause",
                    tint = YtmTokens.Text,
                    modifier = Modifier.size(28.dp),
                )
            }
        }
        PhoneMiniProgressLine(
            positionMsFlow = positionMsFlow,
            durationMs = playback.durationMs,
            accent = accent,
        )
    }
}

@Composable
private fun PhoneMiniProgressLine(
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
            .height(2.5.dp)
            .background(Color.White.copy(alpha = 0.12f)),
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
private fun PhoneNowPlayingSheet(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    videoFullscreen: Boolean,
    onEnterVideoFullscreen: () -> Unit,
    onDismiss: () -> Unit,
) {
    val track = playback.currentTrack ?: return
    val pagerState = rememberPagerState(initialPage = 0, pageCount = { 3 })
    val coroutineScope = rememberCoroutineScope()
    var dragDown by remember { mutableFloatStateOf(0f) }
    var showQualityDialog by remember { mutableStateOf(false) }

    KeepScreenOnEffect(enabled = playback.isShowingVideo)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(YtmTokens.Bg.copy(alpha = 0.90f))
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // Header with swipe-down handle & pager pills
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .pointerInput(Unit) {
                    detectVerticalDragGestures(
                        onDragStart = { dragDown = 0f },
                        onVerticalDrag = { _, amount -> dragDown += amount },
                        onDragEnd = { if (dragDown > 80f) onDismiss() },
                    )
                }
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onDismiss) {
                Icon(Icons.Rounded.KeyboardArrowDown, contentDescription = "Close", tint = YtmTokens.Text, modifier = Modifier.size(28.dp))
            }

            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(YtmTokens.GlassBar)
                    .padding(3.dp),
            ) {
                listOf("Player", "Lyrics", "Up Next").forEachIndexed { idx, label ->
                    val sel = pagerState.currentPage == idx
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(17.dp))
                            .background(if (sel) YtmTokens.Text else Color.Transparent)
                            .clickable {
                                coroutineScope.launch { pagerState.animateScrollToPage(idx) }
                            }
                            .padding(horizontal = 14.dp, vertical = 6.dp),
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelMedium.copy(
                                color = if (sel) YtmTokens.Bg else YtmTokens.TextDim,
                                fontWeight = FontWeight.SemiBold,
                            ),
                        )
                    }
                }
            }

            IconButton(onClick = { vm.openTrackMenu(track) }) {
                Icon(Icons.Rounded.MoreVert, contentDescription = "Options", tint = YtmTokens.Text)
            }
        }

        HorizontalPager(
            state = pagerState,
            modifier = Modifier.weight(1f),
        ) { page ->
            when (page) {
                0 -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 24.dp, vertical = 12.dp),
                        verticalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            if (playback.canSwitchSource) {
                                YtmSourceTogglePill(
                                    mode = playback.sourceMode,
                                    loading = playback.videoSwitching,
                                    accent = accent,
                                    onSelect = vm.player::setSourceMode,
                                )
                                Spacer(modifier = Modifier.height(14.dp))
                            }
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
                                        val coverSide = minOf(maxWidth * 0.90f, maxHeight)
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
                        }

                        Column(modifier = Modifier.fillMaxWidth()) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = track.title,
                                        style = MaterialTheme.typography.headlineMedium.copy(fontSize = 24.sp),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = track.artists,
                                        style = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.TextDim),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                IconButton(onClick = vm.player::toggleCurrentLike) {
                                    Icon(
                                        if (track.liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                        contentDescription = "Like",
                                        tint = if (track.liked) accent else YtmTokens.TextDim,
                                        modifier = Modifier.size(26.dp),
                                    )
                                }
                            }

                            Spacer(modifier = Modifier.height(10.dp))
                            PhoneNowPlayingSeekBar(
                                positionMsFlow = vm.positionMs,
                                durationMs = playback.durationMs,
                                accent = accent,
                                onSeek = vm.player::seekTo,
                            )

                            Spacer(modifier = Modifier.height(12.dp))
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(bottom = 14.dp),
                                horizontalArrangement = Arrangement.SpaceEvenly,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                IconButton(onClick = vm.player::toggleShuffle) {
                                    Icon(Icons.Rounded.Shuffle, null, tint = if (playback.shuffle) accent else YtmTokens.TextDim)
                                }
                                IconButton(onClick = vm.player::skipPrevious, modifier = Modifier.size(52.dp)) {
                                    Icon(Icons.Rounded.SkipPrevious, null, tint = YtmTokens.Text, modifier = Modifier.size(34.dp))
                                }
                                IconButton(
                                    onClick = vm.player::togglePlayPause,
                                    modifier = Modifier
                                        .size(66.dp)
                                        .clip(CircleShape)
                                        .background(YtmTokens.Text),
                                ) {
                                    Icon(
                                        if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                        null,
                                        tint = YtmTokens.Bg,
                                        modifier = Modifier.size(36.dp),
                                    )
                                }
                                IconButton(onClick = vm.player::skipNext, modifier = Modifier.size(52.dp)) {
                                    Icon(Icons.Rounded.SkipNext, null, tint = YtmTokens.Text, modifier = Modifier.size(34.dp))
                                }
                                IconButton(onClick = vm.player::cycleRepeatMode) {
                                    val icon = if (playback.repeatMode == RepeatMode.One) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat
                                    Icon(icon, null, tint = if (playback.repeatMode != RepeatMode.Off) accent else YtmTokens.TextDim)
                                }
                            }
                        }
                    }
                }
                1 -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 16.dp),
                    ) {
                        ScopedKaraokeLyricsView(
                            vm = vm,
                            playback = playback,
                            accent = accent,
                            isTvMode = false,
                            modifier = Modifier.weight(1f),
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 10.dp),
                            horizontalArrangement = Arrangement.SpaceEvenly,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            IconButton(onClick = vm.player::skipPrevious) {
                                Icon(Icons.Rounded.SkipPrevious, null, tint = YtmTokens.Text, modifier = Modifier.size(30.dp))
                            }
                            IconButton(
                                onClick = vm.player::togglePlayPause,
                                modifier = Modifier
                                    .size(52.dp)
                                    .clip(CircleShape)
                                    .background(YtmTokens.Text),
                            ) {
                                Icon(
                                    if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                    null,
                                    tint = YtmTokens.Bg,
                                )
                            }
                            IconButton(onClick = vm.player::skipNext) {
                                Icon(Icons.Rounded.SkipNext, null, tint = YtmTokens.Text, modifier = Modifier.size(30.dp))
                            }
                        }
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        itemsIndexed(playback.queue) { idx, qTrack ->
                            val isCurrent = idx == playback.currentIndex
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(YtmTokens.CardShape)
                                    .background(if (isCurrent) accent.copy(alpha = 0.16f) else Color.Transparent)
                                    .clickable { vm.player.jumpToQueueIndex(idx) }
                                    .padding(horizontal = 10.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                AsyncImage(
                                    model = qTrack.thumbUrl,
                                    contentDescription = qTrack.title,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier
                                        .size(44.dp)
                                        .clip(YtmTokens.ThumbShape),
                                )
                                Spacer(modifier = Modifier.width(10.dp))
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
private fun PhoneNowPlayingSeekBar(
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
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(formatDurationMs(positionMs), style = MaterialTheme.typography.labelMedium)
        Text(formatDurationMs(durationMs), style = MaterialTheme.typography.labelMedium)
    }
}
