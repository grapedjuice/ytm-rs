### App interface.

nav-recap = Retrospectivă

recap-7-days = 7 zile
recap-30-days = 30 de zile
recap-this-year = Anul acesta
recap-all-time = Tot timpul
recap-this-account = Acest cont
recap-this-computer = Toți utilizatorii acestui PC
recap-play-story = Vezi povestea
recap-share-card = Distribuie o imagine
recap-error = Nu am putut citi istoricul de ascultare
recap-history-updating = Istoricul de ascultare se actualizează. Încearcă din nou într-un moment.
recap-empty = Nu ai ascultat nimic în această perioadă
recap-empty-all = Încă nu ai ascultat nimic
recap-empty-desc = Retrospectiva se completează pe măsură ce asculți muzică pe acest computer. Pentru piesele de cel puțin 30 de secunde, se înregistrează o ascultare după ce ai ascultat jumătate din piesă sau 4 minute.
recap-empty-go = Caută ceva de ascultat

recap-minutes = { $n ->
        [one] 1 minut
        [few] { $n } minute
       *[other] { $n } de minute
    }
recap-led-by = de muzică, cu { $artist } în top.
recap-of-music = de muzică.
recap-most-played = Ai ascultat piesa „{ $song }” { $plays ->
        [one] o dată
        [few] de { $shown } ori
       *[other] de { $shown } de ori
    }.
recap-a-day = { $time } pe zi
recap-more-than = cu { $share } mai mult decât { $period ->
        [week] în cele 7 zile anterioare
        [month] în cele 30 de zile anterioare
       *[year] în aceeași perioadă a anului trecut
    }
recap-less-than = cu { $share } mai puțin decât { $period ->
        [week] în cele 7 zile anterioare
        [month] în cele 30 de zile anterioare
       *[year] în aceeași perioadă a anului trecut
    }
recap-times-as-much = cam de { $times } ori mai mult decât { $period ->
        [week] în cele 7 zile anterioare
        [month] în cele 30 de zile anterioare
       *[year] în aceeași perioadă a anului trecut
    }
recap-same-as = cam la fel ca { $period ->
        [week] în cele 7 zile anterioare
        [month] în cele 30 de zile anterioare
       *[year] în aceeași perioadă a anului trecut
    }
recap-active-days = ai ascultat muzică în { $active } din { $days ->
        [one] 1 zi
        [few] { $days } zile
       *[other] { $days } de zile
    }
recap-album-by = { $artist } · { $plays }
recap-by-day = Pe zile
recap-by-week = Pe săptămâni
recap-by-month = Pe luni
recap-mostly = Mai ales { $name }
recap-nothing = Nicio ascultare
recap-heard-through = Ascultate mereu până la capăt
recap-heard-through-note = Cel puțin { $plays } ascultări, de fiecare dată până la capăt
recap-when = Când asculți muzică
recap-peak-hours = Ore de vârf
recap-biggest-day = Ziua cu cele mai multe ore de muzică
recap-longest-streak = Cea mai lungă serie
recap-longest-streak-tip = Zile consecutive în care ai ascultat muzică. Seria actuală: { $n ->
        [one] 1 zi
        [few] { $n } zile
       *[other] { $n } de zile
    }
recap-finish-rate = Ascultate până la capăt
recap-finish-rate-tip = Ascultări în care ai ajuns la finalul piesei
recap-skip-rate = Omise
recap-skip-rate-tip = Ascultări în care ai trecut la altă piesă în primele 30 de secunde
recap-started-from = Pornești muzica mai ales din
recap-monday = luni
recap-tuesday = marți
recap-wednesday = miercuri
recap-thursday = joi
recap-friday = vineri
recap-saturday = sâmbătă
recap-sunday = duminică
recap-mon = lun.
recap-tue = mar.
recap-wed = mie.
recap-thu = joi
recap-fri = vin.
recap-sat = sâm.
recap-sun = dum.
recap-heat-tip = { $day }, { $from } – { $to }
recap-songs = { $n ->
        [one] 1 piesă
        [few] { $shown } piese
       *[other] { $shown } de piese
    }

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } h { $m } min
recap-percent = { $n }%
recap-plays = { $n ->
        [one] 1 ascultare
        [few] { $shown } ascultări
       *[other] { $shown } de ascultări
    }
recap-days = { $n ->
        [one] 1 zi
        [few] { $n } zile
       *[other] { $n } de zile
    }
