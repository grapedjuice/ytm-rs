### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Wyczyścić pamięć podręczną?
dialog-cache-freed-size = Zwolni to { $size }.
dialog-clear-history-title = Wyczyścić historię słuchania?
dialog-clear-history-body = Wszystkie odtworzenia zapisane na tym komputerze zostaną usunięte dla wszystkich kont. Tej operacji nie można cofnąć.
dialog-clear-recognized-title = Wyczyścić rozpoznane utwory?
dialog-clear-recognized-body = Lista rozpoznanych utworów zostanie usunięta z tego komputera. Tej czynności nie można cofnąć.
dialog-clear-recognized = Wyczyść rozpoznane utwory
dialog-cache-frees-space = Zwolni to miejsce.
dialog-delete-playlist-title = Usunąć playlistę?
dialog-delete-playlist = Usuń playlistę
dialog-delete-upload-title = Usunąć przesłany utwór?
dialog-delete-upload = Usuń przesłany utwór
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Dodać to źródło?
dialog-add-source = Dodaj źródło
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Zainstalować ten motyw?
dialog-theme-link-body = Aeri pobierze motyw { $id } z galerii motywów i przełączy się na niego.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Zastąpi zainstalowany motyw { $name }, który ma ten sam identyfikator.
dialog-theme-link-install = Zainstaluj motyw
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Zmienić motyw?
dialog-theme-switch-body = Przełączyć na wbudowany motyw { $name }?
dialog-theme-switch = Zmień
dialog-theme-update-title = Zaktualizować { $name }?
dialog-theme-update-body = Dostępna jest nowa wersja tego motywu. Twoje ustawienia pozostaną bez zmian.
dialog-theme-update-changelog = Co nowego: { $text }
dialog-theme-updates-title = Aktualizacje motywów
dialog-theme-update = Aktualizuj
dialog-theme-update-all = Aktualizuj wszystkie
dialog-theme-updates-later = Nie teraz
dialog-theme-updating = Aktualizowanie…
dialog-theme-updated = Zaktualizowano
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) otrzyma tytuł i wykonawcę utworów, które odtwarzasz, oraz tych następnych, a także tych, które pobierasz, jeśli włączysz Pobieraj ze źródeł, i może zobaczyć Twój adres IP albo adres proxy, jeśli go używasz. Aeri nie udostępnia ani nie sprawdza źródeł. Dodawaj tylko te, którym ufasz i których masz prawo używać.
dialog-name = Nazwa
dialog-my-playlist = Moja playlista
dialog-search-playlists = Szukaj na swoich playlistach
dialog-private-desc = Prywatna · widoczna tylko dla Ciebie
dialog-playlist-name = Nazwa playlisty
dialog-description = Opis
dialog-optional-description = Dodaj opcjonalny opis
dialog-visibility = Widoczność
dialog-private = Prywatna
dialog-unlisted = Niepubliczna
dialog-public = Publiczna
dialog-visibility-prompt = Bez zmian. Wybierz, kto może ją widzieć.
dialog-turn-off = Wyłącz
dialog-stop-collaboration = Wyłączyć współpracę?
dialog-stop-collaboration-desc = Współpracownicy stracą dostęp do playlisty. Dodane przez nich utwory pozostaną.
dialog-collaboration-allow = Współpracownicy mogą dodawać utwory.
dialog-collaboration-allow-private = Współpracownicy mogą dodawać utwory. Prywatna playlista stanie się niepubliczna.
dialog-new-collaborators = Zezwalaj na nowych współpracowników
dialog-new-collaborators-desc = Wyłącz, aby nikt nowy nie mógł dołączyć przez link.
dialog-copy-invite = Kopiuj link z zaproszeniem
dialog-invite-copied = Skopiowano link. Każdy, kto go otworzy, może dodawać utwory.
dialog-invite-instructions = Wyślij link osobom, które chcesz zaprosić. Dołączą przez YouTube Music.
dialog-invites-off = Nowe osoby nie mogą dołączyć. Zezwól na nowych współpracowników, by uzyskać link.
dialog-collaborators = Współpracownicy
dialog-no-collaborators = Nikt jeszcze nie dołączył.
dialog-no-credits = YouTube Music nie ma kredytów dla tego utworu. Mają je tylko utwory, nie filmy.
dialog-credits-failed = Nie udało się wczytać kredytów.
dialog-delete-playlist-body = Playlista „{ $title }” zostanie usunięta z biblioteki YouTube Music. Tej operacji nie można cofnąć.
dialog-delete-upload-body = Utwór „{ $title }” zostanie usunięty z przesłanych w YouTube Music. Tej operacji nie można cofnąć.
dialog-download-count = Pobierz ({ $count })
dialog-edit-playlist = Edytuj playlistę
dialog-picture = Obraz
dialog-change-picture = Zmień obraz
dialog-remove-picture = Usuń
dialog-download-body = Utwory do pobrania: { $count }. Pobieranie działa w tle, od bieżącego utworu.
dialog-download-collection-body = Utwory do pobrania z „{ $title }”: { $count }. Pobieranie działa w tle, od bieżącego utworu.
dialog-add-duplicates-title = Już na playliście
dialog-add-duplicates-some = Część tych utworów jest już w „{ $title }”. Dodać mimo to?
dialog-add-duplicates-body =
    { $count ->
        [one] „{ $songs }” jest już w „{ $title }”. Dodać mimo to?
        [few] { $more ->
            [0] Te { $count } utwory są już w „{ $title }”: { $songs }. Dodać mimo to?
           *[other] Te { $count } utwory są już w „{ $title }”: { $songs } i jeszcze { $more }. Dodać mimo to?
        }
        [many] { $more ->
            [0] Tych { $count } utworów jest już w „{ $title }”: { $songs }. Dodać mimo to?
           *[other] Tych { $count } utworów jest już w „{ $title }”: { $songs } i jeszcze { $more }. Dodać mimo to?
        }
       *[other] { $more ->
            [0] Tego { $count } utworu jest już w „{ $title }”: { $songs }. Dodać mimo to?
           *[other] Tego { $count } utworu jest już w „{ $title }”: { $songs } i jeszcze { $more }. Dodać mimo to?
        }
    }
