package com.ytmrs.android.ui.tv

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.graphics.Bitmap
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.AccountCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Explore
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Fullscreen
import androidx.compose.material.icons.rounded.FullscreenExit
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Share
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
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.tv.material3.Border
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.ExperimentalTvMaterial3Api
import androidx.tv.material3.Surface as TvSurface
import coil.compose.AsyncImage
import coil.imageLoader
import coil.request.ImageRequest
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
import com.ytmrs.android.ui.components.rememberUpNextListController
import com.ytmrs.android.ui.components.sharePlaylistExport
import com.ytmrs.android.ui.theme.YtmTokens
import com.ytmrs.android.ui.theme.YtmTvTypography
import com.ytmrs.android.voice.VOICE_LANGUAGE_PRESETS
import com.ytmrs.android.voice.VoiceLanguageOption
import uniffi.ytm_android_ffi.FfiAccountInfo
import uniffi.ytm_android_ffi.FfiCard
import uniffi.ytm_android_ffi.FfiChip
import uniffi.ytm_android_ffi.FfiShelf
import uniffi.ytm_android_ffi.FfiTrack
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map

private val LocalTvReduceMotion = staticCompositionLocalOf { false }

/**
 * Remembers the last focused browse item so closing Now Playing can put the
 * remote back where it was instead of jumping to the top. A [FocusRequester]
 * itself does not survive the browse tree being disposed while the player is
 * open (`remember` recreates it on return), so items register their *current*
 * requester under a stable key here, and the key is what gets restored.
 * Lives in `TvApp`, so the map itself survives disposal.
 */
private class TvFocusMemory {
    var targetKey: String? = null
    val requesters = mutableMapOf<String, FocusRequester>()
}

private val LocalTvFocusMemory = staticCompositionLocalOf<TvFocusMemory?> { null }

/** Registers [requester] under [key] for [TvFocusMemory] restore while composed. */
@Composable
private fun TvFocusKey(requester: FocusRequester, key: String?) {
    val memory = LocalTvFocusMemory.current ?: return
    if (key == null) return
    DisposableEffect(key, requester) {
        memory.requesters[key] = requester
        onDispose {
            if (memory.requesters[key] == requester) {
                memory.requesters.remove(key)
            }
        }
    }
}

/** TV focus scale, disabled when the user asked for reduced motion. */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun tvFocusScale(focusedScale: Float) =
    ClickableSurfaceDefaults.scale(
        focusedScale = if (LocalTvReduceMotion.current) 1f else focusedScale,
    )

/**
 * Short-tween focus zoom drawn as a plain graphicsLayer. Pair with
 * `scale = tvFocusScale(1f)` on the surface so the library's own scale
 * spring stays settled at 1. The library spring keeps animating for
 * several hundred ms after every D-pad move; on low-end TV GPUs that means
 * the highlight never settles before the next press and each tap costs a
 * dozen animating frames. A 110ms tween reads the same from across the
 * room and settles in a handful of frames.
 */
@Composable
private fun Modifier.tvFocusZoom(focusedScale: Float): Modifier {
    var focused by remember { mutableStateOf(false) }
    val reduceMotion = LocalTvReduceMotion.current
    val scale by animateFloatAsState(
        targetValue = if (focused && !reduceMotion) focusedScale else 1f,
        animationSpec = tween(durationMillis = 110, easing = FastOutSlowInEasing),
        label = "tvFocusZoom",
    )
    return this
        .onFocusChanged { focused = it.hasFocus }
        .graphicsLayer { scaleX = scale; scaleY = scale }
}

/**
 * D-pad focus moves make lazy lists animate a scroll to reveal the newly
 * focused item. The platform default spec keeps the whole viewport
 * redrawing for ~300ms after each press; on weak TV GPUs that is most of
 * the perceived browsing lag. 120ms keeps the motion readable while
 * settling in a few frames.
 */
@OptIn(ExperimentalFoundationApi::class)
private val tvBringIntoViewSpec = object : BringIntoViewSpec {
    override val scrollAnimationSpec: AnimationSpec<Float> = tween(120)
}

private fun AppRoute.stableKey(): String = when (this) {
    AppRoute.Home -> "home"
    AppRoute.Explore -> "explore"
    AppRoute.Search -> "search"
    AppRoute.Library -> "library"
    AppRoute.Settings -> "settings"
    is AppRoute.Mood -> "mood:$params"
    is AppRoute.Collection -> "collection:$id:$isAlbum"
    is AppRoute.Artist -> "artist:$id"
}

/**
 * The browse item a route should put the remote on when it opens and nothing
 * else (a per-screen landing effect, or the item focused before navigating
 * away and back) has claimed it. Matches the `memoryKey`s those items
 * register with [TvFocusMemory]; routes not listed fall back to restoring
 * the previously focused item, then to the header account pill.
 */
private fun AppRoute.tvLandingKey(): String? = when (this) {
    AppRoute.Home -> "hero:play"
    AppRoute.Search -> "search:field"
    is AppRoute.Collection -> "collection:play-all"
    is AppRoute.Artist -> "artist:play-top"
    AppRoute.Settings -> "settings:account-action"
    AppRoute.Explore, AppRoute.Library, is AppRoute.Mood -> null
}

/**
 * Android TV (10-foot D-pad) shell:
 * - Collapsible icon/label rail: fixed collapsed rail plus an overlay panel
 *   that slides in with a layout offset (browse content never relayouts or
 *   recomposes while the drawer animates)
 * - 48dp / 27dp overscan safe padding
 * - Focusable cards & track rows with dynamic sleeve accent border + scale
 * - Global media key (`MediaPlayPause`, `MediaNext`, `MediaPrevious`, `Back`) handling
 * - 16:9 Split Now Playing / 10-foot Karaoke screen with `FLAG_KEEP_SCREEN_ON`
 * - QR + LAN phone cookie handoff dialog with WebView fallback
 */
