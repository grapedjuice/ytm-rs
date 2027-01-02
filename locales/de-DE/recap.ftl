### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Rückblick

## The page.

recap-7-days = 7 Tage
recap-30-days = 30 Tage
recap-this-year = Dieses Jahr
recap-all-time = Gesamte Zeit
recap-this-account = Dieses Konto
recap-this-computer = Alle auf diesem PC
recap-play-story = Story abspielen
recap-share-card = Karte teilen
recap-error = Hörverlauf konnte nicht gelesen werden
recap-history-updating = Der Hörverlauf wird gerade aktualisiert. Versuche es gleich noch einmal.
recap-empty = In diesem Zeitraum wurde noch nichts abgespielt
recap-empty-all = Noch nichts abgespielt
recap-empty-desc = Dein Rückblick füllt sich, während du auf diesem Computer hörst. Ein Titel ab 30 Sekunden zählt als Wiedergabe, sobald du die Hälfte oder 4 Minuten gehört hast.
recap-empty-go = Etwas zum Abspielen finden

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 Minute
       *[other] { $n } Minuten
    }
recap-led-by = Musik, angeführt von { $artist }.
recap-of-music = Musik.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Zu { $song } bist du { $plays ->
        [one] einmal
       *[other] { $shown }-mal
    } zurückgekehrt.
recap-a-day = { $time } pro Tag
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } mehr als { $period ->
        [week] in den 7 Tagen davor
        [month] in den 30 Tagen davor
       *[year] um diese Zeit letztes Jahr
    }
recap-less-than =
    { $share } weniger als { $period ->
        [week] in den 7 Tagen davor
        [month] in den 30 Tagen davor
       *[year] um diese Zeit letztes Jahr
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    etwa { $times ->
        [2] doppelt
       *[other] { $times }-mal
    } so viel wie { $period ->
        [week] in den 7 Tagen davor
        [month] in den 30 Tagen davor
       *[year] um diese Zeit letztes Jahr
    }
recap-same-as =
    etwa genauso viel wie { $period ->
        [week] in den 7 Tagen davor
        [month] in den 30 Tagen davor
       *[year] um diese Zeit letztes Jahr
    }
recap-active-days =
    Musik an { $active } von { $days ->
        [one] 1 Tag
       *[other] { $days } Tagen
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Tag für Tag
recap-by-week = Woche für Woche
recap-by-month = Monat für Monat
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Meistens { $name }
recap-nothing = Nichts abgespielt
recap-heard-through = Nie übersprungen
recap-heard-through-note = { $plays }-mal oder öfter abgespielt, jedes Mal bis zum Ende
recap-when = Wann du hörst
recap-peak-hours = Stoßzeiten
recap-biggest-day = Stärkster Tag
recap-longest-streak = Längste Serie
recap-longest-streak-tip =
    Aufeinanderfolgende Tage mit mindestens einer Wiedergabe. Aktuell: { $n ->
        [one] 1 Tag
       *[other] { $n } Tage
    }
recap-finish-rate = Bis zum Ende gehört
recap-finish-rate-tip = Wiedergaben, die das Ende des Titels erreicht haben
recap-skip-rate = Übersprungen
recap-skip-rate-tip = Wiedergaben, die du innerhalb von 30 Sekunden weitergeklickt hast
recap-started-from = Meistens gestartet aus
recap-monday = Montag
recap-tuesday = Dienstag
recap-wednesday = Mittwoch
recap-thursday = Donnerstag
recap-friday = Freitag
recap-saturday = Samstag
recap-sunday = Sonntag
recap-mon = Mo
recap-tue = Di
recap-wed = Mi
recap-thu = Do
recap-fri = Fr
recap-sat = Sa
recap-sun = So
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 Titel
       *[other] { $shown } Titel
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } Min.
recap-hours-minutes-short = { $h } Std. { $m } Min.
recap-percent = { $n } %
recap-plays =
    { $n ->
        [one] 1 Wiedergabe
       *[other] { $shown } Wiedergaben
    }
recap-days =
    { $n ->
        [one] 1 Tag
       *[other] { $n } Tage
    }
recap-month-1 = Jan.
recap-month-2 = Feb.
recap-month-3 = März
recap-month-4 = Apr.
recap-month-5 = Mai
recap-month-6 = Juni
recap-month-7 = Juli
recap-month-8 = Aug.
recap-month-9 = Sep.
recap-month-10 = Okt.
recap-month-11 = Nov.
recap-month-12 = Dez.
recap-date = { $day }. { $month }
recap-date-year = { $day }. { $month } { $year }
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
recap-period-week = Letzte 7 Tage
recap-period-month = Letzte 30 Tage
recap-period-all = Gesamte Zeit
recap-source-album = Alben
recap-source-playlist = Playlists
recap-source-artist = Künstler
recap-source-queue = Warteschlange
recap-source-history = Verlauf
recap-source-downloads = Downloads
recap-source-uploads = Uploads
recap-source-other = Woanders

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Stil
recap-format-discord = Discord
recap-format-cassette = Kassette
recap-format-poster = Festival
recap-format-mosaic = Cover-Mosaik
recap-format-fingerprint = Schallplatte
recap-look-cover = Vom Cover
recap-look-paper = Warmes Papier
recap-look-obsidian = Obsidian Mono
recap-look-emerald = Tiefes Smaragd
recap-card-hours =
    { $hours ->
        [one] 1 Stunde
       *[other] { $shown } Stunden
    }
recap-card-hours-short = { $hours } Std.
recap-card-side-a = Seite A
recap-card-side-b = Seite B
recap-card-heard-in = { $time } gehört · { $period }
recap-card-blank-tape = Auf diesem Band ist noch nichts
recap-top-artists = Top-Künstler
recap-top-songs = Top-Titel
recap-card-led-by = angeführt von { $artist }
recap-card-record = Eine Rille für jeden Wochentag, dicker dort, wo du gehört hast
recap-card-loudest = Am aktivsten um { $hour }
recap-hours-unit =
    { $n ->
        [one] Stunde
       *[other] Stunden
    }
recap-minutes-unit =
    { $n ->
        [one] Minute
       *[other] Minuten
    }
recap-card-heard-to-end = der Wiedergaben bis zum Ende gehört

## The story.

recap-slide-time = Deine Zeit
recap-slide-artist = Dein Künstler Nr. 1
recap-slide-rhythm = Dein Rhythmus
recap-slide-top = Deine Top 5
recap-story-time-kicker =
    { $period ->
        [week] In den letzten 7 Tagen hast du gehört
        [month] In den letzten 30 Tagen hast du gehört
        [year] In { $year } hast du gehört
       *[all] Bisher hast du gehört
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] Stunde
       *[other] Stunden
    } und { $m ->
        [one] 1 Minute
       *[other] { $m } Minuten
    }
