### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Riproduzione
settings-lyrics = Testi
settings-appearance = Aspetto
settings-connections = Collegamenti
settings-account = Account
settings-general = Generali
settings-keyboard-shortcuts = Scorciatoie da tastiera
settings-about = Informazioni
settings-content-and-ratings = Contenuti e classificazioni
settings-advanced = Avanzate
# The headings the categories are grouped under, down the side.
settings-group-listening = Ascolto
settings-group-look = Aspetto
settings-group-accounts = Account
settings-group-app = App
settings-group-more = Altro
settings-section-text = Testo e dimensioni
settings-section-layout = Disposizione
settings-section-motion = Movimento
settings-section-between-songs = Tra un brano e l'altro
settings-section-translation = Traduzione e romanizzazione
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Risultati di ricerca
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Contenuti
settings-colours = Colori
settings-no-match = Nessuna impostazione corrisponde a «{ $query }»
settings-title = Impostazioni
settings-search-box = Cerca impostazioni
settings-clear = Cancella
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Riavvia per applicare

## Account

settings-signed-in-desc = Hai effettuato l’accesso con Google. Il feed della home, la raccolta e i «Mi piace» provengono da questo account. I dati di accesso sono cifrati in Gestione credenziali di Windows.
settings-signed-in-desc-system = Hai effettuato l’accesso con Google. Il feed della home, la raccolta e i «Mi piace» provengono da questo account. I dati di accesso sono nel portachiavi di sistema o, se non si può usare, in un file che solo tu puoi leggere.
settings-sign-out = Esci
settings-channel = Canale
settings-channel-desc = Il tuo account Google e ogni canale YouTube che gestisce hanno raccolta, «Mi piace», cronologia e suggerimenti propri.
settings-not-signed-in = Accesso non eseguito
settings-not-signed-in-desc = Accedi per ritrovare il feed della home, la raccolta e i «Mi piace».
settings-sign-in-with-google = Accedi con Google
settings-sign-in-finish = Completa l’accesso nella finestra che si è aperta.
settings-sign-in-with-cookies = Accedi con i cookie
settings-sign-in-with-cookies-desc = Incolla l’intestazione Cookie da youtube.com o music.youtube.com nel browser.
settings-paste-cookies = Incolla cookie
settings-open-in-browser = Apri nel browser
settings-cookie-instructions = Accedi su youtube.com o music.youtube.com in una finestra di navigazione privata e apri gli strumenti per sviluppatori (F12, oppure ⌥⌘I su un Mac). In Rete, ricarica la pagina, fai clic su una richiesta e copia la sua intestazione Cookie. Poi chiudi la finestra privata senza uscire, così il browser smette di usare quell’accesso.
settings-cookie-hint = Intestazione Cookie (SAPISID=…; SID=…)
settings-sign-in = Accedi
settings-no-channel = { $name } (nessun canale)
settings-another-channel = Altro canale
settings-channel-not-during-transfer = Non disponibile durante il trasferimento
settings-switching = Cambio in corso…
settings-music-premium = Il mio account ha YouTube Music Premium
settings-music-premium-desc = Attiva se i brani impiegano tempo a partire con Music Premium. Partono dal lettore integrato più veloce e, se YouTube ne rifiuta uno, viene riprodotto nel modo solito.

## Playback

settings-autoplay = Riproduzione automatica
settings-autoplay-desc = Continua con brani simili quando termina la coda.
settings-autoplay-from = Riproduzione automatica da
settings-autoplay-from-desc = Radio riproduce brani dello stesso stile. Correlati aggiunge un brano alla volta da «Potrebbe piacerti anche», così la musica varia di più.
settings-pick-up-queue = Riprendi la coda da altri dispositivi
settings-pick-up-queue-desc = Quando qui non è in riproduzione nulla, porta la coda ascoltata per ultima sul telefono o altrove, in pausa. Richiede Premium.
settings-resume-on-open = Riprendi la riproduzione all’apertura dell’app
settings-resume-on-open-desc = Riprende l’ultimo brano da dove l’hai lasciato, anche quando l’app si avvia nell’area di notifica all’accesso.
settings-shuffle-mode = Modalità riproduzione casuale
settings-shuffle-mode-desc = Bilanciata distribuisce artisti e album in modo uniforme nella coda. Casuale pura usa un mescolamento completamente casuale senza distanziare gli artisti.
settings-shuffle-mode-balanced = Bilanciata
settings-shuffle-mode-random = Casuale pura
settings-shuffle-unplayed-albums = Riproduzione casuale dei soli brani non ascoltati
settings-shuffle-unplayed-albums-desc = Se attivi la riproduzione casuale durante un album, vengono messi in coda solo i brani che non sono ancora partiti nella coda corrente.
settings-smart-shuffle = Casuale intelligente
settings-smart-shuffle-desc = Consente di passare alla riproduzione casuale intelligente, mescolando brani simili a quello in corso a un intervallo fisso. Disattivandola rimuove i consigli aggiunti e mantiene il pulsante a 2 stati.
settings-shuffle-off = Casuale disattivata
settings-shuffle-tip-off = Casuale disattivata (fai clic per attivare)
settings-shuffle-tip-off-menu = Fai clic per attivare · Clic destro per le opzioni
settings-shuffle-tip-on = Casuale attiva (fai clic per disattivare)
settings-shuffle-tip-on-smart = Casuale attiva (fai clic per Casuale intelligente)
settings-shuffle-tip-smart = Casuale intelligente attiva (fai clic per disattivare)
settings-smart-shuffle-interval = Intervallo casuale intelligente
settings-smart-shuffle-interval-desc = Numero di brani in coda da riprodurre prima di inserire un brano consigliato (predefinito: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } brano
       *[other] { $count } brani
    }
settings-gapless-playback = Riproduzione senza interruzioni
settings-gapless-playback-desc = Riproduce i brani di seguito senza pausa, per album e live che scorrono uno nell’altro.
settings-crossfade-songs = Dissolvenza tra brani
settings-crossfade-songs-desc = Sovrappone la fine di ogni brano all’inizio del successivo.
settings-crossfade-length = Durata della dissolvenza
settings-crossfade-style = Stile della dissolvenza
settings-crossfade-style-desc = Mescola a ritmo costante, attenua l’inizio e la fine della dissolvenza, oppure scambia i bassi verso il centro.
settings-crossfade-linear = Lineare
settings-crossfade-smooth = Morbida
settings-crossfade-bass-swap = Scambio dei bassi
settings-crossfade-when-skipping = Dissolvenza quando salti un brano
settings-crossfade-when-skipping-desc = Applica la dissolvenza anche quando salti al brano successivo. Tornando indietro o scegliendo un brano, il cambio è immediato.
settings-skip-silence = Salta il silenzio finale
settings-skip-silence-desc = Se un brano resta in silenzio per qualche secondo nella seconda metà, si passa al successivo. Salta finali lunghi di silenzio e le tracce nascoste che li seguono.
settings-keep-screen-on = Mantieni lo schermo acceso durante la riproduzione musicale
settings-keep-screen-on-desc = Mentre un brano è in riproduzione, l’app chiede al sistema di tenere acceso lo schermo, come per un video musicale. In ogni caso, la musica impedisce al computer di andare in sospensione.
settings-double-click-play = Doppio clic per riprodurre i brani
settings-double-click-play-desc = Un clic evidenzia la riga di un brano senza entrare in modalità selezione; fai doppio clic (o fai clic sull’icona di riproduzione sulla copertina) per riprodurre. Ctrl+clic, Maiusc+clic o Seleziona selezionano comunque le righe.
settings-queue-up-next = Aggiungi alla coda riproduce per prossimo
settings-queue-up-next-desc = Inserisce i brani aggiunti alla coda prima dei brani rimanenti della playlist e della riproduzione automatica, nell’ordine in cui li aggiungi. Quando è disattivato, vanno prima del primo brano in riproduzione automatica successivo, o alla fine se non ce ne sono.
settings-keep-queued-on-play = Mantieni i brani in coda quando riproduci altro
settings-keep-queued-on-play-desc = Mantiene i brani aggiunti con Riproduci dopo o Aggiungi alla coda davanti alla nuova playlist, album o brano invece di cancellarli.
settings-hide-disconnected-outputs = Nascondi uscite audio non disponibili
settings-hide-disconnected-outputs-desc = Nasconde le uscite audio HDMI e DisplayPort scollegate senza alcun monitor connesso.
settings-hide-explicit-songs = Nascondi i brani espliciti
settings-hide-explicit-songs-desc = Esclude i brani contrassegnati con E da elenchi, ricerca, coda e riproduzione automatica. I brani già in riproduzione proseguono fino alla fine.
settings-hidden-artists = Artisti nascosti
settings-hidden-artists-none = Nessun artista nascosto. Per nasconderne uno, usa Nascondi artista nella sua pagina o nel menu di un brano.
settings-hidden-songs = Brani nascosti
settings-hidden-songs-none = Nessun brano nascosto. Per nasconderne uno, usa Nascondi brano nel suo menu.
settings-personal-search = Risultati di ricerca personalizzati
settings-personal-search-desc = YouTube Music ordina brani, video e il risultato principale per il tuo account. Se disattivato, arrivano come da disconnesso, il che spesso trova meglio i titoli esatti.
settings-playlist-suggestions = Brani suggeriti nelle playlist
settings-playlist-suggestions-desc = Sotto le tue playlist, i brani che YouTube Music suggerisce per loro, ciascuno con un pulsante per aggiungerlo.
settings-show-podcasts = Mostra i podcast
settings-show-podcasts-desc = Mostra programmi ed episodi nella ricerca, aggiunge il filtro Podcast alla home e mostra quelli salvati nella raccolta.
settings-show-comments = Mostra i commenti
settings-show-comments-desc = Aggiunge la scheda Commenti accanto a In coda e Testi in In riproduzione. Puoi leggere i commenti principali o recenti e le risposte. Accedi per commentare, rispondere e mettere «Mi piace».
settings-use-youtubes-restricted-mode = Usa la Modalità con restrizioni di YouTube
settings-use-youtubes-restricted-mode-desc = YouTube esclude anche gli altri contenuti che considera per un pubblico adulto. Si applica alle pagine caricate da questo momento.

