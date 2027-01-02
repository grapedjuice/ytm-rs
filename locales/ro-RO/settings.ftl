### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Redare
settings-lyrics = Versuri
settings-appearance = Aspect
settings-connections = Conexiuni
settings-account = Cont
settings-general = General
settings-keyboard-shortcuts = Comenzi rapide de la tastatură
settings-about = Despre
settings-content-and-ratings = Conținut și evaluări
settings-advanced = Avansat
# The headings the categories are grouped under, down the side.
settings-group-listening = Ascultare
settings-group-look = Aspect
settings-group-accounts = Conturi
settings-group-app = Aplicație
settings-group-more = Altele
settings-section-text = Text și dimensiune
settings-section-layout = Aranjare
settings-section-motion = Mișcare
settings-section-between-songs = Între melodii
settings-section-translation = Traducere și transliterare
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Rezultatele căutării
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Conținut
settings-colours = Culori
settings-no-match = Nicio setare nu corespunde căutării „{ $query }”
settings-title = Setări
settings-search-box = Caută în setări
settings-clear = Șterge
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Repornește pentru a aplica modificările

## Account

settings-signed-in-desc = Te-ai conectat prin Google. Recomandările de pe pagina principală, biblioteca și aprecierile provin din acest cont. Datele de conectare sunt criptate și salvate în Managerul de acreditări Windows.
settings-signed-in-desc-system = Te-ai conectat prin Google. Recomandările de pe pagina principală, biblioteca și aprecierile provin din acest cont. Datele de conectare sunt salvate în portcheiul sistemului sau, dacă acesta nu e disponibil, într-un fișier pe care doar tu îl poți citi.
settings-sign-out = Deconectează-te
settings-channel = Canal
settings-channel-desc = Contul Google și fiecare canal YouTube gestionat prin acesta au biblioteci, aprecieri, istoric și recomandări separate.
settings-not-signed-in = Nu ești conectat
settings-not-signed-in-desc = Conectează-te pentru a vedea recomandările, biblioteca și aprecierile tale.
settings-sign-in-with-google = Conectează-te prin Google
settings-sign-in-finish = Finalizează conectarea în fereastra care s-a deschis.
settings-sign-in-with-cookies = Conectează-te cu ajutorul cookie-urilor
settings-sign-in-with-cookies-desc = Lipește antetul Cookie din browser de pe youtube.com sau music.youtube.com.
settings-paste-cookies = Lipește cookie-urile
settings-open-in-browser = Deschide în browser
settings-cookie-instructions = Conectează-te la youtube.com sau music.youtube.com într-o fereastră privată a browserului și deschide instrumentele pentru dezvoltatori (F12 sau ⌥⌘I pe Mac). În fila Network, reîncarcă pagina, dă clic pe o solicitare și copiază antetul Cookie. Apoi închide fereastra privată fără să te deconectezi, ca browserul să nu mai folosească acea sesiune.
settings-cookie-hint = Antet Cookie (SAPISID=…; SID=…)
settings-sign-in = Conectează-te
settings-no-channel = { $name } (fără canal)
settings-another-channel = Alt canal
settings-channel-not-during-transfer = Indisponibil în timpul transferului
settings-switching = Se schimbă canalul…
settings-music-premium = Contul meu are YouTube Music Premium
settings-music-premium-desc = Activează dacă piesele pornesc greu când ești conectat cu Music Premium. Vor porni prin playerul integrat mai rapid, iar dacă YouTube refuză una, se va reda ca de obicei.

## Playback

settings-autoplay = Redare automată
settings-autoplay-desc = Continuă cu piese similare când se termină lista de redare.
settings-autoplay-from = Redare automată din
settings-autoplay-from-desc = Radio redă piese în același stil. Similare adaugă câte o piesă din „S-ar putea să-ți placă și”, astfel încât muzica variază mai mult.
settings-pick-up-queue = Preia lista de redare de pe alte dispozitive
settings-pick-up-queue-desc = Când nu se redă nimic aici, preia ultima listă de redare de pe telefon sau de pe alt dispozitiv fără a porni redarea. Necesită Premium.
settings-resume-on-open = Reia redarea la deschiderea aplicației
settings-resume-on-open-desc = Continuă ultima piesă de unde ai rămas, inclusiv când aplicația pornește în zona de notificare la conectarea în sistem.
settings-shuffle-mode = Mod redare aleatorie
settings-shuffle-mode-desc = Echilibrat distribuie artiștii și albumele uniform în lista de redare. Aleatoriu pur amestecă simplu, fără a spația artiștii.
settings-shuffle-mode-balanced = Echilibrat
settings-shuffle-mode-random = Aleatoriu pur
settings-shuffle-unplayed-albums = Amestecă doar piesele neredate de pe album
settings-shuffle-unplayed-albums-desc = Când activezi redarea aleatorie în timpul unui album, se amestecă doar piesele a căror redare nu a început încă în această listă de redare.
settings-smart-shuffle = Redare aleatorie inteligentă
settings-smart-shuffle-desc = Permite trecerea la Amestecare inteligentă, intercalând piese similare cu cea redată la un interval stabilit. Dezactivarea elimină recomandările intercalate și păstrează butonul cu 2 stări.
settings-shuffle-off = Redare aleatorie dezactivată
settings-shuffle-tip-off = Redare aleatorie dezactivată (clic pentru activare)
settings-shuffle-tip-off-menu = Clic pentru redare aleatorie · Clic dreapta pentru opțiuni
settings-shuffle-tip-on = Redare aleatorie activată (clic pentru dezactivare)
settings-shuffle-tip-on-smart = Redare aleatorie activată (clic pentru Redare aleatorie inteligentă)
settings-shuffle-tip-smart = Redare aleatorie inteligentă activată (clic pentru dezactivare)
settings-smart-shuffle-interval = Interval amestecare inteligentă
settings-smart-shuffle-interval-desc = Numărul de piese din coadă redate înainte de a intercala o piesă recomandată (implicit: 3).
settings-smart-shuffle-interval-songs =
    { RO_PLURAL($count) ->
        [one] { $count } piesă
        [few] { $count } piese
       *[other] { $count } de piese
    }
settings-gapless-playback = Redare fără pauze
settings-gapless-playback-desc = Redă piesele consecutiv, fără pauze între ele. Util pentru albume și concerte înregistrate fără întreruperi.
settings-crossfade-songs = Tranziție între piese
settings-crossfade-songs-desc = Suprapune sfârșitul fiecărei piese cu începutul celei următoare.
settings-crossfade-length = Durata tranziției
settings-crossfade-style = Stilul tranziției
settings-crossfade-style-desc = Alege o tranziție cu ritm constant, una cu început și sfârșit lin sau una care schimbă basul la mijloc.
settings-crossfade-linear = Liniar
settings-crossfade-smooth = Lin
settings-crossfade-bass-swap = Schimb de bas
settings-crossfade-when-skipping = Tranziție la omiterea pieselor
settings-crossfade-when-skipping-desc = Aplică tranziția și când treci la piesa următoare. Revenirea la piesa anterioară sau alegerea unei piese rămâne instantanee.
settings-skip-silence = Omite liniștea de la final
settings-skip-silence-desc = Dacă în a doua jumătate a piesei se lasă liniștea pentru câteva secunde, treci la piesa următoare. Se omit și piesele ascunse după pauze lungi.
settings-keep-screen-on = Menține ecranul aprins în timpul redării
settings-keep-screen-on-desc = În timpul redării unei piese, aplicația cere sistemului să mențină ecranul aprins, la fel ca în cazul videoclipurilor. Indiferent de setare, redarea muzicii împiedică intrarea computerului în repaus.
settings-double-click-play = Dublu clic pentru a reda o piesă
settings-double-click-play-desc = Un singur clic evidențiază rândul piesei fără a intra în modul de selecție; dă dublu clic (sau clic pe pictograma de redare de pe copertă) ca să o redai. Ctrl-clic, Shift-clic sau Selectează selectează în continuare rândurile.
settings-queue-up-next = Redă mai întâi piesele adăugate în lista de redare
settings-queue-up-next-desc = Plasează piesele adăugate în coadă înaintea pieselor rămase din playlist și a celor din redarea automată, în ordinea în care le adaugi. Când este dezactivat, ajung înaintea primei piese din redarea automată sau la final dacă nu există niciuna.
settings-keep-queued-on-play = Păstrează piesele din coadă când redai altceva
settings-keep-queued-on-play-desc = Păstrează piesele adăugate cu Redă următoarea sau Adaugă în coadă înaintea noului playlist, album sau piesă, în loc să le șteargă.
settings-hide-disconnected-outputs = Ascunde ieșirile audio indisponibile
settings-hide-disconnected-outputs-desc = Ascunde ieșirile audio HDMI și DisplayPort deconectate care nu au un monitor conectat.
settings-hide-explicit-songs = Ascunde piesele cu conținut explicit
settings-hide-explicit-songs-desc = Exclude piesele marcate cu E din liste, căutări, lista de redare și redarea automată. Piesa aflată deja în redare continuă până la final.
settings-hidden-artists = Artiști ascunși
settings-hidden-artists-none = Niciun artist ascuns. Pentru a ascunde unul, folosește Ascunde artistul pe pagina lui sau în meniul unei piese.
settings-hidden-songs = Piese ascunse
settings-hidden-songs-none = Nicio piesă ascunsă. Pentru a ascunde una, folosește Ascunde piesa din meniul ei.
settings-personal-search = Rezultate de căutare personalizate
settings-personal-search-desc = YouTube Music ordonează piesele, videoclipurile și rezultatul principal pentru contul tău. Când este dezactivat, rezultatele apar ca fără conectare, ceea ce găsește adesea mai bine titlurile exacte.
settings-playlist-suggestions = Piese sugerate în playlisturi
settings-playlist-suggestions-desc = La finalul fiecărui playlist creat de tine, afișează piesele sugerate de YouTube Music și un buton de adăugare pentru fiecare piesă.
settings-show-podcasts = Arată podcasturile
settings-show-podcasts-desc = Arată emisiunile și episoadele salvate în bibliotecă și filtrul Podcasturi pe pagina principală și în rezultatele căutării.
settings-show-comments = Arată comentariile
settings-show-comments-desc = Adaugă fila Comentarii lângă Urmează și Versuri pe ecranul de redare. Vezi cele mai populare sau cele mai noi comentarii și răspunsurile lor. După conectare poți comenta, răspunde și aprecia comentarii.
settings-use-youtubes-restricted-mode = Folosește Modul restricționat YouTube
settings-use-youtubes-restricted-mode-desc = Filtrare mai strictă. YouTube ascunde și alte materiale pe care le consideră destinate adulților. Se aplică paginilor încărcate de acum înainte.

