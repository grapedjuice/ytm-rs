### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Récap

## The page.

recap-7-days = 7 jours
recap-30-days = 30 jours
recap-this-year = Cette année
recap-all-time = Depuis le début
recap-this-account = Ce compte
recap-this-computer = Tout le monde sur ce PC
recap-play-story = Lancer la story
recap-share-card = Carte à partager
recap-error = Impossible de lire l’historique d’écoute
recap-history-updating = L’historique d’écoute est en cours de mise à jour. Réessayez dans un instant.
recap-empty = Aucune écoute sur cette période pour l’instant
recap-empty-all = Aucune écoute pour l’instant
recap-empty-desc = Votre Récap se remplit au fil de vos écoutes sur cet ordinateur. Un titre d’au moins 30 secondes compte comme une écoute une fois lu à moitié, ou pendant 4 minutes.
recap-empty-go = Trouver de la musique

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
        [one] { $n } minute
       *[other] { $n } minutes
    }
recap-led-by = de musique, avec { $artist } en tête.
recap-of-music = de musique.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = Vous avez écouté { $song } { $plays ->
        [one] une fois
       *[other] { $shown } fois
    }.
recap-a-day = { $time } par jour
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $share } de plus que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] l’an dernier à la même période
    }
recap-less-than = { $share } de moins que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] l’an dernier à la même période
    }
# $times: 2, 3 or 4.
recap-times-as-much = environ { $times ->
        [2] deux fois
       *[other] { $times } fois
    } plus que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] l’an dernier à la même période
    }
recap-same-as = à peu près autant que { $period ->
        [week] les 7 jours précédents
        [month] les 30 jours précédents
       *[year] l’an dernier à la même période
    }
recap-active-days = de la musique { $active ->
        [one] { $active } jour
       *[other] { $active } jours
    } sur { $days }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Jour par jour
recap-by-week = Semaine par semaine
recap-by-month = Mois par mois
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Surtout { $name }
recap-nothing = Aucune écoute
recap-heard-through = Jamais passés
recap-heard-through-note = Lus au moins { $plays } fois, toujours jusqu’au bout
recap-when = Quand vous écoutez
recap-peak-hours = Heures de pointe
recap-biggest-day = Jour record
recap-longest-streak = Plus longue série
recap-longest-streak-tip = Jours d’affilée avec au moins une écoute. En ce moment : { $n ->
        [one] { $n } jour
       *[other] { $n } jours
    }
recap-finish-rate = Lus jusqu’au bout
recap-finish-rate-tip = Écoutes allées jusqu’à la fin du titre
recap-skip-rate = Passés
recap-skip-rate-tip = Titres passés dans les 30 premières secondes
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
recap-songs = { $n ->
        [one] { $shown } titre
       *[other] { $shown } titres
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } h { $m } min
recap-percent = { $n } %
recap-plays = { $n ->
        [one] { $shown } écoute
       *[other] { $shown } écoutes
    }
recap-days = { $n ->
        [one] { $n } jour
       *[other] { $n } jours
    }
recap-month-1 = janv.
recap-month-2 = févr.
recap-month-3 = mars
recap-month-4 = avr.
recap-month-5 = mai
recap-month-6 = juin
recap-month-7 = juil.
recap-month-8 = août
recap-month-9 = sept.
recap-month-10 = oct.
recap-month-11 = nov.
recap-month-12 = déc.
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
        [12] 0 h
       *[other] { $h } h
    }
recap-hour-pm = { $h ->
        [1] 13 h
        [2] 14 h
        [3] 15 h
        [4] 16 h
        [5] 17 h
        [6] 18 h
        [7] 19 h
        [8] 20 h
        [9] 21 h
        [10] 22 h
        [11] 23 h
       *[other] { $h } h
    }
recap-period-week = 7 derniers jours
recap-period-month = 30 derniers jours
recap-period-all = Depuis le début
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
recap-format-mosaic = Mosaïque
recap-format-fingerprint = Vinyle
recap-look-cover = D’après la pochette
recap-look-paper = Papier crème
recap-look-obsidian = Obsidienne
recap-look-emerald = Vert émeraude
recap-card-hours = { $hours ->
        [one] { $shown } heure
       *[other] { $shown } heures
    }
recap-card-hours-short = { $hours } h
recap-card-side-a = Face A
recap-card-side-b = Face B
recap-card-heard-in = { $time } · { $period }
recap-card-blank-tape = Rien sur cette cassette pour l’instant
recap-top-artists = Top artistes
recap-top-songs = Top titres
recap-card-led-by = avec { $artist } en tête
recap-card-record = Un sillon par jour de la semaine, plus épais aux heures où vous écoutez
recap-card-loudest = Pic d’écoute à { $hour }
recap-hours-unit = { $n ->
        [one] heure
       *[other] heures
    }
recap-minutes-unit = { $n ->
        [one] minute
       *[other] minutes
    }
recap-card-heard-to-end = d’écoutes complètes

## The story.

recap-slide-time = Votre temps d’écoute
recap-slide-artist = Votre artiste n° 1
recap-slide-rhythm = Votre rythme
recap-slide-top = Votre top 5
recap-story-time-kicker = { $period ->
        [week] Ces 7 derniers jours, vous avez écouté
        [month] Ces 30 derniers jours, vous avez écouté
        [year] En { $year }, vous avez écouté
       *[all] Jusqu’ici, vous avez écouté
    }
recap-story-hours-and-minutes = { $h ->
        [one] heure
       *[other] heures
    } et { $m ->
        [one] { $m } minute
       *[other] { $m } minutes
    }
recap-story-time-line = Soit { $daily } par jour, avec { $active ->
        [one] { $active } jour
       *[other] { $active } jours
    } d’écoute sur { $days }.
recap-story-no-artist = Aucun artiste ne se démarque encore. Continuez à écouter.
recap-story-artist-share = Soit { $share } de vos écoutes { $period ->
        [week] ces 7 derniers jours
        [month] ces 30 derniers jours
        [year] en { $year }
       *[all] jusqu’ici
    }.
recap-story-top-song = Surtout { $title } : { $plays ->
        [one] { $plays } écoute
       *[other] { $plays } écoutes
    }
recap-story-stride = Votre pic d’écoute
recap-story-no-rhythm = Votre rythme apparaîtra quand vous aurez écouté un peu plus.
recap-story-late = la nuit, de 22 h à 4 h
recap-story-daytime = en journée, de 8 h à 18 h
recap-story-in-full = { $period ->
        [week] Le bilan de vos 7 derniers jours
        [month] Le bilan de vos 30 derniers jours
        [year] Le bilan de votre année { $year }
       *[all] Le bilan de toutes vos écoutes
    }
recap-story-with-2 = Avec { $a } et { $b } en tête.
recap-story-with-3 = Avec { $a }, { $b } et { $c } en tête.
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
recap-save-note = « Enregistrer le PNG » place l’image dans votre dossier Images.
recap-saving = Enregistrement…
recap-making = Création de l’image…
recap-copied = Image copiée
recap-saved = { $name } a été enregistré
recap-save-failed = Impossible d’enregistrer l’image : { $error }
recap-no-pictures-folder = il n’y a pas de dossier Images
