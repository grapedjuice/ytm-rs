### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Golești memoria cache?
dialog-cache-freed-size = Se vor elibera { $size }.
dialog-clear-history-title = Golești istoricul de ascultare?
dialog-clear-history-body = Toate redările notate pe acest computer sunt șterse, pentru toate conturile. Acțiunea nu poate fi anulată.
dialog-clear-recognized-title = Ștergi lista de piese identificate?
dialog-clear-recognized-body = Lista de piese identificate va fi ștearsă de pe acest computer. Acțiunea nu poate fi anulată.
dialog-clear-recognized = Șterge lista de piese identificate
dialog-cache-frees-space = Se va elibera spațiu.
dialog-delete-playlist-title = Ștergi playlistul?
dialog-delete-playlist = Șterge playlistul
dialog-delete-upload-title = Ștergi fișierul încărcat?
dialog-delete-upload = Șterge fișierul încărcat
dialog-add-source-title = Adaugi această sursă?
dialog-add-source = Adaugă sursa
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Instalezi această temă?
dialog-theme-link-body = Aeri va descărca tema { $id } din galeria de teme și va trece la ea.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Înlocuiește tema instalată { $name }, care are același ID.
dialog-theme-link-install = Instalează tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Schimbi tema?
dialog-theme-switch-body = Treci la tema inclusă { $name }?
dialog-theme-switch = Schimbă
dialog-theme-update-title = Actualizezi { $name }?
dialog-theme-update-body = A apărut o versiune nouă a acestei teme. Setările tale rămân neschimbate.
dialog-theme-update-changelog = Noutăți: { $text }
dialog-theme-updates-title = Actualizări de teme
dialog-theme-update = Actualizează
dialog-theme-update-all = Actualizează tot
dialog-theme-updates-later = Nu acum
dialog-theme-updating = Se actualizează…
dialog-theme-updated = Actualizată
dialog-add-source-body = { $name } ({ $host }) va primi titlul și artistul fiecărei piese pe care o redai, precum și ale pieselor care urmează. Dacă activezi „Descarcă din surse”, va primi aceste informații și pentru piesele pe care le descarci. Sursa îți poate vedea adresa IP sau, dacă folosești un proxy, adresa IP a acestuia. Aeri nu oferă și nu verifică surse. Adaugă doar surse în care ai încredere și pe care ai dreptul să le folosești.
dialog-name = Nume
dialog-my-playlist = Playlistul meu
dialog-search-playlists = Caută în playlisturile tale
dialog-private-desc = Privat · doar tu îl poți vedea
dialog-playlist-name = Numele playlistului
dialog-description = Descriere
dialog-optional-description = Adaugă o descriere opțională
dialog-visibility = Vizibilitate
dialog-private = Privat
dialog-unlisted = Nelistat
dialog-public = Public
dialog-visibility-prompt = Neschimbată. Alege cine poate vedea playlistul.
dialog-turn-off = Dezactivează
dialog-stop-collaboration = Dezactivezi colaborarea?
dialog-stop-collaboration-desc = Colaboratorii vor fi eliminați din playlist. Piesele adăugate de ei vor rămâne.
dialog-collaboration-allow = Colaboratorii pot adăuga piese.
dialog-collaboration-allow-private = Colaboratorii pot adăuga piese. Playlistul privat va deveni nelistat.
dialog-new-collaborators = Permite colaboratori noi
dialog-new-collaborators-desc = Dezactivează opțiunea pentru a împiedica alte persoane să se alăture prin link.
dialog-copy-invite = Copiază linkul de invitație
dialog-invite-copied = Link de invitație copiat. Oricine îl deschide poate adăuga piese.
dialog-invite-instructions = Trimite linkul persoanelor pe care vrei să le adaugi. Acestea se pot alătura din YouTube Music.
dialog-invites-off = Nu se pot alătura colaboratori noi. Activează „Permite colaboratori noi” pentru a obține un link de invitație.
dialog-collaborators = Colaboratori
dialog-no-collaborators = Încă nu s-a alăturat nimeni.
dialog-no-credits = YouTube Music nu oferă informații despre autori aici. Acestea sunt disponibile doar pentru piese, nu și pentru videoclipuri.
dialog-credits-failed = Nu s-au putut încărca informațiile despre autori.
dialog-delete-playlist-body = „{ $title }” va fi eliminat din biblioteca ta YouTube Music. Acțiunea este ireversibilă.
dialog-delete-upload-body = „{ $title }” va fi șters din fișierele încărcate pe YouTube Music. Acțiunea este ireversibilă.
dialog-download-count = Descarcă ({ $count })
dialog-edit-playlist = Editează playlistul
dialog-picture = Imagine
dialog-change-picture = Schimbă imaginea
dialog-remove-picture = Elimină
dialog-download-body = Piese rămase de descărcat: { $count }. Descărcările au loc în fundal, începând cu piesa curentă.
dialog-download-collection-body = Piese rămase de descărcat din „{ $title }”: { $count }. Descărcările au loc în fundal, începând cu piesa curentă.
dialog-add-duplicates-title = Deja în playlist
dialog-add-duplicates-some = Unele dintre aceste piese sunt deja în „{ $title }”. Le adaugi oricum?
dialog-add-duplicates-body = { $count ->
    [one] „{ $songs }” este deja în „{ $title }”. O adaugi oricum?
   *[other] { $more ->
        [0] Piese deja în „{ $title }” ({ $count }): { $songs }. Le adaugi oricum?
       *[other] Piese deja în „{ $title }” ({ $count }): { $songs } și încă { $more }. Le adaugi oricum?
    }
}
dialog-add-anyway = Adaugă oricum
dialog-skip-duplicates = Omite dublurile
dialog-lyrics-title = Caută versuri
dialog-lyrics-field-title = Titlu
dialog-lyrics-hint-title = Titlul piesei
dialog-lyrics-field-artist = Artist
dialog-lyrics-hint-artist = Numele artistului
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Opțional
dialog-lyrics-field-duration = Durată
dialog-lyrics-hint-duration = de ex. 3:45
dialog-lyrics-search = Caută
dialog-lyrics-import = Importă un fișier…
dialog-lyrics-searching = Se caută…
dialog-lyrics-no-results = Nu s-au găsit versuri. Modifică titlul sau numele artistului ori importă un fișier.
dialog-lyrics-import-empty = Fișierul nu conține versuri care să poată fi folosite.
dialog-lyrics-import-failed = Nu s-a putut citi fișierul: { $error }
dialog-lyrics-import-too-large = Fișierul este prea mare pentru versuri (peste { $limit } MB).
dialog-lyrics-import-not-utf8 = Fișierul nu conține text în format UTF-8 sau UTF-16, așa că nu poate fi citit ca versuri.
dialog-lyrics-search-failed = Nu se pot accesa serviciile de versuri. Verifică conexiunea și încearcă din nou.
dialog-lyrics-file-filter = Versuri
lyrics-source-local-file = Fișier local
dialog-lyrics-lines = { RO_PLURAL($count) ->
    [one] { $count } vers
    [few] { $count } versuri
   *[other] { $count } de versuri
}

