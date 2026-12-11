package com.ytmrs.android.ui.tv

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.graphics.Bitmap
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Fullscreen
import androidx.compose.material.icons.rounded.FullscreenExit
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Videocam
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.tv.material3.Border
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.DrawerValue
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.NavigationDrawer
import androidx.tv.material3.NavigationDrawerItem
import androidx.tv.material3.NavigationDrawerItemDefaults
import androidx.tv.material3.Surface as TvSurface
import androidx.tv.material3.rememberDrawerState
import coil.compose.AsyncImage
import com.ytmrs.android.R
import com.ytmrs.android.auth.TvLoginServer
import com.ytmrs.android.media.MediaSourceMode
import com.ytmrs.android.media.PlaybackState
import com.ytmrs.android.media.RepeatMode
import com.ytmrs.android.ui.AppRoute
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.UiState
import com.ytmrs.android.ui.mergeSearchSuggestions
import com.ytmrs.android.ui.components.LocalSearchBarBounds
import com.ytmrs.android.ui.components.ScopedKaraokeLyricsView
import com.ytmrs.android.ui.components.YtmVideoSurface
import com.ytmrs.android.ui.components.formatDurationMs
import com.ytmrs.android.ui.components.formatDurationSeconds
import com.ytmrs.android.ui.components.formatVideoQualityLabel
import com.ytmrs.android.ui.theme.YtmTokens
import com.ytmrs.android.voice.VOICE_LANGUAGE_PRESETS
import com.ytmrs.android.voice.VoiceLanguageOption
import uniffi.ytm_android_ffi.FfiCard
import uniffi.ytm_android_ffi.FfiChip
import uniffi.ytm_android_ffi.FfiShelf
import uniffi.ytm_android_ffi.FfiTrack

/**
 * Android TV (10-foot D-pad) shell:
 * - `androidx.tv.material3.NavigationDrawer` collapsible icon/label rail
 * - 48dp / 27dp overscan safe padding
 * - Focusable cards & track rows with dynamic sleeve accent border + scale
 * - Global media key (`MediaPlayPause`, `MediaNext`, `MediaPrevious`, `Back`) handling
 * - 16:9 Split Now Playing / 10-foot Karaoke screen with `FLAG_KEEP_SCREEN_ON`
 * - QR + LAN phone cookie handoff dialog with WebView fallback
 */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