@OptIn(ExperimentalTvMaterial3Api::class, ExperimentalFoundationApi::class)
@Composable
fun TvApp(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestWebViewSignIn: () -> Unit,
    onRequestVoiceSearch: (() -> Unit)? = null,
    onRequestRecognizeSong: (() -> Unit)? = null,
) {
    var showTvSignIn by remember { mutableStateOf(false) }
    var tvVideoFullscreen by remember { mutableStateOf(false) }
    // Custom overlay drawer (see TvDrawerPanel): the expanded panel is
    // composed at its final size and only moved by a layout offset,
    // so opening/closing it never relayouts or recomposes the browse content.
    // The library drawers animate the sheet width (animateContentSize +
    // per-item width animations), which on the Chromecast costs ~90-120ms
    // GPU-bound frames for the whole open/close animation.
    var drawerOpen by rememberSaveable { mutableStateOf(false) }
    val drawerProgress = remember { Animatable(0f) }
    var drawerPanelMounted by remember { mutableStateOf(false) }
    // Landing spot of last resort, on the header account pill: the header has
    // no Menu/Back buttons any more (Left opens the drawer, remote Back pops
    // the route), so this only catches routes whose own landing item has not
    // claimed the remote by the time the route-change effect below runs.
    val headerFallbackFocus = remember { FocusRequester() }
    val drawerFocus = remember { FocusRequester() }
    val browseFocusMemory = remember { TvFocusMemory() }
    val focusManager = LocalFocusManager.current
    val saveableStateHolder = rememberSaveableStateHolder()
    var rootHasFocus by remember { mutableStateOf(false) }

    // The currently composed browse item registered under [key], focused.
    fun requestFocusForKey(key: String?): Boolean =
        key?.let { browseFocusMemory.requesters[it] }?.let {
            runCatching { it.requestFocus(); true }.getOrDefault(false)
        } ?: false

    val openDrawer: () -> Unit = { drawerOpen = true }
    // Closing because focus moved into the browse content must not yank
    // the remote back (see the drawerOpen effect below); Back/Select closes
    // hand focus back to the browse item focused before the drawer opened.
    var drawerRestoreFocusOnClose by remember { mutableStateOf(true) }
    fun closeDrawer(restoreFocus: Boolean = true) {
        drawerRestoreFocusOnClose = restoreFocus
        drawerOpen = false
    }
    // Read lazily where hero rotation is decided, so opening the drawer does
    // not recompose the whole TV shell.
    val drawerOpenState = remember { derivedStateOf { drawerOpen } }

    // Always leave the remote somewhere; otherwise focus is lost after
    // Back/navigation. A per-screen landing effect (Home hero, a playlist's
    // Play all, ...) runs sooner and updates the remembered target, so only
    // step in when none did: restore the item focused before navigating away
    // (the Back case), else the new route's landing item, else the header.
    LaunchedEffect(ui.currentRoute) {
        val previousTargetKey = browseFocusMemory.targetKey
        delay(350)
        // The drawer-close effect below may have parked the remote on the
        // header account pill in the meantime; that is the fallback, not a
        // landing claiming this route, so it does not count here.
        val claimedKey = browseFocusMemory.targetKey
        if (claimedKey != previousTargetKey && claimedKey != "header:account") {
            return@LaunchedEffect
        }
        if (previousTargetKey != "header:account" && requestFocusForKey(previousTargetKey)) {
            return@LaunchedEffect
        }
        if (requestFocusForKey(ui.currentRoute.tvLandingKey())) return@LaunchedEffect
        runCatching { headerFallbackFocus.requestFocus() }
    }

    LaunchedEffect(drawerOpen) {
        if (drawerOpen) {
            drawerPanelMounted = true
            drawerProgress.animateTo(1f, tween(220, easing = FastOutSlowInEasing))
        } else {
            drawerProgress.animateTo(0f, tween(180, easing = FastOutSlowInEasing))
            drawerPanelMounted = false
        }
    }

    LaunchedEffect(drawerOpen) {
        if (drawerOpen) {
            delay(80)
            runCatching { drawerFocus.requestFocus() }
        } else if (drawerRestoreFocusOnClose) {
            // The focused drawer item is gone; hand the remote back to the
            // browse item focused before the drawer opened (drawer items
            // never replace it in the focus memory).
            // (Focus-leave closes skip this: the user just navigated into the
            // browse content themselves and the remote should stay there.)
            delay(120)
            // Selecting a route in the drawer closes it too: the remembered
            // item belongs to the previous route then, so try the new
            // route's landing item before dropping to the header fallback
            // (which the route-change effect treats as unclaimed anyway).
            if (!requestFocusForKey(browseFocusMemory.targetKey) &&
                !requestFocusForKey(ui.currentRoute.tvLandingKey())
            ) {
                runCatching { headerFallbackFocus.requestFocus() }
            }
        }
    }

    // Now Playing replaces the whole screen; its focused transport button is
    // disposed on close. Snapshot the browse item that was focused when the
    // player opened and put the remote back on it, so the user resumes
    // browsing where they left off instead of jumping to the top.
    var wasNowPlayingOpen by remember { mutableStateOf(false) }
    var focusToRestoreKey by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(ui.nowPlayingOpen) {
        if (ui.nowPlayingOpen) {
            focusToRestoreKey = browseFocusMemory.targetKey
        } else if (wasNowPlayingOpen) {
            // Wait out the close transition and the focus system's own
            // restoration, which otherwise wins the race back to the hero.
            // By now the browse tree has recomposed and re-registered its
            // requesters under their stable keys.
            delay(500)
            val target = focusToRestoreKey?.let { browseFocusMemory.requesters[it] }
            val restored = target?.let {
                runCatching { it.requestFocus(); true }.getOrDefault(false)
            } ?: false
            if (!restored) {
                runCatching { headerFallbackFocus.requestFocus() }
            }
        }
        wasNowPlayingOpen = ui.nowPlayingOpen
    }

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
                Key.Menu -> {
                    openDrawer()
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
                        drawerOpen -> {
                            closeDrawer()
                            true
                        }
                        else -> vm.popBack()
                    }
                }
                else -> false
            }
        }
        .onFocusChanged { rootHasFocus = it.hasFocus }
        .onKeyEvent { event ->
            if (
                event.type != KeyEventType.KeyDown ||
                event.key != Key.DirectionLeft ||
                !rootHasFocus ||
                ui.nowPlayingOpen ||
                tvVideoFullscreen ||
                drawerOpen
            ) {
                return@onKeyEvent false
            }
            // The usual 10-foot gesture: Left at the left edge opens the nav drawer.
            if (!focusManager.moveFocus(FocusDirection.Left)) {
                openDrawer()
            }
            true
        }

    MaterialTheme(
        colorScheme = MaterialTheme.colorScheme,
        typography = YtmTvTypography,
    ) {
        CompositionLocalProvider(
            LocalTvReduceMotion provides ui.reduceMotion,
            LocalTvFocusMemory provides browseFocusMemory,
            LocalBringIntoViewSpec provides tvBringIntoViewSpec,
        ) {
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
                    // Overlay drawer: browse content keeps a constant layout
                    // (start inset = collapsed rail + overscan) while the
                    // expanded panel slides over it. Only the panel itself
                    // moves; the browse content never relayouts.
                    Box(modifier = Modifier.fillMaxSize()) {
                        // Start inset is the collapsed rail width plus the
                        // usual 48dp overscan inset; constant in both drawer
                        // states because the panel overlays instead of pushing.
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(
                                    start = TvRailWidth + 48.dp,
                                    end = 48.dp,
                                    top = 27.dp,
                                    bottom = 27.dp,
                                ),
                        ) {
                            TvHeaderBar(
                                ui = ui,
                                playback = playback,
                                accent = accent,
                                headerFallbackFocus = headerFallbackFocus,
                                onRefresh = { vm.refreshCurrent() },
                                onOpenNowPlaying = { vm.setNowPlayingOpen(true) },
                                onOpenSignIn = { showTvSignIn = true },
                                onRequestRecognizeSong = onRequestRecognizeSong,
                            )
                            Spacer(Modifier.height(14.dp))
                            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                                saveableStateHolder.SaveableStateProvider(ui.currentRoute.stableKey()) {
                                    TvRouteBody(
                                        vm = vm,
                                        ui = ui,
                                        playback = playback,
                                        accent = accent,
                                        onRequestSignIn = { showTvSignIn = true },
                                        onRequestVoiceSearch = onRequestVoiceSearch,
                                        onRequestRecognizeSong = onRequestRecognizeSong,
                                        drawerOpen = { drawerOpenState.value },
                                    )
                                }
                            }
                            // Persistent footer player (like the phone/car mini
                            // players): visible on every browse route while a
                            // track is loaded, so Now Playing is one D-pad Down
                            // plus Select away instead of a trip to the header.
                            playback.currentTrack?.let {
                                Spacer(Modifier.height(14.dp))
                                TvNowPlayingBar(
                                    vm = vm,
                                    playback = playback,
                                    accent = accent,
                                    onOpenNowPlaying = { vm.setNowPlayingOpen(true) },
                                )
                            }
                        }

                        // Collapsed icon rail; focusing an icon opens the panel.
                        TvDrawerRail(
                            ui = ui,
                            playback = playback,
                            accent = accent,
                            drawerOpen = drawerOpen,
                            progress = drawerProgress,
                            onOpen = openDrawer,
                        )

                        if (drawerPanelMounted) {
                            TvDrawerPanel(
                                ui = ui,
                                playback = playback,
                                accent = accent,
                                panelFocusable = drawerOpen,
                                firstItemFocus = drawerFocus,
                                progress = drawerProgress,
                                onSelectRoute = { route ->
                                    vm.navigateTop(route)
                                    closeDrawer()
                                },
                                onOpenNowPlaying = {
                                    vm.setNowPlayingOpen(true)
                                    closeDrawer()
                                },
                                onFocusLeft = { closeDrawer(restoreFocus = false) },
                            )
                        }
                    }
                }
        
                ui.actionTrack?.let { track ->
                    TvTrackActionsDialog(
                        track = track,
                        accent = accent,
                        onDismiss = { vm.dismissTrackMenu() },
                        onPlay = {
                            playTrackAndOpenPlayer(vm, listOf(track), 0, playback.currentTrack?.id)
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
    }
}

private val TvRailWidth = 80.dp
private val TvPanelWidth = 280.dp
private val TvDrawerBackground = Color(0xFF100D14)
private val TvDrawerItemHeight = 56.dp
private val TvDrawerItemHeightTwoLine = 64.dp

private val TvDrawerItems = listOf(
    Triple(AppRoute.Home, "Home", Icons.Rounded.Home),
    Triple(AppRoute.Explore, "Explore", Icons.Rounded.Explore),
    Triple(AppRoute.Search, "Search", Icons.Rounded.Search),
    Triple(AppRoute.Library, "Library", Icons.Rounded.LibraryMusic),
    Triple(AppRoute.Settings, "Settings", Icons.Rounded.Settings),
)

/**
 * The launcher icon at sidebar size. Draws the adaptive icon's foreground
 * PNG on the same black the adaptive background declares, clipped to a
 * rounded square, so it reads as the app icon without depending on the
 * launcher's mask shape.
 */
@Composable
private fun TvAppIcon(size: Dp, contentDescription: String? = null) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(size / 4f))
            .background(Color.Black),
        contentAlignment = Alignment.Center,
    ) {
        Image(
            painter = painterResource(R.mipmap.ic_launcher_foreground),
            contentDescription = contentDescription,
            modifier = Modifier.fillMaxSize(),
        )
    }
}

