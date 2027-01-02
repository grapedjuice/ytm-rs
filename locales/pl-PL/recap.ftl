### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Podsumowanie

## The page.

recap-7-days = 7 dni
recap-30-days = 30 dni
recap-this-year = Ten rok
recap-all-time = Cały czas
recap-this-account = To konto
recap-this-computer = Wszyscy na tym komputerze
recap-play-story = Odtwórz historię
recap-share-card = Karta do udostępnienia
recap-error = Nie udało się odczytać historii słuchania
recap-history-updating = Historia odsłuchu jest aktualizowana. Spróbuj ponownie za chwilę.
recap-empty = Nic jeszcze nie odtwarzano w tym okresie
recap-empty-all = Nic jeszcze nie odtwarzano
recap-empty-desc = Twoje Podsumowanie zapełnia się w miarę słuchania na tym komputerze. Utwór trwający co najmniej 30 sekund liczy się jako odtworzenie po wysłuchaniu połowy lub 4 minut.
recap-empty-go = Znajdź coś do posłuchania

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] { $n } minuta
        [few] { $n } minuty
        [many] { $n } minut
       *[other] { $n } minuty
    }
recap-led-by = muzyki, na czele z { $artist }.
recap-of-music = muzyki.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Do utworu { $song } wracałeś { $plays ->
        [one] raz
        [few] { $shown } razy
        [many] { $shown } razy
       *[other] { $shown } razy
    }.
recap-a-day = { $time } dziennie
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    o { $share } więcej niż { $period ->
        [week] w poprzednich 7 dniach
        [month] w poprzednich 30 dniach
       *[year] o tej porze w zeszłym roku
    }
recap-less-than =
    o { $share } mniej niż { $period ->
        [week] w poprzednich 7 dniach
        [month] w poprzednich 30 dniach
       *[year] o tej porze w zeszłym roku
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    około { $times ->
        [2] dwa razy
       *[other] { $times } razy
    } więcej niż { $period ->
        [week] w poprzednich 7 dniach
        [month] w poprzednich 30 dniach
       *[year] o tej porze w zeszłym roku
    }
recap-same-as =
    mniej więcej tyle samo co { $period ->
        [week] w poprzednich 7 dniach
        [month] w poprzednich 30 dniach
       *[year] o tej porze w zeszłym roku
    }
recap-active-days =
    muzyka w { $active } z { $days ->
        [one] { $days } dnia
        [few] { $days } dni
        [many] { $days } dni
       *[other] { $days } dnia
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Dzień po dniu
recap-by-week = Tydzień po tygodniu
recap-by-month = Miesiąc po miesiącu
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Głównie { $name }
recap-nothing = Nic nie odtwarzano
recap-heard-through = Nigdy nie pominięte
recap-heard-through-note = Odtworzone co najmniej { $plays } razy, za każdym razem do końca
recap-when = Kiedy słuchasz
recap-peak-hours = Godziny szczytu
recap-biggest-day = Najaktywniejszy dzień
recap-longest-streak = Najdłuższa seria
recap-longest-streak-tip =
    Kolejne dni z choć jednym odtworzeniem. Teraz: { $n ->
        [one] { $n } dzień
        [few] { $n } dni
        [many] { $n } dni
       *[other] { $n } dnia
    }
recap-finish-rate = Wysłuchane do końca
recap-finish-rate-tip = Odtworzenia, które dotrwały do końca utworu
recap-skip-rate = Pominięte
recap-skip-rate-tip = Odtworzenia przełączone w ciągu pierwszych 30 sekund
recap-started-from = Najczęściej włączane z
recap-monday = Poniedziałek
recap-tuesday = Wtorek
recap-wednesday = Środa
recap-thursday = Czwartek
recap-friday = Piątek
recap-saturday = Sobota
recap-sunday = Niedziela
recap-mon = Pon
recap-tue = Wt
recap-wed = Śr
recap-thu = Czw
recap-fri = Pt
recap-sat = Sob
recap-sun = Ndz
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] { $shown } utwór
        [few] { $shown } utwory
        [many] { $shown } utworów
       *[other] { $shown } utworu
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } godz. { $m } min
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] { $shown } odtworzenie
        [few] { $shown } odtworzenia
        [many] { $shown } odtworzeń
       *[other] { $shown } odtworzenia
    }
recap-days =
    { $n ->
        [one] { $n } dzień
        [few] { $n } dni
        [many] { $n } dni
       *[other] { $n } dnia
    }
recap-month-1 = Sty
recap-month-2 = Lut
recap-month-3 = Mar
recap-month-4 = Kwi
recap-month-5 = Maj
recap-month-6 = Cze
recap-month-7 = Lip
recap-month-8 = Sie
recap-month-9 = Wrz
recap-month-10 = Paź
recap-month-11 = Lis
recap-month-12 = Gru
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
        [12] 00:00
        [10] 10:00
        [11] 11:00
       *[other] 0{ $h }:00
    }
