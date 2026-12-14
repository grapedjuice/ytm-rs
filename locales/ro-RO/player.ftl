### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Arată timpul rămas
player-time-show-length = { $time }. Arată durata piesei
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, conținut explicit

# From the interface-wide catalog (#228).
player-full-screen = Ecran complet
player-exit-full-screen = Ieși din modul ecran complet
player-pip = Imagine în imagine
player-with-shortcut = { $action } ({ $key })
player-fit-video = Potrivește la ecran
player-fill-video = Umple ecranul
player-comments = Comentarii
player-related = Similare
player-loading-related = Se încarcă muzica similară…
player-no-related = Nu există muzică similară pentru această piesă
player-related-load-failed = Nu s-a putut încărca muzica similară
player-no-lyrics = Nu sunt disponibile versuri pentru această piesă
player-video-lyrics = Versurile sunt sincronizate cu piesa. Treci la „Piesă”
player-loading-lyrics = Se încarcă versurile…
player-resume-autoscroll = Reia derularea automată
player-lyrics-unsynced = Aceste versuri nu sunt sincronizate
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copiază versul
player-copy-lyrics = Copiază versurile
player-lyric-line-copied = Vers copiat
player-lyrics-copied = Versuri copiate
player-sync-syllable = Sincronizare pe silabe
player-sync-word = Sincronizare pe cuvinte
player-sync-line = Sincronizare pe versuri
player-sync-none = Fără sincronizare
player-lyrics-source = Sursa versurilor
player-only-lyrics-source = Sursa versurilor · o singură sursă găsită
player-lyrics-source-name = Sursa versurilor: { $name }
player-lyrics-original-retimed = Sincronizare după original
player-lyrics-from-unison = Versuri de pe Unison
player-lyrics-submitted-by = trimise de { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Versuri de { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Versuri de { $names } și { $last }
player-timing = Sincronizare
player-lyrics-later = Versuri mai târziu (+0,1 s)
player-lyrics-earlier = Versuri mai devreme (−0,1 s)
player-timing-reset = Sincronizarea versurilor pentru această piesă. Dublu clic pentru resetare.
player-translation-language = Traducere · { $language }
player-nothing-playing = Nu se redă nimic
player-full-window = Fereastră întreagă
player-more = Mai mult
player-less = Mai puțin
player-volume-level = Volum { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { RO_PLURAL($count) ->
    [one] { $pitch } semiton
    [few] { $pitch } semitonuri
   *[other] { $pitch } de semitonuri
}
player-reverb-amount = Reverberație { $percent }%
player-playing-playlist = Se redă din playlist
player-playing-album = Se redă de pe album
player-playing-artist = Se redă de la artist
player-playing-podcast = Se redă din podcast
player-shuffle-on = Redare aleatorie activată
player-shuffle-off = Redare aleatorie dezactivată
player-repeat-off = Repetare dezactivată
player-repeat-all = Repetă tot
player-repeat-one = Repetă această piesă
player-hide-queue = Ascunde lista de redare
player-show-queue = Arată lista de redare
player-play-item = Redă „{ $title }”
player-pause-item = Întrerupe „{ $title }”
player-next-song = Piesa următoare
player-previous-song = Piesa anterioară
player-added-by = Adăugată de { $name }
player-play-next = Redă după piesa curentă
player-start-radio = Pornește radioul
player-go-to-album = Accesează albumul
player-go-to-artist = Accesează pagina artistului
player-sleep-timer = Temporizator de oprire
player-sleep-off = Dezactivat
player-sleep-minutes = { $minutes } min
player-sleep-song-end = La sfârșitul piesei
player-search-lyrics = Caută versuri…
player-reset-lyrics = Revino la versurile alese automat