recap-story-time-line =
    Das sind { $daily } pro Tag, mit Musik an { $active } von { $days ->
        [one] 1 Tag
       *[other] { $days } Tagen
    }.
recap-story-no-artist = Noch sticht kein Künstler hervor. Hör einfach weiter.
recap-story-artist-share =
    Das sind { $share } von allem, was du { $period ->
        [week] in den letzten 7 Tagen
        [month] in den letzten 30 Tagen
        [year] in { $year }
       *[all] bisher
    } gehört hast.
recap-story-top-song =
    Meistens { $title }: { $plays ->
        [one] 1 Wiedergabe
       *[other] { $plays } Wiedergaben
    }
recap-story-stride = Am aktivsten bist du
recap-story-no-rhythm = Dein Rhythmus zeigt sich, sobald du noch etwas mehr gehört hast.
recap-story-late = spät nachts, 22:00 bis 4:00 Uhr
recap-story-daytime = tagsüber, 8:00 bis 18:00 Uhr
recap-story-in-full =
    { $period ->
        [week] Deine letzten 7 Tage im Überblick
        [month] Deine letzten 30 Tage im Überblick
        [year] Dein { $year } im Überblick
       *[all] Dein Hörverlauf im Überblick
    }
recap-story-with-2 = Angeführt von { $a } und { $b }.
recap-story-with-3 = Angeführt von { $a }, { $b } und { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Vorherige Folie
recap-story-next = Nächste Folie
recap-story-close = Schließen
recap-save-slide = Folie als PNG speichern

## Saving pictures.

recap-copy-png = PNG kopieren
recap-save-png = PNG speichern
recap-save-as = Speichern unter…
recap-save-note = „PNG speichern“ legt das Bild in deinem Ordner „Bilder“ ab.
recap-saving = Wird gespeichert…
recap-making = Bild wird erstellt…
recap-copied = Bild kopiert
recap-saved = { $name } gespeichert
recap-save-failed = Bild konnte nicht gespeichert werden: { $error }
recap-no-pictures-folder = es gibt keinen Ordner „Bilder“