recap-hour-pm = { $h ->
        [1] 13:00
        [2] 14:00
        [3] 15:00
        [4] 16:00
        [5] 17:00
        [6] 18:00
        [7] 19:00
        [8] 20:00
        [9] 21:00
        [10] 22:00
        [11] 23:00
       *[other] { $h }:00
    }
recap-period-week = Ostatnie 7 dni
recap-period-month = Ostatnie 30 dni
recap-period-all = Cały czas
recap-source-album = Albumy
recap-source-playlist = Playlisty
recap-source-artist = Wykonawcy
recap-source-queue = Kolejka
recap-source-history = Historia
recap-source-downloads = Pobrane
recap-source-uploads = Przesłane
recap-source-other = Inne miejsca

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Wygląd
recap-format-discord = Discord
recap-format-cassette = Kaseta
recap-format-poster = Festiwal
recap-format-mosaic = Mapa okładek
recap-format-fingerprint = Płyta
recap-look-cover = Z okładki
recap-look-paper = Ciepły papier
recap-look-obsidian = Obsydian mono
recap-look-emerald = Głęboki szmaragd
recap-card-hours =
    { $hours ->
        [one] { $shown } godzina
        [few] { $shown } godziny
        [many] { $shown } godzin
       *[other] { $shown } godziny
    }
recap-card-hours-short = { $hours } godz.
recap-card-side-a = Strona A
recap-card-side-b = Strona B
recap-card-heard-in = Przesłuchano { $time } · { $period }
recap-card-blank-tape = Na tej kasecie nic jeszcze nie ma
recap-top-artists = Najlepsi wykonawcy
recap-top-songs = Najlepsze utwory
recap-card-led-by = na czele z { $artist }
recap-card-record = Rowek na każdy dzień tygodnia — tym grubszy, im więcej słuchania
recap-card-loudest = Najgłośniej o { $hour }
recap-hours-unit =
    { $n ->
        [one] godzina
        [few] godziny
        [many] godzin
       *[other] godziny
    }
recap-minutes-unit =
    { $n ->
        [one] minuta
        [few] minuty
        [many] minut
       *[other] minuty
    }
recap-card-heard-to-end = odtworzeń wysłuchanych do końca

## The story.

recap-slide-time = Twój czas
recap-slide-artist = Twój wykonawca nr 1
recap-slide-rhythm = Twój rytm
recap-slide-top = Twoja pierwsza piątka
recap-story-time-kicker =
    { $period ->
        [week] W ostatnich 7 dniach przesłuchałeś
        [month] W ostatnich 30 dniach przesłuchałeś
        [year] W { $year } roku słuchałeś przez
       *[all] Do tej pory słuchałeś przez
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] godzinę
        [few] godziny
        [many] godzin
       *[other] godziny
    } i { $m ->
        [one] { $m } minutę
        [few] { $m } minuty
        [many] { $m } minut
       *[other] { $m } minuty
    }
recap-story-time-line =
    To { $daily } dziennie, z muzyką w { $active } z { $days ->
        [one] { $days } dnia
        [few] { $days } dni
        [many] { $days } dni
       *[other] { $days } dnia
    }.
recap-story-no-artist = Żaden wykonawca jeszcze się nie wyróżnił. Słuchaj dalej.
recap-story-artist-share =
    To { $share } wszystkiego, czego słuchałeś { $period ->
        [week] w ostatnich 7 dniach
        [month] w ostatnich 30 dniach
        [year] w { $year } roku
       *[all] do tej pory
    }.
recap-story-top-song =
    Głównie { $title }: { $plays ->
        [one] { $plays } odtworzenie
        [few] { $plays } odtworzenia
        [many] { $plays } odtworzeń
       *[other] { $plays } odtworzenia
    }
recap-story-stride = Najgłośniej grasz o
recap-story-no-rhythm = Twój rytm pojawi się, gdy posłuchasz trochę więcej.
recap-story-late = późno w nocy, od 22:00 do 4:00
recap-story-daytime = w ciągu dnia, od 8:00 do 18:00
recap-story-in-full =
    { $period ->
        [week] Twoje ostatnie 7 dni w całości
        [month] Twoje ostatnie 30 dni w całości
        [year] Twój rok { $year } w całości
       *[all] Twoje słuchanie w całości
    }
recap-story-with-2 = Na czele { $a } i { $b }.
recap-story-with-3 = Na czele { $a }, { $b } i { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Poprzedni slajd
recap-story-next = Następny slajd
recap-story-close = Zamknij
recap-save-slide = Zapisz slajd jako PNG

## Saving pictures.

recap-copy-png = Kopiuj PNG
recap-save-png = Zapisz PNG
recap-save-as = Zapisz jako…
recap-save-note = Zapisz PNG umieszcza obrazek w folderze Obrazy.
recap-saving = Zapisywanie…
recap-making = Tworzenie obrazka…
recap-copied = Skopiowano obrazek
recap-saved = Zapisano { $name }
recap-save-failed = Nie udało się zapisać obrazka: { $error }
recap-no-pictures-folder = brak folderu Obrazy
