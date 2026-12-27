### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Récap

## The page.

recap-7-days = 7 jours
recap-30-days = 30 jours
recap-this-year = Cette année
recap-all-time = Depuis toujours
recap-this-account = Ce compte
recap-this-computer = Tout le monde sur ce PC
recap-play-story = Lire l’histoire
recap-share-card = Partager la carte
recap-error = Impossible de lire l’historique d’écoute
recap-empty = Rien n’a encore été écouté sur cette période
recap-empty-all = Rien n’a encore été écouté
recap-empty-desc = Votre Récap se remplit au fil de vos écoutes sur cet ordinateur. Un titre de 30 secondes ou plus compte comme une écoute une fois la moitié ou 4 minutes écoutées.
recap-empty-go = Trouver quelque chose à écouter

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 minute
       *[other] { $n } minutes
    }
recap-led-by = de musique, menée par { $artist }.
recap-of-music = de musique.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Vous êtes revenu à { $song } { $plays ->
        [one] une fois
       *[other] { $shown } fois
    }.
recap-a-day = { $time } par jour
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } de plus que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] à la même période l’an dernier
    }
recap-less-than =
    { $share } de moins que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] à la même période l’an dernier
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    environ { $times ->
        [2] deux fois
       *[other] { $times } fois
    } plus que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] à la même période l’an dernier
    }
recap-same-as =
    à peu près autant que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] à la même période l’an dernier
    }
recap-active-days =
    musique { $active } sur { $days ->
        [one] 1 jour
       *[other] { $days } jours
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Jour par jour
recap-by-week = Semaine par semaine
recap-by-month = Mois par mois
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Surtout { $name }
recap-nothing = Rien d’écouté
recap-heard-through = Jamais passés
recap-heard-through-note = Écoutés { $plays } fois ou plus, jusqu’au bout à chaque fois
recap-when = Quand vous écoutez
recap-peak-hours = Heures de pointe
recap-biggest-day = Plus grosse journée
recap-longest-streak = Plus longue série
recap-longest-streak-tip =
    Jours consécutifs avec au moins une écoute. En ce moment : { $n ->
        [one] 1 jour
       *[other] { $n } jours
    }
recap-finish-rate = Écoutés jusqu’au bout
recap-finish-rate-tip = Écoutes ayant atteint la fin du titre
recap-skip-rate = Passés
recap-skip-rate-tip = Écoutes que vous avez passées en moins de 30 secondes
recap-started-from = Lancés surtout depuis
recap-monday = Lundi
recap-tuesday = Mardi
recap-wednesday = Mercredi
recap-thursday = Jeudi
recap-friday = Vendredi
recap-saturday = Samedi
recap-sunday = Dimanche
recap-mon = Lun
recap-tue = Mar
recap-wed = Mer
recap-thu = Jeu
recap-fri = Ven
recap-sat = Sam
recap-sun = Dim
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 titre
       *[other] { $shown } titres
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } h { $m } min
recap-percent = { $n } %
recap-plays =
    { $n ->
        [one] 1 écoute
       *[other] { $shown } écoutes
    }
recap-days =
    { $n ->
        [one] 1 jour
       *[other] { $n } jours
    }
recap-month-1 = Janv.
recap-month-2 = Févr.
recap-month-3 = Mars
recap-month-4 = Avr.
recap-month-5 = Mai
recap-month-6 = Juin
recap-month-7 = Juil.
recap-month-8 = Août
recap-month-9 = Sept.
recap-month-10 = Oct.
recap-month-11 = Nov.
recap-month-12 = Déc.
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } h AM
recap-hour-pm = { $h } h PM
recap-period-week = 7 derniers jours
recap-period-month = 30 derniers jours
recap-period-all = Depuis toujours
recap-source-album = Albums
recap-source-playlist = Playlists
recap-source-artist = Artistes
recap-source-queue = File d’attente
recap-source-history = Historique
recap-source-downloads = Téléchargements
recap-source-uploads = Titres importés
recap-source-other = Ailleurs

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Style
recap-format-discord = Discord
recap-format-cassette = Cassette
recap-format-poster = Festival
recap-format-mosaic = Mosaïque de pochettes
recap-format-fingerprint = Vinyle
recap-look-cover = Selon la pochette
recap-look-paper = Papier chaud
recap-look-obsidian = Obsidienne mono
recap-look-emerald = Émeraude profond
recap-card-hours =
    { $hours ->
        [one] 1 heure
       *[other] { $shown } heures
    }
