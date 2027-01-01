### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Recap

## The page.

recap-7-days = 7 giorni
recap-30-days = 30 giorni
recap-this-year = Quest’anno
recap-all-time = Di sempre
recap-this-account = Questo account
recap-this-computer = Tutti su questo PC
recap-play-story = Avvia la storia
recap-share-card = Condividi scheda
recap-error = Impossibile leggere la cronologia di ascolto
recap-history-updating = La cronologia di ascolto è in aggiornamento. Riprova tra un momento.
recap-empty = Ancora nulla di riprodotto in questo periodo
recap-empty-all = Ancora nulla di riprodotto
recap-empty-desc = Il tuo Recap si popola man mano che ascolti su questo computer. Un brano di almeno 30 secondi conta come riproduzione dopo averne ascoltato metà, o 4 minuti.
recap-empty-go = Trova qualcosa da ascoltare

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 minuto
       *[other] { $n } minuti
    }
recap-led-by = di musica, in testa { $artist }.
recap-of-music = di musica.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Sei tornato su { $song } { $plays ->
        [one] una volta
       *[other] { $shown } volte
    }.
recap-a-day = { $time } al giorno
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } in più rispetto { $period ->
        [week] ai 7 giorni precedenti
        [month] ai 30 giorni precedenti
       *[year] a questo periodo l’anno scorso
    }
recap-less-than =
    { $share } in meno rispetto { $period ->
        [week] ai 7 giorni precedenti
        [month] ai 30 giorni precedenti
       *[year] a questo periodo l’anno scorso
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    circa { $times ->
        [2] il doppio
       *[other] { $times } volte tanto
    } rispetto { $period ->
        [week] ai 7 giorni precedenti
        [month] ai 30 giorni precedenti
       *[year] a questo periodo l’anno scorso
    }
recap-same-as =
    circa quanto { $period ->
        [week] nei 7 giorni precedenti
        [month] nei 30 giorni precedenti
       *[year] in questo periodo l’anno scorso
    }
recap-active-days =
    musica in { $active } su { $days ->
        [one] 1 giorno
       *[other] { $days } giorni
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Giorno per giorno
recap-by-week = Settimana per settimana
recap-by-month = Mese per mese
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Soprattutto { $name }
recap-nothing = Nulla di riprodotto
recap-heard-through = Mai saltati
recap-heard-through-note = Riprodotti { $plays } o più volte, sempre fino alla fine
recap-when = Quando ascolti
recap-peak-hours = Ore di punta
recap-biggest-day = Giorno più intenso
recap-longest-streak = Serie più lunga
recap-longest-streak-tip =
    Giorni consecutivi con almeno un ascolto. Attualmente: { $n ->
        [one] 1 giorno
       *[other] { $n } giorni
    }
recap-finish-rate = Ascoltati fino alla fine
recap-finish-rate-tip = Riproduzioni arrivate fino alla fine del brano
recap-skip-rate = Saltati
recap-skip-rate-tip = Riproduzioni interrotte entro 30 secondi
recap-started-from = Avviati soprattutto da
recap-monday = Lunedì
recap-tuesday = Martedì
recap-wednesday = Mercoledì
recap-thursday = Giovedì
recap-friday = Venerdì
recap-saturday = Sabato
recap-sunday = Domenica
recap-mon = Lun
recap-tue = Mar
recap-wed = Mer
recap-thu = Gio
recap-fri = Ven
recap-sat = Sab
recap-sun = Dom
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 brano
       *[other] { $shown } brani
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } h { $m } min
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1 riproduzione
       *[other] { $shown } riproduzioni
    }
recap-days =
    { $n ->
        [one] 1 giorno
       *[other] { $n } giorni
    }
