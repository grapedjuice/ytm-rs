### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Svuotare la cache?
dialog-cache-freed-size = Verranno liberati { $size }.
dialog-clear-history-title = Cancellare la cronologia di ascolto?
dialog-clear-history-body = Tutte le riproduzioni annotate su questo computer vengono eliminate, per ogni account. L’operazione non si può annullare.
dialog-clear-recognized-title = Cancellare i brani riconosciuti?
dialog-clear-recognized-body = L’elenco dei brani che hai riconosciuto viene eliminato da questo computer. Questa azione non può essere annullata.
dialog-clear-recognized = Cancella brani riconosciuti
dialog-cache-frees-space = Questo libererà spazio.
dialog-delete-playlist-title = Eliminare la playlist?
dialog-delete-playlist = Elimina playlist
dialog-delete-upload-title = Eliminare il caricamento?
dialog-delete-upload = Elimina caricamento
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Aggiungere questa fonte?
dialog-add-source = Aggiungi fonte
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Installare questo tema?
dialog-theme-link-body = Aeri scaricherà il tema { $id } dalla galleria dei temi e passerà a quello.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Sostituisce il tema installato { $name }, che ha lo stesso ID.
dialog-theme-link-install = Installa tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Cambiare tema?
dialog-theme-switch-body = Passare al tema incluso { $name }?
dialog-theme-switch = Cambia
dialog-theme-update-title = Aggiornare { $name }?
dialog-theme-update-body = È uscita una nuova versione di questo tema. Le tue impostazioni resteranno invariate.
dialog-theme-update-changelog = Novità: { $text }
dialog-theme-updates-title = Aggiornamenti temi
dialog-theme-update = Aggiorna
dialog-theme-update-all = Aggiorna tutto
dialog-theme-updates-later = Non ora
dialog-theme-updating = Aggiornamento…
dialog-theme-updated = Aggiornato
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) riceverà il titolo e l’artista dei brani che riproduci e di quelli in coda, e di quelli che scarichi se attivi Scarica dalle fonti, e può vedere il tuo indirizzo IP, o quello del proxy se ne usi uno. Aeri non fornisce né verifica le fonti. Aggiungi solo quelle di cui ti fidi e che hai il diritto di usare.
dialog-name = Nome
dialog-my-playlist = La mia playlist
dialog-search-playlists = Cerca nelle tue playlist
dialog-private-desc = Privata · visibile solo a te
dialog-playlist-name = Nome della playlist
dialog-description = Descrizione
dialog-optional-description = Aggiungi una descrizione facoltativa
dialog-visibility = Visibilità
dialog-private = Privata
dialog-unlisted = Non in elenco
dialog-public = Pubblica
dialog-visibility-prompt = Invariata. Scegli chi può vedere la playlist.
dialog-turn-off = Disattiva
dialog-stop-collaboration = Disattivare la collaborazione?
dialog-stop-collaboration-desc = I collaboratori saranno rimossi dalla playlist. I brani aggiunti resteranno.
dialog-collaboration-allow = I collaboratori possono aggiungere brani.
dialog-collaboration-allow-private = I collaboratori possono aggiungere brani. La playlist privata diventa non in elenco.
dialog-new-collaborators = Consenti nuovi collaboratori
dialog-new-collaborators-desc = Disattiva per impedire nuovi accessi tramite link.
dialog-copy-invite = Copia link di invito
dialog-invite-copied = Link copiato. Chi lo apre può aggiungere brani.
dialog-invite-instructions = Invia il link alle persone da invitare. Si uniranno da YouTube Music.
dialog-invites-off = I nuovi collaboratori non possono unirsi. Consenti nuovi collaboratori per ottenere un link.
dialog-collaborators = Collaboratori
dialog-no-collaborators = Non si è ancora unito nessuno.
dialog-no-credits = YouTube Music non ha crediti per questo. Solo i brani li hanno, non i video.
dialog-credits-failed = Impossibile caricare i crediti.
dialog-delete-playlist-body = «{ $title }» verrà rimossa dalla tua raccolta di YouTube Music. L’operazione non può essere annullata.
dialog-delete-upload-body = «{ $title }» verrà eliminato dai tuoi caricamenti su YouTube Music. L’operazione non può essere annullata.
dialog-download-count = Scarica ({ $count })
dialog-edit-playlist = Modifica playlist
dialog-picture = Immagine
dialog-change-picture = Cambia immagine
dialog-remove-picture = Rimuovi
dialog-download-body = Brani da scaricare: { $count }. Il download avviene in background, a partire dal brano in riproduzione.
dialog-download-collection-body = Brani da scaricare da «{ $title }»: { $count }. Il download avviene in background, a partire dal brano in riproduzione.
dialog-add-duplicates-title = Già nella playlist
dialog-add-duplicates-some = Alcuni di questi brani sono già in «{ $title }». Aggiungerli comunque?
dialog-add-duplicates-body =
    { $count ->
        [one] «{ $songs }» è già in «{ $title }». Aggiungerlo comunque?
       *[other] { $more ->
            [0] Questi { $count } brani sono già in «{ $title }»: { $songs }. Aggiungerli comunque?
           *[other] Questi { $count } brani sono già in «{ $title }»: { $songs } e altri { $more }. Aggiungerli comunque?
        }
    }