## Song ratings

settings-song-ratings = Valutazioni dei brani
settings-ratings-player-button = Pulsante «Non mi piace» nel lettore
settings-ratings-player-button-desc = Mostra il pollice verso il basso accanto al cuore.
settings-ratings-list-icons = Icone di valutazione negli elenchi
settings-ratings-list-icons-desc = Mostra le valutazioni accanto alla durata. Passa il puntatore su un brano senza voto per mostrare «Mi piace».
settings-ratings-dim-disliked = Attenua i brani contrassegnati con «Non mi piace»
settings-ratings-dim-disliked-desc = Mostra negli elenchi i brani con «Non mi piace» in colori attenuati.
settings-ratings-skip-disliked = Salta il brano dopo «Non mi piace»
settings-ratings-skip-disliked-desc = Passa al brano successivo quando YouTube Music conferma il voto. In Ascolta insieme, gli ospiti seguono la riproduzione di chi ospita.
settings-ratings-dislike-notices = Notifiche per «Non mi piace»
settings-ratings-dislike-notices-desc = Mostra un avviso quando aggiungi o rimuovi un «Non mi piace».
settings-ratings-unlike-notices = Notifiche di rimozione dei «Mi piace»
settings-ratings-unlike-notices-desc = Mostra il pulsante Annulla prima di inviare la rimozione a YouTube Music.
settings-ratings-safe-likes = Proteggi i «Mi piace»
settings-ratings-safe-likes-desc = Tieni premuto il pulsante «Mi piace» per rimuoverlo.
settings-ratings-hold-to-remove = Tieni premuto per rimuovere il «Mi piace»

## Sound