recap-month-1 = Gen
recap-month-2 = Feb
recap-month-3 = Mar
recap-month-4 = Apr
recap-month-5 = Mag
recap-month-6 = Giu
recap-month-7 = Lug
recap-month-8 = Ago
recap-month-9 = Set
recap-month-10 = Ott
recap-month-11 = Nov
recap-month-12 = Dic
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
recap-period-week = Ultimi 7 giorni
recap-period-month = Ultimi 30 giorni
recap-period-all = Di sempre
recap-source-album = Album
recap-source-playlist = Playlist
recap-source-artist = Artisti
recap-source-queue = Coda
recap-source-history = Cronologia
recap-source-downloads = Download
recap-source-uploads = Caricamenti
recap-source-other = Altrove

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Aspetto
recap-format-discord = Discord
recap-format-cassette = Cassetta
recap-format-poster = Festival
recap-format-mosaic = Mappa copertine
recap-format-fingerprint = Vinile
recap-look-cover = Dalla copertina
recap-look-paper = Carta calda
recap-look-obsidian = Ossidiana mono
recap-look-emerald = Smeraldo intenso
recap-card-hours =
    { $hours ->
        [one] 1 ora
       *[other] { $shown } ore
    }
recap-card-hours-short = { $hours }h
recap-card-side-a = Lato A
recap-card-side-b = Lato B
recap-card-heard-in = { $time } di ascolto · { $period }
recap-card-blank-tape = Ancora nulla su questa cassetta
recap-top-artists = Artisti principali
recap-top-songs = Brani principali
recap-card-led-by = in testa { $artist }
recap-card-record = Un solco per ogni giorno della settimana, più spesso dove hai ascoltato
recap-card-loudest = Picco alle { $hour }
recap-hours-unit =
    { $n ->
        [one] ora
       *[other] ore
    }
recap-minutes-unit =
    { $n ->
        [one] minuto
       *[other] minuti
    }
recap-card-heard-to-end = di riproduzioni ascoltate fino alla fine

## The story.

recap-slide-time = Il tuo tempo
recap-slide-artist = Il tuo artista #1
recap-slide-rhythm = Il tuo ritmo
recap-slide-top = La tua top cinque
recap-story-time-kicker =
    { $period ->
        [week] Negli ultimi 7 giorni hai ascoltato
        [month] Negli ultimi 30 giorni hai ascoltato
        [year] Nel { $year } hai ascoltato per
       *[all] Finora hai ascoltato per
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] ora
       *[other] ore
    } e { $m ->
        [one] 1 minuto
       *[other] { $m } minuti
    }
recap-story-time-line =
    Sono { $daily } al giorno, con musica in { $active } su { $days ->
        [one] 1 giorno
       *[other] { $days } giorni
    }.
recap-story-no-artist = Nessun artista si è ancora distinto. Continua ad ascoltare.
recap-story-artist-share =
    È il { $share } di tutto ciò che hai ascoltato { $period ->
        [week] negli ultimi 7 giorni
        [month] negli ultimi 30 giorni
        [year] nel { $year }
       *[all] finora
    }.
recap-story-top-song =
    Soprattutto { $title }: { $plays ->
        [one] 1 riproduzione
       *[other] { $plays } riproduzioni
    }
recap-story-stride = Ascolti di più
recap-story-no-rhythm = Il tuo ritmo apparirà quando avrai ascoltato ancora un po’.
recap-story-late = a tarda notte, dalle 22:00 alle 4:00
recap-story-daytime = di giorno, dalle 8:00 alle 18:00
recap-story-in-full =
    { $period ->
        [week] I tuoi ultimi 7 giorni in dettaglio
        [month] I tuoi ultimi 30 giorni in dettaglio
        [year] Il tuo { $year } in dettaglio
       *[all] I tuoi ascolti in dettaglio
    }
recap-story-with-2 = In testa { $a } e { $b }.
recap-story-with-3 = In testa { $a }, { $b } e { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Diapositiva precedente
recap-story-next = Diapositiva successiva
recap-story-close = Chiudi
recap-save-slide = Salva diapositiva come PNG

## Saving pictures.

recap-copy-png = Copia PNG
recap-save-png = Salva PNG
recap-save-as = Salva con nome…
recap-save-note = Salva PNG salva l’immagine nella cartella Immagini.
recap-saving = Salvataggio…
recap-making = Creazione dell’immagine…
recap-copied = Immagine copiata
recap-saved = Salvato { $name }
recap-save-failed = Impossibile salvare l’immagine: { $error }
recap-no-pictures-folder = nessuna cartella Immagini trovata
