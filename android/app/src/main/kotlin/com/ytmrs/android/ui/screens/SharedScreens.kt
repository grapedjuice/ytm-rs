package com.ytmrs.android.ui.screens

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import com.ytmrs.android.R
import com.ytmrs.android.media.PlaybackState
import com.ytmrs.android.ui.AppRoute
import com.ytmrs.android.ui.MainViewModel
import com.ytmrs.android.ui.UiState
import com.ytmrs.android.ui.mergeSearchSuggestions
import com.ytmrs.android.ui.components.YtmErrorRetry
import com.ytmrs.android.ui.components.YtmExportDialog
import com.ytmrs.android.ui.components.sharePlaylistExport
import com.ytmrs.android.ui.components.YtmLoadingCenter
import com.ytmrs.android.ui.components.YtmMediaCard
import com.ytmrs.android.ui.components.YtmMoodChipsRow
import com.ytmrs.android.ui.components.YtmSearchPill
import com.ytmrs.android.ui.components.YtmTrackRow
import com.ytmrs.android.ui.theme.YtmTokens
import com.ytmrs.android.voice.VOICE_LANGUAGE_PRESETS
import com.ytmrs.android.voice.VoiceLanguageOption
import uniffi.ytm_android_ffi.FfiCard
import uniffi.ytm_android_ffi.FfiShelf
import uniffi.ytm_android_ffi.FfiTrack

/**
 * Shared page bodies for Phone & Car Box shells (TV uses focused `TvApp` shelves/rows).
 */
@Composable
fun SharedRouteContent(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    showInlineSearchBar: Boolean,
    isCarBox: Boolean,
    onRequestSignIn: () -> Unit,
    modifier: Modifier = Modifier,
    onRequestVoiceSearch: (() -> Unit)? = null,
    onRequestRecognizeSong: (() -> Unit)? = null,
) {
    when (val route = ui.currentRoute) {
        AppRoute.Home -> HomeScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            modifier = modifier,
        )
        AppRoute.Explore -> ExploreScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            modifier = modifier,
        )
        is AppRoute.Mood -> MoodScreenBody(
            title = route.title,
            shelves = ui.moodShelves,
            loading = ui.moodLoading,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            onCardClick = { card -> vm.openCard(card, openNowPlaying = true) },
            onPlayTrack = { tracks, idx -> vm.playTracksAndOpenNowPlaying(tracks, idx) },
            onMoreTrack = vm::openTrackMenu,
            modifier = modifier,
        )
        AppRoute.Search -> SearchScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            showInlineSearchBar = showInlineSearchBar,
            onRequestVoiceSearch = onRequestVoiceSearch,
            onRequestRecognizeSong = onRequestRecognizeSong,
            modifier = modifier,
        )
        AppRoute.Library -> LibraryScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            onRequestSignIn = onRequestSignIn,
            modifier = modifier,
        )
        is AppRoute.Collection -> CollectionScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            bottomPadding = bottomPadding,
            modifier = modifier,
        )
        is AppRoute.Artist -> ArtistScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            cardWidth = cardWidth,
            bottomPadding = bottomPadding,
            modifier = modifier,
        )
        AppRoute.Settings -> SettingsScreenBody(
            vm = vm,
            ui = ui,
            playback = playback,
            accent = accent,
            bottomPadding = bottomPadding,
            isCarBox = isCarBox,
            onRequestSignIn = onRequestSignIn,
            modifier = modifier,
        )
    }
}

