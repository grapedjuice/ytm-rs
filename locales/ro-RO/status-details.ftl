### App interface.

status-upload-complete = Încărcare finalizată ({ $count }). Procesarea pieselor în YouTube Music poate dura un minut.
status-upload-failed = Încărcarea a eșuat: { $details }
status-upload-partial = Fișiere încărcate: { $count }. Erori: { $details }
status-upload-duplicate = { $name } (deja în fișierele încărcate)
status-waiting-transfer = Se așteaptă finalizarea transferului în Muzică apreciată…
status-liking-progress = Se adaugă aprecieri: { $done } din { $total }…
status-unliking-progress = Se retrag aprecieri: { $done } din { $total }…
status-playlist-created = Playlist creat
status-new-playlist-tracks = Piese adăugate în noul playlist: { $count }
status-playlist-added = S-a adăugat în playlist
status-added-playlists = { RO_PLURAL($count) ->
    [one] S-a adăugat în playlist
    [few] S-a adăugat în { $count } playlisturi
   *[other] S-a adăugat în { $count } de playlisturi
}
status-removed-playlists = { RO_PLURAL($count) ->
    [one] S-a eliminat din playlist
    [few] S-a eliminat din { $count } playlisturi
   *[other] S-a eliminat din { $count } de playlisturi
}
status-saved-to = Salvat în { $playlist }
status-playlist-updated = Playlist actualizat
status-playlists-updated = Playlisturi actualizate
status-picture-unreadable = Nu s-a putut citi imaginea. Încearcă un fișier JPEG, PNG sau WebP.
status-playlist-sorted = Playlist sortat
status-playlist-sort-failed = Nu s-a putut sorta playlistul
status-playlist-move-failed = YouTube Music nu a acceptat mutarea
status-library-saved = S-a salvat în bibliotecă
status-library-removed = S-a eliminat din bibliotecă
status-speed-dial-pinned = S-a fixat în „Ascultă din nou”
status-speed-dial-unpinned = S-a anulat fixarea în „Ascultă din nou”
status-not-interested = Eliminat de pe pagina principală
status-artist-hidden = { $name } este ascuns. Îl poți readuce din Setări › Conținut și evaluări.
status-hidden-from-sidebar = S-a ascuns din bara laterală. Poți reactiva afișarea din meniul playlistului din Bibliotecă › Playlisturi.
status-unsubscribed = Te-ai dezabonat
status-subscribe-failed = Abonarea a eșuat
status-unsubscribe-failed = Dezabonarea a eșuat
status-like-success = Aprecieri adăugate: { $count }
status-like-refused = YouTube Music nu a acceptat modificarea. Încearcă din nou mai târziu.
status-refused-count = Refuzate de YouTube Music: { $count }
status-removed-liked = S-a eliminat din piesele apreciate
status-download-batch = Piese în curs de descărcare: { $count }
status-download-collection = Se descarcă din „{ $title }”: { $count }
status-download-stopped = Descărcare oprită{ $name }. Salvate: { $songs }
status-download-already = Deja descărcat
status-download-name-already = „{ $title }” este deja descărcat
status-download-done = Descărcare finalizată{ $name }: { $songs }
status-download-already-count = Deja disponibile: { $count }
status-download-fail-count = Descărcări nereușite: { $count } ({ $details })
status-play-premium = Pentru „{ $title }” ai nevoie de YouTube Music Premium
status-play-sign-in = Conectează-te pentru a reda „{ $title }”
status-age-restricted = există o restricție de vârstă
status-upload-premium = piesele încărcate au nevoie de YouTube Music Premium în această aplicație deocamdată
status-songs = { RO_PLURAL($count) ->
    [one] { $count } piesă
    [few] { $count } piese
   *[other] { $count } de piese
}
status-episodes = { RO_PLURAL($count) ->
    [one] { $count } episod
    [few] { $count } episoade
   *[other] { $count } de episoade
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { RO_PLURAL($count) ->
    [one] { $shown } redare
    [few] { $shown } redări
   *[other] { $shown } de redări
}
status-subscribers = { RO_PLURAL($count) ->
    [one] { $shown } abonat
    [few] { $shown } abonați
   *[other] { $shown } de abonați
}
status-monthly-audience = { RO_PLURAL($count) ->
    [one] { $shown } ascultător lunar
    [few] { $shown } ascultători lunari
   *[other] { $shown } de ascultători lunari
}
status-download-quoted-title = „{ $title }”
discord-view-artist = Vezi artistul
discord-view-album = Vezi albumul
status-kept-downloaded = Playlist păstrat offline. Se vor descărca și piesele adăugate ulterior
status-not-kept-downloaded = Playlistul nu mai este păstrat offline. Piesele deja descărcate rămân pe dispozitiv
status-kept-cleaned-up = { RO_PLURAL($count) ->
    [one] S-a șters o piesă eliminată dintr-un playlist păstrat offline
    [few] S-au șters { $count } piese eliminate din playlisturile păstrate offline
   *[other] S-au șters { $count } de piese eliminate din playlisturile păstrate offline
}
status-resumed-at = Se reia redarea de unde ai rămas, la { $time }
status-settings-exported = Setări exportate
status-settings-export-failed = Nu s-au putut exporta setările: { $error }
status-settings-imported = Setări importate. Se repornește aplicația…
status-settings-not-a-settings-file = Fișierul nu conține setări pentru această aplicație sau este deteriorat. Nu s-a modificat nimic.
status-settings-from-newer-app = Setările provin dintr-o versiune mai nouă a aplicației. Actualizează mai întâi aplicația. Nu s-a modificat nimic.
status-settings-file-empty = Fișierul nu conține setări. Nu s-a modificat nimic.
status-settings-file-unreadable = Nu s-a putut citi fișierul. Nu s-a modificat nimic.
status-settings-bad-value = Fișierul conține o valoare neacceptată pentru „{ $setting }”. Nu s-a modificat nimic.
status-downloads-moved = Muzica ta se află acum în dosarul Aeri
status-downloads-moved-but = { RO_PLURAL($count) ->
    [one] Un fișier nu a putut fi mutat și se află în continuare în dosarul vechi
    [few] { $count } fișiere nu au putut fi mutate și se află în continuare în dosarul vechi
   *[other] { $count } de fișiere nu au putut fi mutate și se află în continuare în dosarul vechi
}
status-downloads-not-moved = Muzica nu a putut fi mutată. Se află în continuare în dosarul vechi.