/**
 * Collapsed icon rail, always composed at a fixed 80dp width. Focusing an
 * icon opens the expanded panel (the usual 10-foot gesture).
 */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvDrawerRail(
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    drawerOpen: Boolean,
    progress: Animatable<Float, AnimationVector1D>,
    onOpen: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(TvRailWidth)
            .fillMaxHeight()
            .background(TvDrawerBackground)
            .padding(horizontal = 12.dp, vertical = 27.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            TvAppIcon(size = 40.dp, contentDescription = "Music")
        }

        // Guard against the focus system handing focus back to a rail icon
        // while the panel is animating closed (items become unfocusable);
        // only a settled-closed rail may open the drawer on focus.
        val openOnFocus: () -> Boolean = { !drawerOpen && progress.value <= 0f }

        TvDrawerItems.forEach { (route, label, icon) ->
            val selected = !ui.nowPlayingOpen && ui.currentRoute == route
            TvDrawerIconItem(
                selected = selected,
                accent = accent,
                openOnFocus = openOnFocus,
                onOpen = onOpen,
                onClick = onOpen,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = label,
                    tint = if (selected) accent else YtmTokens.TextDim,
                )
            }
        }

        Spacer(Modifier.weight(1f))

        playback.currentTrack?.let { cur ->
            TvDrawerIconItem(
                selected = ui.nowPlayingOpen,
                accent = accent,
                height = TvDrawerItemHeightTwoLine,
                openOnFocus = openOnFocus,
                onOpen = onOpen,
                onClick = onOpen,
            ) {
                TvThumb(
                    url = cur.thumbUrl,
                    contentDescription = cur.title,
                    size = 28.dp,
                    shape = RoundedCornerShape(6.dp),
                )
            }
        }
    }
}

/**
 * Expanded drawer panel. Composed at its final size only while the drawer
 * is open or animating; the open/close animation is a layout offset of the
 * panel alone, so the browse content behind it never relayouts or
 * recomposes per frame.
 */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvDrawerPanel(
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    panelFocusable: Boolean,
    firstItemFocus: FocusRequester,
    progress: Animatable<Float, AnimationVector1D>,
    onSelectRoute: (AppRoute) -> Unit,
    onOpenNowPlaying: () -> Unit,
    onFocusLeft: () -> Unit,
) {
    val panelWidthPx = with(LocalDensity.current) { TvPanelWidth.toPx() }
    // Close when focus leaves the panel for the browse content (e.g. Right
    // out of the drawer), like the library drawer does. The had-focus guard
    // stops the panel's initial unfocused state (it mounts before the open
    // effect moves focus into it) from closing the drawer immediately.
    var panelHadFocus by remember { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .width(TvPanelWidth)
            .fillMaxHeight()
            // Layout-phase offset, deliberately not a graphicsLayer: a
            // layer would be composited as a separate full-screen texture
            // every animation frame, which measured slower on the
            // Chromecast GPU than remeasuring this small panel subtree
            // while its (single-layer) damage stays in the left strip.
            .offset { IntOffset((-panelWidthPx * (1f - progress.value)).roundToInt(), 0) }
            .background(TvDrawerBackground)
            .padding(horizontal = 12.dp, vertical = 27.dp)
            .onFocusChanged { state ->
                if (state.hasFocus) {
                    panelHadFocus = true
                } else if (panelHadFocus && panelFocusable) {
                    onFocusLeft()
                }
            }
            .focusGroup(),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            TvAppIcon(size = 36.dp)
            Spacer(Modifier.width(10.dp))
            Text(
                text = "Music",
                style = MaterialTheme.typography.titleMedium,
                color = YtmTokens.Text,
                fontWeight = FontWeight.ExtraBold,
            )
        }

        TvDrawerItems.forEach { (route, label, icon) ->
            val selected = !ui.nowPlayingOpen && ui.currentRoute == route
            TvDrawerPanelItem(
                selected = selected,
                accent = accent,
                focusable = panelFocusable,
                focusRequester = if (route == AppRoute.Home) firstItemFocus else null,
                onClick = { onSelectRoute(route) },
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = label,
                    tint = if (selected) accent else YtmTokens.TextDim,
                )
                Spacer(Modifier.width(12.dp))
                Text(label, style = MaterialTheme.typography.titleMedium, maxLines = 1)
            }
        }

        Spacer(Modifier.weight(1f))

        playback.currentTrack?.let { cur ->
            TvDrawerPanelItem(
                selected = ui.nowPlayingOpen,
                accent = accent,
                focusable = panelFocusable,
                focusRequester = null,
                height = TvDrawerItemHeightTwoLine,
                onClick = onOpenNowPlaying,
            ) {
                TvThumb(
                    url = cur.thumbUrl,
                    contentDescription = cur.title,
                    size = 28.dp,
                    shape = RoundedCornerShape(6.dp),
                )
                Spacer(Modifier.width(12.dp))
                Column {
                    Text(
                        "Now Playing",
                        style = MaterialTheme.typography.bodyLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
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
private fun TvDrawerIconItem(
    selected: Boolean,
    accent: Color,
    height: Dp = TvDrawerItemHeight,
    openOnFocus: () -> Boolean,
    onOpen: () -> Unit,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(999.dp)),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = if (selected) Color.White.copy(alpha = 0.12f) else Color.Transparent,
            contentColor = YtmTokens.TextDim,
            focusedContainerColor = accent.copy(alpha = 0.24f),
            focusedContentColor = YtmTokens.Text,
        ),
        scale = tvFocusScale(1f),
        modifier = Modifier
            .width(56.dp)
            .height(height)
            .onFocusChanged { if (it.hasFocus && openOnFocus()) onOpen() },
    ) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { content() }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvDrawerPanelItem(
    selected: Boolean,
    accent: Color,
    focusable: Boolean,
    focusRequester: FocusRequester?,
    height: Dp = TvDrawerItemHeight,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(999.dp)),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = if (selected) Color.White.copy(alpha = 0.12f) else Color.Transparent,
            contentColor = YtmTokens.TextDim,
            focusedContainerColor = accent.copy(alpha = 0.24f),
            focusedContentColor = YtmTokens.Text,
        ),
        scale = tvFocusScale(1f),
        modifier = Modifier
            .fillMaxWidth()
            .height(height)
            .focusProperties { canFocus = focusable }
            .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier),
    ) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { content() }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvHeaderBar(
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    headerFallbackFocus: FocusRequester,
    onRefresh: () -> Unit,
    onOpenNowPlaying: () -> Unit,
    onOpenSignIn: () -> Unit,
    onRequestRecognizeSong: (() -> Unit)? = null,
) {
    // No Menu/Back pills: pressing Left at the left edge opens the sidebar
    // drawer (see the root key handler in TvApp) and the remote's Back key
    // pops the route, so the header only carries the title and the actions
    // that are not navigation.
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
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
            modifier = Modifier.weight(1f).widthIn(min = 72.dp),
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
                scale = tvFocusScale(1f),
                modifier = Modifier.tvFocusZoom(1.04f),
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
                        modifier = Modifier.widthIn(max = 150.dp),
                    )
                }
            }
        }

        // Recognize and Refresh are icon-only on TV so the now-playing chip
        // and the account chip always fit on screen; their labels would
        // push the account name off the right edge.
        if (onRequestRecognizeSong != null) {
            TvCircleIconBtn(
                icon = Icons.Rounded.Headphones,
                desc = stringResource(R.string.recognize_song_label),
                accent = accent,
                sizeDp = 44,
                onClick = onRequestRecognizeSong,
            )
        }

        TvCircleIconBtn(
            icon = Icons.Rounded.Refresh,
            desc = "Refresh",
            accent = accent,
            sizeDp = 44,
            onClick = onRefresh,
        )

        TvAccountPill(
            account = ui.account,
            accent = accent,
            focusRequester = headerFallbackFocus,
            onClick = onOpenSignIn,
        )
    }
}