dialog-export-playlist = Exportă playlistul
dialog-export-csv = Salvează ca CSV…
dialog-export-json = Salvează ca JSON…
dialog-export-extension = Folosește extensia .{ $extension } pentru acest format.
dialog-move-downloads-title = ytm-rs se numește acum Aeri
dialog-move-downloads-body = Muzica descărcată se află în dosarul vechi. O muți în cel nou?
dialog-move-downloads-from = Dosarul vechi
dialog-move-downloads-to = Dosarul nou
dialog-move-downloads = Mută în Aeri
dialog-move-downloads-keep = Păstrează dosarul vechi
dialog-move-downloads-moving = Se mută muzica…
dialog-pair-phone-title = Asociază un telefon
dialog-pair-phone-body = Pe telefon, deschide Setări › Computer și introdu acest cod. Codul este valabil două minute.
dialog-pair-phone-left = Timp rămas: { $time }
dialog-pair-phone-out = Codul a expirat.
dialog-pair-phone-new = Cod nou
dialog-pair-phone-address =
    { $count ->
        [one] Dacă acest computer nu apare în lista de pe telefon, introdu adresa { $address }
       *[other] Dacă acest computer nu apare în lista de pe telefon, introdu una dintre aceste adrese: { $address }
    }
dialog-pair-phone-firewall = Dacă telefonul nu se poate conecta, este posibil ca firewallul acestui computer să blocheze conexiunea. Permite portul TCP { $port } din rețeaua ta.
