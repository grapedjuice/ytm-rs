### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Pokaż pozostały czas
player-time-show-length = { $time }. Pokaż długość utworu
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Treści dla dorosłych
player-live = NA ŻYWO

# From the interface-wide catalog (#228).
player-full-screen = Pełny ekran
player-exit-full-screen = Opuść pełny ekran
player-pip = Obraz w obrazie
player-with-shortcut = { $action } ({ $key })
player-fit-video = Dopasuj do ekranu
player-fill-video = Wypełnij ekran
player-comments = Komentarze
player-likes = Polubienia · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Najczęściej powtarzane
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Najczęściej powtarzane · { $time }
player-related = Powiązane
player-loading-related = Wczytywanie powiązanych…
player-no-related = Brak powiązanych dla tego utworu
player-related-load-failed = Nie udało się wczytać powiązanej muzyki
player-no-lyrics = Brak tekstu tego utworu
player-video-lyrics = Tekst jest zsynchronizowany z wersją audio. Przełącz na Utwór.
player-loading-lyrics = Wczytywanie tekstu…
player-resume-autoscroll = Wznów przewijanie automatyczne
player-lyrics-unsynced = Ten tekst nie jest zsynchronizowany
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Kopiuj wiersz
player-copy-lyrics = Kopiuj tekst
player-lyric-line-copied = Skopiowano wiersz
player-lyrics-copied = Skopiowano tekst
player-sync-syllable = Synchronizacja sylabami
player-sync-word = Synchronizacja słowami
player-sync-line = Synchronizacja wierszami
player-sync-none = Bez synchronizacji
player-lyrics-source = Źródło tekstu
player-only-lyrics-source = Źródło tekstu · znaleziono tylko jedno
player-lyrics-source-name = Źródło tekstu: { $name }
player-lyrics-original-retimed = Dopasowany czasowo do oryginału
player-lyrics-from-unison = Tekst z Unison
player-lyrics-submitted-by = dodane przez { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Autor tekstu: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Autorzy tekstu: { $names } i { $last }
player-timing = Synchronizacja
player-lyrics-later = Opóźnij tekst (+0,1 s)
player-lyrics-earlier = Przyspiesz tekst (−0,1 s)
player-timing-reset = Przesunięcie tekstu tego utworu. Kliknij dwukrotnie, aby je wyzerować.
player-translation-language = Tłumaczenie · { $language }
player-nothing-playing = Nic nie jest odtwarzane
player-full-window = Pełne okno
player-more = Więcej
player-less = Mniej
player-volume-level = Głośność { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } półton
    [few] { $pitch } półtony
    [many] { $pitch } półtonów
   *[other] { $pitch } półtonu
}
player-reverb-amount = Pogłos { $percent }%
player-bass-amount = Bas +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Zapisano dla tego utworu
player-remember-song = Zapamiętaj dla tego utworu
player-playing-playlist = Odtwarzanie z playlisty
player-playing-album = Odtwarzanie z albumu
player-playing-artist = Odtwarzanie ze strony wykonawcy
player-playing-podcast = Odtwarzanie z podcastu
player-playing-library = Odtwarzanie z biblioteki
player-playing-search = Odtwarzanie z wyszukiwania
player-playing-radio = Odtwarzanie z radia
player-playing-from = Odtwarzanie z
player-reshuffle = Przetasuj ponownie
player-shuffle-on = Włącz losowość
player-shuffle-off = Wyłącz losowość
player-repeat-off = Wyłącz powtarzanie
player-repeat-all = Powtarzaj wszystko
player-repeat-one = Powtarzaj ten utwór
player-hide-queue = Ukryj kolejkę
player-show-queue = Pokaż kolejkę
player-play-item = Odtwórz { $title }
player-pause-item = Wstrzymaj { $title }
player-next-song = Następny utwór
player-previous-song = Poprzedni utwór
player-added-by = Dodał(a) { $name }
player-play-next = Odtwórz jako następny
player-start-radio = Uruchom radio
player-go-to-album = Przejdź do albumu
player-go-to-artist = Przejdź do wykonawcy
player-sleep-timer = Wyłącznik czasowy
player-sleep-off = Wył.
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Koniec utworu
player-search-lyrics = Szukaj tekstu…
player-reset-lyrics = Przywróć automatyczny tekst
np-look-theme = Okładka
np-look-record = Winyl
np-look-poster = Plakat
np-look-words = Tylko tekst
np-look-previous = Poprzedni wygląd
np-look-next = Następny wygląd
# Sing: turns the singer down so you can sing along
sing = Śpiewaj
sing-tip = Śpiewaj razem: ścisz wokal
sing-unavailable = Śpiewaj nie jest dostępne dla podcastów, transmisji na żywo ani utworów bez znanej długości
sing-intro = Śpiewaj ścisza wokal, żebyś mógł śpiewać razem z dowolnym utworem.
sing-download = Wymaga jednorazowego pobrania o rozmiarze { $size }.
sing-local = Działa na tym komputerze: nic nie jest nigdzie wysyłane.
sing-off-idle = Gdy jest wyłączone, nic nie działa.
sing-install = Pobierz
sing-downloading = Pobieranie { $done } z { $total }
sing-cancel = Anuluj
sing-install-failed = Pobieranie się nie zakończyło: { $error }
sing-damaged = Część plików Śpiewaj jest uszkodzona. Pobierz je ponownie, aby je naprawić.
sing-turn-on = Włącz
sing-turn-off = Wyłącz
sing-reset = Resetuj
sing-vocals = Wokal
sing-preparing = Przygotowywanie wokalu…
sing-full = Pełny wokal: nic nie działa.
sing-failed = Śpiewaj zatrzymało się: { $error }
sing-out-of-step = Wokal nie zgrał się z tym utworem, więc gra on bez zmian.
sing-jam = Słyszysz to tylko Ty, nie pozostali w jam.
sing-model = Który wokal
sing-model-all = Cały wokal
sing-model-lead = Tylko główny wokal
sing-model-all-desc = Usuwa wszystkie głosy, także chórki.
sing-model-lead-desc = Zostawia chórki i harmonie. Podwojony lub nałożony główny głos może zostać.