## Song ratings

settings-song-ratings = Evaluarea pieselor
settings-ratings-player-button = Butonul „Nu îmi place” în player
settings-ratings-player-button-desc = Arată butonul cu degetul mare în jos lângă inimă.
settings-ratings-list-icons = Pictograme de evaluare în listele de piese
settings-ratings-list-icons-desc = Arată evaluările lângă durată. Treci cu mouse-ul peste o piesă neevaluată pentru a vedea butonul „Îmi place”.
settings-ratings-dim-disliked = Estompează piesele care nu îți plac
settings-ratings-dim-disliked-desc = Afișează în culori estompate piesele marcate cu „Nu îmi place” în liste.
settings-ratings-skip-disliked = Treci la piesa următoare când alegi „Nu îmi place”
settings-ratings-skip-disliked-desc = Treci mai departe după confirmarea de la YouTube Music. În „Ascultați împreună”, invitații urmează redarea gazdei.
settings-ratings-dislike-notices = Notificări pentru aprecieri negative
settings-ratings-dislike-notices-desc = Arată un mesaj când se salvează sau se retrage o apreciere negativă.
settings-ratings-unlike-notices = Notificări la retragerea aprecierilor
settings-ratings-unlike-notices-desc = Arată butonul „Anulează acțiunea” înainte de a trimite modificarea la YouTube Music.
settings-ratings-safe-likes = Protejează piesele apreciate
settings-ratings-safe-likes-desc = Ține apăsat butonul „Îmi place” pentru a retrage aprecierea.
settings-ratings-hold-to-remove = Ține apăsat pentru a retrage aprecierea

## Sound

