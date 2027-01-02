### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Restzeit anzeigen
player-time-show-length = { $time }. Titellänge anzeigen
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, explizit
player-live = LIVE

# From the interface-wide catalog (#228).
player-full-screen = Vollbild
player-exit-full-screen = Vollbild verlassen
player-pip = Bild im Bild
player-with-shortcut = { $action } ({ $key })
player-fit-video = In Bildschirm einpassen
player-fill-video = Bildschirm ausfüllen
player-comments = Kommentare
player-likes = Likes · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Am häufigsten wiederholt
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Am häufigsten wiederholt · { $time }
player-related = Ähnliche Titel
player-loading-related = Ähnliche Titel werden geladen…
player-no-related = Keine ähnlichen Titel für diesen Titel
player-related-load-failed = Ähnliche Musik konnte nicht geladen werden
player-no-lyrics = Kein Liedtext für diesen Titel
player-video-lyrics = Der Liedtext ist auf den Titel abgestimmt. Wechsle zu „Titel“.
player-loading-lyrics = Liedtext wird geladen…
player-resume-autoscroll = Automatisch weiterscrollen
player-lyrics-unsynced = Dieser Liedtext ist nicht synchronisiert
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Zeile kopieren
player-copy-lyrics = Liedtext kopieren
player-lyric-line-copied = Zeile kopiert
player-lyrics-copied = Liedtext kopiert
player-sync-syllable = Silbensynchron
player-sync-word = Wortsynchron
player-sync-line = Zeilensynchron
player-sync-none = Nicht synchronisiert
player-lyrics-source = Liedtextquelle
player-only-lyrics-source = Liedtextquelle · nur eine gefunden
player-lyrics-source-name = Liedtextquelle: { $name }
player-lyrics-original-retimed = Zeitlich an das Original angepasst
player-lyrics-from-unison = Liedtext von Unison
player-lyrics-submitted-by = eingereicht von { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Geschrieben von { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Geschrieben von { $names } & { $last }
player-timing = Timing
player-lyrics-later = Liedtext verzögern (+0,1 s)
player-lyrics-earlier = Liedtext vorziehen (−0,1 s)
player-timing-reset = Zeitversatz für diesen Liedtext. Doppelklick setzt ihn zurück.
player-translation-language = Übersetzung · { $language }
player-nothing-playing = Keine Wiedergabe
player-full-window = Vollständiges Fenster
player-more = Mehr
player-less = Weniger
player-volume-level = Lautstärke { $percent } %
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } Halbton
   *[other] { $pitch } Halbtöne
}
player-reverb-amount = Hall { $percent }%
player-bass-amount = Bass +{ $percent } %
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Für diesen Titel gespeichert
player-remember-song = Für diesen Titel merken
player-playing-playlist = Wiedergabe aus der Playlist
player-playing-album = Wiedergabe aus dem Album
player-playing-artist = Wiedergabe vom Interpreten
player-playing-podcast = Wiedergabe aus dem Podcast
player-playing-library = Wiedergabe aus der Mediathek
player-playing-search = Wiedergabe aus der Suche
player-playing-radio = Wiedergabe aus Radio
player-playing-from = Wiedergabe aus
player-reshuffle = Neu mischen
player-shuffle-on = Zufallswiedergabe ein
player-shuffle-off = Zufallswiedergabe aus
player-repeat-off = Wiederholen aus
player-repeat-all = Alles wiederholen
player-repeat-one = Diesen Titel wiederholen
player-hide-queue = Warteschlange ausblenden
player-show-queue = Warteschlange anzeigen
player-play-item = { $title } abspielen
player-pause-item = { $title } pausieren
player-next-song = Nächster Titel
player-previous-song = Vorheriger Titel
player-added-by = Hinzugefügt von { $name }
player-play-next = Als Nächstes abspielen
player-start-radio = Radio starten
player-go-to-album = Zum Album
player-go-to-artist = Zum Interpreten
player-sleep-timer = Sleep-Timer
player-sleep-off = Aus
player-sleep-minutes = { $minutes } Min.
player-sleep-song-end = Ende des Songs
player-search-lyrics = Liedtext suchen…
player-reset-lyrics = Auf automatischen Liedtext zurücksetzen
np-look-theme = Cover
np-look-record = Schallplatte
np-look-poster = Poster
np-look-words = Nur Liedtext
np-look-previous = Vorherige Ansicht
np-look-next = Nächste Ansicht
# Sing: turns the singer down so you can sing along
sing = Mitsingen
sing-tip = Mitsingen: den Gesang leiser stellen
sing-unavailable = Mitsingen ist für Podcasts, Livestreams oder Titel ohne bekannte Länge nicht verfügbar
sing-intro = Mitsingen stellt den Gesang leiser, damit du bei jedem Titel mitsingen kannst.
sing-download = Dafür ist ein einmaliger Download von { $size } nötig.
sing-local = Es läuft auf diesem Computer: nichts wird irgendwohin gesendet.
sing-off-idle = Solange es aus ist, läuft nichts.
sing-install = Herunterladen
sing-downloading = Lade { $done } von { $total } herunter
sing-cancel = Abbrechen
sing-install-failed = Der Download wurde nicht abgeschlossen: { $error }
sing-damaged = Einige Dateien von Mitsingen waren beschädigt. Lade sie erneut herunter, um sie zu reparieren.
sing-turn-on = Einschalten
sing-turn-off = Ausschalten
sing-reset = Zurücksetzen
sing-vocals = Gesang
sing-preparing = Gesang wird vorbereitet…
sing-full = Voller Gesang: nichts läuft.
sing-failed = Mitsingen wurde angehalten: { $error }
sing-out-of-step = Der Gesang passte nicht zu diesem Titel, deshalb läuft er unverändert.
sing-jam = Nur du hörst das, nicht die anderen in der Hörsession.
sing-model = Welcher Gesang
sing-model-all = Gesamter Gesang
sing-model-lead = Nur Hauptstimme
sing-model-all-desc = Entfernt jede Stimme, auch den Hintergrundgesang.
sing-model-lead-desc = Behält Hintergrundgesang und Harmonien. Eine verdoppelte oder geschichtete Hauptstimme kann bleiben.