@Composable
private fun HomeScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    modifier: Modifier = Modifier,
) {
    val feed = ui.homeFeed
    if (ui.homeLoading && feed == null) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    if (ui.homeError != null && feed == null) {
        YtmErrorRetry(ui.homeError, accent, onRetry = { vm.loadHome(ui.selectedMoodParams) }, modifier = modifier)
        return
    }
    if (feed == null) return

    val listState = rememberLazyListState()
    val nearBottom by remember {
        derivedStateOf {
            val info = listState.layoutInfo
            val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
            info.totalItemsCount > 0 && last >= info.totalItemsCount - 2
        }
    }
    LaunchedEffect(nearBottom) {
        if (nearBottom) vm.loadMoreHome()
    }

    LazyColumn(
        state = listState,
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(20.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        if (feed.chips.isNotEmpty()) {
            item {
                YtmMoodChipsRow(
                    chips = feed.chips,
                    accent = accent,
                    onChipClick = { chip -> vm.loadHome(chip.params) },
                )
            }
        }
        items(feed.shelves) { shelf ->
            ShelfSection(
                shelf = shelf,
                playback = playback,
                accent = accent,
                cardWidth = cardWidth,
                onCardClick = { card -> vm.openCard(card, openNowPlaying = true) },
                onPlayTrack = { tracks, idx -> vm.playTracksAndOpenNowPlaying(tracks, idx) },
                onMoreTrack = vm::openTrackMenu,
            )
        }
    }
}

@Composable
fun ShelfSection(
    shelf: FfiShelf,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    onCardClick: (FfiCard) -> Unit,
    onPlayTrack: (List<FfiTrack>, Int) -> Unit,
    onMoreTrack: (FfiTrack) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        if (shelf.title.isNotBlank()) {
            Text(
                text = shelf.title,
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
            Spacer(modifier = Modifier.height(10.dp))
        }
        if (shelf.cards.isNotEmpty()) {
            LazyRow(
                contentPadding = PaddingValues(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(shelf.cards) { card ->
                    YtmMediaCard(
                        card = card,
                        cardWidth = cardWidth,
                        onClick = { onCardClick(card) },
                    )
                }
            }
        }
        if (shelf.tracks.isNotEmpty()) {
            Column(
                modifier = Modifier.padding(horizontal = 12.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                shelf.tracks.forEachIndexed { idx, track ->
                    YtmTrackRow(
                        track = track,
                        isPlayingThis = playback.currentTrack?.id == track.id,
                        accent = accent,
                        onClick = { onPlayTrack(shelf.tracks, idx) },
                        onMoreClick = { onMoreTrack(track) },
                    )
                }
            }
        }
    }
}

@Composable
private fun ExploreScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    modifier: Modifier = Modifier,
) {
    val exp = ui.exploreFeed
    if (ui.exploreLoading && exp == null) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    if (exp == null) {
        YtmErrorRetry("Could not load Explore", accent, onRetry = vm::loadExplore, modifier = modifier)
        return
    }

    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(22.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        if (exp.newReleases.isNotEmpty()) {
            item {
                ShelfSection(
                    shelf = FfiShelf("New albums & singles", exp.newReleases, emptyList()),
                    playback = playback,
                    accent = accent,
                    cardWidth = cardWidth,
                    onCardClick = { card -> vm.openCard(card, openNowPlaying = true) },
                    onPlayTrack = { _, _ -> },
                    onMoreTrack = vm::openTrackMenu,
                )
            }
        }
        if (exp.moods.isNotEmpty()) {
            item {
                Text(
                    text = "Moods & genres",
                    style = MaterialTheme.typography.titleLarge,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
                Spacer(modifier = Modifier.height(10.dp))
                YtmMoodChipsRow(
                    chips = exp.moods,
                    accent = accent,
                    onChipClick = { chip ->
                        chip.params?.let { params ->
                            vm.pushRoute(AppRoute.Mood(chip.title, params))
                        }
                    },
                )
            }
        }
        if (exp.chartsPlaylists.isNotEmpty()) {
            item {
                ShelfSection(
                    shelf = FfiShelf("Charts", exp.chartsPlaylists, emptyList()),
                    playback = playback,
                    accent = accent,
                    cardWidth = cardWidth,
                    onCardClick = { card -> vm.openCard(card, openNowPlaying = true) },
                    onPlayTrack = { _, _ -> },
                    onMoreTrack = vm::openTrackMenu,
                )
            }
        }
        if (exp.chartsSongs.isNotEmpty()) {
            item {
                Text(
                    text = "Top songs",
                    style = MaterialTheme.typography.titleLarge,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
            itemsIndexed(exp.chartsSongs) { idx, track ->
                YtmTrackRow(
                    track = track,
                    isPlayingThis = playback.currentTrack?.id == track.id,
                    accent = accent,
                    indexNumber = idx + 1,
                    onClick = { vm.playTracksAndOpenNowPlaying(exp.chartsSongs, idx) },
                    onMoreClick = { vm.openTrackMenu(track) },
                    modifier = Modifier.padding(horizontal = 12.dp),
                )
            }
        }
    }
}

@Composable
private fun MoodScreenBody(
    title: String,
    shelves: List<FfiShelf>,
    loading: Boolean,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    onCardClick: (FfiCard) -> Unit,
    onPlayTrack: (List<FfiTrack>, Int) -> Unit,
    onMoreTrack: (FfiTrack) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (loading) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(20.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        item {
            Text(
                text = title,
                style = MaterialTheme.typography.headlineMedium,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
        }
        items(shelves) { shelf ->
            ShelfSection(shelf, playback, accent, cardWidth, onCardClick, onPlayTrack, onMoreTrack)
        }
    }
}

@Composable
private fun SearchScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    showInlineSearchBar: Boolean,
    onRequestVoiceSearch: (() -> Unit)?,
    onRequestRecognizeSong: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val dismissKeyboard = {
        focusManager.clearFocus(force = true)
        keyboard?.hide()
    }

    LaunchedEffect(ui.searchLoading) {
        if (ui.searchLoading) {
            dismissKeyboard()
        }
    }

    val mergedTerms = remember(ui.searchQuery, ui.recentSearches, ui.suggestions) {
        mergeSearchSuggestions(
            query = ui.searchQuery,
            recentSearches = ui.recentSearches,
            remoteTerms = ui.suggestions?.terms.orEmpty(),
        )
    }
    val showSuggestionsPanel = ui.searchFocused || (ui.searchResults == null && !ui.searchLoading)

    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        if (showInlineSearchBar) {
            item {
                YtmSearchPill(
                    query = ui.searchQuery,
                    onQueryChange = vm::updateSearchQuery,
                    onSubmit = { vm.submitSearch() },
                    accent = accent,
                    onFocusChanged = vm::setSearchFocused,
                    onRequestVoiceSearch = onRequestVoiceSearch,
                    onRequestRecognizeSong = onRequestRecognizeSong,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                )
            }
        }

        if (showSuggestionsPanel) {
            if (ui.searchQuery.isBlank() && mergedTerms.isNotEmpty()) {
                item {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Recent searches",
                            style = MaterialTheme.typography.titleMedium,
                            color = YtmTokens.TextDim,
                        )
                        Text(
                            text = "Clear",
                            style = MaterialTheme.typography.labelLarge.copy(color = accent),
                            modifier = Modifier
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { vm.clearRecentSearches() }
                                .padding(horizontal = 8.dp, vertical = 4.dp),
                        )
                    }
                }
            }

            if (mergedTerms.isNotEmpty()) {
                items(mergedTerms) { item ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                dismissKeyboard()
                                vm.submitSearch(item.text)
                            }
                            .padding(horizontal = 20.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            imageVector = if (item.isHistory) Icons.Rounded.History else Icons.Rounded.Search,
                            contentDescription = null,
                            tint = if (item.isHistory) accent else YtmTokens.TextDim,
                            modifier = Modifier.size(20.dp),
                        )
                        Spacer(modifier = Modifier.width(12.dp))
                        Text(
                            text = item.text,
                            style = MaterialTheme.typography.bodyLarge,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        if (item.isHistory) {
                            IconButton(
                                onClick = { vm.removeRecentSearch(item.text) },
                                modifier = Modifier.size(32.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Close,
                                    contentDescription = "Remove recent search",
                                    tint = YtmTokens.TextFaint,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    }
                }
            }

            val hits = ui.suggestions?.hits.orEmpty()
            if (ui.searchQuery.isNotBlank() && hits.isNotEmpty()) {
                item {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(hits) { card ->
                            YtmMediaCard(
                                card = card,
                                cardWidth = 132.dp,
                                onClick = {
                                    dismissKeyboard()
                                    vm.openCard(card, openNowPlaying = true)
                                },
                            )
                        }
                    }
                }
            }
        }

        if (ui.searchLoading) {
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(180.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    YtmLoadingCenter(accent)
                }
            }
        }

        val res = ui.searchResults
        if (!showSuggestionsPanel && res != null) {
            // YouTube Music's own lead for the words typed (desktop #962): the spelling
            // it went by, and its Top result above the searches of each kind.
            if (res.showingFor != null) {
                item {
                    Text(
                        text = "Showing results for \"${res.showingFor}\"",
                        style = MaterialTheme.typography.bodyMedium,
                        color = YtmTokens.TextDim,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                    )
                }
            } else if (res.didYouMean != null) {
                item {
                    Text(
                        text = "Did you mean: ${res.didYouMean}",
                        style = MaterialTheme.typography.bodyMedium.copy(color = accent, fontWeight = FontWeight.SemiBold),
                        modifier = Modifier
                            .clickable { vm.submitSearch(res.didYouMean!!) }
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                    )
                }
            }
            if (res.top != null) {
                item {
                    Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) {
                        Text(
                            text = "Top result",
                            style = MaterialTheme.typography.titleLarge,
                            modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp),
                        )
                        YtmMediaCard(
                            card = res.top!!,
                            cardWidth = 176.dp,
                            onClick = { vm.openCard(res.top!!, openNowPlaying = true) },
                        )
                    }
                }
            }
            if (res.songs.isNotEmpty()) {
                item {
                    Text(
                        text = "Songs",
                        style = MaterialTheme.typography.titleLarge,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                    )
                }
                itemsIndexed(res.songs.take(15)) { idx, track ->
                    YtmTrackRow(
                        track = track,
                        isPlayingThis = playback.currentTrack?.id == track.id,
                        accent = accent,
                        onClick = { vm.playTracksAndOpenNowPlaying(res.songs, idx) },
                        onMoreClick = { vm.openTrackMenu(track) },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                }
            }
            if (res.albums.isNotEmpty()) {
                item {
                    ShelfSection(
                        FfiShelf("Albums", res.albums, emptyList()),
                        playback,
                        accent,
                        cardWidth,
                        { card -> vm.openCard(card, openNowPlaying = true) },
                        { _, _ -> },
                        vm::openTrackMenu,
                    )
                }
            }
            if (res.artists.isNotEmpty()) {
                item {
                    ShelfSection(
                        FfiShelf("Artists", res.artists, emptyList()),
                        playback,
                        accent,
                        cardWidth,
                        { card -> vm.openCard(card, openNowPlaying = true) },
                        { _, _ -> },
                        vm::openTrackMenu,
                    )
                }
            }
            if (res.playlists.isNotEmpty()) {
                item {
                    ShelfSection(
                        FfiShelf("Playlists", res.playlists, emptyList()),
                        playback,
                        accent,
                        cardWidth,
                        { card -> vm.openCard(card, openNowPlaying = true) },
                        { _, _ -> },
                        vm::openTrackMenu,
                    )
                }
            }
            if (res.videos.isNotEmpty()) {
                item {
                    Text(
                        text = "Videos",
                        style = MaterialTheme.typography.titleLarge,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                    )
                }
                itemsIndexed(res.videos.take(10)) { idx, track ->
                    YtmTrackRow(
                        track = track,
                        isPlayingThis = playback.currentTrack?.id == track.id,
                        accent = accent,
                        onClick = { vm.playTracksAndOpenNowPlaying(res.videos, idx) },
                        onMoreClick = { vm.openTrackMenu(track) },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun LibraryScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    onRequestSignIn: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!ui.account.signedIn) {
        Column(
            modifier = modifier
                .fillMaxSize()
                .padding(24.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = "Sign in to see your library",
                style = MaterialTheme.typography.titleLarge,
            )
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "Playlists, liked songs, albums, and listening history sync with your YouTube Music account.",
                style = MaterialTheme.typography.bodyMedium,
            )
            Spacer(modifier = Modifier.height(16.dp))
            Button(
                onClick = onRequestSignIn,
                colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = YtmTokens.Text),
            ) {
                Text("Sign in with Google")
            }
        }
        return
    }

    val lib = ui.library
    if (ui.libraryLoading && lib == null) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    if (lib == null) return

    var tabIndex by remember { mutableIntStateOf(0) }
    val tabs = listOf("Playlists", "Albums", "Artists", "History")

    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(14.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        item {
            LazyRow(
                contentPadding = PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                itemsIndexed(tabs) { idx, title ->
                    val selected = idx == tabIndex
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(18.dp))
                            .background(if (selected) YtmTokens.Text else YtmTokens.GlassBar)
                            .border(1.dp, if (selected) accent else YtmTokens.GlassBorder, RoundedCornerShape(18.dp))
                            .clickable { tabIndex = idx }
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                    ) {
                        Text(
                            text = title,
                            style = MaterialTheme.typography.bodyMedium.copy(
                                color = if (selected) YtmTokens.Bg else YtmTokens.Text,
                                fontWeight = FontWeight.SemiBold,
                            ),
                        )
                    }
                }
            }
        }

        when (tabIndex) {
            0 -> item {
                CardGridSection(lib.playlists, cardWidth, { card -> vm.openCard(card, openNowPlaying = true) })
            }
            1 -> item {
                CardGridSection(lib.albums, cardWidth, { card -> vm.openCard(card, openNowPlaying = true) })
            }
            2 -> item {
                CardGridSection(lib.artists, cardWidth, { card -> vm.openCard(card, openNowPlaying = true) })
            }
            else -> if (lib.history.isEmpty()) {
                item {
                    Text(
                        text = "Nothing here yet",
                        style = MaterialTheme.typography.bodyMedium,
                        color = YtmTokens.TextDim,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                    )
                }
            } else {
                itemsIndexed(lib.history) { idx, track ->
                    YtmTrackRow(
                        track = track,
                        isPlayingThis = playback.currentTrack?.id == track.id,
                        accent = accent,
                        onClick = { vm.playTracksAndOpenNowPlaying(lib.history, idx) },
                        onMoreClick = { vm.openTrackMenu(track) },
                        modifier = Modifier.padding(horizontal = 12.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun CardGridSection(
    cards: List<FfiCard>,
    cardWidth: Dp,
    onCardClick: (FfiCard) -> Unit,
) {
    if (cards.isEmpty()) {
        Text(
            text = "Nothing here yet",
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
        )
        return
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        cards.chunked(2).forEach { pair ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                pair.forEach { card ->
                    YtmMediaCard(
                        card = card,
                        cardWidth = cardWidth,
                        onClick = { onCardClick(card) },
                        modifier = Modifier.weight(1f),
                    )
                }
                if (pair.size == 1) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun CollectionScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    bottomPadding: Dp,
    modifier: Modifier = Modifier,
) {
    val col = ui.collection
    if (ui.collectionLoading && col == null) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    if (col == null) return

    var showExport by remember(col.id) { mutableStateOf(false) }
    val context = LocalContext.current

    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AsyncImage(
                    model = col.thumbUrl,
                    contentDescription = col.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(112.dp)
                        .clip(YtmTokens.CoverShape)
                        .background(YtmTokens.GlassPanel),
                )
                Spacer(modifier = Modifier.width(16.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = col.title,
                        style = MaterialTheme.typography.titleLarge,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = col.subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        maxLines = 2,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = { vm.playTracksAndOpenNowPlaying(col.tracks, 0) },
                            colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = YtmTokens.Text),
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Play")
                        }
                        OutlinedButton(
                            onClick = {
                                if (col.tracks.isNotEmpty()) {
                                    vm.playTracksAndOpenNowPlaying(col.tracks.shuffled(), 0)
                                }
                            },
                        ) {
                            Icon(Icons.Rounded.Shuffle, null, tint = YtmTokens.Text, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Shuffle", color = YtmTokens.Text)
                        }
                        if (!col.isAlbum) {
                            OutlinedButton(onClick = { showExport = true }) {
                                Icon(Icons.Rounded.Share, null, tint = YtmTokens.Text, modifier = Modifier.size(18.dp))
                                Spacer(modifier = Modifier.width(4.dp))
                                Text("Export", color = YtmTokens.Text)
                            }
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
        }

        itemsIndexed(col.tracks) { idx, track ->
            YtmTrackRow(
                track = track,
                isPlayingThis = playback.currentTrack?.id == track.id,
                accent = accent,
                indexNumber = if (col.isAlbum) idx + 1 else null,
                onClick = { vm.playTracksAndOpenNowPlaying(col.tracks, idx) },
                onMoreClick = { vm.openTrackMenu(track) },
                modifier = Modifier.padding(horizontal = 12.dp),
            )
        }
    }

    if (showExport) {
        YtmExportDialog(
            title = col.title,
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
private fun ArtistScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    cardWidth: Dp,
    bottomPadding: Dp,
    modifier: Modifier = Modifier,
) {
    val artist = ui.artist
    if (ui.artistLoading && artist == null) {
        YtmLoadingCenter(accent, modifier)
        return
    }
    if (artist == null) return

    LazyColumn(
        contentPadding = PaddingValues(top = 12.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(18.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                AsyncImage(
                    model = artist.thumbUrl,
                    contentDescription = artist.name,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .size(88.dp)
                        .clip(CircleShape)
                        .background(YtmTokens.GlassPanel),
                )
                Spacer(modifier = Modifier.width(16.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(text = artist.name, style = MaterialTheme.typography.headlineMedium)
                    val subs = artist.subscribers
                    if (subs != null) {
                        Text(
                            text = "${subs / 1000u}K subscribers",
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                    if (artist.topSongs.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(8.dp))
                        Button(
                            onClick = { vm.playTracksAndOpenNowPlaying(artist.topSongs, 0) },
                            colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = YtmTokens.Text),
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Play top songs")
                        }
                    }
                }
            }
        }

        if (artist.topSongs.isNotEmpty()) {
            item {
                Text(
                    text = "Top songs",
                    style = MaterialTheme.typography.titleLarge,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
            }
            itemsIndexed(artist.topSongs.take(10)) { idx, track ->
                YtmTrackRow(
                    track = track,
                    isPlayingThis = playback.currentTrack?.id == track.id,
                    accent = accent,
                    onClick = { vm.playTracksAndOpenNowPlaying(artist.topSongs, idx) },
                    onMoreClick = { vm.openTrackMenu(track) },
                    modifier = Modifier.padding(horizontal = 12.dp),
                )
            }
        }

        items(artist.shelves) { shelf ->
            ShelfSection(
                shelf = shelf,
                playback = playback,
                accent = accent,
                cardWidth = cardWidth,
                onCardClick = { card -> vm.openCard(card, openNowPlaying = true) },
                onPlayTrack = { tracks, idx -> vm.playTracksAndOpenNowPlaying(tracks, idx) },
                onMoreTrack = vm::openTrackMenu,
            )
        }
    }
}

@Composable
private fun SettingsScreenBody(
    vm: MainViewModel,
    ui: UiState,
    playback: PlaybackState,
    accent: Color,
    bottomPadding: Dp,
    isCarBox: Boolean,
    onRequestSignIn: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyColumn(
        contentPadding = PaddingValues(16.dp, 12.dp, 16.dp, bottomPadding),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        modifier = modifier.fillMaxSize(),
    ) {
        item {
            Text(text = "Settings", style = MaterialTheme.typography.headlineMedium)
        }

        item {
            SettingsCard {
                Text(text = "Account", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(6.dp))
                if (ui.account.signedIn) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(text = ui.account.name, style = MaterialTheme.typography.bodyLarge)
                            Text(text = "Signed in with Google", style = MaterialTheme.typography.bodyMedium)
                        }
                        OutlinedButton(onClick = vm::signOut) {
                            Text("Sign out", color = YtmTokens.Text)
                        }
                    }
                } else {
                    Text(
                        text = "Sign in to access your feed, playlists, and library.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Button(
                        onClick = onRequestSignIn,
                        colors = ButtonDefaults.buttonColors(containerColor = accent, contentColor = YtmTokens.Text),
                    ) {
                        Text("Sign in with Google")
                    }
                }
            }
        }

        item {
            SettingsCard {
                Text(text = "Appearance & Performance", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(8.dp))
                SettingsToggleRow(
                    title = "Reduce background motion",
                    subtitle = "Use static crossfade instead of animated Kawarp warp",
                    checked = ui.reduceMotion,
                    accent = accent,
                    onCheckedChange = vm::setReduceMotion,
                )
                if (isCarBox) {
                    Spacer(modifier = Modifier.height(8.dp))
                    SettingsToggleRow(
                        title = "Car high-contrast glass",
                        subtitle = "Raise panel opacity for daylight glare readability",
                        checked = ui.highContrastCarMode,
                        accent = accent,
                        onCheckedChange = vm::setHighContrastCarMode,
                    )
                }
            }
        }

        item {
            SettingsCard {
                Text(text = "Video Playback Quality", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Preferred maximum resolution when watching music videos",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Spacer(modifier = Modifier.height(10.dp))
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
                        val selected = playback.preferredVideoQuality == h
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .background(if (selected) accent else Color.White.copy(alpha = 0.08f))
                                .border(1.dp, if (selected) accent else YtmTokens.GlassBorder, RoundedCornerShape(999.dp))
                                .clickable { vm.setVideoQuality(h) }
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = label,
                                style = MaterialTheme.typography.labelLarge.copy(
                                    color = if (selected) Color.Black else YtmTokens.Text,
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                ),
                            )
                        }
                    }
                }
            }
        }

        item {
            SettingsCard {
                Text(
                    text = stringResource(R.string.voice_search_language_title),
                    style = MaterialTheme.typography.titleMedium,
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = stringResource(
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                            R.string.voice_search_language_subtitle_auto
                        } else {
                            R.string.voice_search_language_subtitle_legacy
                        },
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
                Spacer(modifier = Modifier.height(10.dp))
                val autoLabel = stringResource(R.string.voice_search_language_auto)
                val options = remember(autoLabel) {
                    listOf(VoiceLanguageOption(null, autoLabel)) + VOICE_LANGUAGE_PRESETS
                }
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(options) { option ->
                        val selected = ui.voiceSearchLanguage == option.tag
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(999.dp))
                                .background(if (selected) accent else Color.White.copy(alpha = 0.08f))
                                .border(1.dp, if (selected) accent else YtmTokens.GlassBorder, RoundedCornerShape(999.dp))
                                .clickable { vm.setVoiceSearchLanguage(option.tag) }
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = option.label,
                                style = MaterialTheme.typography.labelLarge.copy(
                                    color = if (selected) Color.Black else YtmTokens.Text,
                                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                ),
                            )
                        }
                    }
                }
            }
        }

        item {
            SettingsCard {
                Text(text = "About", style = MaterialTheme.typography.titleMedium)
                Spacer(modifier = Modifier.height(6.dp))
                val info = ui.coreInfo
                Text(
                    text = if (info != null) {
                        "ytm-rs Android • core v${info.coreVersion} (${info.targetArch})\nTokio: ${info.tokioReady} • Rustls: ${info.rustlsReady}"
                    } else {
                        "ytm-rs Android"
                    },
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }
}

@Composable
private fun SettingsCard(content: @Composable () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(YtmTokens.PanelShape)
            .background(YtmTokens.GlassPanel)
            .border(1.dp, YtmTokens.GlassBorder, YtmTokens.PanelShape)
            .padding(16.dp),
    ) {
        content()
    }
}

@Composable
private fun SettingsToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    accent: Color,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(text = title, style = MaterialTheme.typography.bodyLarge)
            Text(text = subtitle, style = MaterialTheme.typography.bodyMedium)
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(checkedThumbColor = YtmTokens.Text, checkedTrackColor = accent),
        )
    }
}