settings-sound = Audio
settings-volume-normalization = Normalizzazione del volume
settings-logarithmic-volume = Volume logaritmico
settings-logarithmic-volume-desc = Adatta il cursore alla percezione dell’orecchio, lasciando più spazio ai volumi bassi.
settings-volume-step = Passo del volume
settings-volume-step-desc = Di quanto uno scatto della rotella, o Alza / abbassa il volume, sposta il volume.
settings-fade-when-pausing = Dissolvenza audio durante la pausa
settings-fade-when-pausing-desc = Abbassa gradualmente il volume quando metti in pausa e lo ripristina quando riprendi, in 0,2 secondi. Se disattivato, la riproduzione si ferma e riparte subito.
settings-high-quality-audio = Audio di alta qualità
settings-high-quality-audio-desc = 256 kbps invece di 128 kbps per gli account con YouTube Premium. Si applica dal brano successivo.
settings-output-device = Riproduci su
settings-output-device-desc = Dove suona la musica: gli altoparlanti o le cuffie di questo computer, oppure un diffusore della tua rete (con Cerca diffusori nella tua rete attivo). Uno scelto che non c’è lascia il posto a quello predefinito di Windows finché non torna.
settings-output-device-desc-system = Dove suona la musica: gli altoparlanti o le cuffie di questo computer, oppure un diffusore della tua rete (con Cerca diffusori nella tua rete attivo). Uno scelto che non c’è lascia il posto a quello predefinito di sistema finché non torna.
settings-pinned-devices = Dispositivi fissati
settings-pinned-devices-desc = Fissa due schede audio; la scorciatoia da tastiera passa la riproduzione da una all’altra. Imposta la scorciatoia in Impostazioni › Scorciatoie da tastiera.
settings-pin-a = Fissa A
settings-pin-b = Fissa B
settings-pin-none = Niente di fissato
settings-this-computer = Questo computer
settings-on-your-network = Sulla tua rete
settings-playing-on = Riproduzione su { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Riproduci su: { $name }
settings-connecting-to = Connessione a { $name }…
settings-couldnt-play-on = Impossibile riprodurre su { $name }: riproduzione su questo computer
settings-windows-default = Predefinito di Windows
settings-system-default = Predefinito di sistema
settings-not-connected = { $name } (non collegato)
settings-normalization-off-desc = I brani suonano al volume originale. Normale li porta tutti allo stesso livello, Alto allo stesso livello più alto e Basso allo stesso livello più basso.
settings-normalization-loud-desc = I brani suonano allo stesso livello, più alto, 3 dB sopra Normale: quelli forti si abbassano di meno, e quelli deboli salgono fino a 6 dB.
settings-normalization-normal-desc = I brani suonano allo stesso volume. Quelli forti si abbassano come in YouTube Music, quelli deboli salgono fino a 6 dB.
settings-normalization-quiet-desc = I brani suonano allo stesso volume, ma più basso. Quelli forti si abbassano ulteriormente e quelli deboli raramente vanno amplificati.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Questo brano: nessun dato sul volume da YouTube, quindi viene riprodotto così com’è.
settings-normalization-song-level = Questo brano: già al livello corretto.
settings-normalization-song-up = Questo brano: alzato di { $db } dB.
settings-normalization-song-down = Questo brano: abbassato di { $db } dB.
settings-headphone-crossfeed = Crossfeed per cuffie
settings-headphone-crossfeed-desc = Invia a ogni orecchio un po’ di bassi dall’altro canale, come con diffusori davanti a te. Rende i brani sbilanciati su un lato più piacevoli in cuffia.
settings-mono-audio = Audio mono
settings-mono-audio-desc = Riproduce entrambi i canali in ciascun orecchio. Utile con un solo auricolare o per chi sente da un solo lato.
settings-balance = Bilanciamento
settings-balance-desc = Sposta il suono verso sinistra o destra mantenendo il volume complessivo. Un lato aumenta mentre l’altro diminuisce.
settings-centre = Centro

## Equalizer

settings-equalizer = Equalizzatore
settings-equalizer-desc = Regola il suono dai bassi profondi agli alti. Cambia solo ciò che ascolti tu. I download e l’audio degli altri partecipanti non cambiano.
settings-preset = Preimpostazione
settings-custom = Personalizzato
settings-equalizer-preset = Preimpostazione dell’equalizzatore
# The equalizer's presets.
settings-eq-flat = Piatto
settings-eq-bass-boost = Potenziamento bassi
settings-eq-treble-boost = Potenziamento alti
settings-eq-vocal = Voce
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Elettronica
settings-eq-acoustic = Acustica
settings-eq-classical = Classica
settings-eq-late-night = Notturno
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = equalizzatore bande bassi medi alti frequenza
settings-prevent-clipping = Evita il clipping
settings-prevent-clipping-desc = Abbassa il livello generale in base all’amplificazione delle bande per ridurre la distorsione nei brani più forti.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Velocità ed effetti
settings-playback-speed-desc = Riproduci i brani più velocemente o più lentamente, in un’altra tonalità, con riverbero o più bassi, anche da un pulsante nella barra del lettore. I testi restano sincronizzati. Torna normale ogni volta che si avvia Aeri, tranne per i brani che gli hai fatto ricordare.
settings-speed = Velocità
settings-podcast-speed = Velocità podcast
settings-podcast-speed-desc = Gli episodi di podcast vengono riprodotti a questa velocità, che rimane impostata al riavvio di Aeri. La velocità nella barra del lettore la modifica mentre è in riproduzione un episodio.
settings-keep-pitch = Mantieni l’intonazione
settings-keep-pitch-desc = Più veloce o più lento senza suonare più acuto o più grave. Disattivato, l’intonazione segue la velocità, come un disco.
settings-transpose = Trasponi
settings-transpose-desc = Più acuto o più grave per semitoni, alla stessa velocità. 12 è un’ottava.
settings-reverb = Riverbero
settings-reverb-desc = I brani suonano come se fossero riprodotti in una stanza o in una sala. Lo senti solo tu: i download non lo includono.
settings-reverb-room-size = Dimensione della stanza
settings-reverb-room = Stanza
settings-reverb-hall = Sala
settings-reverb-big-hall = Sala grande
settings-bass-desc = Potenzia le basse frequenze in aggiunta all’equalizzatore. Lo senti solo tu: i download non vengono modificati.
settings-playback-speed-jam-note = Nelle sessioni di gruppo si torna alla velocità normale, così tutti ascoltano lo stesso brano.
settings-playback-speed-phone-note = Il telefono sta riproducendo alla propria velocità e senza questi effetti. Torneranno quando la musica verrà riprodotta su questo computer.
settings-remembered-songs = Brani ricordati
settings-remembered-eq = Equalizzatore: { $preset }
settings-remembered-forget = Dimentica
settings-remembered-forget-all = Dimentica tutti
settings-remembered-count =
    { $count ->
        [one] { $count } brano
       *[other] { $count } brani
    }
settings-sources = Fonti
settings-sources-empty = Aggiungi una fonte audio tua, e i brani si riproducono da lì quando li ha. Aeri non fornisce alcuna fonte.
settings-sources-note = Interrogate in quest’ordine, prima di YouTube Music. Le modifiche si applicano dal brano successivo.
settings-sources-downloads = Scarica dalle fonti
settings-sources-downloads-desc = I brani che scarichi arrivano dalle tue fonti quando le hanno. Il file originale viene tenuto a meno che i download siano impostati su MP3. I file senza perdita possono essere dieci volte più grandi o di più, inclusi i brani scaricati automaticamente.
settings-source-address = Indirizzo della fonte
settings-source-add = Aggiungi
settings-source-kept-note = L’indirizzo è tenuto in Gestione credenziali di Windows o, se non si può usare, in un file che solo tu puoi leggere.
settings-source-kept-note-system = L’indirizzo è tenuto nel portachiavi di sistema o, se non si può usare, in un file che solo tu puoi leggere.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = Aggiunto { $name } ({ $host }).
# Under the source address, when it can't be added.
settings-source-bad-address = Non è un indirizzo che una fonte può avere.
settings-source-insecure = Usa un indirizzo https://. L’http:// semplice funziona solo su questo computer o sulla rete di casa.
settings-source-unreachable = Impossibile connettersi a quell’indirizzo. Potrebbe essere fuori servizio, o bloccato dalla rete o dal provider.
settings-source-not-a-source = Quell’indirizzo non ha risposto come fa una fonte.
settings-source-no-search = Quella fonte non può cercare brani, quindi non si può usare.
settings-source-declined = Questa fonte non accetta richieste da Aeri.
settings-source-already-added = Quella fonte è già nel tuo elenco.
settings-source-save-failed = Impossibile salvare le fonti: { $error }
settings-source-answered = Questa fonte ha risposto.

## Music videos

settings-music-videos = Video musicali
settings-songs-not-videos = Preferisci i brani ai video musicali
settings-songs-not-videos-desc = Se YouTube Music ha la versione dell’album, viene riprodotta al posto del video ufficiale, senza introduzioni, scenette o montaggi esclusivi. Gli elenchi mantengono le proprie voci.
settings-show-music-videos = Mostra i video musicali
settings-show-music-videos-desc = I video musicali si vedono in movimento con audio proprio e senza testi. Se l’opzione è disattivata e si preferiscono i brani, il selettore Brano / Video in In riproduzione resta disponibile solo per i video.
settings-video-quality = Qualità video
settings-video-quality-desc = I video usano questa risoluzione o la più vicina disponibile fra quelle inferiori. Il 1080p richiede circa il triplo delle risorse del 720p e può mettere in difficoltà i computer più lenti.
settings-ambient-light = Illuminazione ambientale
settings-ambient-light-desc = Illumina i bordi di In riproduzione con i colori del video.
settings-animated-covers = Copertine animate
settings-animated-covers-desc = Anima alcune copertine in In riproduzione quando Apple Music dispone di un video. La ricerca invia il titolo e l’artista di ogni brano ad Apple Music.
settings-hide-videos-in-search = Nascondi i video nella ricerca
settings-hide-videos-in-search-desc = Mostra solo brani, album, artisti e playlist nei risultati.
settings-home-music-videos = Mostra i video musicali in Home
settings-home-music-videos-desc = Includi scaffali di video musicali e video nel feed della home invece di nasconderli.
settings-widescreen-home-videos = Miniature widescreen in Home
settings-widescreen-home-videos-desc = Mostra i video musicali in Home in 16:9 invece di ritagliarli in quadrati.
settings-skip-non-music-parts = Salta le parti senza musica
settings-skip-non-music-parts-desc = Salta dialoghi, scenette e sponsorizzazioni segnalati dalla comunità di SponsorBlock nei video musicali. Le versioni da album non contengono questi segmenti.

## Lyrics

settings-romanization = Romanizzazione
settings-romanization-desc = Trascrive in caratteri latini il giapponese, il coreano, il cinese, il cirillico e altre scritture. Segue i tempi del testo se la fonte li fornisce.
settings-skip-romanization = Non romanizzare queste lingue
settings-skip-romanization-desc = Mantieni la scrittura originale per queste lingue, anche quando la fonte dei testi non ne indica una. La traduzione continua a funzionare.
settings-roman-only = Solo testi romanizzati
settings-roman-only-desc = Mostra la romanizzazione al posto di ogni riga. Tieni l’originale dove non c’è una romanizzazione.
settings-translation = Traduzione
settings-translation-desc = Ha la precedenza la traduzione fornita con il testo. In sua assenza traduce Unison o, se non disponibile, Google.
settings-translate-into = Traduci in
settings-translate-fallback = Lingua di traduzione alternativa
settings-translate-fallback-desc = Usata quando il testo del brano è già nella lingua di traduzione principale.
settings-translate-fallback-none = Nessuna
settings-skip-translation = Non tradurre queste lingue
settings-skip-translation-desc = Tieni i testi originali in queste lingue. La romanizzazione funziona comunque.
settings-lyrics-look = Stile dei testi
settings-lyrics-look-desc = I testi di un altro tema installato, mentre il resto dell’app mantiene il tuo.
settings-text-size = Dimensione del testo
settings-text-size-desc = Ingrandisce o riduce il testo rispetto alla dimensione prevista dal tema.
settings-larger = Più grande
settings-smaller = Più piccolo
settings-line-weight = Spessore del testo
settings-line-weight-desc = Quanto è grassetto il testo, al posto di quello del tema.
settings-theme-default = Predefinito del tema
settings-lyrics-font = Carattere dei testi
settings-lyrics-font-desc = Solo per le righe del testo. Romanizzazione e traduzione tengono il carattere dell’app.
settings-lyrics-font-app = Carattere dell’app
settings-weight-light = Leggera
settings-weight-regular = Normale
settings-weight-medium = Media
settings-weight-semibold = Semigrassetto
settings-weight-bold = Grassetto
settings-weight-extra-bold = Extra grassetto
settings-translation-size = Dimensione della traduzione
settings-translation-size-desc = Ingrandisce o rimpicciolisce le righe tradotte e romanizzate accanto al testo. 100% è quello del tema.
settings-quick-line-changes = Cambio rapido di riga
settings-quick-line-changes-desc = La riga successiva scatta al suo posto come in Better Lyrics. Se disattivato, ogni tema usa la propria velocità.
settings-lyrics-full-frame-rate = Testi alla frequenza dello schermo
settings-lyrics-full-frame-rate-desc = Anima i testi sincronizzati alla frequenza dello schermo, ad esempio 144 fps su un monitor a 144 Hz invece di 60. L’animazione è più fluida e richiede più risorse da CPU e GPU.

## Lyrics timing

settings-lyrics-timing = Sincronizzazione dei testi
settings-timing-offset = Scostamento
settings-timing-offset-desc = Ritarda (+) o anticipa (−) tutti i testi.
settings-word-synced-trim = Regolazione per parola
settings-word-synced-trim-desc = Scostamento aggiuntivo per i testi sincronizzati per sillaba o parola.
settings-line-synced-trim = Regolazione per riga
settings-line-synced-trim-desc = Scostamento aggiuntivo per i testi sincronizzati per riga.
settings-later = Più tardi
settings-earlier = Prima

## Lyrics sources

settings-netease-source-desc = Cerca il brano su NetEase Cloud Music per titolo, artista e durata. Ottimo per i brani cinesi, spesso con traduzione in cinese e romanizzazione.
settings-lyrics-sources = Fonti dei testi
settings-lyrics-sources-note = Le fonti vengono provate in quest’ordine. Puoi disattivarne una per saltarla o sceglierne un’altra per un singolo brano dal menu ⋯ di In riproduzione.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) e KuGou (Legato) funzionano solo nelle versioni ufficiali di Aeri. Le altre fonti funzionano anche qui.
settings-lower = Sposta in basso
settings-higher = Sposta in alto