dialog-add-anyway = Dodaj mimo to
dialog-skip-duplicates = Pomiń duplikaty
dialog-lyrics-title = Szukaj tekstu
dialog-lyrics-field-title = Tytuł
dialog-lyrics-hint-title = Tytuł utworu
dialog-lyrics-field-artist = Wykonawca
dialog-lyrics-hint-artist = Nazwa wykonawcy
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Opcjonalnie
dialog-lyrics-field-duration = Czas trwania
dialog-lyrics-hint-duration = np. 3:45
dialog-lyrics-search = Szukaj
dialog-lyrics-import = Importuj plik…
dialog-lyrics-searching = Szukanie…
dialog-lyrics-no-results = Nie znaleziono tekstu. Spróbuj poprawić tytuł lub wykonawcę albo zaimportuj plik.
dialog-lyrics-import-empty = Ten plik nie zawiera użytecznego tekstu.
dialog-lyrics-import-failed = Nie udało się odczytać pliku: { $error }
dialog-lyrics-import-too-large = Ten plik jest za duży na tekst utworu (ponad { $limit } MB).
dialog-lyrics-import-not-utf8 = Ten plik nie jest tekstem UTF-8 ani UTF-16, więc nie da się go odczytać jako tekstu utworu.
dialog-lyrics-search-failed = Nie udało się połączyć z serwisami tekstów. Sprawdź połączenie i spróbuj ponownie.
dialog-lyrics-file-filter = Teksty
lyrics-source-local-file = Plik lokalny
dialog-lyrics-lines = { $count ->
    [one] { $count } wiersz
    [few] { $count } wiersze
    [many] { $count } wierszy
   *[other] { $count } wiersza
    }
dialog-export-playlist = Eksportuj playlistę
dialog-export-csv = Zapisz jako CSV…
dialog-export-json = Zapisz jako JSON…
dialog-export-extension = Użyj rozszerzenia .{ $extension } dla tego formatu.

dialog-move-downloads-title = ytm-rs to teraz Aeri
dialog-move-downloads-body = Pobrana muzyka jest w starym folderze. Przenieść ją do nowego?
dialog-move-downloads-from = Stary folder
dialog-move-downloads-to = Nowy folder
dialog-move-downloads = Przenieś do Aeri
dialog-move-downloads-keep = Zachowaj stary folder
dialog-move-downloads-moving = Przenoszenie muzyki…
dialog-pair-phone-title = Sparuj telefon
dialog-pair-phone-body = Na telefonie otwórz Ustawienia › Komputer i wpisz ten kod. Jest ważny przez dwie minuty.
dialog-pair-phone-left = Pozostało: { $time }
dialog-pair-phone-out = Ten kod wygasł.
dialog-pair-phone-new = Nowy kod
dialog-pair-phone-address =
    { $count ->
        [one] Jeśli telefon nie wyświetla tego komputera, wpisz tam ten adres: { $address }
        [few] Jeśli telefon nie wyświetla tego komputera, wpisz tam jeden z tych adresów: { $address }
        [many] Jeśli telefon nie wyświetla tego komputera, wpisz tam jeden z tych adresów: { $address }
       *[other] Jeśli telefon nie wyświetla tego komputera, wpisz tam jeden z tych adresów: { $address }
    }
dialog-pair-phone-firewall = Jeśli telefon nie może się połączyć, zapora sieciowa tego komputera może go blokować. Zezwól na ruch na porcie TCP { $port } w swojej sieci.