/**
 * Persistent footer player shown on every browse route while a track is
 * loaded. The metadata area (artwork, title, artist and the "Now Playing"
 * hint) is the quick route into the full-screen player; the transport
 * buttons next to it stay usable without leaving the current screen, as on
 * the phone and car mini players. The bar itself is not one big click
 * target on purpose: on TV the focus has to land on individual controls,
 * and a focusable container would swallow the D-pad navigation between them.
 */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvNowPlayingBar(
    vm: MainViewModel,
    playback: PlaybackState,
    accent: Color,
    onOpenNowPlaying: () -> Unit,
) {
    val track = playback.currentTrack ?: return
    val focusMemory = LocalTvFocusMemory.current
    val openFocus = remember { FocusRequester() }
    TvFocusKey(openFocus, "footer:open-now-playing")

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .height(84.dp)
            .clip(YtmTokens.PlayerBarShape)
            .background(Color(0xF214111A))
            .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PlayerBarShape),
    ) {
        TvFooterTopLine()
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            TvSurface(
                onClick = onOpenNowPlaying,
                shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(12.dp)),
                colors = ClickableSurfaceDefaults.colors(
                    containerColor = Color.Transparent,
                    focusedContainerColor = accent.copy(alpha = 0.22f),
                    contentColor = YtmTokens.Text,
                    focusedContentColor = YtmTokens.Text,
                ),
                border = ClickableSurfaceDefaults.border(
                    focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = RoundedCornerShape(12.dp)),
                ),
                scale = tvFocusScale(1f),
                modifier = Modifier
                    .weight(1f)
                    .tvFocusZoom(1.02f)
                    .focusRequester(openFocus)
                    .onFocusChanged {
                        if (it.isFocused) focusMemory?.targetKey = "footer:open-now-playing"
                    },
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TvThumb(
                        url = track.thumbUrl,
                        contentDescription = track.title,
                        size = 54.dp,
                        shape = YtmTokens.ThumbShape,
                        background = YtmTokens.GlassPanel,
                    )
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (playback.isBuffering) {
                                // Determinate on purpose: an indeterminate
                                // spinner animates continuously while
                                // buffering, costing constant frames in browse.
                                CircularProgressIndicator(
                                    progress = { 0.75f },
                                    color = accent,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(16.dp),
                                )
                            } else {
                                Icon(
                                    imageVector = Icons.Rounded.GraphicEq,
                                    contentDescription = null,
                                    tint = if (playback.isPlaying) accent else YtmTokens.TextDim,
                                    modifier = Modifier.size(17.dp),
                                )
                            }
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = track.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = YtmTokens.Text,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        if (track.artists.isNotBlank()) {
                            Text(
                                text = track.artists,
                                style = MaterialTheme.typography.bodySmall,
                                color = YtmTokens.TextDim,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    Spacer(Modifier.width(12.dp))
                    Text(
                        text = "Now Playing",
                        style = MaterialTheme.typography.labelLarge,
                        color = accent,
                        maxLines = 1,
                    )
                    Icon(
                        imageVector = Icons.Rounded.KeyboardArrowUp,
                        contentDescription = "Open Now Playing",
                        tint = accent,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }

            TvCircleIconBtn(
                icon = if (track.liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                desc = "Like",
                accent = accent,
                active = track.liked,
                sizeDp = 48,
            ) { vm.player.toggleCurrentLike() }

            TvCircleIconBtn(
                icon = Icons.Rounded.SkipPrevious,
                desc = "Previous",
                accent = accent,
                sizeDp = 48,
            ) { vm.player.skipPrevious() }

            TvCircleIconBtn(
                icon = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                desc = "Play/Pause",
                accent = accent,
                active = true,
                sizeDp = 54,
            ) { vm.player.togglePlayPause() }

            TvCircleIconBtn(
                icon = Icons.Rounded.SkipNext,
                desc = "Next",
                accent = accent,
                sizeDp = 48,
            ) { vm.player.skipNext() }
        }
    }
}

/**
 * Static separator line along the top edge of the footer bar.
 *
 * Deliberately shows no live progress. Measured on the Chromecast:
 * every periodic redraw here costs a full ~34ms GPU composite frame
 * on this hardware, and any redraw cadence (the ~30fps position
 * ticker, a 4Hz bucket, even a 1Hz poll) rendered idle browse while
 * music played at 13-456 frames per 12s vs 0 frames in the pre-footer
 * build — and those hitch frames land inside focus/screen animations,
 * which reads as UI lag. The footer therefore never invalidates on a
 * timer; live position stays on the Now Playing screen, which owns
 * the 30fps ticker for karaoke/seek.
 */
@Composable
private fun TvFooterTopLine() {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(3.dp)
            .background(Color.White.copy(alpha = 0.12f)),
    )
}

/**
 * Account chip for the TV header: avatar (photo or initial) plus the account
 * name ellipsized inside a fixed budget, so long names shorten gracefully
 * instead of being pushed off screen by the other header items.
 */
@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvAccountPill(
    account: FfiAccountInfo,
    accent: Color,
    onClick: () -> Unit,
    focusRequester: FocusRequester? = null,
) {
    val focusMemory = LocalTvFocusMemory.current
    val defaultFocus = remember { FocusRequester() }
    val pillFocus = focusRequester ?: defaultFocus
    TvFocusKey(pillFocus, "header:account")
    val signedIn = account.signedIn
    val name = account.name.ifBlank { if (signedIn) "Account" else "Sign in" }
    TvSurface(
        onClick = onClick,
        shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(999.dp)),
        colors = ClickableSurfaceDefaults.colors(
            containerColor = Color.White.copy(alpha = 0.08f),
            focusedContainerColor = accent.copy(alpha = 0.34f),
            contentColor = YtmTokens.Text,
            focusedContentColor = YtmTokens.Text,
        ),
        border = ClickableSurfaceDefaults.border(
            border = Border(BorderStroke(1.dp, YtmTokens.GlassBorder), shape = RoundedCornerShape(999.dp)),
            focusedBorder = Border(BorderStroke(2.5.dp, accent), shape = RoundedCornerShape(999.dp)),
        ),
        scale = tvFocusScale(1f),
        modifier = Modifier
            .tvFocusZoom(1.05f)
            .focusRequester(pillFocus)
            .onFocusChanged {
                if (it.isFocused) focusMemory?.targetKey = "header:account"
            },
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val avatarUrl = account.avatarUrl
            if (signedIn && !avatarUrl.isNullOrBlank()) {
                TvThumb(
                    url = avatarUrl,
                    contentDescription = name,
                    size = 30.dp,
                    shape = CircleShape,
                )
            } else if (signedIn) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = name.firstOrNull()?.uppercase() ?: "A",
                        style = MaterialTheme.typography.labelLarge,
                        color = Color.Black,
                        fontWeight = FontWeight.Bold,
                    )
                }
            } else {
                Icon(
                    imageVector = Icons.Rounded.AccountCircle,
                    contentDescription = null,
                    tint = YtmTokens.TextDim,
                    modifier = Modifier.size(26.dp),
                )
            }
            Spacer(Modifier.width(8.dp))
            Text(
                text = name,
                style = MaterialTheme.typography.labelLarge,
                color = YtmTokens.Text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 140.dp),
            )
        }
    }
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvActionPill(
    label: String,
    icon: ImageVector?,
    accent: Color,
    selected: Boolean = false,
    modifier: Modifier = Modifier,
    focusRequester: FocusRequester? = null,
    memoryKey: String? = null,
    onClick: () -> Unit,
) {
    val focusMemory = LocalTvFocusMemory.current
    val defaultFocus = remember { FocusRequester() }
    val pillFocus = focusRequester ?: defaultFocus
    TvFocusKey(pillFocus, memoryKey)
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
        scale = tvFocusScale(1f),
        modifier = modifier
            .tvFocusZoom(1.05f)
            .focusRequester(pillFocus)
            .onFocusChanged {
                if (it.isFocused && memoryKey != null) focusMemory?.targetKey = memoryKey
            },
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
    onRequestRecognizeSong: (() -> Unit)?,
    drawerOpen: () -> Boolean = { false },
) {
    when (val route = ui.currentRoute) {
        AppRoute.Home -> TvHomeBody(vm, ui, playback, accent, drawerOpen)
        AppRoute.Explore -> TvExploreBody(vm, ui, playback, accent)
        is AppRoute.Mood -> TvMoodBody(vm, ui, playback, accent, route.params)
        AppRoute.Search -> TvSearchBody(vm, ui, playback, accent, onRequestVoiceSearch, onRequestRecognizeSong)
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
    drawerOpen: () -> Boolean = { false },
) {
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    // Hero rotation must not fight the user for frames while they browse:
    // a crossfade over the 720p artwork costs a burst of full-width redraws
    // exactly when focus/scroll animations need them. Pause it while the
    // list is scrolling or the hero has been scrolled past the first item.
    val heroRotationPaused by remember(listState, drawerOpen) {
        derivedStateOf {
            listState.isScrollInProgress || listState.firstVisibleItemIndex > 0 || drawerOpen()
        }
    }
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
    val heroes = remember(feed) { buildTvHeroes(feed.shelves) }
    val heroPlayFocus = remember { FocusRequester() }
    // Saveable so returning from Now Playing (which disposes this tree) does
    // not re-run the landing effect, steal focus to the hero, and scroll the
    // feed back to the very top.
    var heroFocusRequested by rememberSaveable { mutableStateOf(false) }

    // Landing on Home should put the remote straight on the banner's Play
    // action. The hero's own focus handling scrolls the feed to the very
    // top so the whole banner stays in frame (see TvHomeHero).
    LaunchedEffect(heroes.isNotEmpty()) {
        if (heroes.isEmpty() || heroFocusRequested) return@LaunchedEffect
        heroFocusRequested = true
        delay(180)
        runCatching { heroPlayFocus.requestFocus() }
    }

    LazyColumn(
        state = listState,
        verticalArrangement = Arrangement.spacedBy(6.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        if (heroes.isNotEmpty()) {
            item(key = "hero", contentType = "hero") {
                TvHomeHero(
                    heroes = heroes,
                    accent = accent,
                    playFocus = heroPlayFocus,
                    pauseRotation = { heroRotationPaused },
                    onActionFocused = {
                        scope.launch { listState.scrollToItem(0, 0) }
                    },
                    onPlay = { hero ->
                        val track = hero.track
                        if (track != null) {
                            playTrackAndOpenPlayer(vm, listOf(track), 0, playback.currentTrack?.id)
                        } else {
                            hero.card?.let(vm::openCard)
                        }
                    },
                    onOpen = { hero ->
                        val card = hero.card
                        val track = hero.track
                        val albumId = track?.albumId
                        val artistId = track?.artistId
                        when {
                            card != null -> vm.openCard(card)
                            albumId != null -> vm.pushRoute(
                                AppRoute.Collection(albumId, isAlbum = true, title = track.album ?: "Album"),
                            )
                            artistId != null -> vm.pushRoute(
                                AppRoute.Artist(artistId, track.artists),
                            )
                        }
                    },
                )
            }
        }
        if (feed.chips.isNotEmpty()) {
            item(key = "chips", contentType = "chips") {
                TvMoodChipsRow(feed.chips, accent) { chip -> vm.loadHome(chip.params) }
            }
        }
        tvShelfItems(feed.shelves, playback.currentTrack?.id, accent, vm, "home")
        if (ui.homeLoadingMore) {
            item(key = "loading-more", contentType = "loading") {
                Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = accent, modifier = Modifier.size(26.dp))
                }
            }
        }
    }
}

