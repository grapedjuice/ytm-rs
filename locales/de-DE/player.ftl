### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Restzeit anzeigen
player-time-show-length = { $time }. Titellänge anzeigen
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, explizit

# From the interface-wide catalog (#228).
player-full-screen = Vollbild
player-exit-full-screen = Vollbild verlassen
player-pip = Bild im Bild
player-with-shortcut = { $action } ({ $key })
player-fit-video = In Bildschirm einpassen
player-fill-video = Bildschirm ausfüllen
player-comments = Kommentare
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
player-playing-playlist = Wiedergabe aus der Playlist
player-playing-album = Wiedergabe aus dem Album
player-playing-artist = Wiedergabe vom Interpreten
player-playing-podcast = Wiedergabe aus dem Podcast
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