settings-sound = Sunet
settings-volume-normalization = Normalizarea volumului
settings-logarithmic-volume = Volum logaritmic
settings-logarithmic-volume-desc = Reglează volumul în funcție de felul în care percepem intensitatea sunetului, ca să poți ajusta mai ușor nivelurile joase.
settings-volume-step = Pas de volum
settings-volume-step-desc = Cât se modifică volumul la fiecare pas al rotiței mouse-ului sau la apăsarea comenzilor de volum.
settings-fade-when-pausing = Estompare la pauză
settings-fade-when-pausing-desc = Volumul scade treptat când pui pauză și crește la reluare, în decurs de 0,2 secunde. Cu opțiunea dezactivată, redarea se oprește și pornește imediat.
settings-high-quality-audio = Sunet de înaltă calitate
settings-high-quality-audio-desc = 256 kbps în loc de 128 kbps pentru conturile YouTube Premium. Se aplică de la piesa următoare.
settings-output-device = Redă pe
settings-output-device-desc = Alege unde se redă muzica: în difuzoarele sau căștile computerului ori pe o boxă din rețea dacă ai activat „Caută boxe în rețea”. Cât timp dispozitivul ales lipsește, se folosește cel implicit din Windows.
settings-output-device-desc-system = Alege unde se redă muzica: în difuzoarele sau căștile computerului ori pe o boxă din rețea dacă ai activat „Caută boxe în rețea”. Cât timp dispozitivul ales lipsește, se folosește cel implicit al sistemului.
settings-pinned-devices = Dispozitive fixate
settings-pinned-devices-desc = Fixează două plăci de sunet ca să poți comuta redarea între ele de la tastatură. Alege combinația de taste în Setări > Comenzi rapide de la tastatură.
settings-pin-a = Dispozitivul A
settings-pin-b = Dispozitivul B
settings-pin-none = Niciun dispozitiv fixat
settings-this-computer = Acest computer
settings-on-your-network = În rețeaua ta
settings-playing-on = Se redă pe { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Redă pe: { $name }
settings-connecting-to = Se conectează la { $name }…
settings-couldnt-play-on = Redarea pe { $name } a eșuat. Se redă pe acest computer
settings-windows-default = Implicit în Windows
settings-system-default = Implicit în sistem
settings-not-connected = { $name } (neconectat)
settings-normalization-off-desc = Piesele se redau la volumul original. Modul Normal le aduce pe toate la același nivel, modul Tare la un nivel comun mai ridicat, iar modul Încet la un nivel comun mai scăzut.
settings-normalization-loud-desc = Piesele se redau la același nivel, mai ridicat, cu 3 dB peste Normal: volumul pieselor puternice scade mai puțin, iar al celor mai slabe crește cu până la 6 dB.
settings-normalization-normal-desc = Piesele se redau la același nivel. Volumul pieselor puternice scade ca pe YouTube Music, iar al celor mai slabe crește cu până la 6 dB.
settings-normalization-quiet-desc = Piesele se redau la același nivel mai scăzut. Volumul pieselor puternice scade mai mult, astfel încât rareori trebuie mărit cel al pieselor mai slabe.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = YouTube nu a furnizat date despre volumul acestei piese. Se redă la volumul original.
settings-normalization-song-level = Piesa este deja la nivelul dorit.
settings-normalization-song-up = Volumul piesei a crescut cu { $db } dB.
settings-normalization-song-down = Volumul piesei a scăzut cu { $db } dB.
settings-headphone-crossfeed = Crossfeed pentru căști
settings-headphone-crossfeed-desc = Trimite în fiecare cască puțin din basul canalului opus, ca și cum ai avea boxele în față. Astfel, sunetele concentrate într-o singură parte sunt mai ușor de ascultat.
settings-mono-audio = Sunet mono
settings-mono-audio-desc = Redă ambele canale în fiecare ureche. Util dacă folosești o singură cască sau auzi cu o singură ureche.
settings-balance = Balans
settings-balance-desc = Mută sunetul spre stânga sau spre dreapta. Volumul total rămâne constant pe măsură ce crește într-o parte și scade în cealaltă.
settings-centre = Centru

## Equalizer

settings-equalizer = Egalizator
settings-equalizer-desc = Reglează sunetul de la bas profund la înalte. Modificările afectează doar ce auzi tu. Descărcările și sunetul celorlalți participanți la sesiune rămân neschimbate.
settings-preset = Presetare
settings-custom = Personalizat
settings-equalizer-preset = Presetare egalizator
# The equalizer's presets.
settings-eq-flat = Neutru
settings-eq-bass-boost = Bas accentuat
settings-eq-treble-boost = Înalte accentuate
settings-eq-vocal = Voce
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Electronică
settings-eq-acoustic = Acustică
settings-eq-classical = Clasică
settings-eq-late-night = Noaptea târziu
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Egalizator benzi bas joase medii înalte frecvență
settings-prevent-clipping = Previne distorsiunile
settings-prevent-clipping-desc = Redu volumul general pentru a compensa amplificarea benzilor și a evita distorsiunile la piesele puternice.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Viteză și efecte
settings-playback-speed-desc = Redă piesele mai repede sau mai încet, în altă tonalitate, cu reverberație sau cu mai mult bas, folosind și butonul din bara de redare. Versurile rămân sincronizate. Setările se resetează la fiecare pornire a aplicației Aeri, cu excepția pieselor pe care i-ai spus să le memoreze.
settings-speed = Viteză
settings-podcast-speed = Viteză podcasturi
settings-podcast-speed-desc = Episoadele de podcast se redau în schimb la această viteză, care rămâne salvată la repornirea Aeri. Viteza din bara de redare o modifică în timp ce rulează un episod.
settings-keep-pitch = Păstrează tonalitatea
settings-keep-pitch-desc = Schimbă viteza fără a modifica înălțimea sunetului. Cu opțiunea dezactivată, înălțimea se schimbă odată cu viteza, ca pe un disc de vinil.
settings-transpose = Transpunere
settings-transpose-desc = Ridică sau coboară tonalitatea în semitonuri, la aceeași viteză. 12 semitonuri formează o octavă.
settings-reverb = Reverberație
settings-reverb-desc = Piesele sună ca într-o cameră sau într-o sală. Doar tu auzi efectul. Descărcările rămân neschimbate.
settings-reverb-room-size = Dimensiunea încăperii
settings-reverb-room = Cameră
settings-reverb-hall = Sală
settings-reverb-big-hall = Sală mare
settings-bass-desc = Amplifică frecvențele joase în plus față de egalizator. Efectul se aplică doar la redare, fără a modifica fișierele descărcate.
settings-playback-speed-jam-note = În timpul unei sesiuni se revine la redarea normală, ca toată lumea să audă aceeași piesă.
settings-playback-speed-phone-note = Muzica se redă pe telefon la viteza setată pe acesta, fără aceste efecte. Efectele se aplică din nou când redarea revine pe computer.
settings-remembered-songs = Piese memorate
settings-remembered-eq = Egalizator: { $preset }
settings-remembered-forget = Uită
settings-remembered-forget-all = Uită tot
settings-remembered-count =
    { RO_PLURAL($count) ->
        [one] { $count } piesă
        [few] { $count } piese
       *[other] { $count } de piese
    }
settings-sources = Surse
settings-sources-empty = Adaugă propria sursă audio. Piesele disponibile acolo se vor reda din acea sursă. Aeri nu oferă surse.
settings-sources-note = Sursele sunt verificate în această ordine, înainte de YouTube Music. Modificările se aplică de la următoarea piesă.
settings-sources-downloads = Descarcă din surse
settings-sources-downloads-desc = Piesele se descarcă din sursele tale dacă sunt disponibile acolo. Se păstrează fișierul original, cu excepția cazului în care ai ales formatul MP3. Fișierele audio fără pierderi pot ocupa de cel puțin zece ori mai mult spațiu, inclusiv la descărcările automate.
settings-source-address = Adresa sursei
settings-source-add = Adaugă
settings-source-kept-note = Adresa se păstrează în Managerul de acreditări Windows sau, dacă acesta nu poate fi folosit, într-un fișier pe care doar tu îl poți citi.
settings-source-kept-note-system = Adresa se păstrează în depozitul de chei al sistemului sau, dacă acesta nu poate fi folosit, într-un fișier pe care doar tu îl poți citi.
settings-source-added = S-a adăugat sursa { $name } ({ $host }).
settings-source-bad-address = Adresa nu este validă pentru o sursă audio.
settings-source-insecure = Folosește o adresă care începe cu https://. Adresele care încep cu http:// funcționează doar pe acest computer sau în rețeaua de acasă.
settings-source-unreachable = Nu s-a putut stabili conexiunea la această adresă. Este posibil ca sursa să fie indisponibilă sau ca rețeaua ori furnizorul de internet să blocheze conexiunea.
settings-source-not-a-source = Răspunsul primit de la această adresă nu corespunde unei surse audio.
settings-source-no-search = Sursa nu poate căuta piese, așa că nu poate fi folosită.
settings-source-declined = Sursa nu acceptă cereri de la Aeri.
settings-source-already-added = Această sursă este deja în listă.
settings-source-save-failed = Nu s-au putut salva sursele: { $error }
settings-source-answered = Această sursă a răspuns.

## Music videos

settings-music-videos = Videoclipuri muzicale
settings-songs-not-videos = Redă piesele în locul videoclipurilor
settings-songs-not-videos-desc = Pentru videoclipurile oficiale, redă versiunea de pe album când este disponibilă pe YouTube Music, fără introduceri, scenete sau modificări specifice videoclipului. Listele își păstrează conținutul original.
settings-show-music-videos = Arată videoclipurile muzicale
settings-show-music-videos-desc = Videoclipurile se redau cu imagine și sunet propriu, fără versuri. Când opțiunea e dezactivată și se redau piesele în locul lor, comutatorul Piesă/Videoclip apare pe ecranul de redare doar pentru videoclipuri.
settings-video-quality = Calitate video
settings-video-quality-desc = Redă videoclipurile la rezoluția aleasă sau la cea mai apropiată rezoluție inferioară disponibilă. Redarea la 1080p necesită de aproximativ trei ori mai multe resurse decât la 720p și poate sacada pe computere mai lente.
settings-ambient-light = Lumină ambientală
settings-ambient-light-desc = Culorile videoclipului luminează zona din jurul lui pe ecranul de redare.
settings-animated-covers = Coperte animate
settings-animated-covers-desc = Pe ecranul de redare, unele coperte sunt animate dacă Apple Music oferă un clip. Căutarea trimite către Apple Music titlul și artistul fiecărei piese.
settings-hide-videos-in-search = Ascunde videoclipurile din căutări
settings-hide-videos-in-search-desc = Arată doar piese, albume, artiști și playlisturi în rezultatele căutării.
settings-home-music-videos = Arată videoclipuri muzicale pe pagina principală
settings-home-music-videos-desc = Include videoclipurile și secțiunile cu videoclipuri muzicale pe pagina principală.
settings-widescreen-home-videos = Miniaturi panoramice pe pagina principală
settings-widescreen-home-videos-desc = Pe pagina principală, miniaturile videoclipurilor muzicale apar în format 16:9 în loc de format pătrat.
settings-skip-non-music-parts = Omite secvențele fără muzică
settings-skip-non-music-parts-desc = Sari peste dialoguri, scenete și reclame din videoclipuri, conform marcajelor comunității SponsorBlock. Piesele de pe albume nu au astfel de marcaje.

## Lyrics

settings-romanization = Transliterare în alfabetul latin
settings-romanization-desc = Transcrie cu litere latine versurile scrise cu caractere japoneze, coreene, chinezești, chirilice sau din alte sisteme de scriere. Păstrează sincronizarea oferită de sursă.
settings-skip-romanization = Nu translitera aceste limbi
settings-skip-romanization-desc = Păstrează scrierea originală pentru aceste limbi, chiar și când sursa versurilor nu indică una. Traducerea rămâne disponibilă.
settings-roman-only = Doar versuri transliterate
settings-roman-only-desc = Afișează fiecare vers în alfabetul latin. Dacă transliterarea lipsește, păstrează versul original.
settings-translation = Traducere
settings-translation-desc = Versurile sunt traduse de Unison sau, dacă nu este posibil, de Google. Dacă versurile includ deja o traducere, se folosește aceasta.
settings-translate-into = Tradu în
settings-translate-fallback = Limbă de traducere de rezervă
settings-translate-fallback-desc = Folosită când versurile piesei sunt deja în limba principală de traducere.
settings-translate-fallback-none = Niciuna
settings-skip-translation = Nu traduce din aceste limbi
settings-skip-translation-desc = Păstrează versurile originale în aceste limbi. Transliterarea rămâne disponibilă.
settings-lyrics-look = Stilul versurilor
settings-lyrics-look-desc = Versurile altei teme instalate, în timp ce restul aplicației o păstrează pe a ta.
settings-text-size = Dimensiunea textului
settings-text-size-desc = Mărește sau micșorează versurile în raport cu dimensiunea stabilită de temă.
settings-larger = Mai mare
settings-smaller = Mai mic
settings-line-weight = Grosimea textului
settings-line-weight-desc = Alege cât de îngroșate să fie versurile, în locul valorii stabilite de temă.
settings-theme-default = Ca în temă
settings-lyrics-font = Fontul versurilor
settings-lyrics-font-desc = Se aplică doar versurilor. Transliterarea și traducerea păstrează fontul aplicației.
settings-lyrics-font-app = Fontul aplicației
settings-weight-light = Subțire
settings-weight-regular = Normal
settings-weight-medium = Mediu
settings-weight-semibold = Semialdin
settings-weight-bold = Aldin
settings-weight-extra-bold = Foarte gros
settings-translation-size = Dimensiunea traducerii
settings-translation-size-desc = Mărește sau micșorează traducerea și transliterarea afișate lângă versuri. 100% corespunde dimensiunii din temă.
settings-quick-line-changes = Schimbare rapidă a versurilor
settings-quick-line-changes-desc = Următorul vers ajunge rapid la locul lui, ca în Better Lyrics. Dacă dezactivezi opțiunea, fiecare temă își păstrează ritmul propriu.
settings-lyrics-full-frame-rate = Versuri la rata de reîmprospătare a ecranului
settings-lyrics-full-frame-rate-desc = Animația versurilor sincronizate folosește rata ecranului, de exemplu 144 fps pe un monitor de 144 Hz în loc de 60 fps. Mișcarea e mai fluidă pe ecranele rapide, dar solicită mai mult procesorul și placa video.

## Lyrics timing

settings-lyrics-timing = Sincronizarea versurilor
settings-timing-offset = Decalaj
settings-timing-offset-desc = Afișează toate versurile mai târziu (+) sau mai devreme (−).
settings-word-synced-trim = Ajustare pentru sincronizarea pe cuvinte
settings-word-synced-trim-desc = Decalaj suplimentar pentru versurile sincronizate pe silabe sau cuvinte.
settings-line-synced-trim = Ajustare pentru sincronizarea pe versuri
settings-line-synced-trim-desc = Decalaj suplimentar pentru versurile sincronizate rând cu rând.
settings-later = Mai târziu
settings-earlier = Mai devreme

## Lyrics sources

settings-netease-source-desc = Caută piesa pe NetEase Cloud Music după titlu, artist și durată. O sursă bună pentru piese chinezești, care oferă adesea traduceri în chineză și transliterări.
settings-lyrics-sources = Surse de versuri
settings-lyrics-sources-note = Sursele sunt încercate în această ordine. Dezactivează o sursă pentru a o omite. Din meniul ⋯ al ecranului de redare poți alege altă sursă pentru o singură piesă.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) și KuGou (Legato) funcționează doar în versiunile oficiale Aeri. Celelalte surse funcționează și aici.
settings-lower = Mai jos
settings-higher = Mai sus

