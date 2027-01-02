### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Resterende tijd tonen
player-time-show-length = { $time }. Duur van het nummer tonen
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Expliciet
player-live = LIVE

# From the interface-wide catalog (#228).
player-full-screen = Volledig scherm
player-exit-full-screen = Volledig scherm verlaten
player-pip = Beeld-in-beeld
player-with-shortcut = { $action } ({ $key })
player-fit-video = Aan scherm aanpassen
player-fill-video = Scherm vullen
player-comments = Reacties
player-likes = Likes · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Meest herhaald
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Meest herhaald · { $time }
player-related = Gerelateerd
player-loading-related = Gerelateerd laden…
player-no-related = Niets gerelateerd voor dit nummer
player-related-load-failed = Kan gerelateerde muziek niet laden
player-no-lyrics = Geen songtekst voor dit nummer
player-video-lyrics = De tekst loopt gelijk met de audio. Schakel over naar Nummer.
player-loading-lyrics = Songtekst laden…
player-resume-autoscroll = Automatisch scrollen hervatten
player-lyrics-unsynced = Deze songtekst loopt niet gelijk
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Regel kopiëren
player-copy-lyrics = Songtekst kopiëren
player-lyric-line-copied = Regel gekopieerd
player-lyrics-copied = Songtekst gekopieerd
player-sync-syllable = Per lettergreep gesynchroniseerd
player-sync-word = Per woord gesynchroniseerd
player-sync-line = Per regel gesynchroniseerd
player-sync-none = Niet gesynchroniseerd
player-lyrics-source = Songtekstbron
player-only-lyrics-source = Songtekstbron · slechts één gevonden
player-lyrics-source-name = Songtekstbron: { $name }
player-lyrics-original-retimed = Getimed vanaf het origineel
player-lyrics-from-unison = Songtekst van Unison
player-lyrics-submitted-by = ingediend door { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Geschreven door { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Geschreven door { $names } en { $last }
player-timing = Timing
player-lyrics-later = Songtekst later (+0,1 s)
player-lyrics-earlier = Songtekst eerder (−0,1 s)
player-timing-reset = Timing van dit nummer. Dubbelklik om te herstellen.
player-translation-language = Vertaling · { $language }
player-nothing-playing = Er speelt niets
player-full-window = Volledig venster
player-more = Meer
player-less = Minder
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } halve toon
   *[other] { $pitch } halve tonen
}
player-reverb-amount = Galm { $percent }%
player-bass-amount = Bas +{ $percent }%
player-vibe-slowed = Vertraagd
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Versneld
player-sound-saved = Opgeslagen voor dit nummer
player-remember-song = Onthouden voor dit nummer
player-playing-playlist = Speelt uit de afspeellijst
player-playing-album = Speelt uit het album
player-playing-artist = Speelt van de artiestenpagina
player-playing-podcast = Speelt uit de podcast
player-playing-library = Speelt af uit bibliotheek
player-playing-search = Speelt af uit zoekresultaten
player-playing-radio = Speelt af vanuit radio
player-playing-from = Speelt af vanuit
player-reshuffle = Opnieuw shuffelen
player-shuffle-on = Willekeurig aan
player-shuffle-off = Willekeurig uit
player-repeat-off = Herhalen uit
player-repeat-all = Alles herhalen
player-repeat-one = Dit nummer herhalen
player-hide-queue = Wachtrij verbergen
player-show-queue = Wachtrij tonen
player-play-item = { $title } afspelen
player-pause-item = { $title } pauzeren
player-next-song = Volgend nummer
player-previous-song = Vorig nummer
player-added-by = Toegevoegd door { $name }
player-play-next = Hierna afspelen
player-start-radio = Radio starten
player-go-to-album = Naar album
player-go-to-artist = Naar artiest
player-sleep-timer = Slaaptimer
player-sleep-off = Uit
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Einde van het nummer
player-search-lyrics = Songtekst zoeken…
player-reset-lyrics = Terug naar automatische songtekst
np-look-theme = Hoes
np-look-record = Plaat
np-look-poster = Poster
np-look-words = Alleen songtekst
np-look-previous = Vorige weergave
np-look-next = Volgende weergave
# Sing: turns the singer down so you can sing along
sing = Meezingen
sing-tip = Meezingen: de zanger zachter zetten
sing-unavailable = Meezingen is niet beschikbaar voor podcasts, livestreams of nummers zonder bekende duur
sing-intro = Meezingen zet de zanger zachter, zodat je kunt meezingen, bij elk nummer.
sing-download = Hiervoor is een eenmalige download van { $size } nodig.
sing-local = Het draait op deze computer: er wordt niets ergens naartoe gestuurd.
sing-off-idle = Als het uit staat, draait er niets.
sing-install = Downloaden
sing-downloading = Downloaden: { $done } van { $total }
sing-cancel = Annuleren
sing-install-failed = De download is niet voltooid: { $error }
sing-damaged = Sommige bestanden van Meezingen waren beschadigd. Download ze opnieuw om ze te herstellen.
sing-turn-on = Aanzetten
sing-turn-off = Uitzetten
sing-reset = Herstellen
sing-vocals = Zang
sing-preparing = Zang voorbereiden…
sing-full = Volledige zang: er draait niets.
sing-failed = Meezingen is gestopt: { $error }
sing-out-of-step = De zang liep niet gelijk met dit nummer, dus het speelt zoals het is.
sing-jam = Alleen jij hoort dit, niet de anderen in de sessie.
sing-model = Welke zang
sing-model-all = Alle zang
sing-model-lead = Alleen hoofdzang
sing-model-all-desc = Haalt elke stem weg, ook achtergrondzang.
sing-model-lead-desc = Houdt achtergrondzang en harmonieën. Een verdubbelde of gelaagde hoofdstem kan blijven.