private data class TvHeroItem(
    val key: String,
    val kicker: String,
    val title: String,
    val subtitle: String,
    val imageUrl: String?,
    val explicit: Boolean,
    val card: FfiCard?,
    val track: FfiTrack?,
) {
    val hasDetails: Boolean
        get() = card != null || track?.albumId != null || track?.artistId != null
}

/**
 * Picks a handful of things to feature from the top of Home. Shelf titles are
 * localized, so this goes by position: the first cards from the first shelves
 * (Listen again / mixes / new releases) plus the first songs shelf (Quick picks).
 */
private fun buildTvHeroes(shelves: List<FfiShelf>): List<TvHeroItem> {
    val out = mutableListOf<TvHeroItem>()
    shelves.filter { it.cards.isNotEmpty() }.take(3).forEach { shelf ->
        shelf.cards.take(2).forEach { card ->
            val key = "card:${card.targetKind}:${card.targetId}"
            if (out.size < 6 && out.none { it.key == key }) {
                // Some first-shelf cards carry no title, only a descriptive
                // subtitle (or a playable song). Prefer a real title for the
                // big hero text and drop the subtitle rather than repeating it.
                val songTitle = card.songTrack?.title?.takeIf { it.isNotBlank() }
                val heroTitle = card.title.ifBlank { songTitle ?: card.subtitle }
                val heroSubtitle = if (card.title.isBlank()) "" else card.subtitle
                out += TvHeroItem(
                    key = key,
                    kicker = shelf.title,
                    title = heroTitle,
                    subtitle = heroSubtitle,
                    imageUrl = card.thumbUrl ?: card.songTrack?.thumbUrl,
                    explicit = card.explicit,
                    card = card,
                    track = card.songTrack,
                )
            }
        }
    }
    val trackShelf = shelves.firstOrNull { it.tracks.isNotEmpty() }
    trackShelf?.tracks?.take(2)?.forEach { track ->
        val duplicate = out.any { it.key == "track:${track.id}" || it.track?.id == track.id }
        if (out.size < 6 && !duplicate) {
            out += TvHeroItem(
                key = "track:${track.id}",
                kicker = trackShelf.title,
                title = track.title,
                subtitle = track.artists,
                imageUrl = track.thumbUrl,
                explicit = track.explicit,
                card = null,
                track = track,
            )
        }
    }
    return out
}

private fun heroImageUrl(url: String?): String? {
    if (url == null) return null
    if (!url.contains("googleusercontent.com") && !url.contains("ggpht.com")) return url
    val cut = url.lastIndexOf('=')
    if (cut <= 0) return url
    return url.substring(0, cut) + "=w1280-h720-l90-rj"
}