## Appearance

settings-mode-desc-windows = Pagini deschise sau închise la culoare în orice temă. Opțiunea Sistem urmează modul aplicațiilor din Windows. Ecranul de redare rămâne întunecat, cu coperta albumului în fundal.
settings-mode-desc = Pagini deschise sau închise la culoare în orice temă. Opțiunea Sistem urmează setarea sistemului. Ecranul de redare rămâne întunecat, cu coperta albumului în fundal.
settings-mode = Mod
settings-accent-desc-file = Folosește culorile din theme.conf pentru accent, text și, opțional, fundal. Modificările se aplică la câteva secunde după salvare. Fișierul poate fi generat și cu wallust sau pywal.
settings-accent-desc-windows = Culoarea temei, culoarea de accent din Windows, o culoare dintr-un fișier sau una aleasă de tine.
settings-accent-desc = Culoarea temei, o culoare dintr-un fișier sau una aleasă de tine.
settings-accent-colour = Culoare de accent
settings-edit-file = Editează fișierul
settings-custom-accent-colour = Culoare de accent personalizată
settings-accent-coloured-controls = Comenzi în culoarea de accent
settings-accent-coloured-controls-desc = Butonul de redare și glisorul de volum folosesc culoarea de accent, la fel ca bara de progres.
settings-always-show-seek-knob = Arată mereu cursorul de redare
settings-always-show-seek-knob-desc = În temele care îl includ, cursorul de pe bara de progres rămâne vizibil și când nu treci cu mouse-ul peste el.
settings-waveform-seek-bar = Bară de progres cu forma de undă
settings-waveform-seek-bar-desc = Vezi cum variază volumul piesei pe bara de progres din ecranul de redare. În restul aplicației, treci cu cursorul peste bară. Forma de undă apare după descărcarea piesei.
settings-quality-badge = Calitatea lângă numele piesei
settings-quality-badge-desc = Afișează insigna de calitate audio lângă titlul piesei în locul antetului din În redare.
settings-centered-search-bar = Bară de căutare centrată
settings-centered-search-bar-desc = Mută câmpul de căutare de lângă butoanele de navigare în mijlocul barei de sus.
settings-artist-column = Coloană pentru artiști în listele de piese
settings-artist-column-desc = În listele de piese suficient de late, artiștii apar într-o coloană separată în loc să apară sub titlu.
settings-playlist-track-numbers = Numere de ordine în playlisturi
settings-playlist-track-numbers-desc = Afișează numărul de poziție al fiecărei piese la stânga copertei în playlisturi.
settings-hide-covers = Ascunde coperțile
settings-hide-covers-desc = Lasă fiecare copertă ca o dală neutră și nu descarcă imagini, astfel încât fundalul și culorile de accent să vină din temă, nu din piesă.
settings-animated-background = Fundal animat
settings-animated-background-desc = Coperta albumului se mișcă lent în fundal în temele cu fundal animat.
settings-background-speed = Viteza fundalului
settings-background-speed-desc = Cât de repede se mișcă fundalul în temele cu fundal animat. 100% corespunde vitezei din temă.
settings-faster = Mai repede
settings-slower = Mai încet
settings-background-brightness = Luminozitatea fundalului
settings-background-brightness-desc = Luminează sau întunecă imaginea copertei din fundalul paginilor și al ecranului de redare. 100% corespunde luminozității din temă.
settings-brighter = Mai luminos
settings-darker = Mai întunecat
settings-animation-speed = Viteza animațiilor
settings-animation-speed-desc = Cât de repede se mișcă și apar paginile, meniurile și panourile. Versurile rămân sincronizate cu piesa. 100% corespunde vitezei din temă.
settings-high-refresh = Rată de reîmprospătare ridicată
settings-high-refresh-desc = Redarea și animațiile urmează rata de reîmprospătare a ecranului, de exemplu 120 de cadre pe secundă. Consumul de energie crește cât timp fereastra este vizibilă.
settings-smooth-scrolling = Derulare lină
settings-smooth-scrolling-desc = Netezește derularea cu rotița mouse-ului. Dacă dezactivezi opțiunea, fiecare pas se aplică instantaneu. Derularea pe touchpad nu se schimbă.
settings-always-show-scrollbars = Afișează mereu barele de derulare
settings-always-show-scrollbars-desc = Afișează barele de derulare chiar și în temele care le ascund.
settings-compact-collection-actions = Acțiuni compacte în antetul playlistului
settings-compact-collection-actions-desc = Folosește butoane cu pictogramă pentru Bibliotecă și Descarcă, mută Selectează și Radio în meniul suplimentar și pune căutarea și Sortează pe un rând separat deasupra pieselor.
settings-rubber-band-scrolling = Derulare elastică
settings-rubber-band-scrolling-desc = Pagina trece puțin de marginea de sus sau de jos și revine. Dacă dezactivezi opțiunea, se oprește la margine.
settings-flat-background = Fundal uniform
settings-flat-background-desc = O singură culoare pe fundalul paginilor și al ecranului de redare, fără copertă sau degradeu.
settings-flat-background-colour = Culoare de fundal
settings-frosted-glass = Sticlă mată
settings-frosted-glass-desc = Meniurile și barele plutitoare estompează fundalul în temele compatibile. Dacă dezactivezi opțiunea, devin puțin mai opace.
settings-np-playlist = Link către playlist pe ecranul de redare
settings-np-playlist-desc = Când secțiunea „Urmează” este ascunsă, afișează playlistul în antet. Apasă pe numele lui pentru a găsi piesa curentă.
settings-up-next-beside-lyrics = Lista de redare lângă versuri
settings-up-next-beside-lyrics-desc = Pe ecranul de redare, poți activa simultan versurile și lista de redare folosind butoanele lor sau tastele L și Q. Lista apare lângă versuri dacă fereastra este suficient de lată și tema afișează coperta lângă versuri.
settings-np-look = Aspectul În redare
settings-np-look-desc = Modul în care În redare afișează piesa. Și punctele de sub copertă îl schimbă.
settings-np-rest = Estompează controalele
settings-np-rest-desc = În În redare, butoanele, bara de redare și cursorul se estompează cât timp muzica rulează și nu miști nimic. Mișcă mouse-ul ca să le aduci înapoi.
settings-lyrics-hide-bar = Ascunde bara de redare la versuri
settings-lyrics-hide-bar-desc = În În redare, bara se retrage cât timp sunt afișate versurile. Du cursorul în partea de jos a ferestrei ca să o aduci înapoi.
settings-lyrics-hide-title = Ascunde titlul și artistul la versuri
settings-lyrics-hide-title-desc = În În redare, coperta apare singură cât timp sunt afișate versurile.
settings-classic-title-bar = Bară de titlu clasică
settings-classic-title-bar-desc = Butoane de fereastră pătrate în dreapta sus, fără decupaj. Butoanele ecranului de redare și cel al contului stau lângă ele.
settings-pulse-with-the-music = Pulsează în ritmul muzicii
settings-pulse-with-the-music-desc = Fundalul se dilată în ritmul muzicii în temele cu fundal animat.
settings-visualizer = Vizualizator
settings-visualizer-desc = În partea de jos a ecranului de redare apar bare în culoarea de accent care se mișcă în ritmul muzicii.
settings-dim-bright-covers = Estompează copertele luminoase
settings-dim-bright-covers-desc = Întunecă fundalul când coperta este luminoasă, ca să poți citi ușor versurile și titlurile. Copertele întunecate rămân neschimbate.
settings-font = Font
settings-font-desc = Pentru toată aplicația, inclusiv versurile. Poți folosi orice font instalat pe computer, de exemplu unul creat pentru limba ta.
settings-themes = Teme
settings-themes-included-note = Fiecare temă restilizează fundalul, versurile, coperta, bara de redare și restul aplicației, iar toate setările de mai sus funcționează în fiecare dintre ele. Aeri include aceste două teme și poți instala mai multe mai jos.
settings-zoom = Zoom
settings-zoom-desc = Mărește sau micșorează întreaga interfață. Poți folosi și Ctrl + plus sau Ctrl + minus. Ctrl + 0 revine la 100%.
settings-window-material-desc = Folosește materialul din Windows 11 în locul fundalului temei.
settings-window-material-desc-needs-opengl = Folosește materialul din Windows 11 în fundalul paginilor. Necesită OpenGL și nu funcționează cu Vulkan.
settings-window-material = Materialul ferestrei
settings-window-material-restart-desc = Noul material se aplică la următoarea pornire.
settings-themes-font = Fontul temei
settings-installed-on-this-pc = Instalate pe acest computer
settings-looking-for-fonts = Se caută fonturi…