recap-month-1 = ian.
recap-month-2 = feb.
recap-month-3 = mar.
recap-month-4 = apr.
recap-month-5 = mai
recap-month-6 = iun.
recap-month-7 = iul.
recap-month-8 = aug.
recap-month-9 = sept.
recap-month-10 = oct.
recap-month-11 = nov.
recap-month-12 = dec.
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
recap-period-week = Ultimele 7 zile
recap-period-month = Ultimele 30 de zile
recap-period-all = Tot timpul
recap-source-album = Albume
recap-source-playlist = Playlisturi
recap-source-artist = Artiști
recap-source-queue = Lista de redare
recap-source-history = Istoric
recap-source-downloads = Descărcări
recap-source-uploads = Încărcări
recap-source-other = Alte surse

recap-look = Aspect
recap-format-discord = Discord
recap-format-cassette = Casetă
recap-format-poster = Festival
recap-format-mosaic = Mozaic de coperți
recap-format-fingerprint = Disc
recap-look-cover = Culorile copertei
recap-look-paper = Hârtie în tonuri calde
recap-look-obsidian = Obsidian monocrom
recap-look-emerald = Verde smarald
recap-card-hours = { $hours ->
        [one] 1 oră
        [few] { $shown } ore
       *[other] { $shown } de ore
    }
recap-card-hours-short = { $hours } h
recap-card-side-a = Fața A
recap-card-side-b = Fața B
recap-card-heard-in = { $time } de muzică · { $period }
recap-card-blank-tape = Caseta e încă goală
recap-top-artists = Top artiști
recap-top-songs = Top piese
recap-card-led-by = cu { $artist } în top
recap-card-record = Câte un șanț pentru fiecare zi a săptămânii, mai gros la orele când ai ascultat muzică
recap-card-loudest = Asculți cel mai mult la { $hour }
recap-hours-unit = { $n ->
        [one] oră
        [few] ore
       *[other] de ore
    }
recap-minutes-unit = { $n ->
        [one] minut
        [few] minute
       *[other] de minute
    }
recap-card-heard-to-end = dintre ascultări au ajuns la final

recap-slide-time = Timpul tău
recap-slide-artist = Artistul tău preferat
recap-slide-rhythm = Ritmul tău
recap-slide-top = Top 5
recap-story-time-kicker = { $period ->
        [week] În ultimele 7 zile ai ascultat muzică timp de
        [month] În ultimele 30 de zile ai ascultat muzică timp de
        [year] În { $year } ai ascultat muzică timp de
       *[all] Până acum ai ascultat muzică timp de
    }
recap-story-hours-and-minutes = { $h ->
        [one] oră
        [few] ore
       *[other] de ore
    } și { $m ->
        [one] 1 minut
        [few] { $m } minute
       *[other] { $m } de minute
    }
recap-story-time-line = Adică { $daily } pe zi. Ai ascultat muzică în { $active } din { $days ->
        [one] 1 zi
        [few] { $days } zile
       *[other] { $days } de zile
    }.
recap-story-no-artist = Încă nu se remarcă niciun artist. Ascultă în continuare.
recap-story-artist-share = Adică { $share } din tot ce ai ascultat { $period ->
        [week] în ultimele 7 zile
        [month] în ultimele 30 de zile
        [year] în { $year }
       *[all] până acum
    }.
recap-story-top-song = Cel mai des ai ascultat „{ $title }”: { $plays ->
        [one] 1 ascultare
        [few] { $plays } ascultări
       *[other] { $plays } de ascultări
    }
recap-story-stride = Asculți cel mai mult la
recap-story-no-rhythm = Ritmul tău se va contura pe măsură ce asculți muzică.
recap-story-late = noaptea, între 22:00 și 04:00
recap-story-daytime = ziua, între 08:00 și 18:00
recap-story-in-full = { $period ->
        [week] Ultimele 7 zile în detaliu
        [month] Ultimele 30 de zile în detaliu
        [year] Anul { $year } în detaliu
       *[all] Toată activitatea ta în detaliu
    }
recap-story-with-2 = În frunte sunt { $a } și { $b }.
recap-story-with-3 = În frunte sunt { $a }, { $b } și { $c }.
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Imaginea anterioară
recap-story-next = Imaginea următoare
recap-story-close = Închide
recap-save-slide = Salvează imaginea în format PNG

recap-copy-png = Copiază imaginea PNG
recap-save-png = Salvează ca PNG
recap-save-as = Salvează ca…
recap-save-note = „Salvează ca PNG” pune imaginea în folderul Imagini.
recap-saving = Se salvează…
recap-making = Se creează imaginea…
recap-copied = Imagine copiată
recap-saved = S-a salvat { $name }
recap-save-failed = Imaginea nu a putut fi salvată: { $error }
recap-no-pictures-folder = nu există un folder Imagini
