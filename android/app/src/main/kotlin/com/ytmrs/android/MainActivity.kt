package com.ytmrs.android

import android.Manifest
import android.app.Activity
import android.app.SearchManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color as AndroidColor
import android.os.Build
import android.os.Bundle
import android.speech.RecognizerIntent
import android.view.KeyEvent
import androidx.core.content.ContextCompat
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.ytmrs.android.auth.WebViewLoginActivity
import com.ytmrs.android.ui.AppRoute
import com.ytmrs.android.ui.DeviceFormFactor
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.RecognizeState
import com.ytmrs.android.ui.car.CarBoxApp
import com.ytmrs.android.ui.components.LocalSearchBarBounds
import com.ytmrs.android.ui.components.SearchBarBoundsHolder
import com.ytmrs.android.ui.components.YtmFullscreenVideoOverlay
import com.ytmrs.android.ui.components.YtmRecognizeSongDialog
import com.ytmrs.android.ui.phone.PhoneApp
import com.ytmrs.android.ui.rememberDeviceDisplayProfile
import com.ytmrs.android.ui.theme.KawarpBackdrop
import com.ytmrs.android.ui.theme.YtmTheme
import com.ytmrs.android.ui.theme.YtmTokens
import com.ytmrs.android.ui.tv.TvApp
import com.ytmrs.android.voice.firstSpokenQuery
import com.ytmrs.android.voice.isVoiceSearchAvailable
import com.ytmrs.android.voice.voiceSearchIntent

class MainActivity : ComponentActivity() {
    private val viewModel: MainViewModel by viewModels()