## Appearance

settings-mode-desc-windows = Pagine chiare o scure con qualsiasi tema. Sistema segue la modalità delle app di Windows. In riproduzione resta scura sopra la copertina.
settings-mode-desc = Pagine chiare o scure con qualsiasi tema. Sistema segue l’impostazione del sistema. In riproduzione resta scura sopra la copertina.
settings-mode = Modalità
settings-accent-desc-file = Usa i colori di accento, testo e, se vuoi, sfondo da theme.conf. Le modifiche si applicano pochi secondi dopo il salvataggio. Anche wallust o pywal possono scrivere il file.
settings-accent-desc-windows = Usa il colore del tema, quello di Windows, un colore da file o uno a tua scelta.
settings-accent-desc = Usa il colore del tema, un colore da file o uno a tua scelta.
settings-accent-colour = Colore d’accento
settings-edit-file = Modifica file
settings-custom-accent-colour = Colore d’accento personalizzato
settings-accent-coloured-controls = Comandi nel colore d’accento
settings-accent-coloured-controls-desc = Applica il colore d’accento al pulsante di riproduzione e al cursore del volume, come nella barra di avanzamento.
settings-always-show-seek-knob = Mostra sempre l’indicatore di avanzamento
settings-always-show-seek-knob-desc = Nei temi che lo prevedono, l’indicatore resta visibile anche quando il puntatore non è sulla barra di avanzamento.
settings-waveform-seek-bar = Barra di avanzamento con forma d’onda
settings-waveform-seek-bar-desc = Mostra l’intensità del brano lungo la linea di avanzamento in In riproduzione, e altrove quando passi il puntatore sulla linea. Appare dopo il download del brano.
settings-quality-badge = Qualità accanto al nome del brano
settings-quality-badge-desc = Mostra il badge della qualità audio accanto al titolo del brano invece che nell’intestazione di In riproduzione.
settings-centered-search-bar = Barra di ricerca centrata
settings-centered-search-bar-desc = Posiziona la casella di ricerca al centro della barra superiore, invece che accanto ai pulsanti di navigazione.
settings-artist-column = Colonna artista negli elenchi
settings-artist-column-desc = Mostra gli artisti in una colonna propria negli elenchi larghi invece che sotto il titolo.
settings-playlist-track-numbers = Numeri di traccia nelle playlist
settings-playlist-track-numbers-desc = Mostra il numero di posizione di ogni brano a sinistra della copertina nelle playlist.
settings-hide-covers = Nascondi copertine
settings-hide-covers-desc = Lascia ogni copertina come riquadro neutro senza scaricarla, così sfondo e colori in risalto vengono dal tema invece che dal brano.
settings-animated-background = Sfondo animato
settings-animated-background-desc = Nei temi con sfondo animato, la copertina dell’album si sposta lentamente sullo sfondo.
settings-background-speed = Velocità dello sfondo
settings-background-speed-desc = Quanto veloce si muove lo sfondo, nei temi in cui si muove. 100% è quello del tema.
settings-faster = Più veloce
settings-slower = Più lento
settings-background-brightness = Luminosità dello sfondo
settings-background-brightness-desc = Rende la copertina dietro In riproduzione e le pagine più chiara o più scura. 100% è quella del tema.
settings-brighter = Più chiaro
settings-darker = Più scuro
settings-animation-speed = Velocità delle animazioni
settings-animation-speed-desc = Quanto velocemente si muovono e compaiono pagine, menu e pannelli. I testi restano sincronizzati con il brano. 100% è il valore del tema.
settings-high-refresh = Frequenza di aggiornamento elevata
settings-high-refresh-desc = Riproduzione e animazioni seguono la frequenza di aggiornamento dello schermo, come 120 fps. Consuma più energia mentre la finestra è visibile.
settings-smooth-scrolling = Scorrimento fluido
settings-smooth-scrolling-desc = Gli scatti della rotella del mouse scorrono in modo fluido. Disattivato, ogni scatto scorre subito. I touchpad scorrono allo stesso modo in entrambi i casi.
settings-always-show-scrollbars = Mostra sempre le barre di scorrimento
settings-always-show-scrollbars-desc = Mostra le barre di scorrimento anche nei temi che le nascondono.
settings-compact-collection-actions = Azioni compatte nell’intestazione playlist
settings-compact-collection-actions-desc = Usa pulsanti con icona per Libreria e Scarica, sposta Seleziona e Radio nel menu extra e mette la ricerca e Ordina su una riga dedicata sopra i brani.
settings-rubber-band-scrolling = Scorrimento elastico
settings-rubber-band-scrolling-desc = Una pagina supera l’inizio o la fine e torna indietro. Disattivato, si ferma ai bordi.
settings-flat-background = Sfondo piatto
settings-flat-background-desc = Un solo colore dietro le pagine e In riproduzione, senza copertina e senza sfumatura.
settings-flat-background-colour = Colore di sfondo
settings-frosted-glass = Vetro satinato
settings-frosted-glass-desc = Nei temi compatibili, menu e barre mobili sfocano ciò che sta dietro. Senza l’effetto sono un po’ più opachi.
settings-np-playlist = Link alla playlist in In riproduzione
settings-np-playlist-desc = Quando In coda è nascosto, mostra la playlist nell’intestazione. Fai clic sul nome per trovare il brano attuale.
settings-up-next-beside-lyrics = Coda accanto ai testi
settings-up-next-beside-lyrics-desc = In In riproduzione, i pulsanti Testi e Coda (e L e Q) possono essere attivi insieme, mostrando la coda in una colonna accanto ai testi. Richiede una finestra ampia e un tema che mostri la copertina accanto ai testi.
settings-np-look = Aspetto di In riproduzione
settings-np-look-desc = Come In riproduzione mostra il brano. Anche i puntini sotto la copertina lo cambiano.
settings-np-rest = Dissolvi i controlli
settings-np-rest-desc = In In riproduzione, i pulsanti, la barra del lettore e il puntatore del mouse svaniscono mentre la musica suona e nulla si muove. Muovi il mouse per farli riapparire.
settings-lyrics-hide-bar = Nascondi la barra del lettore nei testi
settings-lyrics-hide-bar-desc = In In riproduzione, la barra scorre via mentre sono mostrati i testi. Punta verso il fondo della finestra per riportarla su.
settings-lyrics-hide-title = Nascondi titolo e artista nei testi
settings-lyrics-hide-title-desc = In In riproduzione, la copertina resta da sola mentre vengono mostrati i testi.
settings-classic-title-bar = Barra del titolo classica
settings-classic-title-bar-desc = Pulsanti della finestra quadrati in alto a destra, invece che in una tacca. I pulsanti di In riproduzione e il pulsante dell'account sono accanto.
settings-pulse-with-the-music = Pulsa a ritmo di musica
settings-pulse-with-the-music-desc = Nei temi con sfondo animato, lo sfondo si espande a ritmo di musica.
settings-visualizer = Visualizzatore
settings-visualizer-desc = Delle barre in fondo a In riproduzione si muovono con la musica, nel colore di accento.
settings-dim-bright-covers = Scurisci le copertine luminose
settings-dim-bright-covers-desc = Scurisce lo sfondo delle copertine luminose per mantenere leggibili testi e titoli. Le copertine scure conservano la propria luminosità.
settings-font = Carattere
settings-font-desc = Carattere per tutta l’app e per i testi. Puoi usare qualunque carattere installato, anche uno adatto alla tua lingua.
settings-themes = Temi
settings-themes-included-note = Ogni tema ridisegna lo sfondo, i testi, la copertina, la barra del lettore e il resto dell’app, e ogni impostazione sopra funziona con tutti. Aeri include questi due e puoi installarne altri qui sotto.
settings-zoom = Zoom
settings-zoom-desc = Cambia la dimensione dell’interfaccia. Puoi usare anche Ctrl + più e Ctrl + meno. Ctrl + 0 ripristina il 100%.
settings-window-material-desc = Usa il materiale di Windows 11 dietro le pagine al posto dello sfondo del tema.
settings-window-material-desc-needs-opengl = Usa il materiale di Windows 11 dietro le pagine. Richiede OpenGL.
settings-window-material = Materiale della finestra
settings-window-material-restart-desc = Il materiale della finestra cambierà al prossimo avvio.
settings-themes-font = Carattere del tema
settings-installed-on-this-pc = Installati su questo computer
settings-looking-for-fonts = Ricerca dei caratteri…