@Composable
private fun TvHomeHero(
    heroes: List<TvHeroItem>,
    accent: Color,
    playFocus: FocusRequester,
    pauseRotation: () -> Boolean = { false },
    onActionFocused: () -> Unit = {},
    onPlay: (TvHeroItem) -> Unit,
    onOpen: (TvHeroItem) -> Unit,
) {
    if (heroes.isEmpty()) return
    var index by remember(heroes) { mutableIntStateOf(0) }
    var focusPaused by remember { mutableStateOf(false) }
    var focusedAction by remember { mutableIntStateOf(0) }
    val reduceMotion = LocalTvReduceMotion.current
    val context = LocalContext.current
    val lifecycleState by LocalLifecycleOwner.current.lifecycle.currentStateFlow
        .collectAsStateWithLifecycle()
    // Scrims are identical for every slide, so build them once and draw them
    // above the crossfade instead of once per animating layer.
    val horizontalScrim = remember {
        Brush.horizontalGradient(
            0f to YtmTokens.Bg.copy(alpha = 0.96f),
            0.46f to YtmTokens.Bg.copy(alpha = 0.72f),
            1f to Color.Transparent,
        )
    }
    val verticalScrim = remember {
        Brush.verticalGradient(
            0.55f to Color.Transparent,
            1f to YtmTokens.Bg.copy(alpha = 0.78f),
        )
    }
    val canRotate = heroes.size > 1 && !reduceMotion && !focusPaused && !pauseRotation() &&
        lifecycleState == Lifecycle.State.RESUMED

    LaunchedEffect(canRotate, heroes) {
        if (!canRotate) return@LaunchedEffect
        while (true) {
            delay(7_000)
            index = (index + 1) % heroes.size
        }
    }

    val hero = heroes[index.coerceIn(0, heroes.lastIndex)]

    // Fetch only the upcoming slide ahead of time, not the whole pool.
    LaunchedEffect(index, heroes) {
        if (heroes.size < 2) return@LaunchedEffect
        val nextUrl = heroImageUrl(heroes[(index + 1) % heroes.size].imageUrl) ?: return@LaunchedEffect
        context.imageLoader.enqueue(
            ImageRequest.Builder(context).data(nextUrl).size(1280, 720).build(),
        )
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(280.dp)
            .clip(YtmTokens.PanelShape)
            .onFocusChanged { focusPaused = it.hasFocus }
            .onPreviewKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || heroes.size < 2) {
                    return@onPreviewKeyEvent false
                }
                val lastAction = if (hero.hasDetails) 1 else 0
                val previous = event.key == Key.DirectionLeft && focusedAction == 0
                val next = event.key == Key.DirectionRight && focusedAction == lastAction
                if (!previous && !next) return@onPreviewKeyEvent false
                index = if (previous) {
                    (index - 1 + heroes.size) % heroes.size
                } else {
                    (index + 1) % heroes.size
                }
                // The Details action can disappear on the next slide; keep the
                // remote on Play instead of dropping focus.
                focusedAction = 0
                runCatching { playFocus.requestFocus() }
                true
            },
    ) {
        // Only the artwork crossfades; copy and action buttons live outside
        // the animation so a slide change can never clip them or destroy the
        // focused node.
        AnimatedContent(
            targetState = index,
            transitionSpec = {
                // Shorter crossfade: two stacked 720p artworks plus gradients
                // are among the most expensive frames on low-end TV GPUs.
                fadeIn(tween(if (reduceMotion) 0 else 220)) togetherWith
                    fadeOut(tween(if (reduceMotion) 0 else 220))
            },
            label = "tv_hero",
        ) { shown ->
            val item = heroes[shown.coerceIn(0, heroes.lastIndex)]
            val request = remember(item.imageUrl) {
                ImageRequest.Builder(context)
                    .data(heroImageUrl(item.imageUrl))
                    .size(1280, 720)
                    .crossfade(false)
                    .build()
            }
            Box(modifier = Modifier.fillMaxSize()) {
                AsyncImage(
                    model = request,
                    contentDescription = item.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }

        // Static scrims over the crossfading artwork. Keeping them out of the
        // animation halves the full-screen gradient work on every fade frame.
        Box(modifier = Modifier.fillMaxSize().background(horizontalScrim))
        Box(modifier = Modifier.fillMaxSize().background(verticalScrim))

        // Copy lives outside the artwork animation (like the action buttons)
        // so a slide change can never clip it; it simply fades back in.
        val textFade = remember { Animatable(1f) }
        LaunchedEffect(index) {
            textFade.snapTo(0f)
            textFade.animateTo(1f, animationSpec = tween(if (reduceMotion) 0 else 220))
        }
        Column(
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(start = 30.dp, top = 22.dp, end = 30.dp)
                .widthIn(max = 640.dp)
                .graphicsLayer { alpha = textFade.value },
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (hero.kicker.isNotBlank()) {
                Text(
                    text = hero.kicker.uppercase(),
                    style = MaterialTheme.typography.labelLarge,
                    color = accent,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = hero.title,
                style = MaterialTheme.typography.headlineMedium,
                color = YtmTokens.Text,
                fontWeight = FontWeight.Bold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (hero.subtitle.isNotBlank()) {
                Text(
                    text = hero.subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = YtmTokens.TextDim,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        Row(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(start = 30.dp, bottom = 22.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TvActionPill(
                label = if (hero.track != null) "Play" else "Open",
                icon = if (hero.track != null) Icons.Rounded.PlayArrow else null,
                accent = accent,
                selected = true,
                focusRequester = playFocus,
                memoryKey = "hero:play",
                modifier = Modifier.onFocusChanged {
                    if (it.isFocused) {
                        focusedAction = 0
                        // Keep the whole banner in frame: without this the
                        // lazy list scrolls just enough to show the pill,
                        // cropping the copy at the top under the header.
                        onActionFocused()
                    }
                },
                onClick = { onPlay(hero) },
            )
            if (hero.hasDetails) {
                TvActionPill(
                    label = "Details",
                    icon = null,
                    accent = accent,
                    memoryKey = "hero:details",
                    modifier = Modifier.onFocusChanged {
                        if (it.isFocused) {
                            focusedAction = 1
                            onActionFocused()
                        }
                    },
                    onClick = { onOpen(hero) },
                )
            }
            if (hero.explicit) {
                Text(
                    text = "Explicit",
                    style = MaterialTheme.typography.labelSmall,
                    color = YtmTokens.TextFaint,
                )
            }
        }

        if (heroes.size > 1) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(horizontal = 24.dp, vertical = 18.dp),
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                heroes.indices.forEach { i ->
                    Box(
                        modifier = Modifier
                            .size(if (i == index) 9.dp else 6.dp)
                            .clip(CircleShape)
                            .background(if (i == index) accent else Color.White.copy(alpha = 0.35f)),
                    )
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
            item(key = "charts-header") {
                Text("Charts", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
            }
            itemsIndexed(
                items = exp.chartsSongs.take(15),
                key = { idx, track -> "chart-${track.id}-$idx" },
                contentType = { _, _ -> "track-row" },
            ) { idx, track ->
                TvTrackRow(
                    track = track,
                    index = idx + 1,
                    isPlaying = playback.currentTrack?.id == track.id,
                    accent = accent,
                    onClick = { playTrackAndOpenPlayer(vm, exp.chartsSongs, idx, playback.currentTrack?.id) },
                    onMore = { vm.openTrackMenu(track) },
                )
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
        verticalArrangement = Arrangement.spacedBy(6.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        tvShelfItems(ui.moodShelves, playback.currentTrack?.id, accent, vm, "mood")
    }
}

@Composable
private fun TvSearchBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    onRequestVoiceSearch: (() -> Unit)?,
    onRequestRecognizeSong: (() -> Unit)?,
) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val boundsHolder = LocalSearchBarBounds.current
    val searchFieldFocus = remember { FocusRequester() }
    TvFocusKey(searchFieldFocus, "search:field")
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
                        .focusRequester(searchFieldFocus)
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
            if (onRequestRecognizeSong != null) {
                if (onRequestVoiceSearch != null) {
                    Spacer(Modifier.width(8.dp))
                }
                TvActionPill(stringResource(R.string.recognize_song_label), Icons.Rounded.Headphones, accent) {
                    focusManager.clearFocus(force = true)
                    keyboard?.hide()
                    onRequestRecognizeSong()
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
                    itemsIndexed(
                        items = mergedTerms,
                        key = { idx, item -> "suggest-${item.isHistory}-${item.text}-$idx" },
                        contentType = { _, _ -> "icon-row" },
                    ) { _, item ->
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
                    // YouTube Music's own lead for the words typed (desktop #962).
                    if (res.showingFor != null) {
                        item(key = "search-showing-for") {
                            Text(
                                "Showing results for \"${res.showingFor}\"",
                                color = YtmTokens.TextDim,
                            )
                        }
                    } else if (res.didYouMean != null) {
                        item(key = "search-did-you-mean") {
                            TvActionPill("Did you mean: ${res.didYouMean}", null, accent, memoryKey = "search-did-you-mean") {
                                vm.submitSearch(res.didYouMean!!)
                            }
                        }
                    }
                    if (res.top != null) {
                        item(key = "search-top") {
                            TvCardRowSection("Top result", listOf(res.top!!), accent) { vm.openCard(it) }
                        }
                    }
                    if (res.songs.isNotEmpty()) {
                        item(key = "search-songs-header") {
                            Text("Songs", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                        }
                        itemsIndexed(
                            items = res.songs,
                            key = { idx, track -> "search-song-${track.id}-$idx" },
                            contentType = { _, _ -> "track-row" },
                        ) { idx, track ->
                            TvTrackRow(
                                track = track,
                                index = idx + 1,
                                isPlaying = playback.currentTrack?.id == track.id,
                                accent = accent,
                                onClick = { playTrackAndOpenPlayer(vm, res.songs, idx, playback.currentTrack?.id) },
                                onMore = { vm.openTrackMenu(track) },
                            )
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
                        item(key = "search-videos-header") {
                            Text("Videos", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                        }
                        itemsIndexed(
                            items = res.videos,
                            key = { idx, track -> "search-video-${track.id}-$idx" },
                            contentType = { _, _ -> "track-row" },
                        ) { idx, track ->
                            TvTrackRow(
                                track = track,
                                index = idx + 1,
                                isPlaying = playback.currentTrack?.id == track.id,
                                accent = accent,
                                onClick = { playTrackAndOpenPlayer(vm, res.videos, idx, playback.currentTrack?.id) },
                                onMore = { vm.openTrackMenu(track) },
                            )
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
        if (lib.history.isEmpty()) {
            item(key = "library-history-empty") {
                Column {
                    Text("Recent history", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
                    Spacer(Modifier.height(6.dp))
                    Text("Nothing here yet", color = YtmTokens.TextDim)
                }
            }
        }
        if (lib.history.isNotEmpty()) {
            item(key = "library-history-header") {
                Text("Recent history", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
            }
            itemsIndexed(
                items = lib.history,
                key = { idx, track -> "library-history-${track.id}-$idx" },
                contentType = { _, _ -> "track-row" },
            ) { idx, track ->
                TvTrackRow(
                    track = track,
                    index = idx + 1,
                    isPlaying = playback.currentTrack?.id == track.id,
                    accent = accent,
                    onClick = { playTrackAndOpenPlayer(vm, lib.history, idx, playback.currentTrack?.id) },
                    onMore = { vm.openTrackMenu(track) },
                )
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
    var showExport by remember(col.id) { mutableStateOf(false) }
    val context = LocalContext.current
    val playAllFocus = remember { FocusRequester() }
    // Saveable so returning from Now Playing (which disposes this tree) does
    // not steal the remote back from where browsing resumed (see TvHomeBody).
    var playAllLandingRequested by rememberSaveable { mutableStateOf(false) }
    // Opening a playlist lands the remote on Play all, so one Select press
    // starts it instead of hunting through the header first.
    LaunchedEffect(col.id, col.tracks.isNotEmpty()) {
        if (col.tracks.isEmpty() || playAllLandingRequested) return@LaunchedEffect
        playAllLandingRequested = true
        delay(180)
        runCatching { playAllFocus.requestFocus() }
    }
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(10.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TvThumb(
                    url = col.thumbUrl,
                    contentDescription = col.title,
                    size = 156.dp,
                    shape = YtmTokens.CoverShape,
                )
                Spacer(Modifier.width(24.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(col.title, style = MaterialTheme.typography.headlineSmall, color = YtmTokens.Text, fontWeight = FontWeight.Bold)
                    if (col.subtitle.isNotBlank()) {
                        Text(col.subtitle, style = MaterialTheme.typography.bodyMedium, color = YtmTokens.TextDim)
                    }
                    Spacer(Modifier.height(14.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        TvActionPill("Play all", Icons.Rounded.PlayArrow, accent, selected = true, focusRequester = playAllFocus, memoryKey = "collection:play-all") {
                            if (col.tracks.isNotEmpty()) {
                                playTrackAndOpenPlayer(vm, col.tracks, 0, playback.currentTrack?.id)
                            }
                        }
                        TvActionPill("Shuffle", Icons.Rounded.Shuffle, accent, memoryKey = "collection:shuffle") {
                            if (col.tracks.isNotEmpty()) {
                                vm.player.playTracks(col.tracks.shuffled(), 0)
                                vm.setNowPlayingOpen(true)
                            }
                        }
                        if (!col.isAlbum) {
                            TvActionPill("Export", Icons.Rounded.Share, accent, memoryKey = "collection:export") {
                                showExport = true
                            }
                        }
                    }
                }
            }
        }
        itemsIndexed(
            items = col.tracks,
            key = { idx, track -> "collection-${track.id}-$idx" },
            contentType = { _, _ -> "track-row" },
        ) { idx, track ->
            TvTrackRow(
                track = track,
                index = idx + 1,
                isPlaying = playback.currentTrack?.id == track.id,
                accent = accent,
                onClick = { playTrackAndOpenPlayer(vm, col.tracks, idx, playback.currentTrack?.id) },
                onMore = { vm.openTrackMenu(track) },
            )
        }
    }

    if (showExport) {
        TvExportDialog(
            title = col.title,
            accent = accent,
            onSelect = { csv ->
                showExport = false
                vm.exportCollection(col.id, csv) { result ->
                    result.fold(
                        onSuccess = { export -> sharePlaylistExport(context, export) },
                        onFailure = { vm.showToast("Couldn't export this playlist") },
                    )
                }
            },
            onDismiss = { showExport = false },
        )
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
    val playTopSongsFocus = remember { FocusRequester() }
    var playTopLandingRequested by rememberSaveable { mutableStateOf(false) }
    // Same landing as a playlist's Play all: open the artist, press Select.
    LaunchedEffect(artist.id, artist.topSongs.isNotEmpty()) {
        if (artist.topSongs.isEmpty() || playTopLandingRequested) return@LaunchedEffect
        playTopLandingRequested = true
        delay(180)
        runCatching { playTopSongsFocus.requestFocus() }
    }
    LazyColumn(
        verticalArrangement = Arrangement.spacedBy(18.dp),
        contentPadding = PaddingValues(bottom = 32.dp),
    ) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TvThumb(
                    url = artist.thumbUrl,
                    contentDescription = artist.name,
                    size = 132.dp,
                    shape = CircleShape,
                )
                Spacer(Modifier.width(24.dp))
                Column {
                    Text(artist.name, style = MaterialTheme.typography.headlineSmall, color = YtmTokens.Text, fontWeight = FontWeight.Bold)
                    artist.subscribers?.let { subs ->
                        Text("$subs subscribers", style = MaterialTheme.typography.bodyMedium, color = YtmTokens.TextDim)
                    }
                    Spacer(Modifier.height(12.dp))
                    if (artist.topSongs.isNotEmpty()) {
                        TvActionPill("Play top songs", Icons.Rounded.PlayArrow, accent, selected = true, focusRequester = playTopSongsFocus, memoryKey = "artist:play-top") {
                            playTrackAndOpenPlayer(vm, artist.topSongs, 0, playback.currentTrack?.id)
                        }
                    }
                }
            }
        }
        if (artist.topSongs.isNotEmpty()) {
            item(key = "artist-top-header") {
                Text("Top songs", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text)
            }
            itemsIndexed(
                items = artist.topSongs,
                key = { idx, track -> "artist-top-${track.id}-$idx" },
                contentType = { _, _ -> "track-row" },
            ) { idx, track ->
                TvTrackRow(
                    track = track,
                    index = idx + 1,
                    isPlaying = playback.currentTrack?.id == track.id,
                    accent = accent,
                    onClick = { playTrackAndOpenPlayer(vm, artist.topSongs, idx, playback.currentTrack?.id) },
                    onMore = { vm.openTrackMenu(track) },
                )
            }
        }
        tvShelfItems(artist.shelves, playback.currentTrack?.id, accent, vm, "artist")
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
                TvActionPill("Sign out", null, accent, memoryKey = "settings:account-action") { vm.signOut() }
            }
        } else {
            TvActionPill("Sign in (QR / Phone)", null, accent, selected = true, memoryKey = "settings:account-action", onClick = onRequestSignIn)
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
            items(
                items = presets,
                key = { "quality-${it.first}" },
                contentType = { "pill" },
            ) { (h, label) ->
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
            items(
                items = voiceOptions,
                key = { "voice-${it.tag ?: "auto"}" },
                contentType = { "pill" },
            ) { option ->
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
        itemsIndexed(
            items = chips,
            key = { idx, chip -> "chip-${chip.title}-${chip.params}-$idx" },
            contentType = { _, _ -> "pill" },
        ) { _, chip ->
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

private fun LazyListScope.tvShelfItems(
    shelves: List<FfiShelf>,
    playingTrackId: String?,
    accent: Color,
    vm: MainViewModel,
    keyPrefix: String,
) {
    shelves.forEachIndexed { shelfIndex, shelf ->
        val prefix = "$keyPrefix-$shelfIndex"
        if (shelf.title.isNotBlank()) {
            item(key = "$prefix-header", contentType = "shelf-header") {
                Text(
                    text = shelf.title,
                    style = MaterialTheme.typography.titleLarge,
                    color = YtmTokens.Text,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(top = 14.dp),
                )
            }
        }
        if (shelf.cards.isNotEmpty()) {
            item(key = "$prefix-cards", contentType = "card-row") {
                TvCardRow(shelf.cards, accent) { vm.openCard(it) }
            }
        }
        itemsIndexed(
            items = shelf.tracks,
            key = { idx, track -> "$prefix-track-${track.id}-$idx" },
            contentType = { _, _ -> "track-row" },
        ) { idx, track ->
            TvTrackRow(
                track = track,
                index = idx + 1,
                isPlaying = playingTrackId == track.id,
                accent = accent,
                onClick = { playTrackAndOpenPlayer(vm, shelf.tracks, idx, playingTrackId) },
                onMore = { vm.openTrackMenu(track) },
            )
        }
    }
}

@Composable
private fun TvCardRow(
    cards: List<FfiCard>,
    accent: Color,
    onCardClick: (FfiCard) -> Unit,
) {
    LazyRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        itemsIndexed(
            items = cards,
            // A shelf can repeat a target, so the position is part of the key.
            key = { idx, card -> "${card.targetKind}:${card.targetId}:$idx" },
            contentType = { _, _ -> "media-card" },
        ) { _, card ->
            TvMediaCard(card = card, accent = accent) { onCardClick(card) }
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
        TvCardRow(cards, accent, onCardClick)
    }
}

@Composable
private fun TvThumb(
    url: String?,
    contentDescription: String?,
    size: Dp,
    shape: Shape = YtmTokens.ThumbShape,
    background: Color? = null,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val px = with(LocalDensity.current) { size.roundToPx() }
    val request = remember(url, px) {
        ImageRequest.Builder(context)
            .data(url)
            .size(px)
            .crossfade(false)
            .build()
    }
    AsyncImage(
        model = request,
        contentDescription = contentDescription,
        contentScale = ContentScale.Crop,
        modifier = modifier
            .size(size)
            .clip(shape)
            .then(if (background != null) Modifier.background(background) else Modifier),
    )
}

@OptIn(ExperimentalTvMaterial3Api::class)
@Composable
private fun TvMediaCard(
    card: FfiCard,
    accent: Color,
    onClick: () -> Unit,
) {
    val coverShape = if (card.isRound) CircleShape else YtmTokens.CardShape
    val focusMemory = LocalTvFocusMemory.current
    val cardFocus = remember { FocusRequester() }
    val cardKey = "card:${card.targetKind}:${card.targetId}"
    TvFocusKey(cardFocus, cardKey)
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
        scale = tvFocusScale(1f),
        modifier = Modifier
            .tvFocusZoom(1.06f)
            .width(180.dp)
            .focusRequester(cardFocus)
            .onFocusChanged {
                if (it.isFocused) focusMemory?.targetKey = cardKey
            },
    ) {
        Column(modifier = Modifier.padding(10.dp)) {
            TvThumb(
                url = card.thumbUrl,
                contentDescription = card.title,
                size = 160.dp,
                shape = coverShape,
                background = Color.White.copy(alpha = 0.06f),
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

/**
 * Selecting a song on TV plays it and opens the player view, so the remote
 * lands on the transport controls and lyrics instead of a background list.
 * Re-selecting the track that is already playing just opens the player
 * without restarting it.
 */
private fun playTrackAndOpenPlayer(
    vm: MainViewModel,
    tracks: List<FfiTrack>,
    index: Int,
    currentTrackId: String?,
) {
    val track = tracks.getOrNull(index) ?: return
    if (track.id != currentTrackId) {
        vm.player.playTracks(tracks, index)
    }
    vm.setNowPlayingOpen(true)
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
    val focusMemory = LocalTvFocusMemory.current
    val rowFocus = remember(track.id) { FocusRequester() }
    val moreFocus = remember(track.id) { FocusRequester() }
    val rowKey = "track:${track.id}:$index"
    val moreKey = "$rowKey:more"
    TvFocusKey(rowFocus, rowKey)
    TvFocusKey(moreFocus, moreKey)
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
            scale = tvFocusScale(1f),
            modifier = Modifier
                .weight(1f)
                .tvFocusZoom(1.015f)
                .focusRequester(rowFocus)
                .onFocusChanged {
                    if (it.isFocused) focusMemory?.targetKey = rowKey
                },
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
                TvThumb(
                    url = track.thumbUrl,
                    contentDescription = track.title,
                    size = 46.dp,
                    shape = YtmTokens.ThumbShape,
                    background = YtmTokens.GlassPanel,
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
            scale = tvFocusScale(1f),
            modifier = Modifier
                .tvFocusZoom(1.08f)
                .focusRequester(moreFocus)
                .onFocusChanged {
                    if (it.isFocused) focusMemory?.targetKey = moreKey
                },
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
    val playPauseFocus = remember { FocusRequester() }
    val fullscreenFocus = remember { FocusRequester() }

    // Now Playing replaces the whole screen, so the previous focus owner is gone.
    LaunchedEffect(videoFullscreen, playback.isShowingVideo) {
        delay(120)
        runCatching {
            if (videoFullscreen) fullscreenFocus.requestFocus() else playPauseFocus.requestFocus()
        }
    }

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
                    modifier = Modifier.focusRequester(fullscreenFocus),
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

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 48.dp, vertical = 27.dp),
    ) {
        Row(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(36.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Left 40%: Cover / Video + metadata. The seek bar and transport
            // live in the full-width play bar below this row.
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
                            TvThumb(
                                url = track.thumbUrl,
                                contentDescription = track.title,
                                size = coverSide,
                                shape = YtmTokens.CoverShape,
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
            }

            // Right 58%: panel title + Close, then 10-foot Karaoke Lyrics or
            // Queue. Switching panels and switching Song/Video both live in the
            // play bar below, next to the transport controls.
            Column(modifier = Modifier.weight(0.58f).fillMaxHeight()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (rightTab == 0) "Lyrics" else "Up Next (${playback.queue.size})",
                        style = MaterialTheme.typography.titleMedium,
                        color = YtmTokens.Text,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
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
                        // Opens on the playing song and follows it as playback
                        // advances. No hand-scroll pause or jump pill here: the
                        // remote navigates by focus, which the follow state
                        // deliberately does not treat as browsing away.
                        val upNext = rememberUpNextListController(
                            currentIndex = playback.currentIndex,
                            currentTrackId = playback.currentTrack?.id,
                            queueSize = playback.queue.size,
                            visible = true,
                        )
                        LazyColumn(
                            state = upNext.listState,
                            contentPadding = PaddingValues(14.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            itemsIndexed(
                                items = playback.queue,
                                key = { idx, track -> "queue-${track.id}-$idx" },
                                contentType = { _, _ -> "track-row" },
                            ) { idx, qTrack ->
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

        Spacer(Modifier.height(16.dp))

        // Full-width play bar: seek, transport, the Song/Video switcher and
        // the Up Next toggle in one strip, so every playback control is a
        // short D-pad run from Play/Pause. The weighted side boxes keep the
        // transport centered; the switcher pills take the left box and the
        // video-only extras (quality, fullscreen) take the right one with
        // Up Next, so neither side overflows into the transport.
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(YtmTokens.PlayerBarShape)
                .background(Color(0xF214111A))
                .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PlayerBarShape)
                .padding(horizontal = 20.dp, vertical = 12.dp),
        ) {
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

            Spacer(Modifier.height(10.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    if (playback.canSwitchSource) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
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
                        }
                    }
                }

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
                        modifier = Modifier.focusRequester(playPauseFocus),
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

                Box(
                    modifier = Modifier.weight(1f),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // Video-only extras sit here rather than with the
                        // Song/Video pills: four pills would overflow the
                        // left third into the transport row. They are
                        // icon-only for the same reason on the right: the
                        // labeled quality pill plus Up Next is wider than
                        // the side box at TV dp widths and pushed Up Next
                        // off the bar.
                        if (playback.canSwitchSource && playback.isShowingVideo) {
                            TvCircleIconBtn(
                                icon = Icons.Rounded.HighQuality,
                                desc = formatVideoQualityLabel(playback.preferredVideoQuality, playback.currentVideoHeight),
                                accent = accent,
                            ) { showQualityDialog = true }
                            TvCircleIconBtn(
                                icon = Icons.Rounded.Fullscreen,
                                desc = "Full",
                                accent = accent,
                            ) { onSetVideoFullscreen(true) }
                        }
                        // Toggles the queue panel above; lit while Up Next is
                        // showing, pressed again to go back to Lyrics.
                        TvCircleIconBtn(
                            icon = Icons.AutoMirrored.Rounded.QueueMusic,
                            desc = "Up Next",
                            accent = accent,
                            active = rightTab == 1,
                        ) { rightTab = if (rightTab == 1) 0 else 1 }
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
private fun TvExportDialog(
    title: String,
    accent: Color,
    onSelect: (csv: Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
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
            Text("Export playlist", style = MaterialTheme.typography.titleMedium, color = YtmTokens.Text, fontWeight = FontWeight.Bold)
            Text(title, style = MaterialTheme.typography.bodySmall, color = YtmTokens.TextDim, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Spacer(Modifier.height(4.dp))
            TvSimpleRow("Export as CSV", accent) { onSelect(true) }
            TvSimpleRow("Export as JSON", accent) { onSelect(false) }
            TvSimpleRow("Cancel", accent, onDismiss)
        }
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
    modifier: Modifier = Modifier,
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
        scale = tvFocusScale(1f),
        modifier = modifier.tvFocusZoom(1.12f),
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
    // The position clock ticks at ~30fps, but this block shows a slow-moving
    // bar and a seconds-resolution label. Ten updates a second is plenty and
    // leaves the GPU to the lyrics beside it.
    val positionFlow = remember(vm) {
        vm.positionMs
            .map { (it / 100L) * 100L }
            .distinctUntilChanged()
    }
    val positionMs by positionFlow.collectAsStateWithLifecycle(initialValue = 0L)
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