fun TvApp(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestWebViewSignIn: () -> Unit,
    onRequestVoiceSearch: (() -> Unit)? = null,
) {
    var showTvSignIn by remember { mutableStateOf(false) }
    var tvVideoFullscreen by remember { mutableStateOf(false) }
    val drawerState = rememberDrawerState(initialValue = DrawerValue.Closed)

    LaunchedEffect(ui.nowPlayingOpen, playback.isShowingVideo) {
        if (!ui.nowPlayingOpen || !playback.isShowingVideo) {
            tvVideoFullscreen = false
        }
    }

    BackHandler(enabled = tvVideoFullscreen) {
        tvVideoFullscreen = false
    }

    val rootModifier = Modifier
        .fillMaxSize()
        .onPreviewKeyEvent { event ->
            if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
            when (event.key) {
                Key.MediaPlayPause, Key.MediaPlay, Key.MediaPause -> {
                    vm.player.togglePlayPause()
                    true
                }
                Key.MediaNext -> {
                    vm.player.skipNext()
                    true
                }
                Key.MediaPrevious -> {
                    vm.player.skipPrevious()
                    true
                }
                Key.Back, Key.Escape -> {
                    when {
                        showTvSignIn -> {
                            showTvSignIn = false
                            true
                        }
                        tvVideoFullscreen -> {
                            tvVideoFullscreen = false
                            true
                        }
                        else -> vm.popBack()
                    }
                }
                else -> false
            }
        }

    Box(modifier = rootModifier) {
        if (ui.nowPlayingOpen && playback.currentTrack != null) {
            TvNowPlayingScreen(
                vm = vm,
                playback = playback,
                accent = accent,
                videoFullscreen = tvVideoFullscreen,
                onSetVideoFullscreen = { tvVideoFullscreen = it },
                onClose = {
                    tvVideoFullscreen = false
                    vm.setNowPlayingOpen(false)
                },
            )
        } else {
            NavigationDrawer(
                drawerState = drawerState,
                drawerContent = { drawerValue ->
                    val expanded = drawerValue == DrawerValue.Open
                    TvDrawerRail(
                        expanded = expanded,
                        ui = ui,
                        playback = playback,
                        accent = accent,
                        onSelectRoute = { route ->
                            vm.navigateTop(route)
                            drawerState.setValue(DrawerValue.Closed)
                        },
                        onOpenNowPlaying = {
                            vm.setNowPlayingOpen(true)
                            drawerState.setValue(DrawerValue.Closed)
                        },
                    )
                },
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 48.dp, vertical = 27.dp),
                ) {
                    TvHeaderBar(
                        ui = ui,
                        playback = playback,
                        accent = accent,
                        onBack = { vm.popBack() },
                        onRefresh = { vm.refreshCurrent() },
                        onOpenNowPlaying = { vm.setNowPlayingOpen(true) },
                        onOpenSignIn = { showTvSignIn = true },
                    )
                    Spacer(Modifier.height(14.dp))
                    Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                        TvRouteBody(
                            vm = vm,
                            ui = ui,
                            playback = playback,
                            accent = accent,
                            onRequestSignIn = { showTvSignIn = true },
                            onRequestVoiceSearch = onRequestVoiceSearch,
                        )
                    }
                }
            }
        }

        ui.actionTrack?.let { track ->
            TvTrackActionsDialog(
                track = track,
                accent = accent,
                onDismiss = { vm.dismissTrackMenu() },
                onPlay = {
                    vm.player.playTracks(listOf(track), 0)
                    vm.dismissTrackMenu()
                },
                onPlayNext = {
                    vm.player.playNext(track)
                    vm.showToast("Playing next: ${track.title}")
                    vm.dismissTrackMenu()
                },
                onAddQueue = {
                    vm.player.addToQueue(track)
                    vm.showToast("Added to queue: ${track.title}")
                    vm.dismissTrackMenu()
                },
                onStartRadio = {
                    vm.startRadio(track)
                    vm.dismissTrackMenu()
                },
                onOpenArtist = track.artistId?.let { aid ->
                    {
                        vm.dismissTrackMenu()
                        vm.pushRoute(AppRoute.Artist(aid, track.artists))
                    }
                },
                onOpenAlbum = track.albumId?.let { alid ->
                    {
                        vm.dismissTrackMenu()
                        vm.pushRoute(AppRoute.Collection(alid, isAlbum = true, title = track.album ?: "Album"))
                    }
                },
            )
        }

        if (showTvSignIn) {
            TvQrSignInDialog(
                accent = accent,
                onCookieReceived = { cookie ->
                    showTvSignIn = false
                    vm.onSignedInCookie(cookie)
                },
                onFallbackWebView = {
                    showTvSignIn = false
                    onRequestWebViewSignIn()
                },
                onDismiss = { showTvSignIn = false },
            )
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun androidx.tv.material3.NavigationDrawerScope.TvDrawerRail(
    expanded: Boolean,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onSelectRoute: (AppRoute) -> Unit,
    onOpenNowPlaying: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxHeight()
            .background(Color(0xE0100D14))
            .padding(horizontal = 12.dp, vertical = 27.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(12.dp)
                    .clip(CircleShape)
                    .background(accent),
            )
            if (expanded) {
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "ytm-rs",
                    style = MaterialTheme.typography.titleMedium,
                    color = YtmTokens.Text,
                    fontWeight = FontWeight.ExtraBold,
                )
            }
        }

        val items = listOf(
            Triple(AppRoute.Home, "Home", Icons.Rounded.Home),
            Triple(AppRoute.Explore, "Explore", Icons.Rounded.Explore),
            Triple(AppRoute.Search, "Search", Icons.Rounded.Search),
            Triple(AppRoute.Library, "Library", Icons.Rounded.LibraryMusic),
            Triple(AppRoute.Settings, "Settings", Icons.Rounded.Settings),
        )

        val itemColors = NavigationDrawerItemDefaults.colors(
            containerColor = Color.Transparent,
            contentColor = YtmTokens.TextDim,
            focusedContainerColor = accent.copy(alpha = 0.24f),
            focusedContentColor = YtmTokens.Text,
            selectedContainerColor = Color.White.copy(alpha = 0.12f),
            selectedContentColor = YtmTokens.Text,
        )

        items.forEach { (route, label, icon) ->
            val selected = !ui.nowPlayingOpen && ui.currentRoute == route
            NavigationDrawerItem(
                selected = selected,
                onClick = { onSelectRoute(route) },
                colors = itemColors,
                leadingContent = {
                    Icon(
                        imageVector = icon,
                        contentDescription = label,
                        tint = if (selected) accent else YtmTokens.TextDim,
                    )
                },
            ) {
                Text(label, maxLines = 1)
            }
        }

        Spacer(Modifier.weight(1f))

        playback.currentTrack?.let { cur ->
            NavigationDrawerItem(
                selected = ui.nowPlayingOpen,
                onClick = onOpenNowPlaying,
                colors = itemColors,
                leadingContent = {
                    AsyncImage(
                        model = cur.thumbUrl,
                        contentDescription = cur.title,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(6.dp)),
                    )
                },
            ) {
                Column {
                    Text("Now Playing", maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(
                        text = cur.title,
                        style = MaterialTheme.typography.labelSmall,
                        color = YtmTokens.TextFaint,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvHeaderBar(
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onBack: () -> Unit,
    onRefresh: () -> Unit,
    onOpenNowPlaying: () -> Unit,
    onOpenSignIn: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (ui.canGoBack) {
            TvActionPill(
                label = "Back",
                icon = Icons.AutoMirrored.Rounded.ArrowBack,
                accent = accent,
                onClick = onBack,
            )
        }
        val title = when (val r = ui.currentRoute) {
            AppRoute.Home -> "Home"
            AppRoute.Explore -> "Explore"
            is AppRoute.Mood -> r.title
            AppRoute.Search -> "Search"
            AppRoute.Library -> "Library"
            is AppRoute.Collection -> r.title
            is AppRoute.Artist -> r.name
            AppRoute.Settings -> "Settings"
        }
        Text(
            text = title,
            style = MaterialTheme.typography.headlineSmall,
            color = YtmTokens.Text,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )

        playback.currentTrack?.let { cur ->
            TvSurface(
                onClick = onOpenNowPlaying,
                shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(999.dp)),
                colors = ClickableSurfaceDefaults.colors(
                    containerColor = Color.White.copy(alpha = 0.08f),
                    focusedContainerColor = accent.copy(alpha = 0.25f),
                    contentColor = YtmTokens.Text,
                    focusedContentColor = YtmTokens.Text,
                ),
                border = ClickableSurfaceDefaults.border(
                    border = Border(BorderStroke(1.dp, YtmTokens.GlassBorder), shape = RoundedCornerShape(999.dp)),
                    focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = RoundedCornerShape(999.dp)),
                ),
                scale = ClickableSurfaceDefaults.scale(focusedScale = 1.04f),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = null,
                        tint = if (playback.isPlaying) accent else YtmTokens.TextDim,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = "${cur.title} - ${cur.artists}",
                        style = MaterialTheme.typography.bodySmall,
                        color = YtmTokens.Text,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.width(220.dp),
                    )
                }
            }
        }

        TvActionPill(
            label = "Refresh",
            icon = Icons.Rounded.Refresh,
            accent = accent,
            onClick = onRefresh,
        )

        TvActionPill(
            label = if (ui.account.signedIn) ui.account.name.ifBlank { "Account" } else "Sign in",
            icon = null,
            accent = accent,
            onClick = onOpenSignIn,
        )
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvActionPill(
    label: String,
    icon: ImageVector?,
    accent: Color,
    selected: Boolean = false,
    onClick: () -> Unit,
) {
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(999.dp)),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = if (selected) accent.copy(alpha = 0.26f) else Color.White.copy(alpha = 0.08f),
            focusedContainerColor = accent.copy(alpha = 0.34f),
            contentColor = YtmTokens.Text,
            focusedContentColor = YtmTokens.Text,
        ),
        border = ClickableSurfaceDefaults.border(
            border = Border(
                BorderStroke(1.dp, if (selected) accent else YtmTokens.GlassBorder),
                shape = RoundedCornerShape(999.dp),
            ),
            focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = RoundedCornerShape(999.dp)),
        ),
        scale = ClickableSurfaceDefaults.scale(focusedScale = 1.05f),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (icon != null) {
                Icon(icon, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
            }
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun TvRouteBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestSignIn: () -> Unit,
    onRequestVoiceSearch: (() -> Unit)?,
) {
    when (val route = ui.currentRoute) {
        AppRoute.Home -> TvHomeBody(vm, ui, playback, accent)
        AppRoute.Explore -> TvExploreBody(vm, ui, playback, accent)
        is AppRoute.Mood -> TvMoodBody(vm, ui, playback, accent, route.params)
        AppRoute.Search -> TvSearchBody(vm, ui, playback, accent, onRequestVoiceSearch)
        AppRoute.Library -> TvLibraryBody(vm, ui, playback, accent, onRequestSignIn)
        is AppRoute.Collection -> TvCollectionBody(vm, ui, playback, accent)
        is AppRoute.Artist -> TvArtistBody(vm, ui, playback, accent)
        AppRoute.Settings -> TvSettingsBody(vm, ui, playback, accent, onRequestSignIn)
    }
}

