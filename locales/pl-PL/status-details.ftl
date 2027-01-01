### App interface.

status-upload-complete = Przesyłanie ukończone ({ $count }). Przetworzenie przez YouTube Music może zająć minutę.
status-upload-failed = Przesyłanie nieudane: { $details }
status-upload-partial = Przesłano: { $count }. Błędy: { $details }
status-upload-duplicate = { $name } (już w Twoich przesłanych)
status-waiting-transfer = Oczekiwanie na zakończenie przenoszenia polubień…
status-liking-progress = Dodawanie polubień: { $done } z { $total }…
status-unliking-progress = Cofanie polubień: { $done } z { $total }…
status-playlist-created = Utworzono playlistę
status-new-playlist-tracks = Dodano do nowej playlisty: { $count }
status-playlist-added = Dodano do playlisty
status-added-playlists = { $count ->
    [one] Dodano do playlisty
    [few] Dodano do { $count } playlist
    [many] Dodano do { $count } playlist
   *[other] Dodano do { $count } playlisty
    }
status-removed-playlists = { $count ->
    [one] Usunięto z playlisty
    [few] Usunięto z { $count } playlist
    [many] Usunięto z { $count } playlist
   *[other] Usunięto z { $count } playlisty
    }
status-saved-to = Zapisano w { $playlist }
status-playlist-updated = Zaktualizowano playlistę
status-playlists-updated = Zaktualizowano playlisty
status-picture-unreadable = Nie udało się odczytać tego obrazu. Spróbuj JPEG, PNG lub WebP.
status-playlist-sorted = Posortowano playlistę
status-playlist-sort-failed = Nie udało się posortować playlisty
status-playlist-move-failed = YouTube Music nie zapisał przeniesienia
status-library-saved = Zapisano w bibliotece
status-library-removed = Usunięto z biblioteki
status-speed-dial-pinned = Przypięto do Posłuchaj ponownie
status-speed-dial-unpinned = Odpięto od Posłuchaj ponownie
status-not-interested = Usunięto ze strony głównej
status-artist-hidden = Ukryto wykonawcę { $name }. Przywrócisz go w Ustawienia › Treści i oceny.
status-hidden-from-sidebar = Ukryto na pasku bocznym. Pokaż ponownie z menu w Biblioteka › Playlisty.
status-unsubscribed = Anulowano subskrypcję
status-subscribe-failed = Nie udało się zasubskrybować
status-unsubscribe-failed = Nie udało się anulować subskrypcji
status-like-success = Dodano polubienia: { $count }
status-like-refused = YouTube Music nie przyjął zmiany. Spróbuj ponownie później.
status-refused-count = YouTube Music odrzucił: { $count }
status-removed-liked = Usunięto z polubionych utworów
status-download-batch = Pobieranie utworów: { $count }
status-download-collection = Pobieranie z „{ $title }”: { $count }
status-download-stopped = Zatrzymano pobieranie{ $name }. Zapisano: { $songs }
status-download-already = Już pobrano
status-download-name-already = „{ $title }” już pobrano
status-download-done = Pobrano{ $name }: { $songs }
status-download-already-count = Już pobrane: { $count }
status-download-fail-count = Nie udało się pobrać: { $count } ({ $details })
status-play-premium = „{ $title }” wymaga YouTube Music Premium
status-play-sign-in = Zaloguj się, aby odtworzyć „{ $title }”
status-age-restricted = obowiązuje ograniczenie wiekowe
status-upload-premium = przesłane utwory wymagają na razie YouTube Music Premium w tej aplikacji
status-songs = { $count ->
    [one] { $count } utwór
    [few] { $count } utwory
    [many] { $count } utworów
   *[other] { $count } utworu
}
status-episodes = { $count ->
    [one] { $count } odcinek
    [few] { $count } odcinki
    [many] { $count } odcinków
   *[other] { $count } odcinka
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } odtworzenie
    [few] { $shown } odtworzenia
    [many] { $shown } odtworzeń
   *[other] { $shown } odtworzenia
}
status-subscribers = { $count ->
    [one] { $shown } subskrybent
    [few] { $shown } subskrybentów
    [many] { $shown } subskrybentów
   *[other] { $shown } subskrybenta
}
status-monthly-audience = { $count ->
    [one] { $shown } słuchacz miesięcznie
    [few] { $shown } słuchaczy miesięcznie
    [many] { $shown } słuchaczy miesięcznie
   *[other] { $shown } słuchacza miesięcznie
    }
status-download-quoted-title = „{ $title }”
discord-view-artist = Przejdź do wykonawcy
discord-view-album = Przejdź do albumu
status-kept-downloaded = Zostaw pobrane: utwory dodane do tej playlisty też są pobierane
status-not-kept-downloaded = Już nie zostaje pobrana. Utwory pobrane wcześniej zostają
status-kept-cleaned-up = { $count ->
    [one] Usunięto 1 utwór, który zniknął z zachowanej playlisty
    [few] Usunięto { $count } utwory, które zniknęły z zachowanych playlist
    [many] Usunięto { $count } utworów, które zniknęły z zachowanych playlist
   *[other] Usunięto { $count } utworu, które zniknęły z zachowanych playlist
    }
status-resumed-at = Wznawianie tam, gdzie skończyłeś, o { $time }
status-settings-exported = Wyeksportowano ustawienia
status-settings-export-failed = Nie udało się wyeksportować ustawień: { $error }
status-settings-imported = Zaimportowano ustawienia. Ponowne uruchamianie…
status-settings-not-a-settings-file = To nie jest plik ustawień tej aplikacji albo jest uszkodzony. Nic nie zmieniono.
status-settings-from-newer-app = Te ustawienia pochodzą z nowszej wersji aplikacji. Najpierw ją zaktualizuj. Nic nie zmieniono.
status-settings-file-empty = Ten plik ustawień nie zawiera żadnych ustawień. Nic nie zmieniono.
status-settings-file-unreadable = Nie udało się odczytać tego pliku. Nic nie zmieniono.
status-settings-bad-value = Ten plik ustawień ma wartość, której aplikacja nie może użyć dla „{ $setting }”. Nic nie zmieniono.

status-downloads-moved = Muzyka jest teraz w folderze Aeri
status-downloads-moved-but = { $count ->
    [one] Nie udało się przenieść 1 pliku. Nadal jest w starym folderze
    [few] Nie udało się przenieść { $count } plików. Nadal są w starym folderze
    [many] Nie udało się przenieść { $count } plików. Nadal są w starym folderze
   *[other] Nie udało się przenieść { $count } pliku. Nadal są w starym folderze
}
status-downloads-not-moved = Nie udało się przenieść muzyki. Nadal jest w starym folderze.