dialog-add-anyway = Aggiungi comunque
dialog-skip-duplicates = Salta i duplicati
dialog-lyrics-title = Cerca testi
dialog-lyrics-field-title = Titolo
dialog-lyrics-hint-title = Titolo del brano
dialog-lyrics-field-artist = Artista
dialog-lyrics-hint-artist = Nome dell’artista
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Facoltativo
dialog-lyrics-field-duration = Durata
dialog-lyrics-hint-duration = es. 3:45
dialog-lyrics-search = Cerca
dialog-lyrics-import = Importa file…
dialog-lyrics-searching = Ricerca in corso…
dialog-lyrics-no-results = Nessun testo trovato. Prova a modificare titolo o artista, oppure importa un file.
dialog-lyrics-import-empty = Quel file non contiene testi utilizzabili.
dialog-lyrics-import-failed = Impossibile leggere il file: { $error }
dialog-lyrics-import-too-large = Quel file è troppo grande per i testi (oltre { $limit } MB).
dialog-lyrics-import-not-utf8 = Quel file non è testo UTF-8 o UTF-16, quindi non si può leggere come testi.
dialog-lyrics-search-failed = Impossibile raggiungere i servizi dei testi. Controlla la connessione e riprova.
dialog-lyrics-file-filter = Testi
lyrics-source-local-file = File locale
dialog-lyrics-lines =
    { $count ->
        [one] { $count } riga
       *[other] { $count } righe
    }
dialog-export-playlist = Esporta playlist
dialog-export-csv = Salva come CSV…
dialog-export-json = Salva come JSON…
dialog-export-extension = Usa l’estensione .{ $extension } per questo formato.

dialog-move-downloads-title = ytm-rs ora si chiama Aeri
dialog-move-downloads-body = La musica che hai scaricato è nella vecchia cartella. Vuoi spostarla in quella nuova?
dialog-move-downloads-from = Vecchia cartella
dialog-move-downloads-to = Nuova cartella
dialog-move-downloads = Sposta in Aeri
dialog-move-downloads-keep = Mantieni la vecchia cartella
dialog-move-downloads-moving = Spostamento della musica…
dialog-pair-phone-title = Associa un telefono
dialog-pair-phone-body = Sul telefono apri Impostazioni › Computer e digita questo codice. Rimane valido per due minuti.
dialog-pair-phone-left = { $time } rimasti
dialog-pair-phone-out = Questo codice è scaduto.
dialog-pair-phone-new = Nuovo codice
dialog-pair-phone-address =
    { $count ->
        [one] Se il telefono non elenca questo computer, digita lì questo indirizzo: { $address }
       *[other] Se il telefono non elenca questo computer, digita lì uno di questi indirizzi: { $address }
    }
dialog-pair-phone-firewall = Se il telefono non riesce a connettersi, il firewall di questo computer potrebbe bloccarlo. Consenti la porta TCP { $port } dalla tua rete.