## Mini player

settings-pill-mini-player-desc = Experimental. O bară compactă în formă de capsulă care afișează comenzile când treci cu mouse-ul peste ea. Dă dublu clic pentru a deschide fereastra completă.
settings-pill-mini-player-desc-needs-opengl = Experimental. O bară compactă în formă de capsulă care afișează comenzile când treci cu mouse-ul peste ea. Necesită OpenGL și nu funcționează cu Vulkan.
settings-mini-player = Miniplayer
settings-auto-mini-player = Activează miniplayerul când fereastra devine inactivă
settings-auto-mini-player-desc = Când treci la altă aplicație, fereastra devine miniplayer. Când revii la Aeri, se restabilește fereastra completă. Un clic pe miniplayer îl păstrează deschis.
settings-pill-mini-player = Miniplayer în formă de capsulă
settings-mini-autohide = Ascunde automat comenzile
settings-mini-scroll-action = Acțiune la derulare
settings-mini-scroll-action-desc = Alege ce se întâmplă când derulezi deasupra miniplayerului.
settings-mini-scroll-volume = Volum
settings-mini-scroll-seek = Derulare în piesă
settings-mini-swipe = Glisare în colț
settings-mini-autohide-desc = În modul versuri, bara de sus și comenzile de redare se retrag. Rămân doar versurile. Comenzile reapar când treci cu mouse-ul peste miniplayer.
settings-mini-next-line = Afișează versul următor
settings-mini-next-line-desc = Dacă încap ambele versuri, următorul apare sub cel curent într-o nuanță mai estompată.
settings-mini-translation = Afișează traducerea versurilor
settings-mini-translation-desc = Dacă ai activat traducerea în secțiunea Versuri, aceasta apare sub fiecare vers pe card sau în locul lui în capsulă.
settings-mini-pill-extended = Păstrează capsula extinsă în modul versuri
settings-mini-pill-extended-desc = Când afișează versuri, miniplayerul rămâne la lățimea maximă pentru a lăsa mai mult loc textului. Comenzile apar când treci cu mouse-ul peste el.
settings-mini-pill-snap = Fixează la loc după tragere
settings-mini-pill-snap-desc = O pastilă eliberată lângă un colț al ecranului, sau lângă mijlocul marginii de sus ori de jos, alunecă în acel loc. Eliberată oriunde altundeva, rămâne unde ai pus-o.
settings-mini-cover-bg = Copertă ca fundal
settings-mini-cover-bg-desc = Coperta piesei umple miniplayerul și apare estompată în spatele versurilor și comenzilor.
settings-mini-cover-blur = Gradul de estompare a copertei
settings-mini-cover-opacity = Opacitatea copertei
settings-mini-pill-opacity = Opacitatea capsulei
settings-mini-pill-opacity-desc = Cât de opac este fundalul capsulei și al cardului fără copertă. Textul, coperta și butoanele rămân opace.
settings-mini-scale = Scara miniplayerului
settings-mini-scale-desc = Dimensiunea textului, copertei și controalelor miniplayerului, independentă de zoomul ferestrei principale. Ctrl + plus / minus / 0 o ajustează și când miniplayerul este deschis.
settings-keep-on-top = Mereu deasupra
settings-keep-on-top-desc = Miniplayerul rămâne deasupra celorlalte ferestre.
settings-mini-all-spaces = Arată pe toate desktopurile
settings-mini-all-spaces-desc = Dezactivează opțiunea pentru a păstra miniplayerul fixat pe un singur desktop.
settings-pill-mini-player-restart-desc = Stilul miniplayerului se schimbă la următoarea pornire.
settings-keep-on-top-wayland = Mereu deasupra pe Wayland
settings-keep-on-top-wayland-desc = Wayland nu permite aplicațiilor să își păstreze fereastra deasupra celorlalte, așa că aplicația pornește prin XWayland. Acolo derularea pe touchpad nu are inerție, iar textul poate părea mai neclar la scalare fracționară.
settings-keep-on-top-wayland-restart-desc = Fereastra se schimbă la următoarea pornire.

## App icon

settings-app-icon-note-linux = Schimbă pictograma din meniul de aplicații, din fereastră și din zona de notificare
settings-app-icon-note = Schimbă pictograma din fereastră, bara de activități, zona de notificare și meniul Start
settings-app-icon-note-desktop = Comanda rapidă de pe desktop a fost instalată pentru toți utilizatorii, așa că păstrează pictograma cu care a fost instalată
settings-app-icon = Pictograma aplicației
settings-preview = Previzualizare
settings-preview-desc = Cum arată în bara de activități și în zona de notificare.
settings-app-icon-named = Pictograma aplicației: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Clasică
settings-app-icon-smile-ring = Inel zâmbitor
settings-app-icon-rust-gear = Roată dințată Rust
settings-app-icon-waveform = Formă de undă
settings-app-icon-record = Disc de vinil
settings-app-icon-lit-line = Linie luminoasă
settings-app-icon-duet = Duet
settings-app-icon-warp = Distorsiune

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Permite unui plugin Stream Deck sau unei alte aplicații de pe acest computer să controleze redarea și să afișeze versurile.
settings-stream-deck-playlists = Gestionează playlisturi
settings-stream-deck-playlists-desc = Permite unui plugin Stream Deck sau altui controler să îți listeze playlisturile și să adauge piese în ele.
settings-link-phone = Aeri pe telefon
settings-link = Aeri Link
settings-link-desc = Redă muzică pe computer sau pe un telefon asociat. Poți controla redarea de pe oricare dintre ele, iar cele două dispozitive rămân sincronizate în rețeaua de acasă.
settings-link-pair = Asociază un telefon
settings-link-pair-desc = Obține un cod pe care să-l introduci pe telefon. Ambele dispozitive trebuie să fie în aceeași rețea.
settings-link-show-code = Arată codul
settings-link-paired = Telefon asociat: { $name }.
settings-link-here-now = Conectat acum
settings-link-here-moment = Ultima conexiune a fost acum câteva clipe
settings-link-here-minutes =
    { $count ->
        [one] Ultima conexiune a fost acum un minut
        [few] Ultima conexiune a fost acum { $count } minute
       *[other] Ultima conexiune a fost acum { $count } de minute
    }
settings-link-here-hours =
    { $count ->
        [one] Ultima conexiune a fost acum o oră
        [few] Ultima conexiune a fost acum { $count } ore
       *[other] Ultima conexiune a fost acum { $count } de ore
    }
