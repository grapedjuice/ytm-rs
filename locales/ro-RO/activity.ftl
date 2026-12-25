### Status messages and notifications.

status-link-copied = Link copiat
status-starting-playback = Se pornește redarea…
status-playing-next = Urmează la redare
status-added-queue = S-a adăugat în lista de redare
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = Se redă muzică
status-removed-queue = S-a eliminat din lista de redare
status-cleared-queue = Lista de redare a fost golită
status-removed-playlist = S-a eliminat din playlist
status-not-added-duplicates = { $count ->
    [one] Piesa este deja în „{ $title }”, așa că nu a fost adăugată
    [few] Nu s-a adăugat nimic. Unele piese sunt deja în „{ $title }”
   *[other] Nu s-a adăugat nimic. Unele piese sunt deja în „{ $title }”
}
status-playlist-deleted = Playlist șters
status-added-liked = S-a adăugat la Muzică apreciată
status-sign-in-like = Conectează-te pentru a aprecia piese
status-sign-in-rate = Conectează-te pentru a evalua piese
status-sign-in-edit = Conectează-te pentru a edita playlisturi
status-sign-in-create = Conectează-te pentru a crea playlisturi
status-sign-in-save = Conectează-te pentru a salva în bibliotecă
status-sign-in-subscribe = Conectează-te pentru a te abona
status-sign-in-upload = Conectează-te pentru a încărca muzică
status-upload-formats = YouTube Music acceptă doar fișiere MP3, M4A, FLAC, OGG și WMA
status-uploading = Piese în curs de încărcare: { $count }…
status-liking = Se adaugă în Muzică apreciată: { $count }…
status-downloading = Se descarcă „{ $title }”
status-downloaded = S-a descărcat „{ $title }”
status-playlist-exported = S-a exportat „{ $title }”
status-export-repeated-page = YouTube Music a trimis de două ori aceeași pagină din playlist, așa că exportul a fost anulat. Încearcă din nou mai târziu.
status-deleted = S-a șters „{ $title }”
status-playlist-loading = Playlistul încă se încarcă. Încearcă din nou în câteva clipe.
status-playlist-reload = YouTube Music nu a indicat poziția acestor piese în playlist. Reîncarcă playlistul și încearcă din nou.
status-song-sound-forgotten =
    { RO_PLURAL($count) ->
        [one] Sunetul salvat al acestei piese a fost uitat
        [few] Sunetul salvat a { $count } piese a fost uitat
       *[other] Sunetul salvat a { $count } de piese a fost uitat
    }
status-queue-changed = Lista de redare s-a schimbat între timp. Nu mai poți anula acțiunea
status-video-unavailable = Acest videoclip nu poate fi afișat
status-upload-deleted = S-a șters din fișierele încărcate
status-disliked = Ai indicat că nu îți place piesa
status-dislike-failed = Nu s-a putut marca piesa ca neapreciată
status-undisliked = Ai retras aprecierea negativă
status-undislike-failed = Nu s-a putut retrage aprecierea negativă
status-unlike-failed = Nu s-a putut retrage aprecierea
status-explicit-skipped = S-a omis o piesă cu conținut explicit
status-no-clean-tracks = Toate piesele disponibile au conținut explicit
status-signed-in = Te-ai conectat
status-signed-out = Te-ai deconectat
status-switched-channel = Ai trecut la { $name }
status-skipped-track = S-a omis „{ $title }”: { $reason }
status-track-failed = Nu se poate reda „{ $title }”: { $reason }
status-track-from-device = Ai preluat „{ $title }” de pe celălalt dispozitiv. Apasă pe Redă pentru a continua.
status-track-disconnected = S-a pierdut conexiunea în timpul redării piesei „{ $title }”. Apasă pe Redă pentru a continua.