recap-card-hours-short = { $hours } h
recap-card-side-a = Face A
recap-card-side-b = Face B
recap-card-heard-in = { $time } d’écoute · { $period }
recap-card-blank-tape = Rien sur cette bande pour l’instant
recap-top-artists = Top artistes
recap-top-songs = Top titres
recap-card-led-by = mené par { $artist }
recap-card-record = Un sillon par jour de la semaine, plus épais là où vous avez écouté
recap-card-loudest = Pic d’écoute à { $hour }
recap-hours-unit =
    { $n ->
        [one] heure
       *[other] heures
    }
recap-minutes-unit =
    { $n ->
        [one] minute
       *[other] minutes
    }
recap-card-heard-to-end = des écoutes menées jusqu’au bout

## The story.

recap-slide-time = Votre temps
recap-slide-artist = Votre artiste n° 1
recap-slide-rhythm = Votre rythme
recap-slide-top = Votre top cinq
recap-story-time-kicker =
    { $period ->
        [week] Ces 7 derniers jours, vous avez écouté
        [month] Ces 30 derniers jours, vous avez écouté
        [year] En { $year }, vous avez écouté
       *[all] Jusqu’ici, vous avez écouté
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] heure
       *[other] heures
    } et { $m ->
        [one] 1 minute
       *[other] { $m } minutes
    }
recap-story-time-line =
    Soit { $daily } par jour, avec de la musique { $active } sur { $days ->
        [one] 1 jour
       *[other] { $days } jours
    }.
recap-story-no-artist = Aucun artiste ne se démarque encore. Continuez à écouter.
recap-story-artist-share =
    Cela représente { $share } de tout ce que vous avez écouté { $period ->
        [week] ces 7 derniers jours
        [month] ces 30 derniers jours
        [year] en { $year }
       *[all] jusqu’ici
    }.
recap-story-top-song =
    Surtout { $title } : { $plays ->
        [one] 1 écoute
       *[other] { $plays } écoutes
    }
recap-story-stride = Votre pic d’écoute est
recap-story-no-rhythm = Votre rythme apparaîtra dès que vous aurez écouté un peu plus.
recap-story-late = tard la nuit, de 22 h à 4 h
recap-story-daytime = en journée, de 8 h à 18 h
recap-story-in-full =
    { $period ->
        [week] Vos 7 derniers jours en détail
        [month] Vos 30 derniers jours en détail
        [year] Votre année { $year } en détail
       *[all] Vos écoutes en détail
    }
recap-story-with-2 = Mené par { $a } et { $b }.
recap-story-with-3 = Mené par { $a }, { $b } et { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Diapositive précédente
recap-story-next = Diapositive suivante
recap-story-close = Fermer
recap-save-slide = Enregistrer la diapositive en PNG

## Saving pictures.

recap-copy-png = Copier le PNG
recap-save-png = Enregistrer le PNG
recap-save-as = Enregistrer sous…
recap-save-note = Enregistrer le PNG place l’image dans votre dossier Images.
recap-saving = Enregistrement…
recap-making = Création de l’image…
recap-copied = Image copiée
recap-saved = { $name } enregistré
recap-save-failed = Impossible d’enregistrer l’image : { $error }
recap-no-pictures-folder = aucun dossier Images trouvé