## Mini player

settings-pill-mini-player-desc = Sperimentale. La capsula mostra i comandi al passaggio del puntatore. Fai doppio clic per tornare alla finestra completa.
settings-pill-mini-player-desc-needs-opengl = Sperimentale. La capsula mostra i comandi al passaggio del puntatore. Richiede OpenGL.
settings-mini-player = Mini lettore
settings-auto-mini-player = Passa al mini lettore se non in primo piano
settings-auto-mini-player-desc = Quando passi a un’altra app, la finestra diventa il mini lettore. Tornare a Aeri riporta la finestra completa; un clic sul mini lettore lo tiene.
settings-pill-mini-player = Mini lettore a capsula
settings-mini-autohide = Nascondi i controlli automaticamente
settings-mini-scroll-action = Azione dello scorrimento
settings-mini-scroll-action-desc = Cosa succede scorrendo sul mini lettore.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Sposta la riproduzione
settings-mini-swipe = Scorri verso un angolo
settings-mini-autohide-desc = Nella modalità testi, la barra in alto e i controlli del lettore si ritirano, e restano solo i testi. Tornano quando punti il mini lettore.
settings-mini-next-line = Mostra la riga di testo successiva
settings-mini-next-line-desc = Mostra la riga successiva sotto quella attuale in un colore più tenue quando ci stanno entrambe.
settings-mini-translation = Mostra le traduzioni dei testi
settings-mini-translation-desc = Quando la traduzione è attiva in Testi, mostra la traduzione sotto ogni riga sulla scheda o al suo posto sulla capsula.
settings-mini-pill-extended = Tieni la capsula estesa nella modalità testi
settings-mini-pill-extended-desc = Il mini lettore resta alla larghezza del passaggio del puntatore mentre i testi sono visibili, e la riga ha più spazio. Puntarlo mostra comunque i controlli.
settings-mini-pill-snap = Aggancia in posizione dopo il trascinamento
settings-mini-pill-snap-desc = Una pillola rilasciata vicino a un angolo dello schermo, o vicino al centro del bordo superiore o inferiore, scivola in quel punto. Rilasciata altrove, resta dove l’hai messa.
settings-mini-cover-bg = Sfondo con la copertina
settings-mini-cover-bg-desc = La copertina del brano riempie la scheda del mini lettore, attenuata dietro i testi e i controlli.
settings-mini-cover-blur = Indice di sfocatura della copertina
settings-mini-cover-opacity = Opacità della copertina
settings-mini-pill-opacity = Opacità della capsula
settings-mini-pill-opacity-desc = Quanto è solido lo sfondo della capsula, e quello della scheda senza copertina. Testo, copertina e pulsanti restano solidi.
settings-mini-scale = Scala del mini lettore
settings-mini-scale-desc = Dimensione di testo, copertina e controlli del mini lettore, indipendente dallo zoom della finestra principale. Anche Ctrl + più / meno / 0 la regola mentre il mini lettore è aperto.
settings-keep-on-top = Sempre in primo piano
settings-keep-on-top-desc = Il mini lettore resta in primo piano sulle altre finestre.
settings-mini-all-spaces = Mostra su tutti i desktop
settings-mini-all-spaces-desc = Disattiva per tenere il mini lettore fissato su un solo desktop.
settings-pill-mini-player-restart-desc = Lo stile del mini lettore cambierà al prossimo avvio.
settings-keep-on-top-wayland = Sempre in primo piano su Wayland
settings-keep-on-top-wayland-desc = Wayland non consente alle app di tenere la finestra sopra le altre, quindi l'app si apre tramite XWayland. Lo scorrimento del touchpad non prosegue da solo, e il testo può risultare più morbido con il ridimensionamento frazionario.
settings-keep-on-top-wayland-restart-desc = La finestra cambia al prossimo avvio.

## App icon

settings-app-icon-note-linux = Cambia l’icona nel menu delle applicazioni, sulla finestra e nell’area di notifica.
settings-app-icon-note = Cambia l’icona sulla finestra, nella barra delle applicazioni, nell’area di notifica e nel menu Start.
settings-app-icon-note-desktop = Il collegamento sul desktop è stato installato per tutti gli utenti, quindi tiene l’icona con cui è stato installato
settings-app-icon = Icona dell’app
settings-preview = Anteprima
settings-preview-desc = Aspetto sulla barra delle applicazioni e nell’area di notifica.
settings-app-icon-named = Icona dell’app: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Classica
settings-app-icon-smile-ring = Anello sorridente
settings-app-icon-rust-gear = Ingranaggio Rust
settings-app-icon-waveform = Forma d’onda
settings-app-icon-record = Vinile
settings-app-icon-lit-line = Linea illuminata
settings-app-icon-duet = Duetto
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Consente a un plugin Stream Deck o a un’altra app su questo computer di controllare la riproduzione e mostrare i testi.
settings-stream-deck-playlists = Gestisci playlist
settings-stream-deck-playlists-desc = Consente a un plugin Stream Deck o a un altro controller di elencare le tue playlist e aggiungervi brani.
settings-link-phone = Aeri sul tuo telefono
settings-link = Aeri Link
settings-link-desc = Riproduci su questo computer o su un telefono associato, controlla l’uno dall’altro e mantieni entrambi sincronizzati sulla rete domestica.
settings-link-pair = Associa un telefono
settings-link-pair-desc = Ottieni un codice da digitare sul telefono. Entrambi devono trovarsi sulla stessa rete.
settings-link-show-code = Mostra codice
settings-link-paired = Associato a { $name }.
settings-link-here-now = Connesso ora
settings-link-here-moment = Ultimo accesso un attimo fa
settings-link-here-minutes =
    { $count ->
        [one] Ultimo accesso { $count } minuto fa
       *[other] Ultimo accesso { $count } minuti fa
    }