@Composable
private fun TvHomeBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
) {
    val listState = rememberLazyListState()
    val shouldLoadMore by remember {
        derivedStateOf {
            val info = listState.layoutInfo
            val total = info.totalItemsCount
            val lastVisible = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            total > 0 && lastVisible >= total - 2
        }
    }
    LaunchedEffect(shouldLoadMore, ui.homeFeed?.continuation) {
        if (shouldLoadMore && ui.homeFeed?.continuation != null) {
            vm.loadMoreHome()
        }
    }

    if (ui.homeLoading && ui.homeFeed == null) {
        TvLoadingBox(accent)
        return
    }
    val err = ui.homeError
    if (err != null && ui.homeFeed == null) {
        TvErrorBox(err, accent) { vm.loadHome(ui.selectedMoodParams) }
        return
    }
    val feed = ui.homeFeed ?: return

    LazyColumn(
        state = listState,
        verticalArrangement = Arrangement.spacedBy(20.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        if (feed.chips.isNotEmpty()) {
            item {
                TvMoodChipsRow(feed.chips, accent) { chip -> vm.loadHome(chip.params) }
            }
        }
        items(feed.shelves) { shelf ->
            TvShelfSection(shelf, playback.currentTrack?.id, accent, vm)
        }
        if (ui.homeLoadingMore) {
            item {
                Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, modifier = Modifier.size(26.dp))
                }
            }
        }
    }
}

