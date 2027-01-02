### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Arată timpul rămas
player-time-show-length = { $time }. Arată durata piesei
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, conținut explicit
player-live = LIVE

# From the interface-wide catalog (#228).
player-full-screen = Ecran complet
player-exit-full-screen = Ieși din modul ecran complet
player-pip = Imagine în imagine
player-with-shortcut = { $action } ({ $key })
player-fit-video = Potrivește la ecran
player-fill-video = Umple ecranul
player-comments = Comentarii
player-likes = Aprecieri · { $shown }
player-most-replayed = Cel mai redat fragment
player-most-replayed-at = Cel mai redat fragment · { $time }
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
player-bass-amount = Bas +{ $percent }%
player-vibe-slowed = Încetinit
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Accelerat
player-sound-saved = Salvat pentru această piesă
player-remember-song = Memorează pentru această piesă
player-playing-playlist = Se redă din playlist
player-playing-album = Se redă de pe album
player-playing-artist = Se redă de la artist
player-playing-podcast = Se redă din podcast
player-playing-library = Se redă din bibliotecă
player-playing-search = Se redă din căutare
player-playing-radio = Redare din radio
player-playing-from = Redare din
player-reshuffle = Reamestecă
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
np-look-theme = Copertă
np-look-record = Disc
np-look-poster = Poster
np-look-words = Doar versuri
np-look-previous = Aspectul anterior
np-look-next = Aspectul următor
sing = Cântă
sing-tip = Cântă și tu. Redu volumul vocii din piesă.
sing-unavailable = Modul „Cântă” nu este disponibil pentru podcasturi, transmisiuni live sau piese cu durată necunoscută
sing-intro = Modul „Cântă” reduce volumul vocii din orice piesă ca să poți cânta și tu.
sing-download = Trebuie să descarci o singură dată { $size }.
sing-local = Totul se procesează pe acest computer. Nu se trimite nimic în afara lui.
sing-off-idle = Cât timp modul este dezactivat, nu rulează nimic.
sing-install = Descarcă
sing-downloading = Se descarcă { $done } din { $total }
sing-cancel = Anulează
sing-install-failed = Descărcarea nu s-a încheiat din cauza următoarei erori: { $error }
sing-damaged = Unele fișiere ale modului „Cântă” s-au deteriorat. Descarcă-le din nou pentru a le repara.
sing-turn-on = Activează
sing-turn-off = Dezactivează
sing-reset = Resetează
sing-vocals = Voci
sing-preparing = Se pregătesc vocile…
sing-full = Vocile se aud la volum normal. Procesarea este oprită.
sing-failed = Modul „Cântă” s-a oprit: { $error }
sing-out-of-step = Vocile nu s-au sincronizat cu piesa, așa că se redă versiunea originală.
sing-jam = Doar tu auzi modificarea. Ceilalți participanți la sesiune aud piesa originală.
sing-model = Ce voci vrei să reduci?
sing-model-all = Toate vocile
sing-model-lead = Doar vocea principală
sing-model-all-desc = Elimină toate vocile, inclusiv vocile de fundal.
sing-model-lead-desc = Păstrează vocile de fundal și armoniile. Vocea principală se poate auzi în continuare dacă e dublată sau înregistrată pe mai multe piste.