    private val loginLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK) {
            val cookie = result.data?.getStringExtra(WebViewLoginActivity.EXTRA_COOKIE).orEmpty()
            if (cookie.isNotBlank()) {
                viewModel.onSignedInCookie(cookie)
            }
        }
    }

    private val voiceLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK) {
            firstSpokenQuery(result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS))
                ?.let(viewModel::onSpokenQuery)
        }
    }

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }

    private val recordAudioPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            viewModel.recognizeSong()
        } else {
            viewModel.showToast(getString(R.string.recognize_permission_denied))
        }
    }

    private var voiceAvailable = false

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    private fun launchVoiceSearch() {
        try {
            val intent = voiceSearchIntent(
                prompt = getString(R.string.voice_search_prompt),
                languageTag = viewModel.ui.value.voiceSearchLanguage,
            )
            voiceLauncher.launch(intent)
        } catch (_: ActivityNotFoundException) {
            viewModel.showToast(getString(R.string.voice_search_unavailable))
        }
    }

    private fun requestRecognizeSong() {
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            viewModel.recognizeSong()
        } else {
            recordAudioPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
        }
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEARCH) {
            firstSpokenQuery(listOfNotNull(intent.getStringExtra(SearchManager.QUERY)))
                ?.let(viewModel::onSpokenQuery)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        voiceAvailable = isVoiceSearchAvailable(this)
        val onRequestVoiceSearch: () -> Unit = ::launchVoiceSearch
        val onRequestRecognizeSong: () -> Unit = ::requestRecognizeSong
        // A rotation re-creates the activity with the same intent; the search already ran.
        if (savedInstanceState == null) {
            handleIncomingIntent(intent)
            requestNotificationPermissionIfNeeded()
        }

        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )

        setContent {
            val ui by viewModel.ui.collectAsStateWithLifecycle()
            val playback by viewModel.playback.collectAsStateWithLifecycle()
            val profile = rememberDeviceDisplayProfile()
            val isTv = profile.formFactor == DeviceFormFactor.Tv

            val targetAccent = playback.art?.accentArgb?.let { Color(it.toInt()) } ?: YtmTokens.AccentDefault
            val accent by animateColorAsState(
                targetValue = targetAccent,
                // A full-tree accent tween is too expensive on TV; snap instead.
                animationSpec = tween(durationMillis = if (ui.reduceMotion || isTv) 0 else 450),
                label = "ytm_accent",
            )

            LaunchedEffect(playback.isShowingVideo, ui.videoFullscreen) {
                if (!playback.isShowingVideo && ui.videoFullscreen) {
                    viewModel.setVideoFullscreen(false)
                }
            }

            BackHandler(
                enabled = ui.videoFullscreen || ui.nowPlayingOpen || ui.canGoBack || ui.actionTrack != null,
            ) {
                viewModel.popBack()
            }

            val launchWebViewSignIn = {
                loginLauncher.launch(Intent(this@MainActivity, WebViewLoginActivity::class.java))
            }
            val searchBarBounds = remember { SearchBarBoundsHolder() }
            val focusManager = LocalFocusManager.current
            val keyboard = LocalSoftwareKeyboardController.current

            LaunchedEffect(ui.currentRoute) {
                if (ui.currentRoute != AppRoute.Search && ui.searchFocused) {
                    focusManager.clearFocus(force = true)
                    keyboard?.hide()
                }
            }

            val dismissSearchOnOutsideTap = if (ui.searchFocused) {
                Modifier.pointerInput(searchBarBounds) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                        if (searchBarBounds.boundsInRoot.contains(down.position)) return@awaitEachGesture
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Final)
                            if (event.changes.none { it.pressed }) {
                                focusManager.clearFocus(force = true)
                                keyboard?.hide()
                                break
                            }
                        }
                    }
                }
            } else {
                Modifier
            }

            CompositionLocalProvider(LocalSearchBarBounds provides searchBarBounds) {
                YtmTheme(accent = accent) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(YtmTokens.Bg)
                            .then(dismissSearchOnOutsideTap),
                    ) {
                    KawarpBackdrop(
                        art = playback.art,
                        isPlaying = playback.isPlaying && !playback.isShowingVideo,
                        dim = if (ui.nowPlayingOpen) 0.85f else 0.48f,
                        reduceMotion = ui.reduceMotion,
                        animate = !isTv,
                        modifier = Modifier.fillMaxSize(),
                    )

                    when (profile.formFactor) {
                        DeviceFormFactor.Phone -> PhoneApp(
                            vm = viewModel,
                            ui = ui,
                            playback = playback,
                            accent = accent,
                            onRequestSignIn = launchWebViewSignIn,
                            onRequestVoiceSearch = onRequestVoiceSearch,
                            onRequestRecognizeSong = onRequestRecognizeSong,
                        )
                        DeviceFormFactor.CarBox -> CarBoxApp(
                            vm = viewModel,
                            ui = ui,
                            playback = playback,
                            profile = profile,
                            accent = accent,
                            onRequestSignIn = launchWebViewSignIn,
                            onRequestVoiceSearch = onRequestVoiceSearch,
                            onRequestRecognizeSong = onRequestRecognizeSong,
                        )
                        DeviceFormFactor.Tv -> TvApp(
                            vm = viewModel,
                            ui = ui,
                            playback = playback,
                            accent = accent,
                            onRequestWebViewSignIn = launchWebViewSignIn,
                            onRequestVoiceSearch = onRequestVoiceSearch,
                            onRequestRecognizeSong = onRequestRecognizeSong,
                        )
                    }

                    if (ui.recognize !is RecognizeState.Hidden) {
                        YtmRecognizeSongDialog(
                            state = ui.recognize,
                            playback = playback,
                            accent = accent,
                            onDismiss = viewModel::dismissRecognize,
                            onPlay = { track ->
                                viewModel.player.playTracks(listOf(track), 0)
                                viewModel.dismissRecognize()
                            },
                            onQueue = { track ->
                                viewModel.player.addToQueue(track)
                                viewModel.dismissRecognize()
                            },
                            onSearch = { query ->
                                viewModel.dismissRecognize()
                                viewModel.navigateTop(AppRoute.Search)
                                viewModel.submitSearch(query)
                            },
                        )
                    }

                    if (ui.videoFullscreen && playback.isShowingVideo && profile.formFactor != DeviceFormFactor.Tv) {
                        YtmFullscreenVideoOverlay(
                            vm = viewModel,
                            playback = playback,
                            accent = accent,
                            onDismiss = { viewModel.setVideoFullscreen(false) },
                        )
                    }

                    AnimatedVisibility(
                        visible = ui.toastMessage != null,
                        enter = fadeIn(tween(180)),
                        exit = fadeOut(tween(180)),
                        modifier = Modifier
                            .align(Alignment.TopCenter)
                            .safeDrawingPadding()
                            .padding(top = 12.dp),
                    ) {
                        ui.toastMessage?.let { msg ->
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(999.dp))
                                    .background(Color(0xE816121C))
                                    .border(1.dp, accent.copy(alpha = 0.5f), RoundedCornerShape(999.dp))
                                    .padding(horizontal = 18.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    text = msg,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = YtmTokens.Text,
                                )
                            }
                        }
                    }
                }
            }
            }
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val isDown = event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0
        when (event.keyCode) {
            KeyEvent.KEYCODE_SEARCH -> {
                if (isDown) {
                    if (voiceAvailable) launchVoiceSearch() else viewModel.navigateTop(AppRoute.Search)
                }
                return true
            }
            KeyEvent.KEYCODE_MEDIA_NEXT -> {
                if (isDown) viewModel.player.skipNext()
                return true
            }
            KeyEvent.KEYCODE_MEDIA_PREVIOUS -> {
                if (isDown) viewModel.player.skipPrevious()
                return true
            }
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> {
                if (isDown) viewModel.player.togglePlayPause()
                return true
            }
            KeyEvent.KEYCODE_MEDIA_PLAY -> {
                if (isDown) viewModel.player.play()
                return true
            }
            KeyEvent.KEYCODE_MEDIA_PAUSE -> {
                if (isDown) viewModel.player.pause()
                return true
            }
        }
        return super.dispatchKeyEvent(event)
    }
}
