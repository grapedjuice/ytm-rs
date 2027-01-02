### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Recap

## The page.

recap-7-days = 7 dagen
recap-30-days = 30 dagen
recap-this-year = Dit jaar
recap-all-time = Altijd
recap-this-account = Dit account
recap-this-computer = Iedereen op deze pc
recap-play-story = Verhaal afspelen
recap-share-card = Kaart delen
recap-error = Kan luistergeschiedenis niet lezen
recap-history-updating = De luistergeschiedenis wordt bijgewerkt. Probeer het over een moment opnieuw.
recap-empty = Nog niets afgespeeld in deze periode
recap-empty-all = Nog niets afgespeeld
recap-empty-desc = Je Recap vult zich terwijl je op deze computer luistert. Een nummer van 30 seconden of langer telt als afgespeeld zodra je de helft of 4 minuten hebt gehoord.
recap-empty-go = Zoek iets om af te spelen

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 minuut
       *[other] { $n } minuten
    }
recap-led-by = aan muziek, aangevoerd door { $artist }.
recap-of-music = aan muziek.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Je keerde { $plays ->
        [one] één keer
       *[other] { $shown } keer
    } terug naar { $song }.
recap-a-day = { $time } per dag
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } meer dan { $period ->
        [week] de 7 dagen ervoor
        [month] de 30 dagen ervoor
       *[year] rond deze tijd vorig jaar
    }
recap-less-than =
    { $share } minder dan { $period ->
        [week] de 7 dagen ervoor
        [month] de 30 dagen ervoor
       *[year] rond deze tijd vorig jaar
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    ongeveer { $times ->
        [2] twee keer
       *[other] { $times } keer
    } zoveel als { $period ->
        [week] de 7 dagen ervoor
        [month] de 30 dagen ervoor
       *[year] rond deze tijd vorig jaar
    }
recap-same-as =
    ongeveer evenveel als { $period ->
        [week] de 7 dagen ervoor
        [month] de 30 dagen ervoor
       *[year] rond deze tijd vorig jaar
    }
recap-active-days =
    muziek op { $active } van { $days ->
        [one] 1 dag
       *[other] { $days } dagen
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Dag voor dag
recap-by-week = Week voor week
recap-by-month = Maand voor maand
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Meestal { $name }
recap-nothing = Niets afgespeeld
recap-heard-through = Nooit overgeslagen
recap-heard-through-note = { $plays } keer of vaker afgespeeld, elke keer tot het einde
recap-when = Wanneer je luistert
recap-peak-hours = Piekuren
recap-biggest-day = Grootste dag
recap-longest-streak = Langste reeks
recap-longest-streak-tip =
    Dagen op rij waarop iets is afgespeeld. Nu: { $n ->
        [one] 1 dag
       *[other] { $n } dagen
    }
recap-finish-rate = Tot het einde afgespeeld
recap-finish-rate-tip = Keer dat het nummer helemaal is afgeluisterd
recap-skip-rate = Overgeslagen
recap-skip-rate-tip = Keer dat je binnen 30 seconden doorging
recap-started-from = Meestal gestart vanuit
recap-monday = Maandag
recap-tuesday = Dinsdag
recap-wednesday = Woensdag
recap-thursday = Donderdag
recap-friday = Vrijdag
recap-saturday = Zaterdag
recap-sunday = Zondag
recap-mon = Ma
recap-tue = Di
recap-wed = Wo
recap-thu = Do
recap-fri = Vr
recap-sat = Za
recap-sun = Zo
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 nummer
       *[other] { $shown } nummers
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } u { $m } min
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1 keer afgespeeld
       *[other] { $shown } keer afgespeeld
    }
recap-days =
    { $n ->
        [one] 1 dag
       *[other] { $n } dagen
    }