@Composable
private fun TvExploreBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
) {
    if (ui.exploreLoading && ui.exploreFeed == null) {
        TvLoadingBox(accent)
        return
    }
    val exp = ui.exploreFeed ?: run {
        TvErrorBox("Unable to load Explore.", accent) { vm.loadExplore() }
        return
    }
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(22.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        if (exp.moods.isNotEmpty()) {
            item {
                Text("Moods & genres", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                Spacer(Modifier.height(10.dp))
                TvMoodChipsRow(exp.moods, accent) { chip ->
                    chip.params?.let { vm.pushRoute(AppRoute.Mood(chip.title, it)) }
                }
            }
        }
        if (exp.newReleases.isNotEmpty()) {
            item {
                TvCardRowSection("New releases", exp.newReleases, accent) { vm.openCard(it) }
            }
        }
        if (exp.chartsSongs.isNotEmpty()) {
            item {
                Text("Charts", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                Spacer(Modifier.height(10.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    exp.chartsSongs.take(15).forEachIndexed { idx, track ->
                        TvTrackRow(
                            track = track,
                            index = idx + 1,
                            isPlaying = playback.currentTrack?.id == track.id,
                            accent = accent,
                            onClick = { vm.player.playTracks(exp.chartsSongs, idx) },
                            onMore = { vm.openTrackMenu(track) },
                        )
                    }
                }
            }
        }
        if (exp.chartsPlaylists.isNotEmpty()) {
            item {
                TvCardRowSection("Chart playlists", exp.chartsPlaylists, accent) { vm.openCard(it) }
            }
        }
    }
}

@Composable
private fun TvMoodBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    params: String,
) {
    if (ui.moodLoading) {
        TvLoadingBox(accent)
        return
    }
    if (ui.moodShelves.isEmpty()) {
        TvErrorBox("No shelves returned for this mood.", accent) { vm.refreshCurrent() }
        return
    }
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(20.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        items(ui.moodShelves) { shelf ->
            TvShelfSection(shelf, playback.currentTrack?.id, accent, vm)
        }
    }
}

@Composable
private fun TvSearchBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestVoiceSearch: (() -> Unit)?,
) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val boundsHolder = LocalSearchBarBounds.current
    val submitAndUnfocus: (String?) -> Unit = { overrideQuery ->
        focusManager.clearFocus(force = true)
        keyboard?.hide()
        if (overrideQuery != null) vm.submitSearch(overrideQuery) else vm.submitSearch()
    }
    DisposableEffect(boundsHolder) {
        onDispose { boundsHolder?.boundsInRoot = Rect.Zero }
    }
    val mergedTerms = remember(ui.searchQuery, ui.recentSearches, ui.suggestions) {
        mergeSearchSuggestions(
            query = ui.searchQuery,
            recentSearches = ui.recentSearches,
            remoteTerms = ui.suggestions?.terms.orEmpty(),
        )
    }
    val showSuggestionsPanel = ui.searchFocused || (ui.searchResults == null && !ui.searchLoading)

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .onGloballyPositioned { boundsHolder?.boundsInRoot = it.boundsInRoot() }
                .height(48.dp)
                .clip(YtmTokens.SearchPillShape)
                .background(Color.White.copy(alpha = 0.08f))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.SearchPillShape)
                .padding(horizontal = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = YtmTokens.TextDim)
            Spacer(Modifier.width(10.dp))
            Box(modifier = Modifier.weight(1f)) {
                if (ui.searchQuery.isEmpty()) {
                    Text(
                        text = "Search songs, albums, artists...",
                        style = MaterialTheme.typography.bodyLarge,
                        color = YtmTokens.TextFaint,
                    )
                }
                BasicTextField(
                    value = ui.searchQuery,
                    onValueChange = { vm.updateSearchQuery(it) },
                    singleLine = true,
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = YtmTokens.Text),
                    cursorBrush = SolidColor(accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(
                        onSearch = { submitAndUnfocus(null) },
                        onDone = { submitAndUnfocus(null) },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .onFocusChanged { vm.setSearchFocused(it.isFocused) },
                )
            }
            if (ui.searchQuery.isNotEmpty()) {
                TvActionPill("Go", null, accent) { submitAndUnfocus(null) }
                if (onRequestVoiceSearch != null) {
                    Spacer(Modifier.width(8.dp))
                }
            }
            if (onRequestVoiceSearch != null) {
                TvActionPill(stringResource(R.string.voice_search_label), Icons.Rounded.Mic, accent) {
                    focusManager.clearFocus(force = true)
                    keyboard?.hide()
                    onRequestVoiceSearch()
                }
            }
        }

        if (ui.searchLoading) {
            TvLoadingBox(accent)
        } else if (showSuggestionsPanel) {
            val hits = ui.suggestions?.hits.orEmpty()
            if (mergedTerms.isNotEmpty() || (ui.searchQuery.isNotBlank() && hits.isNotEmpty())) {
                LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (ui.searchQuery.isBlank() && ui.recentSearches.isNotEmpty()) {
                        item {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "Recent searches",
                                    style = MaterialTheme.typography.titleMedium,
                                    color = YtmTokens.TextDim,
                                )
                                TvActionPill("Clear history", Icons.Rounded.Close, accent) {
                                    vm.clearRecentSearches()
                                }
                            }
                        }
                    }
                    items(mergedTerms) { item ->
                        TvIconRow(
                            text = item.text,
                            accent = accent,
                            leadingIcon = if (item.isHistory) Icons.Rounded.History else Icons.Rounded.Search,
                            onClick = { submitAndUnfocus(item.text) },
                        )
                    }
                    if (ui.searchQuery.isNotBlank() && hits.isNotEmpty()) {
                        item {
                            TvCardRowSection("Top matches", hits, accent) { card ->
                                focusManager.clearFocus(force = true)
                                keyboard?.hide()
                                vm.openCard(card)
                            }
                        }
                    }
                }
            } else {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        "Use the TV keyboard or voice remote in the search bar above.",
                        color = YtmTokens.TextDim,
                    )
                }
            }
        } else {
            val res = ui.searchResults
            if (res == null) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        "Use the TV keyboard or voice remote in the search bar above.",
                        color = YtmTokens.TextDim,
                    )
                }
            } else {
                LazyColumn(
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                    contentPadding = PaddingValues(bottom = 32.dp),
                ) {
                    if (res.songs.isNotEmpty()) {
                        item {
                            Text("Songs", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                            Spacer(Modifier.height(8.dp))
                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                res.songs.forEachIndexed { idx, track ->
                                    TvTrackRow(
                                        track = track,
                                        index = idx + 1,
                                        isPlaying = playback.currentTrack?.id == track.id,
                                        accent = accent,
                                        onClick = { vm.player.playTracks(res.songs, idx) },
                                        onMore = { vm.openTrackMenu(track) },
                                    )
                                }
                            }
                        }
                    }
                    if (res.albums.isNotEmpty()) {
                        item { TvCardRowSection("Albums", res.albums, accent) { vm.openCard(it) } }
                    }
                    if (res.artists.isNotEmpty()) {
                        item { TvCardRowSection("Artists", res.artists, accent) { vm.openCard(it) } }
                    }
                    if (res.playlists.isNotEmpty()) {
                        item { TvCardRowSection("Playlists", res.playlists, accent) { vm.openCard(it) } }
                    }
                    if (res.videos.isNotEmpty()) {
                        item {
                            Text("Videos", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                            Spacer(Modifier.height(8.dp))
                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                res.videos.forEachIndexed { idx, track ->
                                    TvTrackRow(
                                        track = track,
                                        index = idx + 1,
                                        isPlaying = playback.currentTrack?.id == track.id,
                                        accent = accent,
                                        onClick = { vm.player.playTracks(res.videos, idx) },
                                        onMore = { vm.openTrackMenu(track) },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TvLibraryBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestSignIn: () -> Unit,
) {
    if (!ui.account.signedIn) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text("Sign in to access your YouTube Music library", style = MaterialTheme.typography.titleLarge, color = YtmTokens.Text)
                Spacer(Modifier.height(10.dp))
                Text("Scan a QR code from your phone on the same Wi-Fi — no password typing on TV.", color = YtmTokens.TextDim)
                Spacer(Modifier.height(18.dp))
                TvActionPill("Sign in with Phone QR", null, accent, selected = true, onClick = onRequestSignIn)
            }
        }
        return
    }
    if (ui.libraryLoading && ui.library == null) {
        TvLoadingBox(accent)
        return
    }
    val lib = ui.library ?: run {
        TvErrorBox("Library empty or failed to load.", accent) { vm.loadLibrary() }
        return
    }
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(20.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        if (lib.playlists.isNotEmpty()) {
            item { TvCardRowSection("Playlists", lib.playlists, accent) { vm.openCard(it) } }
        }
        if (lib.albums.isNotEmpty()) {
            item { TvCardRowSection("Saved albums", lib.albums, accent) { vm.openCard(it) } }
        }
        if (lib.artists.isNotEmpty()) {
            item { TvCardRowSection("Artists", lib.artists, accent) { vm.openCard(it) } }
        }
        if (lib.history.isNotEmpty()) {
            item {
                Text("Recent history", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                Spacer(Modifier.height(8.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    lib.history.forEachIndexed { idx, track ->
                        TvTrackRow(
                            track = track,
                            index = idx + 1,
                            isPlaying = playback.currentTrack?.id == track.id,
                            accent = accent,
                            onClick = { vm.player.playTracks(lib.history, idx) },
                            onMore = { vm.openTrackMenu(track) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun TvCollectionBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
) {
    if (ui.collectionLoading && ui.collection == null) {
        TvLoadingBox(accent)
        return
    }
    val col = ui.collection ?: return
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(10.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AsyncImage(
                    model = col.thumbUrl,
                    contentDescription = col.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.size(156.dp).clip(YtmTokens.CoverShape),
                )
                Spacer(Modifier.width(24.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(col.title, style = MaterialTheme.typography.headlineSmall, color = YtmTokens.Text, fontWeight = FontWeight.Bold)
                    if (col.subtitle.isNotBlank()) {
                        Text(col.subtitle, style = MaterialTheme.typography.bodyMedium, color = YtmTokens.TextDim)
                    }
                    Spacer(Modifier.height(14.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        TvActionPill("Play all", Icons.Rounded.PlayArrow, accent, selected = true) {
                            if (col.tracks.isNotEmpty()) vm.player.playTracks(col.tracks, 0)
                        }
                        TvActionPill("Shuffle", Icons.Rounded.Shuffle, accent) {
                            if (col.tracks.isNotEmpty()) vm.player.playTracks(col.tracks.shuffled(), 0)
                        }
                    }
                }
            }
        }
        itemsIndexed(col.tracks) { idx, track ->
            TvTrackRow(
                track = track,
                index = idx + 1,
                isPlaying = playback.currentTrack?.id == track.id,
                accent = accent,
                onClick = { vm.player.playTracks(col.tracks, idx) },
                onMore = { vm.openTrackMenu(track) },
            )
        }
    }
}

@Composable
private fun TvArtistBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
) {
    if (ui.artistLoading && ui.artist == null) {
        TvLoadingBox(accent)
        return
    }
    val artist = ui.artist ?: return
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(18.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                AsyncImage(
                    model = artist.thumbUrl,
                    contentDescription = artist.name,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.size(132.dp).clip(CircleShape),
                )
                Spacer(Modifier.width(24.dp))
                Column {
                    Text(artist.name, style = MaterialTheme.typography.headlineSmall, color = YtmTokens.Text, fontWeight = FontWeight.Bold)
                    artist.subscribers?.let { subs ->
                        Text("$subs subscribers", style = MaterialTheme.typography.bodyMedium, color = YtmTokens.TextDim)
                    }
                    Spacer(Modifier.height(12.dp))
                    if (artist.topSongs.isNotEmpty()) {
                        TvActionPill("Play top songs", Icons.Rounded.PlayArrow, accent, selected = true) {
                            vm.player.playTracks(artist.topSongs, 0)
                        }
                    }
                }
            }
        }
        if (artist.topSongs.isNotEmpty()) {
            item {
                Text("Top songs", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                Spacer(Modifier.height(8.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    artist.topSongs.forEachIndexed { idx, track ->
                        TvTrackRow(
                            track = track,
                            index = idx + 1,
                            isPlaying = playback.currentTrack?.id == track.id,
                            accent = accent,
                            onClick = { vm.player.playTracks(artist.topSongs, idx) },
                            onMore = { vm.openTrackMenu(track) },
                        )
                    }
                }
            }
        }
        items(artist.shelves) { shelf ->
            TvShelfSection(shelf, playback.currentTrack?.id, accent, vm)
        }
    }
}

@Composable
private fun TvSettingsBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestSignIn: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("Account", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
        if (ui.account.signedIn) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Text("Signed in as ${ui.account.name}", color = YtmTokens.TextDim)
                TvActionPill("Sign out", null, accent) { vm.signOut() }
            }
        } else {
            TvActionPill("Sign in (QR / Phone)", null, accent, selected = true, onClick = onRequestSignIn)
        }

        Spacer(Modifier.height(8.dp))
        Text("Playback & Visuals", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
        TvActionPill(
            label = if (ui.reduceMotion) "Reduce motion: ON" else "Reduce motion: OFF",
            icon = null,
            accent = accent,
            selected = ui.reduceMotion,
        ) {
            vm.setReduceMotion(!ui.reduceMotion)
        }

        Text("Video quality", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            val presets = listOf(
                0 to "Auto (1080p)",
                2160 to "2160p (4K)",
                1440 to "1440p",
                1080 to "1080p",
                720 to "720p",
                480 to "480p",
                360 to "360p",
            )
            items(presets) { (h, label) ->
                TvActionPill(
                    label = label,
                    icon = null,
                    accent = accent,
                    selected = playback.preferredVideoQuality == h,
                ) {
                    vm.setVideoQuality(h)
                }
            }
        }

        Text(
            text = stringResource(R.string.voice_search_language_title),
            style = MaterialTheme.typography.titleMedium,
            color = YtmTokens.Text,
        )
        val autoLabel = stringResource(R.string.voice_search_language_auto)
        val voiceOptions = remember(autoLabel) {
            listOf(VoiceLanguageOption(null, autoLabel)) + VOICE_LANGUAGE_PRESETS
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            items(voiceOptions) { option ->
                TvActionPill(
                    label = option.label,
                    icon = null,
                    accent = accent,
                    selected = ui.voiceSearchLanguage == option.tag,
                ) {
                    vm.setVoiceSearchLanguage(option.tag)
                }
            }
        }

        ui.coreInfo?.let { info ->
            Spacer(Modifier.height(8.dp))
            Text(
                text = "Core: ytm-core v${info.coreVersion} (${info.targetArch})",
                style = MaterialTheme.typography.bodySmall,
                color = YtmTokens.TextFaint,
            )
        }
    }
}

@Composable
private fun TvMoodChipsRow(
    chips: List<FfiChip>,
    accent: Color,
    onClick: (FfiChip) -> Unit,
) {
    LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        items(chips) { chip ->
            TvActionPill(
                label = chip.title,
                icon = null,
                accent = accent,
                selected = chip.selected,
                onClick = { onClick(chip) },
            )
        }
    }
}

@Composable
private fun TvShelfSection(
    shelf: FfiShelf,
    playingTrackId: String?,
    accent: Color,
    vm: MainViewModel,
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (shelf.title.isNotBlank()) {
            Text(
                text = shelf.title,
                style = MaterialTheme.typography.titleLarge,
                color = YtmTokens.Text,
                fontWeight = FontWeight.Bold,
            )
        }
        if (shelf.cards.isNotEmpty()) {
            LazyRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                items(shelf.cards) { card ->
                    TvMediaCard(card = card, accent = accent) { vm.openCard(card) }
                }
            }
        }
        if (shelf.tracks.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                shelf.tracks.forEachIndexed { idx, track ->
                    TvTrackRow(
                        track = track,
                        index = idx + 1,
                        isPlaying = playingTrackId == track.id,
                        accent = accent,
                        onClick = { vm.player.playTracks(shelf.tracks, idx) },
                        onMore = { vm.openTrackMenu(track) },
                    )
                }
            }
        }
    }
}

@Composable
private fun TvCardRowSection(
    title: String,
    cards: List<FfiCard>,
    accent: Color,
    onCardClick: (FfiCard) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleLarge,
            color = YtmTokens.Text,
            fontWeight = FontWeight.Bold,
        )
        LazyRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            items(cards) { card ->
                TvMediaCard(card = card, accent = accent) { onCardClick(card) }
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvMediaCard(
    card: FfiCard,
    accent: Color,
    onClick: () -> Unit,
) {
    val coverShape = if (card.isRound) CircleShape else YtmTokens.CardShape
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(YtmTokens.CardShape),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = Color.White.copy(alpha = 0.04f),
            focusedContainerColor = Color.White.copy(alpha = 0.14f),
            contentColor = YtmTokens.Text,
            focusedContentColor = YtmTokens.Text,
        ),
        border = ClickableSurfaceDefaults.border(
            border = Border(BorderStroke(1.dp, Color.Transparent), shape = YtmTokens.CardShape),
            focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = YtmTokens.CardShape),
        ),
        scale = ClickableSurfaceDefaults.scale(focusedScale = 1.06f),
        modifier = Modifier.width(180.dp),
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            AsyncImage(
                model = card.thumbUrl,
                contentDescription = card.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .clip(coverShape)
                    .background(Color.White.copy(alpha = 0.06f)),
            )
            Spacer(Modifier.height(10.dp))
            Text(
                text = card.title,
                style = MaterialTheme.typography.titleSmall,
                color = YtmTokens.Text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (card.subtitle.isNotBlank()) {
                Text(
                    text = card.subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = YtmTokens.TextDim,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvTrackRow(
    track: FfiTrack,
    index: Int,
    isPlaying: Boolean,
    accent: Color,
    onClick: () -> Unit,
    onMore: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        TvSurface(
            onClick = onClick,
            shape = ClickableSurfaceDefaults.shape(YtmTokens.CardShape),
            colors = ClickableSurfaceDefaults.colors(
                containerColor = if (isPlaying) accent.copy(alpha = 0.16f) else Color.White.copy(alpha = 0.04f),
                focusedContainerColor = accent.copy(alpha = 0.25f),
                contentColor = YtmTokens.Text,
                focusedContentColor = YtmTokens.Text,
            ),
            border = ClickableSurfaceDefaults.border(
                border = Border(
                    BorderStroke(1.dp, if (isPlaying) accent.copy(alpha = 0.4f) else Color.Transparent),
                    shape = YtmTokens.CardShape,
                ),
                focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = YtmTokens.CardShape),
            ),
            scale = ClickableSurfaceDefaults.scale(focusedScale = 1.015f),
            modifier = Modifier.weight(1f),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.width(28.dp), contentAlignment = Alignment.Center) {
                    if (isPlaying) {
                        Icon(Icons.Rounded.GraphicEq, contentDescription = null, tint = accent, modifier = Modifier.size(18.dp))
                    } else {
                        Text("$index", style = MaterialTheme.typography.bodySmall, color = YtmTokens.TextFaint)
                    }
                }
                Spacer(Modifier.width(10.dp))
                AsyncImage(
                    model = track.thumbUrl,
                    contentDescription = track.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.size(46.dp).clip(YtmTokens.ThumbShape),
                )
                Spacer(Modifier.width(14.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        style = MaterialTheme.typography.bodyLarge,
                        color = if (isPlaying) accent else YtmTokens.Text,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = track.artists,
                        style = MaterialTheme.typography.bodySmall,
                        color = YtmTokens.TextDim,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                formatDurationSeconds(track.durationSecs).takeIf { it.isNotEmpty() }?.let { dur ->
                    Text(dur, style = MaterialTheme.typography.bodySmall, color = YtmTokens.TextFaint)
                }
            }
        }

        TvSurface(
            onClick = onMore,
            shape = ClickableSurfaceDefaults.shape(CircleShape),
            colors = ClickableSurfaceDefaults.colors(
                containerColor = Color.White.copy(alpha = 0.06f),
                focusedContainerColor = accent.copy(alpha = 0.30f),
                contentColor = YtmTokens.TextDim,
                focusedContentColor = YtmTokens.Text,
            ),
            border = ClickableSurfaceDefaults.border(
                focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = CircleShape),
            ),
            scale = ClickableSurfaceDefaults.scale(focusedScale = 1.08f),
        ) {
            Box(modifier = Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                Icon(Icons.Rounded.MoreVert, contentDescription = "Track options", modifier = Modifier.size(20.dp))
            }
        }
    }
}

@Composable
private fun TvSimpleRow(
    text: String,
    accent: Color,
    onClick: () -> Unit,
) = TvIconRow(text = text, accent = accent, leadingIcon = null, onClick = onClick)

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvIconRow(
    text: String,
    accent: Color,
    leadingIcon: ImageVector?,
    onClick: () -> Unit,
) {
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(YtmTokens.CardShape),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = Color.White.copy(alpha = 0.05f),
            focusedContainerColor = accent.copy(alpha = 0.25f),
            contentColor = YtmTokens.Text,
            focusedContentColor = YtmTokens.Text,
        ),
        border = ClickableSurfaceDefaults.border(
            focusedBorder = Border(BorderStroke(2.dp, accent), shape = YtmTokens.CardShape),
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (leadingIcon != null) {
                Icon(
                    imageVector = leadingIcon,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp),
                )
                Spacer(Modifier.width(12.dp))
            }
            Text(
                text = text,
                style = MaterialTheme.typography.bodyLarge,
            )
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvNowPlayingScreen(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    videoFullscreen: Boolean,
    onSetVideoFullscreen: (Boolean) -> Unit,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    DisposableEffect(context) {
        val window = context.findActivity()?.window
        window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose {
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    val track = playback.currentTrack ?: return
    var rightTab by remember { mutableIntStateOf(0) } // 0 = Karaoke Lyrics, 1 = Up Next
    var showQualityDialog by remember { mutableStateOf(false) }

    if (videoFullscreen && playback.isShowingVideo) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black)
                .onPreviewKeyEvent { ev ->
                    if (ev.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                    when (ev.key) {
                        Key.Back, Key.Escape -> {
                            onSetVideoFullscreen(false)
                            true
                        }
                        Key.DirectionLeft -> {
                            vm.player.seekBy(-10_000L)
                            true
                        }
                        Key.DirectionRight -> {
                            vm.player.seekBy(10_000L)
                            true
                        }
                        else -> false
                    }
                },
        ) {
            YtmVideoSurface(
                player = vm.player.getVideoPlayer(),
                aspectRatio = playback.videoAspectRatio,
                cornerShape = RoundedCornerShape(0.dp),
                isFullscreen = true,
                modifier = Modifier.fillMaxSize(),
            )
            Row(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(horizontal = 48.dp, vertical = 27.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                TvActionPill(
                    label = if (playback.isPlaying) "Pause" else "Play",
                    icon = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    accent = accent,
                ) { vm.player.togglePlayPause() }
                TvActionPill(
                    label = formatVideoQualityLabel(playback.preferredVideoQuality, playback.currentVideoHeight),
                    icon = Icons.Rounded.HighQuality,
                    accent = accent,
                ) { showQualityDialog = true }
                TvActionPill(
                    label = "Song",
                    icon = Icons.Rounded.MusicNote,
                    accent = accent,
                ) {
                    vm.player.setSourceMode(MediaSourceMode.Song)
                    onSetVideoFullscreen(false)
                }
                TvActionPill(
                    label = "Exit fullscreen",
                    icon = Icons.Rounded.FullscreenExit,
                    accent = accent,
                    selected = true,
                ) { onSetVideoFullscreen(false) }
            }
        }
        if (showQualityDialog) {
            TvVideoQualityDialog(
                selectedQuality = playback.preferredVideoQuality,
                currentHeight = playback.currentVideoHeight,
                availableHeights = playback.availableVideoHeights,
                accent = accent,
                onSelect = vm.player::setVideoQuality,
                onDismiss = { showQualityDialog = false },
            )
        }
        return
    }

    Row(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 48.dp, vertical = 27.dp),
        horizontalArrangement = Arrangement.spacedBy(36.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Left 40%: Cover / Video + metadata + seek bar + transport
        Column(
            modifier = Modifier.weight(0.42f).fillMaxHeight(),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                if (playback.isShowingVideo) {
                    YtmVideoSurface(
                        player = vm.player.getVideoPlayer(),
                        aspectRatio = playback.videoAspectRatio,
                        useSurfaceView = false,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    BoxWithConstraints(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        val coverSide = minOf(maxWidth, maxHeight, 270.dp)
                        AsyncImage(
                            model = track.thumbUrl,
                            contentDescription = track.title,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier
                                .size(coverSide)
                                .clip(YtmTokens.CoverShape),
                        )
                    }
                }
            }
            Spacer(Modifier.height(18.dp))
            Text(
                text = track.title,
                style = MaterialTheme.typography.headlineSmall,
                color = YtmTokens.Text,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = track.artists,
                style = MaterialTheme.typography.bodyLarge,
                color = YtmTokens.TextDim,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(16.dp))

            // D-pad focusable seek bar (Left/Right jumps +/-10s)
            TvSurface(
                onClick = { vm.player.togglePlayPause() },
                shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(10.dp)),
                colors = ClickableSurfaceDefaults.colors(
                    containerColor = Color.Transparent,
                    focusedContainerColor = Color.White.copy(alpha = 0.08f),
                ),
                border = ClickableSurfaceDefaults.border(
                    focusedBorder = Border(BorderStroke(2.dp, accent), shape = RoundedCornerShape(10.dp)),
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .onPreviewKeyEvent { ev ->
                        if (ev.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                        when (ev.key) {
                            Key.DirectionLeft -> {
                                vm.player.seekBy(-10_000L)
                                true
                            }
                            Key.DirectionRight -> {
                                vm.player.seekBy(10_000L)
                                true
                            }
                            else -> false
                        }
                    },
            ) {
                TvNowPlayingProgressBlock(
                    vm = vm,
                    durationMs = playback.durationMs,
                    accent = accent,
                )
            }

            Spacer(Modifier.height(14.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TvCircleIconBtn(
                    icon = Icons.Rounded.Shuffle,
                    desc = "Shuffle",
                    accent = accent,
                    active = playback.shuffle,
                ) { vm.player.toggleShuffle() }

                TvCircleIconBtn(
                    icon = Icons.Rounded.SkipPrevious,
                    desc = "Previous",
                    accent = accent,
                ) { vm.player.skipPrevious() }

                TvCircleIconBtn(
                    icon = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    desc = "Play/Pause",
                    accent = accent,
                    active = true,
                    sizeDp = 60,
                ) { vm.player.togglePlayPause() }

                TvCircleIconBtn(
                    icon = Icons.Rounded.SkipNext,
                    desc = "Next",
                    accent = accent,
                ) { vm.player.skipNext() }

                TvCircleIconBtn(
                    icon = if (playback.repeatMode == RepeatMode.One) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                    desc = "Repeat",
                    accent = accent,
                    active = playback.repeatMode != RepeatMode.Off,
                ) { vm.player.cycleRepeatMode() }

                TvCircleIconBtn(
                    icon = if (track.liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    desc = "Like",
                    accent = accent,
                    active = track.liked,
                ) { vm.player.toggleCurrentLike() }
            }
        }

        // Right 58%: Top mode switcher + 10-foot Karaoke Lyrics or Queue
        Column(modifier = Modifier.weight(0.58f).fillMaxHeight()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    TvActionPill("Lyrics", null, accent, selected = rightTab == 0) { rightTab = 0 }
                    TvActionPill("Up Next (${playback.queue.size})", Icons.Rounded.QueueMusic, accent, selected = rightTab == 1) { rightTab = 1 }
                    if (playback.canSwitchSource) {
                        TvActionPill(
                            label = "Song",
                            icon = Icons.Rounded.MusicNote,
                            accent = accent,
                            selected = playback.sourceMode == MediaSourceMode.Song,
                        ) { vm.player.setSourceMode(MediaSourceMode.Song) }
                        TvActionPill(
                            label = if (playback.videoSwitching) "Video..." else "Video",
                            icon = Icons.Rounded.Videocam,
                            accent = accent,
                            selected = playback.sourceMode == MediaSourceMode.Video,
                        ) { vm.player.setSourceMode(MediaSourceMode.Video) }
                        if (playback.isShowingVideo) {
                            TvActionPill(
                                label = formatVideoQualityLabel(playback.preferredVideoQuality, playback.currentVideoHeight),
                                icon = Icons.Rounded.HighQuality,
                                accent = accent,
                            ) { showQualityDialog = true }
                            TvActionPill(
                                label = "Full",
                                icon = Icons.Rounded.Fullscreen,
                                accent = accent,
                            ) { onSetVideoFullscreen(true) }
                        }
                    }
                }
                TvActionPill("Close", Icons.Rounded.Close, accent, onClick = onClose)
            }
            Spacer(Modifier.height(14.dp))
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .clip(YtmTokens.PanelShape)
                    .background(YtmTokens.GlassPanel)
                    .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape),
            ) {
                if (rightTab == 0) {
                    ScopedKaraokeLyricsView(
                        vm = vm,
                        playback = playback,
                        accent = accent,
                        isTvMode = true,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    LazyColumn(
                        contentPadding = PaddingValues(14.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        itemsIndexed(playback.queue) { idx, qTrack ->
                            TvTrackRow(
                                track = qTrack,
                                index = idx + 1,
                                isPlaying = idx == playback.currentIndex,
                                accent = accent,
                                onClick = { vm.player.jumpToQueueIndex(idx) },
                                onMore = { vm.openTrackMenu(qTrack) },
                            )
                        }
                    }
                }
            }
        }
    }

    if (showQualityDialog) {
        TvVideoQualityDialog(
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
private fun TvVideoQualityDialog(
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
                .width(420.dp)
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF5151219))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "Video quality",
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

            val autoLabel = if (selectedQuality <= 0) {
                if (currentHeight > 0) "• Auto (up to 1080p • ${currentHeight}p)" else "• Auto (up to 1080p)"
            } else {
                "Auto (up to 1080p)"
            }
            TvSimpleRow(autoLabel, accent) {
                onSelect(0)
                onDismiss()
            }
            heights.forEach { h ->
                val base = formatVideoQualityLabel(h, h)
                val label = if (selectedQuality == h) "• $base" else base
                TvSimpleRow(label, accent) {
                    onSelect(h)
                    onDismiss()
                }
            }
            TvSimpleRow("Cancel", accent, onDismiss)
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvCircleIconBtn(
    icon: ImageVector,
    desc: String,
    accent: Color,
    active: Boolean = false,
    sizeDp: Int = 46,
    onClick: () -> Unit,
) {
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(CircleShape),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = if (active) accent else Color.White.copy(alpha = 0.10f),
            focusedContainerColor = accent.copy(alpha = 0.85f),
            contentColor = if (active) Color.Black else YtmTokens.Text,
            focusedContentColor = Color.Black,
        ),
        border = ClickableSurfaceDefaults.border(
            focusedBorder = Border(BorderStroke(2.5.dp, Color.White), shape = CircleShape),
        ),
        scale = ClickableSurfaceDefaults.scale(focusedScale = 1.12f),
    ) {
        Box(modifier = Modifier.size(sizeDp.dp), contentAlignment = Alignment.Center) {
            Icon(icon, contentDescription = desc, modifier = Modifier.size((sizeDp / 2).dp))
        }
    }
}

@Composable
private fun TvTrackActionsDialog(
    track: FfiTrack,
    accent: Color,
    onDismiss: () -> Unit,
    onPlay: () -> Unit,
    onPlayNext: () -> Unit,
    onAddQueue: () -> Unit,
    onStartRadio: () -> Unit,
    onOpenArtist: (() -> Unit)?,
    onOpenAlbum: (() -> Unit)?,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .width(420.dp)
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF0151219))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(track.title, style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(track.artists, style = MaterialTheme.typography.bodySmall, color = YtmTokens.TextDim, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.height(6.dp))
            TvSimpleRow("Play now", accent, onPlay)
            TvSimpleRow("Play next", accent, onPlayNext)
            TvSimpleRow("Add to queue", accent, onAddQueue)
            TvSimpleRow("Start radio", accent, onStartRadio)
            onOpenArtist?.let { TvSimpleRow("Go to artist", accent, it) }
            onOpenAlbum?.let { TvSimpleRow("Go to album", accent, it) }
            TvSimpleRow("Cancel", accent, onDismiss)
        }
    }
}

@Composable
private fun TvQrSignInDialog(
    accent: Color,
    onCookieReceived: (String) -> Unit,
    onFallbackWebView: () -> Unit,
    onDismiss: () -> Unit,
) {
    var handoffUrl by remember { mutableStateOf<String?>(null) }
    var qrBitmap by remember { mutableStateOf<Bitmap?>(null) }
    val scope = rememberCoroutineScope()

    DisposableEffect(Unit) {
        val server = TvLoginServer { cookie ->
            scope.launch(Dispatchers.Main) {
                onCookieReceived(cookie)
            }
        }
        val url = server.start()
        handoffUrl = url
        qrBitmap = url?.let { TvLoginServer.generateQrBitmap(it, 320) }
        onDispose {
            server.stop()
        }
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Row(
            modifier = Modifier
                .width(720.dp)
                .clip(YtmTokens.PanelShape)
                .background(Color(0xF5141118))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
                .padding(28.dp),
            horizontalArrangement = Arrangement.spacedBy(28.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(260.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color.White),
                contentAlignment = Alignment.Center,
            ) {
                qrBitmap?.let { bmp ->
                    Image(
                        bitmap = bmp.asImageBitmap(),
                        contentDescription = "QR code for phone login",
                        modifier = Modifier.fillMaxSize().padding(12.dp),
                    )
                } ?: Text("No Wi-Fi LAN IP found", color = Color.Black, style = MaterialTheme.typography.bodySmall)
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Sign in to YouTube Music",
                    style = MaterialTheme.typography.headlineSmall,
                    color = YtmTokens.Text,
                    fontWeight = FontWeight.Bold,
                )
                Text(
                    text = "1. Scan this QR code on your phone (same Wi-Fi).\n2. Open music.youtube.com, copy your session Cookie header, and paste it on the page.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = YtmTokens.TextDim,
                    lineHeight = 22.sp,
                )
                handoffUrl?.let { url ->
                    Text(
                        text = url,
                        style = MaterialTheme.typography.titleSmall,
                        color = accent,
                    )
                }
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    TvActionPill("Sign in on TV (WebView)", null, accent, onClick = onFallbackWebView)
                    TvActionPill("Cancel", null, accent, onClick = onDismiss)
                }
            }
        }
    }
}

@Composable
private fun TvLoadingBox(accent: Color) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = accent)
    }
}

@Composable
private fun TvErrorBox(
    message: String,
    accent: Color,
    onRetry: () -> Unit,
) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(message, color = YtmTokens.TextDim)
            Spacer(Modifier.height(14.dp))
            TvActionPill("Retry", Icons.Rounded.Refresh, accent, selected = true, onClick = onRetry)
        }
    }
}

@Composable
private fun TvNowPlayingProgressBlock(
    vm: MainViewModel,
    durationMs: Long,
    accent: Color,
) {
    val positionMs by vm.positionMs.collectAsStateWithLifecycle()
    val progress = if (durationMs > 0) {
        (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    } else {
        0f
    }
    Column(modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
        LinearProgressIndicator(
            progress = { progress },
            color = accent,
            trackColor = Color.White.copy(alpha = 0.18f),
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(999.dp)),
        )
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(formatDurationMs(positionMs), style = MaterialTheme.typography.labelSmall, color = YtmTokens.TextDim)
            Text(formatDurationMs(durationMs), style = MaterialTheme.typography.labelSmall, color = YtmTokens.TextDim)
        }
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