settings-link-here-days =
    { $count ->
        [one] Ultima conexiune a fost acum o zi
        [few] Ultima conexiune a fost acum { $count } zile
       *[other] Ultima conexiune a fost acum { $count } de zile
    }
settings-link-forget = Elimină asocierea
settings-link-not-forgotten = Asocierea cu { $name } nu a putut fi eliminată definitiv. Va reapărea la următoarea pornire a aplicației Aeri.
settings-link-your-phone = Telefonul tău
settings-link-open-there = Deschide Aeri pe telefon pentru a te conecta
settings-link-reconnecting = Se restabilește conexiunea…
settings-link-reconnecting-to = Se restabilește conexiunea cu { $name }…
settings-link-not-moved = Nu s-a putut transfera redarea pe { $name }
settings-link-not-back = Nu s-a putut readuce redarea de pe { $name } pe acest computer
settings-link-cant-play = { $name } nu poate reda fișiere de pe acest computer
settings-link-their-song = O piesă de pe { $name }
settings-link-share-sources = Partajează sursele mele cu { $name }
settings-link-share-sources-desc = Trimite către { $name }, prin conexiunea criptată, adresele surselor tale, inclusiv cheile pe care le conțin.
settings-link-share-sources-left-out =
    { $count ->
        [one] O sursă locală de pe acest computer nu va fi trimisă.
        [few] { $count } surse locale de pe acest computer nu vor fi trimise.
       *[other] { $count } de surse locale de pe acest computer nu vor fi trimise.
    }
settings-link-sources-added =
    { $count ->
        [one] S-a adăugat o sursă de pe { $name }. Este activă, dar nu este folosită pentru descărcări.
        [few] S-au adăugat { $count } surse de pe { $name }. Sunt active, dar nu sunt folosite pentru descărcări.
       *[other] S-au adăugat { $count } de surse de pe { $name }. Sunt active, dar nu sunt folosite pentru descărcări.
    }