settings-link-here-hours =
    { $count ->
        [one] Ultimo accesso { $count } ora fa
       *[other] Ultimo accesso { $count } ore fa
    }
settings-link-here-days =
    { $count ->
        [one] Ultimo accesso { $count } giorno fa
       *[other] Ultimo accesso { $count } giorni fa
    }
settings-link-forget = Dimentica
settings-link-not-forgotten = Impossibile dimenticare definitivamente { $name }, quindi ricomparirà al prossimo avvio di Aeri.
settings-link-your-phone = Il tuo telefono
settings-link-open-there = Apri Aeri sul telefono per connetterti
settings-link-reconnecting = Riconnessione…
settings-link-reconnecting-to = Riconnessione a { $name }…
settings-link-not-moved = Impossibile spostare la musica su { $name }
settings-link-not-back = Impossibile riportare la musica da { $name }
settings-link-cant-play = { $name } non può riprodurre i file di questo computer
settings-link-their-song = Un brano su { $name }
settings-link-share-sources = Condividi le mie fonti con { $name }
settings-link-share-sources-desc = Invia gli indirizzi delle tue fonti, comprese eventuali chiavi al loro interno, a { $name } tramite connessione crittografata.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } fonte su questo stesso computer è esclusa.
       *[other] { $count } fonti su questo stesso computer sono escluse.
    }
settings-link-sources-added =
    { $count ->
        [one] Aggiunta { $count } fonte da { $name }. È attiva, ma non usata per i download.
       *[other] Aggiunte { $count } fonti da { $name }. Sono attive, ma non usate per i download.
    }
