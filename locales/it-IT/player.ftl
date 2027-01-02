### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Mostra il tempo rimanente
player-time-show-length = { $time }. Mostra la durata del brano
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Esplicito
player-live = DAL VIVO

# From the interface-wide catalog (#228).
player-full-screen = Schermo intero
player-exit-full-screen = Esci da schermo intero
player-pip = Picture-in-picture
player-with-shortcut = { $action } ({ $key })
player-fit-video = Adatta allo schermo
player-fill-video = Riempi lo schermo
player-comments = Commenti
player-likes = Mi piace · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Più riascoltati
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Più riascoltati · { $time }
player-related = Correlati
player-loading-related = Caricamento correlati…
player-no-related = Nessun contenuto correlato per questo brano
player-related-load-failed = Impossibile caricare la musica correlata
player-no-lyrics = Testo non disponibile
player-video-lyrics = I testi sono sincronizzati con l’audio. Passa a Brano.
player-loading-lyrics = Caricamento del testo…
player-resume-autoscroll = Riprendi scorrimento automatico
player-lyrics-unsynced = Questo testo non è sincronizzato
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copia riga
player-copy-lyrics = Copia testo
player-lyric-line-copied = Riga copiata
player-lyrics-copied = Testo copiato
player-sync-syllable = Sincronizzato per sillaba
player-sync-word = Sincronizzato per parola
player-sync-line = Sincronizzato per riga
player-sync-none = Non sincronizzato
player-lyrics-source = Fonte del testo
player-only-lyrics-source = Fonte del testo · una sola trovata
player-lyrics-source-name = Fonte del testo: { $name }
player-lyrics-original-retimed = Sincronizzato dall’originale
player-lyrics-from-unison = Testi da Unison
player-lyrics-submitted-by = inviati da { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Scritto da { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Scritto da { $names } e { $last }
player-timing = Sincronizzazione
player-lyrics-later = Ritarda il testo (+0,1 s)
player-lyrics-earlier = Anticipa il testo (−0,1 s)
player-timing-reset = Scostamento del testo. Fai doppio clic per ripristinarlo.
player-translation-language = Traduzione · { $language }
player-nothing-playing = Nessun brano in riproduzione
player-full-window = Finestra completa
player-more = Altro
player-less = Meno
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } semitono
   *[other] { $pitch } semitoni
}
player-reverb-amount = Riverbero { $percent }%
player-bass-amount = Bassi +{ $percent }%
player-vibe-slowed = Rallentato
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Velocizzato
player-sound-saved = Salvato per questo brano
player-remember-song = Ricorda per questo brano
player-playing-playlist = Riproduzione dalla playlist
player-playing-album = Riproduzione dall’album
player-playing-artist = Riproduzione dalla pagina artista
player-playing-podcast = Riproduzione dal podcast
player-playing-library = Riproduzione dalla raccolta
player-playing-search = Riproduzione dalla ricerca
player-playing-radio = Riproduzione da radio
player-playing-from = Riproduzione da
player-reshuffle = Rimescola
player-shuffle-on = Attiva riproduzione casuale
player-shuffle-off = Disattiva riproduzione casuale
player-repeat-off = Disattiva ripetizione
player-repeat-all = Ripeti tutto
player-repeat-one = Ripeti questo brano
player-hide-queue = Nascondi la coda
player-show-queue = Mostra la coda
player-play-item = Riproduci { $title }
player-pause-item = Metti in pausa { $title }
player-next-song = Brano successivo
player-previous-song = Brano precedente
player-added-by = Aggiunto da { $name }
player-play-next = Riproduci come prossimo
player-start-radio = Avvia radio
player-go-to-album = Vai all’album
player-go-to-artist = Vai all’artista
player-sleep-timer = Timer di spegnimento
player-sleep-off = Disattivato
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Fine del brano
player-search-lyrics = Cerca testi…
player-reset-lyrics = Ripristina i testi automatici
np-look-theme = Copertina
np-look-record = Vinile
np-look-poster = Poster
np-look-words = Solo testo
np-look-previous = Aspetto precedente
np-look-next = Aspetto successivo
# Sing: turns the singer down so you can sing along
sing = Canta
sing-tip = Canta insieme: abbassa la voce
sing-unavailable = Canta non è disponibile per podcast, dirette o brani senza una durata nota
sing-intro = Canta abbassa la voce così puoi cantare insieme, su qualsiasi brano.
sing-download = Serve un download una tantum di { $size }.
sing-local = Funziona su questo computer: non viene inviato nulla da nessuna parte.
sing-off-idle = Non viene eseguito nulla mentre è disattivato.
sing-install = Scarica
sing-downloading = Download di { $done } su { $total }
sing-cancel = Annulla
sing-install-failed = Il download non è terminato: { $error }
sing-damaged = Alcuni file di Canta sono danneggiati. Scaricali di nuovo per ripararli.
sing-turn-on = Attiva
sing-turn-off = Disattiva
sing-reset = Ripristina
sing-vocals = Voci
sing-preparing = Preparazione delle voci…
sing-full = Voci complete: non è in esecuzione nulla.
sing-failed = Canta si è fermato: { $error }
sing-out-of-step = Le voci non coincidevano con questo brano, quindi viene riprodotto così com’è.
sing-jam = Lo senti solo tu, non gli altri nella sessione.
sing-model = Quali voci
sing-model-all = Tutte le voci
sing-model-lead = Solo voce principale
sing-model-all-desc = Toglie ogni voce, anche i cori.
sing-model-lead-desc = Tiene cori e armonie. Una voce principale raddoppiata o sovrapposta può restare.