recap-month-1 = jan
recap-month-2 = feb
recap-month-3 = mrt
recap-month-4 = apr
recap-month-5 = mei
recap-month-6 = jun
recap-month-7 = jul
recap-month-8 = aug
recap-month-9 = sep
recap-month-10 = okt
recap-month-11 = nov
recap-month-12 = dec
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
recap-period-week = Laatste 7 dagen
recap-period-month = Laatste 30 dagen
recap-period-all = Altijd
recap-source-album = Albums
recap-source-playlist = Afspeellijsten
recap-source-artist = Artiesten
recap-source-queue = Wachtrij
recap-source-history = Geschiedenis
recap-source-downloads = Downloads
recap-source-uploads = Uploads
recap-source-other = Elders

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Uiterlijk
recap-format-discord = Discord
recap-format-cassette = Cassette
recap-format-poster = Festival
recap-format-mosaic = Hoeskaart
recap-format-fingerprint = Plaat
recap-look-cover = Uit de hoes
recap-look-paper = Warm papier
recap-look-obsidian = Obsidiaan mono
recap-look-emerald = Diep smaragd
recap-card-hours =
    { $hours ->
        [one] 1 uur
       *[other] { $shown } uur
    }
recap-card-hours-short = { $hours }u
recap-card-side-a = Kant A
recap-card-side-b = Kant B
recap-card-heard-in = { $time } geluisterd · { $period }
recap-card-blank-tape = Nog niets op deze cassette
recap-top-artists = Topartiesten
recap-top-songs = Topnummers
recap-card-led-by = aangevoerd door { $artist }
recap-card-record = Een groef voor elke weekdag, dikker waar je luisterde
recap-card-loudest = Meest actief om { $hour }
recap-hours-unit =
    { $n ->
        [one] uur
       *[other] uur
    }
recap-minutes-unit =
    { $n ->
        [one] minuut
       *[other] minuten
    }
recap-card-heard-to-end = van de keren tot het einde gehoord

## The story.

recap-slide-time = Jouw tijd
recap-slide-artist = Jouw #1-artiest
recap-slide-rhythm = Jouw ritme
recap-slide-top = Jouw top vijf
recap-story-time-kicker =
    { $period ->
        [week] In de laatste 7 dagen luisterde je
        [month] In de laatste 30 dagen luisterde je
        [year] In { $year } luisterde je
       *[all] Tot nu toe luisterde je
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] uur
       *[other] uur
    } en { $m ->
        [one] 1 minuut
       *[other] { $m } minuten
    }
recap-story-time-line =
    Dat is { $daily } per dag, met muziek op { $active } van { $days ->
        [one] 1 dag
       *[other] { $days } dagen
    }.
recap-story-no-artist = Er sprong nog geen artiest uit. Blijf luisteren.
recap-story-artist-share =
    Dat is { $share } van alles wat je { $period ->
        [week] in de laatste 7 dagen
        [month] in de laatste 30 dagen
        [year] in { $year }
       *[all] tot nu toe
    } hebt gehoord.
recap-story-top-song =
    Meestal { $title }: { $plays ->
        [one] 1 keer afgespeeld
       *[other] { $plays } keer afgespeeld
    }
recap-story-stride = Je luistert het meest
recap-story-no-rhythm = Je ritme verschijnt zodra je iets meer hebt geluisterd.
recap-story-late = laat op de avond, 22:00 tot 4:00
recap-story-daytime = overdag, 8:00 tot 18:00
recap-story-in-full =
    { $period ->
        [week] Je laatste 7 dagen op een rij
        [month] Je laatste 30 dagen op een rij
        [year] Jouw { $year } op een rij
       *[all] Je hele luisteroverzicht
    }
recap-story-with-2 = Aangevoerd door { $a } en { $b }.
recap-story-with-3 = Aangevoerd door { $a }, { $b } en { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Vorige dia
recap-story-next = Volgende dia
recap-story-close = Sluiten
recap-save-slide = Dia opslaan als PNG

## Saving pictures.

recap-copy-png = PNG kopiëren
recap-save-png = PNG opslaan
recap-save-as = Opslaan als…
recap-save-note = PNG opslaan zet de afbeelding in je map Afbeeldingen.
recap-saving = Opslaan…
recap-making = Afbeelding maken…
recap-copied = Afbeelding gekopieerd
recap-saved = { $name } opgeslagen
recap-save-failed = Kan de afbeelding niet opslaan: { $error }
recap-no-pictures-folder = er is geen map Afbeeldingen