settings-link-share-plays = Condividi la mia cronologia d’ascolto con { $name }
settings-link-share-plays-desc = Invia le riproduzioni della tua cronologia a { $name } e riceve le sue tramite connessione cifrata. Resta disattivata finché non la attivi qui e su { $name }, perché una cronologia unita è difficile da separare di nuovo.
settings-link-sync = Sincronizza ora
settings-link-sync-desc = Invia subito ai telefoni ciò che è cambiato qui e richiedi ciò che è cambiato lì, invece di attendere.
settings-link-sync-done = Tutto ciò che si sincronizza è stato controllato e comunicato ai telefoni.
settings-lastfm-connected = Le riproduzioni vengono registrate nel profilo di { $name }.
settings-lastfm-allow = Autorizza Aeri nella pagina Last.fm che si è aperta nel browser.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm non è stato autorizzato in tempo
settings-lastfm-desc = Registra i tuoi ascolti nel profilo Last.fm tramite scrobbling.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm non è disponibile in questa build di Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm ti ha disconnesso. Ricollegalo in Impostazioni per continuare a fare scrobbling.
settings-disconnect = Disconnetti
settings-connect = Connetti
settings-listenbrainz-connected = Gli ascolti vengono inviati al profilo di { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Invio di ciò che riproduci al profilo di { $name } su { $server }.
settings-listenbrainz-desc = Invia i tuoi ascolti al profilo ListenBrainz.
settings-user-token = Token utente
settings-listenbrainz-token-hint = Incolla il tuo token utente ListenBrainz
settings-listenbrainz-token-link = Ottieni il tuo token su listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = incolla prima il tuo token utente
settings-listenbrainz-token-refused = ListenBrainz non ha accettato quel token
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Lascia vuoto per ListenBrainz, oppure incolla l’indirizzo API di un altro server
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = il server deve essere un indirizzo web, ad esempio https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = quell’indirizzo del server non risponde come l’API ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Sistema ({ $language })
settings-language = Lingua
settings-language-desc = Lingua dell'interfaccia. Titoli, nomi e sezioni di YouTube Music usano la lingua delle informazioni sui brani scelta qui sotto.
settings-language-restart-desc = La lingua cambierà al prossimo avvio.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informazioni sui brani
settings-song-info-language = Lingua delle informazioni sui brani
settings-song-info-language-desc = Lingua dei titoli dei brani, nomi degli artisti e degli album e sezioni di YouTube Music, quando è disponibile una traduzione.
settings-song-info-country = Paese per classifiche e consigli
settings-song-info-country-desc = Il paese a cui si riferiscono classifiche e consigli.
settings-sharing = Condivisione
settings-youtube-links = Copia come link YouTube
settings-youtube-links-desc = I link copiati e condivisi puntano a youtube.com invece che a music.youtube.com.
settings-hidden-home = Nascosto in Home
settings-hidden-home-none = Non è nascosto nulla. Per nascondere una sezione in Home, usa il ⋮ accanto al titolo.
settings-hidden-home-show = Mostra

## Window

settings-window = Finestra
settings-window-on-top = Mantieni la finestra in primo piano
settings-window-on-top-desc = La finestra completa resta sopra le altre finestre. Il mini lettore ha una propria impostazione.
settings-open-on = Pagina all’avvio
settings-open-on-desc = Sceglie la pagina iniziale dell’app. Le schede della raccolta richiedono l’accesso, tranne Download. Senza accesso si apre Home.
settings-home = Home
settings-close-to-tray-desc-linux = Mantiene un’icona nell’area di notifica. Con × la finestra si nasconde e la musica continua. Fai clic sull’icona per mostrare o nascondere la finestra, oppure usa il menu per mostrarla, nasconderla o uscire. Su alcuni desktop, come GNOME, un clic apre il menu. La rotellina del mouse sull’icona regola il volume, dove il desktop la inoltra. Anche un clic sul brano nei controlli multimediali di sistema la riapre. Ctrl+Q chiude l’app.
settings-close-to-tray-desc-macos = Mantiene un’icona nella barra dei menu. Con × la finestra si nasconde lì e la musica continua. Fai clic sull’icona per mostrarla o nasconderla, oppure fai clic destro per nasconderla, mostrarla o uscire. Scorrendo sull’icona si regola il volume.
settings-close-to-tray-desc = Mantiene un’icona nell’area di notifica. Con × la finestra si nasconde e la musica continua. Fai clic sull’icona per mostrare o nascondere la finestra, oppure fai clic destro per nasconderla, mostrarla o uscire.
settings-close-to-tray = Chiudi nell’area di notifica
settings-autostart = Apri all’accesso
settings-autostart-desc = Avvia l’app quando accedi al computer. «Nella barra di sistema» attiva anche «Chiudi nella barra di sistema».
settings-autostart-off = Disattivato
settings-autostart-window = In una finestra
settings-autostart-minimized = Ridotta a icona
settings-autostart-tray = Nella barra di sistema
settings-autostart-failed = Impossibile modificare l’avvio automatico: { $error }
settings-tray-click-plays = Fai clic sull’icona nella barra di sistema per riprodurre o mettere in pausa
settings-tray-click-plays-desc = Un clic sull’icona riproduce o mette in pausa un attimo dopo, invece di mostrare o nascondere la finestra. Un doppio clic la mostra o la nasconde, così come un clic quando non c’è nulla da riprodurre.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Questo desktop non ha un’area di notifica per l’icona. Su GNOME, l’estensione AppIndicator ne aggiunge una.
settings-song-notifications-desc = Mostra una notifica con titolo, artista e copertina del nuovo brano se la finestra è ridotta, nell’area di notifica o dietro altre finestre.
settings-song-notifications-unavailable = Richiede l’app installata. Windows mostra solo le notifiche delle app presenti nel menu Start.
settings-song-notifications = Notifiche dei brani
settings-media-controls = Controlli multimediali
settings-media-controls-desc = Mostra il brano nei controlli multimediali di sistema, come la sovrapposizione che Windows mostra per i tasti media e volume. Disattivato, i tasti media della tastiera non raggiungono più l’app.
settings-close-to-tray-restart-desc = Su Wayland, nascondere e ripristinare la finestra tramite l’area di notifica richiede un riavvio. Fino ad allora × riduce a icona.
settings-title-bar = Barra del titolo
settings-title-bar-desc = Sceglie chi disegna la barra del titolo e i pulsanti. Automatico usa quelli di Aeri se il desktop non li disegna, come GNOME su Wayland.
settings-title-bar-restart-desc = La barra del titolo cambierà al prossimo avvio.
settings-collapse-sidebar = Comprimi la barra laterale
settings-collapse-sidebar-desc = Mostra solo le icone nella barra laterale, utile nelle finestre strette. Il pulsante del menu in alto fa lo stesso.
settings-draw-with = Rendering con { $api }
settings-renderer-restart-desc = L’app userà il nuovo motore grafico al prossimo avvio.
settings-disable-rtss = Disattiva overlay RTSS
settings-disable-rtss-desc = Chiede a RivaTuner Statistics Server di non mostrare il proprio overlay FPS e hardware sopra questa finestra.
settings-settings-file = File delle impostazioni
settings-settings-file-desc = Salva le preferenze in un file, o importale da uno, ad esempio su un altro computer. Accesso e account non ci sono, né la finestra, il dispositivo audio e la cartella dei download di questo computer. L’importazione riavvia l’app.
settings-export-settings = Esporta…
settings-import-settings = Importa…
settings-export-settings-title = Esporta impostazioni
settings-import-settings-title = Importa impostazioni
settings-rtss-restart-desc = L’impostazione dell’overlay RTSS ha effetto dal prossimo avvio.

## Downloads

settings-downloads = Download
settings-downloads-note = Scarica i brani dal relativo menu o interi album e playlist dalla loro pagina. I file sono salvati con la copertina, alla migliore qualità disponibile per il tuo account, e si riproducono anche offline.
settings-download-folder = Cartella dei download
settings-change = Cambia
settings-open = Apri
settings-download-liked = Scarica i brani con Mi piace
settings-download-liked-desc = I brani che ti piacciono vengono scaricati subito. All’attivazione, e a ogni avvio dell’app, anche quelli non ancora scaricati. Solo se hai eseguito l’accesso; circa 4 MB a brano.
settings-keep-downloaded-playlists = Tieni sincronizzate le playlist scaricate
settings-keep-downloaded-playlists-desc = Scaricare una playlist attiva anche Tieni scaricato, così i brani aggiunti dopo vengono scaricati anche loro. Solo se hai eseguito l’accesso.
settings-kept-cleanup = Elimina i brani che escono dalle playlist tenute
settings-kept-cleanup-desc = Elimina il file di un brano quando esce da una playlist tenuta scaricata, o quando togli «Mi piace» con Scarica i brani con Mi piace attivo. I brani che hai scaricato tu o che ha un’altra playlist tenuta restano, così come quelli scaricati prima che fosse attivo.
settings-folder-per-list = Salva ogni album e playlist nella propria cartella
settings-folder-per-list-desc = Scaricando un album o una playlist dalla relativa pagina o dal menu, i brani vengono salvati in una cartella con lo stesso nome. I brani già scaricati rimangono dove sono.
settings-folder-per-artist = Metti gli album in una cartella per l’artista
settings-folder-per-artist-desc = Con l’impostazione sopra attiva, la cartella di un album va dentro una con il nome dell’artista. Gli album senza un solo artista su ogni brano, e le playlist, restano nella cartella dei download. Gli album già scaricati restano dove sono.
settings-file-lyrics = Testo nel file
settings-file-lyrics-desc = I brani scaricati portano il testo che vedi, per gli altri lettori. Il testo sincronizzato viene salvato come LRC.
settings-file-lyrics-synced = Sincronizzato
settings-file-lyrics-plain = Solo testo
settings-file-lyrics-off = Nessuno
settings-file-format = Formato del file
settings-file-format-desc = Per i brani scaricati da ora in poi. AAC si riproduce quasi ovunque. Opus suona un po' meglio a parità di dimensioni, ma alcuni lettori e dispositivi non lo riproducono.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (convertito)
settings-file-format-mp3-desc = Per i brani scaricati da ora in poi. L’MP3 si riproduce su ogni lettore e dispositivo, ma è convertito dal flusso di YouTube, quindi suona un po’ peggio di AAC o Opus e i file sono più grandi.
settings-no-opus = Se un brano non ha Opus
settings-no-opus-desc = Alcuni brani esistono solo in AAC.
settings-no-opus-aac = Salvalo in AAC
settings-no-opus-skip = Saltalo
settings-opus-as-ogg = Salva i download Opus come .ogg
settings-opus-as-ogg-desc = Usa l’estensione .ogg anziché .opus per una migliore compatibilità con altri lettori. Non avviene alcuna conversione: audio, copertina, metadati e testi restano identici.
settings-opus-as-ogg-prompt = Rinominare anche { $count } file .opus esistenti in .ogg?
settings-opus-as-ogg-rename = Rinomina ora
settings-opus-as-ogg-keep = Mantieni come .opus
settings-opus-as-ogg-renamed = Rinominati { $count } file .opus in .ogg.

## Network

settings-network = Rete
settings-backup-stream = Flusso alternativo se la musica si interrompe
settings-backup-stream-desc = Se hai effettuato l'accesso e YouTube interrompe un brano per verificare che tu non sia un bot (può succedere con una VPN), usa un flusso che include il video. Consuma più dati.
settings-local-network = Cerca diffusori nella tua rete
settings-local-network-desc = Cerca altoparlanti AirPlay, Chromecast e DLNA (molte TV e monitor smart lo sono) nella tua rete per riprodurvi la musica. Il firewall potrebbe chiedere una volta di consentire l’app.
settings-local-network-hint = Il firewall può chiedere di lasciar passare l’app
settings-airplay-searching = Ricerca di diffusori…
settings-speakers-searching-more = Ricerca di altri…
settings-speakers-none = Nessun diffusore trovato
settings-backup-stream-prompt-title = Riproduzione interrotta
settings-backup-stream-prompt-body = YouTube ha interrotto questo brano per verificare che tu non sia un bot. Può succedere con una VPN. Un flusso alternativo permette di riprodurlo. Include il video, quindi consuma più dati.
settings-backup-stream-prompt-enable = Attiva e riprova
settings-backup-stream-prompt-settings = Impostazioni
settings-backup-stream-prompt-dismiss = Non ora
settings-proxy = Proxy
settings-proxy-use-system = Usa le impostazioni di Windows
settings-proxy-use-system-system = Usa le impostazioni di sistema
settings-proxy-off = Nessun proxy
settings-proxy-desc = Fa passare tutto il traffico di Aeri da un proxy, inclusi brani, testi, accesso e Ascolta insieme.
settings-proxy-windows-uses = Windows è configurato per usare { $proxy }.
settings-proxy-windows-none = Windows non ha un proxy configurato, quindi Aeri si connette direttamente.
settings-proxy-environment-sets = L’ambiente imposta { $proxy }.
settings-proxy-environment-none = HTTPS_PROXY e ALL_PROXY non sono impostate, quindi Aeri si connette direttamente.
settings-windows-proxy = Proxy di Windows
settings-system-proxy = Proxy di sistema
settings-proxy-address = Indirizzo del proxy
settings-address = Indirizzo
settings-saved = Salvato
settings-save = Salva
settings-proxy-password-note = Se l’indirizzo include una password, viene salvata in Gestione credenziali di Windows.
settings-proxy-password-note-system = Se l’indirizzo include una password, viene salvata nel portachiavi di sistema o, se non si può usare, in un file che solo tu puoi leggere.
settings-checking = Verifica in corso…
settings-proxy-test-desc = Verifica che YouTube Music risponda con questa impostazione.
settings-test-connection = Prova la connessione
settings-test = Prova
settings-test-working = Connessione riuscita. YouTube Music ha risposto in { $ms } ms.
settings-test-failed = Connessione non riuscita: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = non è un indirizzo proxy, come http://127.0.0.1:8080
settings-proxy-scheme = usa un indirizzo http:// o socks5://
settings-proxy-no-host = l’indirizzo richiede un host
settings-proxy-no-port = l’indirizzo richiede una porta, come :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nessuna risposta su { $address }. Il proxy è in esecuzione?
settings-proxy-timed-out = il proxy non ha risposto in tempo.
settings-proxy-sign-in-refused = il proxy non ha accettato nome utente o password.
settings-proxy-not-found = impossibile trovare l’indirizzo di quel proxy.
settings-proxy-restart-desc = La nuova impostazione del proxy si applica dal prossimo avvio.
settings-dns = DNS over HTTPS
settings-dns-desc = Risolvi gli indirizzi dei server tramite HTTPS anziché il DNS di sistema. Ignorato quando è attivo un proxy.
settings-dns-desc-macos = Risolvi gli indirizzi dei server tramite HTTPS anziché il DNS di sistema. Ignorato quando è attivo un proxy; su macOS le finestre di accesso usano comunque il DNS di sistema.
settings-dns-system = Usa DNS di sistema
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL DNS-over-HTTPS
settings-dns-custom-note = Qualsiasi indirizzo di server DNS-over-HTTPS RFC 8484 (https://).
settings-dns-not-an-address = non è un URL DNS-over-HTTPS, ad esempio https://1.1.1.1/dns-query
settings-dns-scheme = usa un indirizzo https://
settings-dns-no-host = l’indirizzo richiede un host
settings-dns-restart-desc = La nuova impostazione DNS verrà usata dal prossimo avvio.

## Storage

settings-cache-cleared = Cache svuotata. Liberati { $size }.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Meno di 1 MB
settings-storage = Archiviazione
settings-clearing = Svuotamento…
settings-measuring = Calcolo in corso…
settings-cache = Cache
settings-clear-cache = Svuota la cache
settings-audio-cache = Tieni i brani ascoltati sul disco
settings-audio-cache-desc = I brani che ascolti restano nella cache, così riascoltarne uno non lo scarica di nuovo. I download hanno comunque la precedenza. Disattivato, i brani tenuti restano finché non svuoti la cache.
settings-audio-cache-limit = Spazio per i brani ascoltati
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } di { $limit } usati
settings-history = Conserva la cronologia di ascolto
settings-history-desc = Annota cosa riproduci e quanto ne ascolti per le tue statistiche. Resta su questo computer a meno che tu non la condivida con un telefono tramite Aeri Link. Se disattivata, non registra nulla di nuovo.
settings-history-data = Cronologia di ascolto
settings-clear-history = Cancella cronologia
settings-export-history = Esporta cronologia
settings-history-cleared = Cronologia di ascolto cancellata
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] Esportata { $count } riproduzione
   *[other] Esportate { $count } riproduzioni
    }