settings-link-share-plays = Partajează istoricul meu de ascultare cu { $name }
settings-link-share-plays-desc = Trimite redările din istoricul tău către { $name } și le preia pe ale lui prin conexiunea criptată. Rămâne dezactivat până îl pornești aici și pe { $name }, deoarece un istoric combinat este greu de separat din nou.
settings-link-sync = Sincronizează acum
settings-link-sync-desc = Trimite telefoanelor ce s-a schimbat aici și cere ce s-a schimbat acolo acum, fără a aștepta.
settings-link-sync-done = Tot ce se sincronizează a fost verificat și trimis telefoanelor.
settings-lastfm-connected = Piesele ascultate se înregistrează pe profilul { $name }.
settings-lastfm-allow = Autorizează Aeri pe pagina Last.fm deschisă în browser.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Autorizarea Last.fm nu s-a încheiat la timp
settings-lastfm-desc = Înregistrează piesele ascultate pe profilul tău Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm nu este disponibil în această versiune Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm te-a deconectat. Reconectează-te din Setări pentru a continua înregistrarea pieselor ascultate.
settings-disconnect = Deconectează
settings-connect = Conectează
settings-listenbrainz-connected = Piesele ascultate se trimit către profilul { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Piesele ascultate se trimit către profilul { $name } de pe { $server }.
settings-listenbrainz-desc = Trimite piesele ascultate către profilul tău ListenBrainz.
settings-user-token = Token de utilizator
settings-listenbrainz-token-hint = Lipește tokenul tău de utilizator ListenBrainz
settings-listenbrainz-token-link = Obține tokenul de pe listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = lipește mai întâi tokenul de utilizator
settings-listenbrainz-token-refused = ListenBrainz nu a acceptat tokenul
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Lasă câmpul gol pentru ListenBrainz sau lipește adresa API a altui server
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = introdu o adresă web pentru server, de exemplu https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = răspunsul serverului nu corespunde API-ului ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Sistem ({ $language })
settings-language = Limbă
settings-language-desc = Limba interfeței. Titlurile pieselor, numele și secțiunile YouTube Music folosesc limba aleasă mai jos pentru informațiile despre piese.
settings-language-restart-desc = Limba aplicației se schimbă la următoarea pornire.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informații despre piese
settings-song-info-language = Limba informațiilor despre piese
settings-song-info-language-desc = Limba în care apar titlurile pieselor, numele artiștilor și albumelor și secțiunile YouTube Music, când sunt disponibile în limba aleasă.
settings-song-info-country = Țara pentru informațiile despre piese
settings-song-info-country-desc = Țara pentru care se afișează clasamentele și recomandările.

## Sharing: what Copy link and Share hand out.

settings-sharing = Distribuire
settings-youtube-links = Copiază ca linkuri YouTube
settings-youtube-links-desc = Linkurile copiate și distribuite duc la youtube.com în loc de music.youtube.com.
settings-hidden-home = Secțiuni ascunse pe pagina principală
settings-hidden-home-none = Nu ai ascuns nimic. Pentru a ascunde o secțiune de pe pagina principală, folosește meniul ⋮ de lângă titlu.
settings-hidden-home-show = Arată

## Window

settings-window = Fereastră
settings-window-on-top = Păstrează fereastra deasupra celorlalte
settings-window-on-top-desc = Fereastra principală rămâne deasupra celorlalte ferestre. Miniplayerul are o setare separată.
settings-open-on = Pagina de pornire
settings-open-on-desc = Pagina care se deschide la pornire. Filele bibliotecii, cu excepția descărcărilor, necesită conectare. Dacă nu te-ai conectat, se deschide pagina principală.
settings-home = Acasă
settings-close-to-tray-desc-linux = Păstrează o pictogramă în zona de notificare. Un clic pe × ascunde fereastra acolo și muzica continuă. Dă clic pe pictogramă pentru a afișa sau a ascunde fereastra, ori folosește meniul pentru a o afișa, a o ascunde ori a închide aplicația. Pe unele desktopuri, cum ar fi GNOME, un clic deschide meniul. Rotița mouse-ului peste pictogramă modifică volumul, acolo unde mediul desktop transmite acest eveniment. Un clic pe piesă în comenzile multimedia ale sistemului readuce fereastra, iar Ctrl+Q închide aplicația.
settings-close-to-tray-desc-macos = Păstrează o pictogramă în bara de meniu. Un clic pe × ascunde fereastra acolo și muzica continuă. Dă clic pe pictogramă pentru a afișa sau a ascunde fereastra ori clic dreapta pentru a o ascunde, a o afișa ori a închide aplicația. Derularea pe pictogramă schimbă volumul.
settings-close-to-tray-desc = Păstrează o pictogramă în zona de notificare. Un clic pe × ascunde fereastra acolo și muzica continuă. Dă clic pe pictogramă pentru a afișa sau a ascunde fereastra ori clic dreapta pentru a o ascunde, a o afișa ori a închide aplicația.
settings-close-to-tray = Închide în zona de notificare
settings-autostart = Pornește la conectare
settings-autostart-desc = Pornește aplicația când te conectezi la computer. Opțiunea „În zona de notificare” activează și „Închide în zona de notificare”.
settings-autostart-off = Dezactivat
settings-autostart-window = Într-o fereastră
settings-autostart-minimized = Minimizat
settings-autostart-tray = În zona de notificare
settings-autostart-failed = Nu s-a putut modifica pornirea automată: { $error }
settings-tray-click-plays = Clic pe pictograma din zona de notificare pentru redare sau pauză
settings-tray-click-plays-desc = Un clic pe pictogramă pornește sau întrerupe redarea după o scurtă întârziere, în loc să afișeze sau să ascundă fereastra. Un dublu clic afișează sau ascunde fereastra, la fel ca un singur clic când nu e nimic de redat.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Acest desktop nu are o zonă de notificare pentru pictogramă. Pe GNOME, extensia AppIndicator adaugă una.
settings-song-notifications-desc = Când începe o piesă nouă și fereastra este minimizată, în zona de notificare sau în spatele altor ferestre, arată o notificare cu titlul, artistul și coperta.
settings-song-notifications-unavailable = Necesită instalarea aplicației. Windows afișează notificări doar pentru aplicațiile din meniul Start.
settings-song-notifications = Notificări despre piese
settings-media-controls = Comenzi multimedia
settings-media-controls-desc = Arată piesa în comenzile multimedia ale sistemului, de exemplu în panoul afișat de Windows la apăsarea tastelor multimedia și de volum. Dacă dezactivezi opțiunea, tastele multimedia nu mai controlează aplicația.
settings-close-to-tray-restart-desc = Pe Wayland, ascunderea în zona de notificare și restabilirea ferestrei sunt disponibile după repornire. Până atunci, × minimizează fereastra.
settings-title-bar = Bară de titlu
settings-title-bar-desc = Alege cine desenează bara de titlu și butoanele ferestrei. Modul Automat le folosește pe cele din Aeri când mediul desktop nu le oferă (GNOME pe Wayland).
settings-title-bar-restart-desc = Bara de titlu se schimbă la următoarea pornire.
settings-collapse-sidebar = Restrânge bara laterală
settings-collapse-sidebar-desc = Arată doar pictogramele în bara laterală pentru ferestre înguste. Butonul de meniu de sus face același lucru.
settings-draw-with = Redă interfața cu { $api }
settings-renderer-restart-desc = Aplicația folosește noul motor grafic de la următoarea pornire.
settings-disable-rtss = Dezactivează suprapunerea RTSS
settings-disable-rtss-desc = Cere aplicației RivaTuner Statistics Server să nu afișeze numărul de cadre pe secundă și informațiile hardware peste această fereastră.
settings-settings-file = Fișier de setări
settings-settings-file-desc = Salvează preferințele într-un fișier sau importă-le dintr-un fișier, de exemplu pe alt computer. Fișierul nu include datele de conectare, contul, setările ferestrei, dispozitivul audio sau dosarul de descărcări al acestui computer. Importul repornește aplicația.
settings-export-settings = Exportă…
settings-import-settings = Importă…
settings-export-settings-title = Exportă setările
settings-import-settings-title = Importă setările
settings-rtss-restart-desc = Setarea pentru suprapunerea RTSS se aplică la următoarea pornire.

## Downloads

settings-downloads = Descărcări
settings-downloads-note = Descarcă piese din meniul lor sau albume și playlisturi întregi de pe paginile lor. Piesele sunt salvate la cea mai bună calitate disponibilă pentru contul tău, cu coperta inclusă, și se redau din fișier chiar și offline.
settings-download-folder = Dosar de descărcări
settings-change = Schimbă
settings-open = Deschide
settings-download-liked = Descarcă piesele apreciate
settings-download-liked-desc = Piesele pe care le apreciezi se descarcă imediat. La activare și la fiecare pornire a aplicației se descarcă și piesele apreciate care lipsesc. Necesită conectare și aproximativ 4 MB per piesă.
settings-keep-downloaded-playlists = Sincronizează playlisturile descărcate
settings-keep-downloaded-playlists-desc = Descărcarea unui playlist activează și „Păstrează offline”, astfel încât piesele adăugate ulterior se descarcă și ele. Necesită conectare.
settings-kept-cleanup = Șterge piesele eliminate din playlisturile păstrate offline
settings-kept-cleanup-desc = Șterge fișierul unei piese când o elimini dintr-un playlist păstrat offline sau când îi retragi aprecierea și ai activat „Descarcă piesele apreciate”. Se păstrează piesele descărcate manual, cele din alte playlisturi păstrate offline și cele descărcate înainte de activarea opțiunii.
settings-folder-per-list = Creează câte un dosar pentru fiecare album și playlist
settings-folder-per-list-desc = Când descarci un album sau un playlist din pagina ori meniul său, piesele se salvează într-un dosar cu același nume. Piesele deja descărcate rămân unde sunt.
settings-folder-per-artist = Grupează albumele în dosare după artist
settings-folder-per-artist-desc = Dacă activezi opțiunea de mai sus, dosarul fiecărui album se salvează într-un dosar cu numele artistului. Playlisturile și albumele fără un artist comun tuturor pieselor rămân în dosarul de descărcări. Albumele deja descărcate rămân unde sunt.
settings-file-lyrics = Versuri în fișier
settings-file-lyrics-desc = Include în fișierele descărcate versurile afișate aici, pentru a le folosi în alte playere. Versurile sincronizate sunt salvate în format LRC.
settings-file-lyrics-synced = Sincronizate
settings-file-lyrics-plain = Doar text
settings-file-lyrics-off = Fără versuri
settings-file-format = Formatul fișierului
settings-file-format-desc = Pentru piesele descărcate de acum înainte. AAC funcționează aproape peste tot. Opus sună puțin mai bine la aceeași dimensiune, dar unele playere și dispozitive nu îl acceptă.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (convertit)
settings-file-format-mp3-desc = Pentru piesele descărcate de acum înainte. Formatul MP3 funcționează pe orice dispozitiv sau player. Din cauza conversiei din fluxul YouTube, sunetul este puțin mai slab decât în format AAC sau Opus, iar fișierele sunt mai mari.
settings-no-opus = Când o piesă nu e disponibilă în format Opus
settings-no-opus-desc = Unele piese sunt disponibile doar în format AAC.
settings-no-opus-aac = Salvează în format AAC
settings-no-opus-skip = Omite piesa
settings-opus-as-ogg = Salvează descărcările Opus ca .ogg
settings-opus-as-ogg-desc = Folosește extensia de fișier .ogg în loc de .opus pentru o compatibilitate mai bună cu alte playere. Nu are loc nicio conversie; sunetul, coperta, metadatele și versurile rămân identice.
settings-opus-as-ogg-prompt =
    { RO_PLURAL($count) ->
        [one] Redenumești și { $count } fișier .opus existent în .ogg?
        [few] Redenumești și cele { $count } fișiere .opus existente în .ogg?
       *[other] Redenumești și cele { $count } de fișiere .opus existente în .ogg?
    }
settings-opus-as-ogg-rename = Redenumește acum
settings-opus-as-ogg-keep = Păstrează ca .opus
settings-opus-as-ogg-renamed =
    { RO_PLURAL($count) ->
        [one] S-a redenumit { $count } fișier .opus în .ogg.
        [few] S-au redenumit { $count } fișiere .opus în .ogg.
       *[other] S-au redenumit { $count } de fișiere .opus în .ogg.
    }

## Network

settings-network = Rețea
settings-backup-stream = Flux de rezervă când se opresc piesele
settings-backup-stream-desc = Dacă te-ai conectat la cont și YouTube oprește o piesă pentru a verifica dacă ești robot (se poate întâmpla când folosești un VPN), redă piesa din fluxul care include și videoclipul. Consumă mai multe date.
settings-local-network = Caută boxe în rețea
settings-local-network-desc = Caută boxe AirPlay, Chromecast și DLNA (multe televizoare și monitoare inteligente sunt astfel de dispozitive) în rețeaua ta, ca muzica să poată fi redată pe ele. Este posibil ca firewallul să îți ceară o singură dată să permiți accesul aplicației.
settings-local-network-hint = Este posibil ca firewallul să îți ceară să permiți accesul aplicației
settings-airplay-searching = Se caută boxe…
settings-speakers-searching-more = Se caută alte boxe…
settings-speakers-none = Nu s-au găsit boxe
settings-backup-stream-prompt-title = Redare oprită
settings-backup-stream-prompt-body = YouTube a oprit piesa pentru a verifica dacă ești robot. Acest lucru se poate întâmpla când folosești un VPN. Poți reda piesa printr-un flux de rezervă care include și videoclipul, deci consumă mai multe date.
settings-backup-stream-prompt-enable = Activează și încearcă din nou
settings-backup-stream-prompt-settings = Setări
settings-backup-stream-prompt-dismiss = Nu acum
settings-proxy = Proxy
settings-proxy-use-system = Folosește setările Windows
settings-proxy-use-system-system = Folosește setările sistemului
settings-proxy-off = Fără proxy
settings-proxy-desc = Trimite printr-un proxy toate solicitările Aeri, inclusiv cele pentru piese, versuri, conectare și „Ascultați împreună”.
settings-proxy-windows-uses = Windows este configurat să folosească { $proxy }.
settings-proxy-windows-none = Windows nu are un proxy configurat, așa că Aeri se conectează direct.
settings-proxy-environment-sets = Variabilele de mediu indică { $proxy }.
settings-proxy-environment-none = Nici HTTPS_PROXY, nici ALL_PROXY nu sunt definite, așa că Aeri se conectează direct.
settings-windows-proxy = Proxy Windows
settings-system-proxy = Proxy de sistem
settings-proxy-address = Adresă proxy
settings-address = Adresă
settings-saved = Salvat
settings-save = Salvează
settings-proxy-password-note = Dacă adresa conține o parolă, aceasta se păstrează în Managerul de acreditări Windows.
settings-proxy-password-note-system = Dacă adresa conține o parolă, aceasta se păstrează în portcheiul sistemului sau, dacă acesta nu e disponibil, într-un fișier pe care doar tu îl poți citi.
settings-checking = Se verifică…
settings-proxy-test-desc = Verifică dacă YouTube Music răspunde cu setarea aleasă.
settings-test-connection = Testează conexiunea
settings-test = Testează
settings-test-working = Conexiunea funcționează. YouTube Music a răspuns în { $ms } ms.
settings-test-failed = Conectarea a eșuat: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = introdu o adresă proxy validă, de exemplu http://127.0.0.1:8080
settings-proxy-scheme = folosește o adresă care începe cu http:// sau socks5://
settings-proxy-no-host = adresa trebuie să includă o gazdă
settings-proxy-no-port = adresa trebuie să includă un port, de exemplu :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nu răspunde nimic la { $address }. Serverul proxy este pornit?
settings-proxy-timed-out = serverul proxy nu a răspuns la timp.
settings-proxy-sign-in-refused = serverul proxy nu a acceptat numele de utilizator sau parola.
settings-proxy-not-found = nu s-a putut găsi adresa serverului proxy.
settings-proxy-restart-desc = Noua setare proxy se aplică la următoarea pornire.

## Storage

settings-dns = DNS prin HTTPS
settings-dns-desc = Caută adresele serverelor prin HTTPS în loc să folosești DNS-ul sistemului. Setarea nu se aplică atunci când folosești un proxy.
settings-dns-desc-macos = Caută adresele serverelor prin HTTPS în loc să folosești DNS-ul sistemului. Setarea nu se aplică atunci când folosești un proxy. Pe macOS, ferestrele de conectare folosesc în continuare DNS-ul sistemului.
settings-dns-system = Folosește DNS-ul sistemului
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = Adresă URL pentru DNS prin HTTPS
settings-dns-custom-note = Orice adresă de server DNS prin HTTPS (https://) conformă cu RFC 8484.
settings-dns-not-an-address = adresa nu este validă pentru DNS prin HTTPS. Exemplu: https://1.1.1.1/dns-query
settings-dns-scheme = folosește o adresă care începe cu https://
settings-dns-no-host = adresa trebuie să includă o gazdă
settings-dns-restart-desc = Noua setare DNS se aplică de la următoarea pornire.
settings-cache-cleared = Memoria cache a fost golită. Spațiu eliberat: { $size }
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Mai puțin de 1 MB
settings-storage = Stocare
settings-clearing = Se golește…
settings-measuring = Se calculează…
settings-cache = Memorie cache
settings-clear-cache = Golește memoria cache
settings-audio-cache = Păstrează pe disc piesele redate
settings-audio-cache-desc = Piesele redate rămân în memoria cache ca să nu fie descărcate din nou când le reasculți. Piesele descărcate au în continuare prioritate. Dacă dezactivezi opțiunea, piesele rămân pe disc până când golești memoria cache.
settings-audio-cache-limit = Spațiu pentru piesele redate
settings-audio-cache-used = Spațiu utilizat: { $used } din { $limit }
settings-history = Păstrează istoricul de ascultare
settings-history-desc = Notează ce redai și cât asculți pentru statisticile tale. Rămâne pe acest computer, cu excepția cazului în care îl partajezi cu un telefon prin Aeri Link. Dezactivat, nu se mai notează nimic nou.
settings-history-data = Istoric de ascultare
settings-clear-history = Golește istoricul
settings-export-history = Exportă istoricul
settings-history-cleared = Istoricul de ascultare a fost golit
# { $count } is how many plays were written to the file.
settings-history-exported = { RO_PLURAL($count) ->
    [one] S-a exportat { $count } redare
    [few] S-au exportat { $count } redări
   *[other] S-au exportat { $count } de redări
    }

## Keyboard shortcuts

settings-play-pause = Redare / pauză
settings-space = Spațiu
settings-next-previous-song = Piesa următoare / anterioară
settings-ctrl = Ctrl
settings-volume-up-down = Mărește / redu volumul
settings-shortcut-seek = Derulează 5 secunde înapoi / înainte
settings-shortcut-jump = Salt la 0%, 10% … 90% din durata piesei
settings-shortcut-now-playing = Deschide sau închide ecranul de redare
settings-shortcut-device = Comută între cele două dispozitive de ieșire fixate
settings-shortcut-like = Apreciază piesa curentă sau retrage aprecierea
settings-shortcut-command-palette = Paletă de comenzi: pagini, setări, playlisturi și acțiuni
settings-shortcut-open-settings = Deschide setările
settings-shortcut-toggle-window = Arată sau ascunde fereastra
settings-other-keyboard-shortcuts = Alte comenzi rapide în aplicație
settings-search = Caută
settings-shortcut-find-in-list = Caută într-o listă de piese
settings-shift = Shift
settings-lyrics-and-now-playing = Versuri și ecranul de redare
settings-shortcut-queue = Arată / ascunde lista de redare
settings-shortcut-full-screen = Arată versurile sau videoclipul pe tot ecranul în timpul redării
settings-shortcut-video-fill = Videoclip pe tot ecranul: umple ecranul sau potrivește imaginea
settings-mini-player-on-off = Activează / dezactivează miniplayerul
settings-back-forward = Înapoi / înainte
settings-alt = Alt
settings-shortcut-back-forward-mouse = Înapoi / înainte cu mouse-ul
settings-side-buttons = Butoane laterale
settings-refresh-the-page = Reîncarcă pagina
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Mărește / micșorează
settings-shortcut-zoom-reset = Revino la 100%
settings-shortcut-leave = Ieși din modul ecran complet, din ecranul de redare sau din selecție
settings-shortcut-undo = Anulează acțiunea indicată în ultimul mesaj
settings-shortcut-quit = Închide aplicația chiar și cu „Închide în zona de notificare” activat
settings-esc = Esc

## Updates

settings-updates = Actualizări
settings-updates-dev-build = Actualizările sunt disponibile doar în aplicația instalată sau portabilă. Aceasta este o versiune de dezvoltare.
settings-checking-for-updates = Se caută actualizări…
settings-up-to-date = Folosești cea mai recentă versiune ({ $version }).
settings-update-downloading = Se descarcă { $version }… { $percent }%
settings-update-ready = Versiunea { $version } este pregătită. Se va instala când închizi Aeri.
settings-update-available = A apărut versiunea { $version }. { $step }
settings-update-failed = Nu s-au putut căuta actualizări: { $error }
settings-update-rate-limited = { RO_PLURAL($minutes) ->
    [one] GitHub limitează verificările de actualizări din rețeaua ta. Încearcă din nou peste un minut.
    [few] GitHub limitează verificările de actualizări din rețeaua ta. Încearcă din nou peste { $minutes } minute.
   *[other] GitHub limitează verificările de actualizări din rețeaua ta. Încearcă din nou peste { $minutes } de minute.
}
settings-version = Versiunea { $version }.
settings-automatic-updates-desc-packaged = Caută versiuni noi și anunță-mă când apare una.
settings-automatic-updates-desc = Descarcă versiunile noi în fundal și instalează-le la închiderea aplicației.
settings-automatic-updates = Actualizări automate
settings-update-channel = Canal de actualizare
settings-nightly = Nightly
settings-stable = Stabil
settings-status = Stare
settings-restart-to-update = Repornește pentru actualizare
settings-download = Descarcă
settings-check-now = Verifică acum
settings-another-copy = Altă instalare
settings-another-copy-desc = Aeri este instalat și din { $kind }. Pentru a elimina acea copie, rulează { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = pachetul .deb
settings-another-copy-arch = pachetul Arch
settings-another-copy-rpm = pachetul .rpm
settings-whats-new = Noutăți
settings-whats-new-in = Noutăți în { $version }

## About

settings-about-tagline = Un client YouTube Music nativ și rapid.
settings-copy = Copiază
settings-copy-version-tip = Dublu clic pentru a copia versiunea
settings-version-copied = Versiune copiată
settings-log-files = Fișiere jurnal
settings-log-files-desc = Fișierele aeri.log din sesiunea curentă și aeri.prev.log din cea anterioară, pe care le poți atașa la raportarea unei erori.
settings-about-lyrics-sources = API Better Lyrics: LRCLIB, QQ, KuGou și Better Lyrics TTML
settings-about-themes-credit = Create de comunitate, multe adaptate din magazinul de teme Better Lyrics; fiecare card menționează creatorii
settings-background = Fundal
settings-about-background-credit = O adaptare a Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Fonturi și pictograme
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { RO_PLURAL($count) ->
    [one] { $shown } descărcare până acum
    [few] { $shown } descărcări până acum
   *[other] { $shown } de descărcări până acum
}
settings-counting-downloads = Se numără descărcările…
settings-sing-desc = Fișiere descărcate pentru modul „Cântă”: { $size }
settings-sing-none = Fișierele nu au fost descărcate
settings-sing-remove = Elimină
settings-sing-removed = S-au eliminat fișierele descărcate pentru modul „Cântă”
settings-sing-remove-failed = Nu s-au putut elimina toate fișierele descărcate pentru modul „Cântă”: { $error }