## Keyboard shortcuts

settings-play-pause = Riproduci / pausa
settings-space = Spazio
settings-next-previous-song = Brano successivo / precedente
settings-ctrl = Ctrl
settings-volume-up-down = Alza / abbassa il volume
settings-shortcut-seek = Indietro / avanti di 5 secondi nel brano
settings-shortcut-jump = Vai allo 0%, 10% … 90% del brano
settings-shortcut-now-playing = Apri / chiudi In riproduzione
settings-shortcut-device = Passa tra i due dispositivi di uscita fissati
settings-shortcut-like = Metti «Mi piace» al brano in riproduzione, o toglilo
settings-shortcut-command-palette = Tavolozza dei comandi (pagine, impostazioni, playlist e azioni)
settings-shortcut-open-settings = Apri Impostazioni
settings-shortcut-toggle-window = Mostra o nascondi la finestra
settings-other-keyboard-shortcuts = Altre scorciatoie da tastiera nell’app
settings-search = Cerca
settings-shortcut-find-in-list = Cerca in un elenco di brani
settings-shift = Maiusc
settings-lyrics-and-now-playing = Testi e In riproduzione
settings-shortcut-queue = Mostra / nascondi la coda
settings-shortcut-full-screen = Testi o video a schermo intero
settings-shortcut-video-fill = Riempi lo schermo o adatta il video
settings-mini-player-on-off = Attiva / disattiva il mini lettore
settings-back-forward = Indietro / avanti
settings-alt = Alt
settings-shortcut-back-forward-mouse = Indietro / avanti con il mouse
settings-side-buttons = Pulsanti laterali
settings-refresh-the-page = Aggiorna la pagina
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Ingrandisci / riduci
settings-shortcut-zoom-reset = Ripristina lo zoom al 100%
settings-shortcut-leave = Esci da schermo intero, In riproduzione o selezione
settings-shortcut-undo = Annulla ciò che l’ultimo messaggio propone di annullare
settings-shortcut-quit = Esci, anche con Chiudi nell’area di notifica attivo
settings-esc = Esc

## Updates

settings-updates = Aggiornamenti
settings-updates-dev-build = Gli aggiornamenti funzionano con l’app installata o portatile. Questa è una build di sviluppo.
settings-checking-for-updates = Ricerca di aggiornamenti…
settings-up-to-date = Stai usando la versione più recente ({ $version }).
settings-update-downloading = Download di { $version }… { $percent }%
settings-update-ready = La versione { $version } è pronta. Verrà installata alla chiusura di Aeri.
settings-update-available = È disponibile la versione { $version }. { $step }
settings-update-failed = Impossibile verificare la disponibilità di aggiornamenti: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub sta limitando i controlli degli aggiornamenti dalla tua rete. Riprova tra { $minutes } minuto.
   *[other] GitHub sta limitando i controlli degli aggiornamenti dalla tua rete. Riprova tra { $minutes } minuti.
}
settings-version = Versione { $version }.
settings-automatic-updates-desc-packaged = Cerca nuove versioni e ti avvisa quando ne viene pubblicata una.
settings-automatic-updates-desc = Scarica le nuove versioni in background e le installa alla chiusura dell’app.
settings-automatic-updates = Aggiornamenti automatici
settings-update-channel = Canale di aggiornamento
settings-nightly = Build notturne
settings-stable = Stabile
settings-status = Stato
settings-restart-to-update = Riavvia per aggiornare
settings-download = Scarica
settings-check-now = Verifica ora
settings-another-copy = Altra installazione
settings-another-copy-desc = Aeri è installato anche tramite { $kind }. Comando di disinstallazione: { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = il pacchetto .deb
settings-another-copy-arch = il pacchetto Arch
settings-another-copy-rpm = il pacchetto .rpm
settings-whats-new = Novità
settings-whats-new-in = Novità della versione { $version }

## About

settings-about-tagline = Un client nativo e veloce per YouTube Music.
settings-copy = Copia
settings-copy-version-tip = Fai doppio clic per copiare la versione
settings-version-copied = Versione copiata
settings-log-files = File di log
settings-log-files-desc = aeri.log di questa sessione e aeri.prev.log della precedente, da allegare a una segnalazione di bug.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou e Better Lyrics TTML
settings-about-themes-credit = Creati dalla community, molti adattati dallo store dei temi di Better Lyrics; ogni scheda accredita i propri creatori
settings-background = Sfondo
settings-about-background-credit = Versione adattata di Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Caratteri e icone
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = Già { $shown } download
settings-counting-downloads = Conteggio dei download…
settings-sing-desc = Download di Canta: { $size }
settings-sing-none = Non scaricato
settings-sing-remove = Rimuovi
settings-sing-removed = Rimosso il download di Canta
settings-sing-remove-failed = Impossibile rimuovere tutto il download di Canta: { $error }
