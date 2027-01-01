### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Afspelen
settings-lyrics = Songteksten
settings-appearance = Weergave
settings-connections = Verbindingen
settings-account = Account
settings-general = Algemeen
settings-keyboard-shortcuts = Sneltoetsen
settings-about = Over de app
settings-content-and-ratings = Inhoud en classificaties
settings-advanced = Geavanceerd
# The headings the categories are grouped under, down the side.
settings-group-listening = Luisteren
settings-group-look = Uiterlijk
settings-group-accounts = Accounts
settings-group-app = App
settings-group-more = Meer
settings-section-text = Tekst en grootte
settings-section-layout = Indeling
settings-section-motion = Beweging
settings-section-between-songs = Tussen nummers
settings-section-translation = Vertaling en romanisering
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Zoekresultaten
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Inhoud
settings-colours = Kleuren
settings-no-match = Geen instellingen gevonden voor ‘{ $query }’
settings-title = Instellingen
settings-search-box = Zoeken
settings-clear = Wissen
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Herstart om toe te passen

## Account

settings-signed-in-desc = Ingelogd met Google. Je startfeed, bibliotheek en likes komen van dit account. Je aanmeldgegevens worden versleuteld opgeslagen in Windows Referentiebeheer.
settings-signed-in-desc-system = Ingelogd met Google. Je startfeed, bibliotheek en likes komen van dit account. Je aanmeldgegevens staan in de sleutelbos van het systeem of, als die niet te gebruiken is, in een bestand dat alleen jij kunt lezen.
settings-sign-out = Uitloggen
settings-channel = Kanaal
settings-channel-desc = Je Google-account en elk YouTube-kanaal dat het beheert, hebben een eigen bibliotheek, likes, geschiedenis en aanbevelingen.
settings-not-signed-in = Niet ingelogd
settings-not-signed-in-desc = Log in om je startfeed, bibliotheek en likes te zien.
settings-sign-in-with-google = Inloggen met Google
settings-sign-in-finish = Rond het inloggen af in het geopende venster.
settings-sign-in-with-cookies = Inloggen met cookies
settings-sign-in-with-cookies-desc = Plak de Cookie-header van youtube.com of music.youtube.com uit je browser.
settings-paste-cookies = Cookies plakken
settings-open-in-browser = Openen in browser
settings-cookie-instructions = Log in op youtube.com of music.youtube.com in een privévenster van de browser en open de ontwikkelaarstools (F12, of ⌥⌘I op een Mac). Herlaad onder Netwerk de pagina, klik op een willekeurig verzoek en kopieer de Cookie-header. Sluit daarna het privévenster zonder uit te loggen, zodat de browser die aanmelding niet meer gebruikt.
settings-cookie-hint = Cookie-header (SAPISID=…; SID=…)
settings-sign-in = Inloggen
settings-no-channel = { $name } (geen kanaal)
settings-another-channel = Ander kanaal
settings-channel-not-during-transfer = Niet beschikbaar tijdens een overdracht
settings-switching = Wisselen…
settings-music-premium = Mijn account heeft YouTube Music Premium
settings-music-premium-desc = Zet aan als nummers traag starten terwijl je bent ingelogd met Music Premium. Ze starten via de snellere ingebouwde speler, en als YouTube er een weigert, speelt hij zoals gebruikelijk.

## Playback

settings-autoplay = Automatisch afspelen
settings-autoplay-desc = Speelt vergelijkbare nummers af als de wachtrij klaar is.
settings-autoplay-from = Automatisch afspelen via
settings-autoplay-from-desc = Radio speelt nummers in dezelfde stijl af. Gerelateerd voegt één nummer tegelijk toe uit 'Misschien vind je dit ook leuk', zodat de muziek meer varieert.
settings-pick-up-queue = Wachtrij van andere apparaten overnemen
settings-pick-up-queue-desc = Als hier niets speelt, de wachtrij ophalen die je het laatst op je telefoon of ergens anders hebt afgespeeld, gepauzeerd. Vereist Premium.
settings-resume-on-open = Afspelen hervatten wanneer de app opent
settings-resume-on-open-desc = Speelt het laatste nummer verder waar je gebleven was, ook wanneer de app bij het aanmelden in het systeemvak start.
settings-shuffle-mode = Willekeurig-modus
settings-shuffle-mode-desc = Gebalanceerd verdeelt artiesten en albums gelijkmatig over de wachtrij. Echt willekeurig gebruikt een gewone willekeurige volgorde zonder spreiding van artiesten.
settings-shuffle-mode-balanced = Gebalanceerd
settings-shuffle-mode-random = Echt willekeurig
settings-shuffle-unplayed-albums = Alleen nog niet gespeelde albumnummers schudden
settings-shuffle-unplayed-albums-desc = Als je tijdens een album willekeurig aanzet, worden daarna alleen nummers geschud die in deze wachtrij nog niet zijn begonnen.
settings-smart-shuffle = Slim willekeurig
settings-smart-shuffle-desc = Laat shuffle doorlopen naar Slim shuffelen, waarbij op een vast interval vergelijkbare nummers worden gemengd. Uitschakelen verwijdert gemengde aanbevelingen en houdt de shuffleknop op 2 standen.
settings-shuffle-off = Willekeurig uit
settings-shuffle-tip-off = Willekeurig uit (klik om in te schakelen)
settings-shuffle-tip-off-menu = Klik voor willekeurig · Rechtsklik voor opties
settings-shuffle-tip-on = Willekeurig aan (klik om uit te schakelen)
settings-shuffle-tip-on-smart = Willekeurig aan (klik voor Slim willekeurig)
settings-shuffle-tip-smart = Slim willekeurig aan (klik om uit te schakelen)
settings-smart-shuffle-interval = Interval voor slim shuffelen
settings-smart-shuffle-interval-desc = Aantal wachtrijnummers dat wordt afgespeeld voordat een aanbevolen nummer wordt gemengd (standaard: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } nummer
       *[other] { $count } nummers
    }
settings-gapless-playback = Naadloos afspelen
settings-gapless-playback-desc = Speelt opeenvolgende nummers zonder pauze ertussen, voor albums en live-opnames die in elkaar overlopen.
settings-crossfade-songs = Nummers laten overvloeien
settings-crossfade-songs-desc = Laat het einde van elk nummer overvloeien in het begin van het volgende.
settings-crossfade-length = Duur van de overgang
settings-crossfade-style = Overvloeistijl
settings-crossfade-style-desc = Gelijkmatig overvloeien, zacht in en uit de overgang gaan, of de bas rond het midden wisselen.
settings-crossfade-linear = Lineair
settings-crossfade-smooth = Vloeiend
settings-crossfade-bass-swap = Baswissel
settings-crossfade-when-skipping = Overvloeien bij overslaan
settings-crossfade-when-skipping-desc = Laat nummers ook bij het overslaan overvloeien. Teruggaan en een nummer kiezen gebeurt meteen.
settings-skip-silence = Stilte aan het einde overslaan
settings-skip-silence-desc = Als een nummer in de tweede helft een paar seconden stil is, gaat het door naar het volgende. Slaat lange stille eindes en verborgen nummers erna over.
settings-keep-screen-on = Scherm aan houden tijdens muziek afspelen
settings-keep-screen-on-desc = Terwijl een nummer speelt, vraagt de app het systeem om het scherm aan te houden, net als bij een muziekvideo. Hoe dan ook vraagt muziek de computer om niet in slaapstand te gaan.
settings-double-click-play = Dubbelklikken om nummers af te spelen
settings-double-click-play-desc = Eén klik markeert een nummerrij zonder de selectiemodus te openen; dubbelklik (of klik op het afspeelpictogram op de hoes) om af te spelen. Ctrl+klik, Shift+klik of Selecteren kiest nog steeds rijen.
settings-queue-up-next = Toevoegen aan wachtrij speelt als volgende
settings-queue-up-next-desc = Plaatst nummers die je aan de wachtrij toevoegt vóór de resterende afspeellijst- en automatisch afgespeelde nummers, in de volgorde waarin je ze toevoegt. Wanneer dit uit staat, komen ze vóór het eerstvolgende automatisch afgespeelde nummer, of aan het einde als die er niet zijn.
settings-keep-queued-on-play = Wachtrijnummers behouden bij iets anders afspelen
settings-keep-queued-on-play-desc = Houdt nummers die zijn toegevoegd met Hierna afspelen of Toevoegen aan wachtrij vóór de nieuwe afspeellijst, het album of het nummer in plaats van ze te wissen.
settings-hide-disconnected-outputs = Niet-beschikbare audio-uitgangen verbergen
settings-hide-disconnected-outputs-desc = Verberg losgekoppelde HDMI- en DisplayPort-audio-uitgangen zonder aangesloten monitor.
settings-hide-explicit-songs = Expliciete nummers verbergen
settings-hide-explicit-songs-desc = Sluit nummers met een E uit van lijsten, zoeken, de wachtrij en automatisch afspelen. Het huidige nummer speelt uit.
settings-hidden-artists = Verborgen artiesten
settings-hidden-artists-none = Er zijn geen artiesten verborgen. Gebruik Artiest verbergen op hun pagina of in het menu van een nummer om er een te verbergen.
settings-hidden-songs = Verborgen nummers
settings-hidden-songs-none = Er zijn geen nummers verborgen. Gebruik Nummer verbergen in het menu om er een te verbergen.
settings-personal-search = Gepersonaliseerde zoekresultaten
settings-personal-search-desc = YouTube Music rangschikt nummers, video's en het topresultaat voor je account. Uitgeschakeld komen ze zoals wanneer je bent uitgelogd, wat vaak beter exacte titels vindt.
settings-playlist-suggestions = Voorgestelde nummers in afspeellijsten
settings-playlist-suggestions-desc = Onder je eigen afspeellijsten staan nummers die YouTube Music ervoor voorstelt, elk met een knop om het toe te voegen.
settings-show-podcasts = Podcasts tonen
settings-show-podcasts-desc = Toont programma’s en afleveringen in zoekresultaten, voegt een podcastfilter toe aan Home en toont opgeslagen podcasts in de bibliotheek.
settings-show-comments = Reacties tonen
settings-show-comments-desc = Voegt bij Speelt nu het tabblad Reacties toe, naast Hierna en Songteksten. Lees de beste of nieuwste reacties en antwoorden. Log in om te reageren, te antwoorden en te liken.
settings-use-youtubes-restricted-mode = Beperkte modus van YouTube gebruiken
settings-use-youtubes-restricted-mode-desc = YouTube verbergt ook andere inhoud die het ongeschikt vindt voor minderjarigen. Geldt voor pagina’s die je vanaf nu laadt.

## Song ratings

settings-song-ratings = Nummerbeoordelingen
settings-ratings-player-button = ‘Vind ik niet leuk’ in de speler
settings-ratings-player-button-desc = Toont de duim omlaag naast het hartje.
settings-ratings-list-icons = Beoordelingspictogrammen in lijsten
settings-ratings-list-icons-desc = Toont beoordelingen naast de speelduur. Wijs een onbeoordeeld nummer aan om de likeknop te zien.
settings-ratings-dim-disliked = Negatief beoordeelde nummers dimmen
settings-ratings-dim-disliked-desc = Toont negatief beoordeelde nummers in lijsten met gedempte kleuren.
settings-ratings-skip-disliked = Overslaan bij ‘Vind ik niet leuk’
settings-ratings-skip-disliked-desc = Gaat verder zodra YouTube Music de beoordeling bevestigt. Gasten bij Samen luisteren volgen de weergave van de host.
settings-ratings-dislike-notices = Meldingen voor ‘Vind ik niet leuk’
settings-ratings-dislike-notices-desc = Toont een melding wanneer je ‘Vind ik niet leuk’ opslaat of intrekt.
settings-ratings-unlike-notices = Meldingen bij het intrekken van een like
settings-ratings-unlike-notices-desc = Toont de knop Ongedaan maken voordat de intrekking naar YouTube Music gaat.
settings-ratings-safe-likes = Likes beveiligen
settings-ratings-safe-likes-desc = Houd de likeknop ingedrukt om de like te verwijderen.
settings-ratings-hold-to-remove = Houd ingedrukt om de like te verwijderen

## Sound

settings-sound = Geluid
settings-volume-normalization = Volumenormalisatie
settings-logarithmic-volume = Logaritmisch volume
settings-logarithmic-volume-desc = Stemt de schuifregelaar af op het gehoor en geeft lage volumes meer ruimte.
settings-volume-step = Volumestap
settings-volume-step-desc = Hoe ver een klik van het muiswiel, of Volume hoger / lager, het volume verplaatst.
settings-fade-when-pausing = Geluid geleidelijk dempen bij pauzeren
settings-fade-when-pausing-desc = Dempt de muziek bij pauzeren en herstelt het volume bij hervatten, in 0,2 seconden. Uitgeschakeld stopt en start de muziek meteen.
settings-high-quality-audio = Audio van hoge kwaliteit
settings-high-quality-audio-desc = 256 kbps in plaats van 128 kbps voor accounts met YouTube Premium. Geldt vanaf het volgende nummer.
settings-output-device = Afspelen op
settings-output-device-desc = Waar de muziek speelt: de speakers of koptelefoon van deze computer, of een speaker in je netwerk (met Speakers op je netwerk zoeken aan). Een gekozen apparaat dat er niet is laat het aan de Windows-standaard tot het terug is.
settings-output-device-desc-system = Waar de muziek speelt: de speakers of koptelefoon van deze computer, of een speaker in je netwerk (met Speakers op je netwerk zoeken aan). Een gekozen apparaat dat er niet is laat het aan de systeemstandaard tot het terug is.
settings-pinned-devices = Vastgemaakte apparaten
settings-pinned-devices-desc = Maakt twee geluidskaarten vast; de sneltoets wisselt het afspelen ertussen. Stel de sneltoets in bij Instellingen › Sneltoetsen.
settings-pin-a = A vastmaken
settings-pin-b = B vastmaken
settings-pin-none = Niets vastgemaakt
settings-this-computer = Deze computer
settings-on-your-network = Op je netwerk
settings-playing-on = Afspelen op { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Afspelen op: { $name }
settings-connecting-to = Verbinden met { $name }…
settings-couldnt-play-on = Afspelen op { $name } lukt niet: afspelen op deze computer
settings-windows-default = Windows-standaard
settings-system-default = Systeemstandaard
settings-not-connected = { $name } (niet verbonden)
settings-normalization-off-desc = Nummers spelen zo luid als ze gemaakt zijn. Normaal brengt ze allemaal op hetzelfde niveau, Luid op hetzelfde, hogere, en Stil op hetzelfde, lagere.
settings-normalization-loud-desc = Nummers spelen op hetzelfde, hogere niveau, 3 dB boven Normaal: luide nummers worden minder gedempt, en zachte nummers tot 6 dB harder gezet.
settings-normalization-normal-desc = Nummers klinken even luid. Luide nummers worden zachter zoals bij YouTube Music, zachte nummers tot 6 dB harder.
settings-normalization-quiet-desc = Nummers klinken even luid op een lager niveau. Luide nummers worden verder gedempt, zodat zachte nummers zelden harder hoeven.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Dit nummer: geen luidheidswaarde van YouTube, dus het speelt af zoals het is.
settings-normalization-song-level = Dit nummer: al op het juiste niveau.
settings-normalization-song-up = Dit nummer: { $db } dB harder gezet.
settings-normalization-song-down = Dit nummer: { $db } dB zachter gezet.
settings-headphone-crossfeed = Crossfeed voor hoofdtelefoons
settings-headphone-crossfeed-desc = Laat elk oor wat lage tonen van het andere kanaal horen, zoals bij luidsprekers voor je. Dat klinkt prettiger bij nummers met veel geluid aan één kant.
settings-mono-audio = Mono-audio
settings-mono-audio-desc = Speelt beide kanalen in elk oor af. Handig met één oordopje of als je met één oor hoort.
settings-balance = Balans
settings-balance-desc = Verschuift het geluid naar links of rechts met hetzelfde totale volume. De ene kant wordt luider terwijl de andere zachter wordt.
settings-centre = Midden

## Equalizer

settings-equalizer = Equalizer
settings-equalizer-desc = Regelt het geluid van diepe bas tot hoge tonen. Je hoort het effect alleen zelf. Downloads en andere deelnemers blijven onveranderd.
settings-preset = Voorinstelling
settings-custom = Aangepast
settings-equalizer-preset = Equalizervoorinstelling
# The equalizer's presets.
settings-eq-flat = Vlak
settings-eq-bass-boost = Basversterking
settings-eq-treble-boost = Hoge tonen
settings-eq-vocal = Vocaal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Elektronisch
settings-eq-acoustic = Akoestisch
settings-eq-classical = Klassiek
settings-eq-late-night = Late avond
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = equalizer banden bas middentonen hoge tonen frequentie
settings-prevent-clipping = Oversturing voorkomen
settings-prevent-clipping-desc = Verlaagt het totale volume met de versterking van de banden, zodat luide nummers minder vervormen.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Snelheid en effecten
settings-playback-speed-desc = Speel nummers sneller of langzamer af, in een andere toonsoort, met galm of meer bas, ook via een knop in de spelersbalk. Songteksten blijven synchroon. Telkens wanneer Aeri start weer normaal, behalve voor nummers die je liet onthouden.
settings-speed = Snelheid
settings-podcast-speed = Podcastsnelheid
settings-podcast-speed-desc = Podcastafleveringen spelen in plaats daarvan op deze snelheid af en dit blijft bewaard als Aeri opnieuw start. De snelheid in de spelersbalk past dit aan terwijl een aflevering speelt.
settings-keep-pitch = Toonhoogte behouden
settings-keep-pitch-desc = Sneller of langzamer zonder hoger of lager te klinken. Uit volgt de toonhoogte de snelheid, zoals bij een plaat.
settings-transpose = Transponeren
settings-transpose-desc = Hoger of lager in halve tonen, op dezelfde snelheid. 12 is een octaaf.
settings-reverb = Galm
settings-reverb-desc = Nummers klinken alsof ze in een kamer of zaal worden gespeeld. Alleen jij hoort het: downloads krijgen het niet.
settings-reverb-room-size = Kamergrootte
settings-reverb-room = Kamer
settings-reverb-hall = Zaal
settings-reverb-big-hall = Grote zaal
settings-bass-desc = Versterkt de lage tonen, bovenop de equalizer. Alleen jij hoort dit: downloads blijven ongewijzigd.
settings-playback-speed-jam-note = Bij Samen luisteren geldt de normale snelheid, zodat iedereen hetzelfde nummer hoort.
settings-playback-speed-phone-note = Je telefoon speelt af op eigen snelheid en zonder deze effecten. Ze zijn terug zodra de muziek op deze computer speelt.
settings-remembered-songs = Onthouden nummers
settings-remembered-eq = Equalizer: { $preset }
settings-remembered-forget = Vergeten
settings-remembered-forget-all = Alles vergeten
settings-remembered-count =
    { $count ->
        [one] { $count } nummer
       *[other] { $count } nummers
    }
settings-sources = Bronnen
settings-sources-empty = Voeg een eigen audiobron toe, dan spelen nummers daarvan af als die bron ze heeft. Aeri levert geen bronnen.
settings-sources-note = Ze worden in deze volgorde gevraagd, vóór YouTube Music. Wijzigingen gelden vanaf het volgende nummer.
settings-sources-downloads = Downloaden van bronnen
settings-sources-downloads-desc = Nummers die je downloadt komen van je bronnen als die ze hebben. Het originele bestand blijft, tenzij downloads op MP3 staan. Verliesvrije bestanden kunnen tien keer zo groot of groter zijn, ook bij automatisch gedownloade nummers.
settings-source-address = Bronadres
settings-source-add = Toevoegen
settings-source-kept-note = Het adres wordt bewaard in Windows Referentiebeheer of, als dat niet te gebruiken is, in een bestand dat alleen jij kunt lezen.
settings-source-kept-note-system = Het adres wordt bewaard in de sleutelbos van het systeem of, als die niet te gebruiken is, in een bestand dat alleen jij kunt lezen.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) toegevoegd.
# Under the source address, when it can't be added.
settings-source-bad-address = Dat is geen adres dat een bron kan hebben.
settings-source-insecure = Gebruik een https://-adres. Gewoon http:// werkt alleen op deze computer of je thuisnetwerk.
settings-source-unreachable = Kan geen verbinding maken met dat adres. Het is misschien offline, of geblokkeerd door je netwerk of internetprovider.
settings-source-not-a-source = Dat adres antwoordde niet zoals een bron dat doet.
settings-source-no-search = Die bron kan geen nummers opzoeken, dus kan die niet worden gebruikt.
settings-source-declined = Deze bron accepteert geen verzoeken van Aeri.
settings-source-already-added = Die bron staat al in je lijst.
settings-source-save-failed = Kan je bronnen niet opslaan: { $error }
settings-source-answered = Deze bron heeft geantwoord.

## Music videos

settings-music-videos = Muziekvideo’s
settings-songs-not-videos = Nummers boven muziekvideo’s verkiezen
settings-songs-not-videos-desc = Als YouTube Music de albumopname heeft, speelt die in plaats van de officiële video, zonder intro’s, sketches of videomontage. De lijsten houden hun eigen inhoud.
settings-show-music-videos = Muziekvideo’s tonen
settings-show-music-videos-desc = Muziekvideo’s spelen als bewegend beeld met hun eigen geluid en zonder songtekst. Staat dit uit en geef je nummers voorrang, dan hebben alleen muziekvideo’s in Speelt nu nog een schakelaar Nummer / Video.
settings-video-quality = Videokwaliteit
settings-video-quality-desc = Video’s gebruiken deze resolutie of de hoogste daaronder die beschikbaar is. 1080p vraagt ongeveer drie keer zoveel rekenwerk als 720p. Een langzamere computer kan dat mogelijk niet bijhouden.
settings-ambient-light = Sfeerverlichting
settings-ambient-light-desc = Laat de omgeving van Speelt nu oplichten in de kleuren van de video.
settings-animated-covers = Geanimeerde hoezen
settings-animated-covers-desc = Animeert sommige albumhoezen in Speelt nu als Apple Music er een clip voor heeft. De zoekopdracht stuurt de titel en artiest van elk nummer naar Apple Music.
settings-hide-videos-in-search = Video’s in zoekresultaten verbergen
settings-hide-videos-in-search-desc = Toont alleen nummers, albums, artiesten en afspeellijsten in de resultaten.
settings-home-music-videos = Muziekvideo’s tonen op Home
settings-home-music-videos-desc = Muziekvideosecties en video’s in je overzicht op Home opnemen in plaats van ze te verbergen.
settings-widescreen-home-videos = Breedbeeldminiaturen op Home
settings-widescreen-home-videos-desc = Muziekvideo’s op Home in 16:9-breedbeeld tonen in plaats van ze tot vierkanten bij te snijden.
settings-skip-non-music-parts = Delen zonder muziek overslaan
settings-skip-non-music-parts-desc = Slaat gesprekken, sketches en sponsorstukken over die de SponsorBlock-community in muziekvideo’s markeert. Albumversies bevatten die delen niet.

## Lyrics

settings-romanization = Romanisering
settings-romanization-desc = Zet Japans, Koreaans, Chinees, Cyrillisch en andere schriften om in Latijnse letters. Loopt gelijk met de tekst als de bron timing biedt.
settings-skip-romanization = Deze talen niet romaniseren
settings-skip-romanization-desc = Behoud het oorspronkelijke schrift voor deze talen, zelfs wanneer de songtekstbron geen taal opgeeft. Vertalen blijft werken.
settings-roman-only = Alleen geromaniseerde songteksten
settings-roman-only-desc = Toont de romanisering in plaats van elke regel. Houd het origineel waar geen romanisering beschikbaar is.
settings-translation = Vertaling
settings-translation-desc = Een vertaling van de bron krijgt voorrang. Anders vertaalt Unison, met Google als terugvaloptie.
settings-translate-into = Vertalen naar
settings-translate-fallback = Terugvaltaal voor vertaling
settings-translate-fallback-desc = Wordt gebruikt wanneer de songtekst al in de hoofdvertaaltaal staat.
settings-translate-fallback-none = Geen
settings-skip-translation = Deze talen niet vertalen
settings-skip-translation-desc = Houd de originele songtekst in deze talen. Romanisering blijft werken.
settings-lyrics-look = Stijl van de songtekst
settings-lyrics-look-desc = De songteksten van een ander geïnstalleerd thema, terwijl de rest van de app het jouwe behoudt.
settings-text-size = Tekstgrootte
settings-text-size-desc = Maakt de songtekst groter of kleiner ten opzichte van het thema.
settings-larger = Groter
settings-smaller = Kleiner
settings-line-weight = Lettergewicht
settings-line-weight-desc = Hoe vet de songtekst is, in plaats van die van het thema.
settings-theme-default = Standaard van het thema
settings-lyrics-font = Lettertype van songteksten
settings-lyrics-font-desc = Alleen voor de songtekstregels. Romanisering en vertaling houden het lettertype van de app.
settings-lyrics-font-app = Lettertype van de app
settings-weight-light = Licht
settings-weight-regular = Normaal
settings-weight-medium = Gemiddeld
settings-weight-semibold = Halfvet
settings-weight-bold = Vet
settings-weight-extra-bold = Extra vet
settings-translation-size = Grootte van de vertaling
settings-translation-size-desc = Maakt vertaalde en geromaniseerde regels groter of kleiner naast de songtekst. 100% is die van het thema.
settings-quick-line-changes = Snel naar de volgende regel
settings-quick-line-changes-desc = De volgende regel springt snel op zijn plaats, zoals bij Better Lyrics. Uitgeschakeld bepaalt het thema het tempo.
settings-lyrics-full-frame-rate = Songteksten op de vernieuwingsfrequentie van het scherm
settings-lyrics-full-frame-rate-desc = Animeert gesynchroniseerde songteksten op de vernieuwingsfrequentie van je scherm, bijvoorbeeld 144 fps op 144 Hz in plaats van 60 fps. Dat oogt vloeiender, maar vraagt meer van CPU en GPU.

## Lyrics timing

settings-lyrics-timing = Timing van songteksten
settings-timing-offset = Tijdverschuiving
settings-timing-offset-desc = Toont alle songteksten later (+) of eerder (−).
settings-word-synced-trim = Correctie per woord
settings-word-synced-trim-desc = Extra verschuiving voor teksten die per lettergreep of woord synchroniseren.
settings-line-synced-trim = Correctie per regel
settings-line-synced-trim-desc = Extra verschuiving voor teksten die per regel synchroniseren.
settings-later = Later
settings-earlier = Eerder

## Lyrics sources

settings-netease-source-desc = Zoekt het nummer op NetEase Cloud Music op titel, artiest en duur. Sterk voor Chinese nummers, vaak met Chinese vertaling en romanisatie.
settings-lyrics-sources = Bronnen voor songteksten
settings-lyrics-sources-note = Bronnen worden in deze volgorde geprobeerd. Schakel er een uit om die over te slaan. In het ⋯-menu van Speelt nu kun je per nummer een andere bron kiezen.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) en KuGou (Legato) werken alleen in officiële Aeri-releases. De andere bronnen werken hier ook.
settings-lower = Omlaag
settings-higher = Omhoog

## Appearance

settings-mode-desc-windows = Lichte of donkere pagina’s in elk thema. Systeem volgt de app-modus van Windows. Speelt nu blijft donker boven de hoes.
settings-mode-desc = Lichte of donkere pagina’s in elk thema. Systeem volgt de instelling van je systeem. Speelt nu blijft donker boven de hoes.
settings-mode = Modus
settings-accent-desc-file = Gebruikt de kleuren voor accent, tekst en eventueel de achtergrond uit theme.conf. Wijzigingen gelden een paar seconden na het opslaan. Ook wallust en pywal kunnen het bestand schrijven.
settings-accent-desc-windows = Gebruik de themakleur, de Windows-accentkleur, een kleurbestand of een eigen kleur.
settings-accent-desc = Gebruik de themakleur, een kleurbestand of een eigen kleur.
settings-accent-colour = Accentkleur
settings-edit-file = Bestand bewerken
settings-custom-accent-colour = Aangepaste accentkleur
settings-accent-coloured-controls = Bedieningselementen in de accentkleur
settings-accent-coloured-controls-desc = Geeft de afspeelknop en volumeregelaar dezelfde accentkleur als de voortgangsbalk.
settings-always-show-seek-knob = Positieknop altijd tonen
settings-always-show-seek-knob-desc = In thema’s met een positieknop blijft die zichtbaar, ook als je de voortgangsbalk niet aanwijst.
settings-waveform-seek-bar = Golfvorm-voortgangsbalk
settings-waveform-seek-bar-desc = Zie hoe luid het nummer overal is, boven de voortgangslijn in Speelt nu en elders wanneer je de lijn aanwijst. Verschijnt zodra het nummer is gedownload.
settings-quality-badge = Kwaliteit naast de titel
settings-quality-badge-desc = Toon de audiokwaliteitspil naast de titel in plaats van in de kop van Speelt nu.
settings-centered-search-bar = Gecentreerde zoekbalk
settings-centered-search-bar-desc = Plaats het zoekvak in het midden van de bovenste balk in plaats van naast de navigatieknoppen.
settings-artist-column = Artiestenkolom in nummerlijsten
settings-artist-column-desc = Toont artiesten in een eigen kolom in brede nummerlijsten in plaats van onder de titel.
settings-playlist-track-numbers = Tracknummers in afspeellijsten
settings-playlist-track-numbers-desc = Toon het positienummer van elk nummer links van de hoes in afspeellijsten.
settings-hide-covers = Albumhoezen verbergen
settings-hide-covers-desc = Laat elke hoes als neutrale tegel en haal niets op, zodat achtergrond- en accentkleuren van het thema komen in plaats van het nummer.
settings-animated-background = Geanimeerde achtergrond
settings-animated-background-desc = In thema’s met bewegende achtergronden schuift de albumhoes langzaam op de achtergrond.
settings-background-speed = Achtergrondsnelheid
settings-background-speed-desc = Hoe snel de achtergrond beweegt, bij thema’s waarvan de achtergrond beweegt. 100% is die van het thema.
settings-faster = Sneller
settings-slower = Langzamer
settings-background-brightness = Helderheid van de achtergrond
settings-background-brightness-desc = Maakt de hoes achter Speelt nu en de pagina’s lichter of donkerder. 100% is die van het thema.
settings-brighter = Lichter
settings-darker = Donkerder
settings-animation-speed = Animatiesnelheid
settings-animation-speed-desc = Hoe snel pagina’s, menu’s en panelen bewegen en invagen. Songteksten blijven in de maat van het nummer. 100% is de standaard van het thema.
settings-high-refresh = Hoge verversingssnelheid
settings-high-refresh-desc = Afspelen en animaties draaien zo snel als je scherm ververst, zoals 120 fps. Gebruikt meer stroom zolang het venster zichtbaar is.
settings-smooth-scrolling = Vloeiend scrollen
settings-smooth-scrolling-desc = De klikjes van het muiswiel glijden vloeiend. Uitgeschakeld scrollt elk klikje direct. Touchpads scrollen in beide gevallen hetzelfde.
settings-always-show-scrollbars = Schuifbalken altijd tonen
settings-always-show-scrollbars-desc = Toon schuifbalken ook in thema's die ze verbergen.
settings-compact-collection-actions = Compacte knoppen in afspeellijstkop
settings-compact-collection-actions-desc = Gebruik pictogramknoppen voor Bibliotheek en Downloaden, verplaats Selecteren en Radio naar het overloopmenu en zet het zoekvak en Sorteren op een eigen rij boven de nummers.
settings-rubber-band-scrolling = Elastisch scrollen
settings-rubber-band-scrolling-desc = Een pagina trekt voorbij de boven- of onderkant en veert terug. Uit stopt hij aan de randen.
settings-flat-background = Egale achtergrond
settings-flat-background-desc = Eén kleur achter de pagina's en Nu aan het afspelen, zonder albumhoes en zonder verloop.
settings-flat-background-colour = Achtergrondkleur
settings-frosted-glass = Matglas
settings-frosted-glass-desc = Menu’s en zwevende balken vervagen hun achtergrond in thema’s die dat ondersteunen. Met het effect uit zijn ze wat minder doorzichtig.
settings-np-playlist = Afspeellijstlink in Speelt nu
settings-np-playlist-desc = Wanneer Hierna verborgen is, toon de afspeellijst in de koptekst. Klik op de naam om het huidige nummer te vinden.
settings-up-next-beside-lyrics = Wachtrij naast songteksten
settings-up-next-beside-lyrics-desc = In Speelt nu kunnen de knoppen Songteksten en Wachtrij (en L en Q) tegelijk aan staan, met de wachtrij in een kolom naast de songtekst. Vereist een breed venster en een thema dat de hoes naast de songtekst toont.
settings-np-look = Weergave van Speelt nu
settings-np-look-desc = Hoe Speelt nu het nummer toont. De stippen onder de hoes veranderen dit ook.
settings-np-rest = Bediening laten vervagen
settings-np-rest-desc = In Speelt nu vervagen de knoppen, de spelerbalk en de muisaanwijzer terwijl de muziek speelt en er niets beweegt. Beweeg de muis om ze terug te halen.
settings-lyrics-hide-bar = Spelersbalk verbergen bij songteksten
settings-lyrics-hide-bar-desc = In Speelt nu schuift de balk weg terwijl songteksten zichtbaar zijn. Wijs naar de onderkant van het venster om hem terug te halen.
settings-lyrics-hide-title = Titel en artiest verbergen bij songtekst
settings-lyrics-hide-title-desc = In Speelt nu staat de hoes op zichzelf terwijl de songtekst wordt getoond.
settings-classic-title-bar = Klassieke titelbalk
settings-classic-title-bar-desc = Vierkante vensterknoppen rechtsboven, in plaats van in een inkeping. De knoppen van Speelt nu en de accountknop staan ernaast.
settings-pulse-with-the-music = Meebewegen op de muziek
settings-pulse-with-the-music-desc = In thema’s met bewegende achtergronden zet de achtergrond uit op de maat.
settings-visualizer = Visualizer
settings-visualizer-desc = Balken onderaan Speelt nu bewegen met de muziek, in de accentkleur.
settings-dim-bright-covers = Heldere hoezen dimmen
settings-dim-bright-covers-desc = Maakt de achtergrond van lichte hoezen donkerder, zodat songteksten en titels leesbaar blijven. Donkere hoezen houden hun helderheid.
settings-font = Lettertype
settings-font-desc = Lettertype voor de hele app en de songteksten. Je kunt elk geïnstalleerd lettertype gebruiken, bijvoorbeeld een voor jouw taal.
settings-themes = Thema’s
settings-themes-included-note = Elk thema geeft de achtergrond, songteksten, hoes, spelersbalk en de rest van de app een nieuwe stijl, en elke instelling hierboven werkt in alle thema’s. Aeri bevat deze twee en je kunt er hieronder meer installeren.
settings-zoom = Zoom
settings-zoom-desc = Maakt alles groter of kleiner. Ctrl + plus en Ctrl + min doen hetzelfde. Met Ctrl + 0 ga je terug naar 100%.
settings-window-material-desc = Gebruikt het venstermateriaal van Windows 11 achter de pagina’s als thema-achtergrond.
settings-window-material-desc-needs-opengl = Gebruikt het venstermateriaal van Windows 11 achter de pagina’s. Vereist OpenGL.
settings-window-material = Venstermateriaal
settings-window-material-restart-desc = Het venstermateriaal verandert bij de volgende start.
settings-themes-font = Lettertype van het thema
settings-installed-on-this-pc = Geïnstalleerd op deze pc
settings-looking-for-fonts = Lettertypen zoeken…

## Mini player

settings-pill-mini-player-desc = Experimenteel. De kleine pil toont de bediening als je hem aanwijst. Dubbelklik voor het volledige venster.
settings-pill-mini-player-desc-needs-opengl = Experimenteel. De kleine pil toont de bediening als je hem aanwijst. Vereist OpenGL.
settings-mini-player = Minispeler
settings-auto-mini-player = Overschakelen naar minispeler bij focusverlies
settings-auto-mini-player-desc = Als je naar een andere app gaat, wordt het venster de minispeler. Terugkomen bij Aeri brengt het volledige venster terug; klikken op de minispeler houdt die.
settings-pill-mini-player = Pilvormige minispeler
settings-mini-autohide = Bediening automatisch verbergen
settings-mini-scroll-action = Scrollactie
settings-mini-scroll-action-desc = Wat scrollen boven de minispeler doet.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Nummer doorspoelen
settings-mini-swipe = Naar een hoek vegen
settings-mini-autohide-desc = In de songtekstmodus schuiven de bovenbalk en de bediening weg, en blijven alleen de songteksten. Ze komen terug als je naar de minispeler wijst.
settings-mini-next-line = Volgende tekstregel tonen
settings-mini-next-line-desc = Toon de volgende regel in een zachtere kleur onder de huidige wanneer beide regels passen.
settings-mini-translation = Vertalingen van songteksten tonen
settings-mini-translation-desc = Als vertaling aan staat bij Songteksten, de vertaling onder elke regel op de kaart tonen of op de plek ervan op de pil.
settings-mini-pill-extended = De pil uitgeklapt houden in de songtekstmodus
settings-mini-pill-extended-desc = De minispeler blijft op de breedte van het aanwijzen zolang de songtekst te zien is, zodat de regel meer ruimte heeft. Aanwijzen toont nog steeds de bediening.
settings-mini-pill-snap = Vastklikken na slepen
settings-mini-pill-snap-desc = Een pil die je loslaat bij een hoek van het scherm, of bij het midden van de boven- of onderrand, schuift naar die plek. Elders blijft hij waar je hem neerzet.
settings-mini-cover-bg = Achtergrond met de hoes
settings-mini-cover-bg-desc = De hoes van het nummer vult de kaart van de minispeler, gedimd achter songtekst en bediening.
settings-mini-cover-blur = Vervagingsindex van de hoes
settings-mini-cover-opacity = Dekking van de hoes
settings-mini-pill-opacity = Dekking van de pil
settings-mini-pill-opacity-desc = Hoe dekkend de achtergrond van de pil is, en die van de kaart zonder hoes. De tekst, hoes en knoppen blijven dekkend.
settings-mini-scale = Schaal van minispeler
settings-mini-scale-desc = Grootte van de tekst, hoes en bediening van de minispeler, onafhankelijk van de zoom van het hoofdvenster. Ctrl + plus / min / 0 past dit ook aan terwijl de minispeler open is.
settings-keep-on-top = Altijd op de voorgrond
settings-keep-on-top-desc = De minispeler blijft boven andere vensters.
settings-mini-all-spaces = Tonen op alle bureaubladen
settings-mini-all-spaces-desc = Zet dit uit om de vastgemaakte minispeler op één bureaublad te houden.
settings-pill-mini-player-restart-desc = De stijl van de minispeler verandert bij de volgende start.
settings-keep-on-top-wayland = Altijd op de voorgrond op Wayland
settings-keep-on-top-wayland-desc = Wayland laat apps hun venster niet boven andere houden, dus de app opent via XWayland. Scrollen met de touchpad loopt daar niet door, en tekst kan zachter ogen bij fractionele schaling.
settings-keep-on-top-wayland-restart-desc = Het venster verandert bij de volgende start.

## App icon

settings-app-icon-note-linux = Wijzigt het pictogram in het appmenu, op het venster en in het systeemvak.
settings-app-icon-note = Wijzigt het pictogram op het venster, op de taakbalk, in het systeemvak en in het startmenu.
settings-app-icon-note-desktop = De snelkoppeling op het bureaublad is voor alle gebruikers geïnstalleerd, dus houdt die het pictogram waarmee hij is geïnstalleerd
settings-app-icon = App-pictogram
settings-preview = Voorbeeld
settings-preview-desc = Zo ziet het pictogram eruit op de taakbalk en in het systeemvak.
settings-app-icon-named = App-pictogram: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Klassiek
settings-app-icon-smile-ring = Glimlachring
settings-app-icon-rust-gear = Rust-tandwiel
settings-app-icon-waveform = Golfvorm
settings-app-icon-record = Plaat
settings-app-icon-lit-line = Verlichte lijn
settings-app-icon-duet = Duet
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Laat een Stream Deck-plug-in of een andere app op deze computer het afspelen bedienen en de songtekst tonen.
settings-stream-deck-playlists = Afspeellijsten beheren
settings-stream-deck-playlists-desc = Laat een Stream Deck-plug-in of andere controller je afspeellijsten opvragen en er nummers aan toevoegen.
settings-link-phone = Aeri op je telefoon
settings-link = Aeri Link
settings-link-desc = Speel af op deze computer of een gekoppelde telefoon, bedien beide vanaf het andere apparaat en houd ze gesynchroniseerd op je thuisnetwerk.
settings-link-pair = Telefoon koppelen
settings-link-pair-desc = Vraag een code op om op de telefoon in te typen. Beide moeten op hetzelfde netwerk zitten.
settings-link-show-code = Code tonen
settings-link-paired = Gekoppeld met { $name }.
settings-link-here-now = Nu verbonden
settings-link-here-moment = Zojuist voor het laatst hier
settings-link-here-minutes =
    { $count ->
        [one] { $count } minuut geleden voor het laatst hier
       *[other] { $count } minuten geleden voor het laatst hier
    }
settings-link-here-hours =
    { $count ->
        [one] { $count } uur geleden voor het laatst hier
       *[other] { $count } uur geleden voor het laatst hier
    }
settings-link-here-days =
    { $count ->
        [one] { $count } dag geleden voor het laatst hier
       *[other] { $count } dagen geleden voor het laatst hier
    }
settings-link-forget = Vergeten
settings-link-not-forgotten = Kon { $name } niet blijvend vergeten, dus het apparaat is de volgende keer dat Aeri start weer terug.
settings-link-your-phone = Je telefoon
settings-link-open-there = Open Aeri op je telefoon om te verbinden
settings-link-reconnecting = Opnieuw verbinden…
settings-link-reconnecting-to = Opnieuw verbinden met { $name }…
settings-link-not-moved = Kon de muziek niet naar { $name } verplaatsen
settings-link-not-back = Kon de muziek niet terughalen van { $name }
settings-link-cant-play = { $name } kan geen bestanden van deze computer afspelen
settings-link-their-song = Een nummer op { $name }
settings-link-share-sources = Mijn bronnen delen met { $name }
settings-link-share-sources-desc = Stuurt de adressen van je bronnen, inclusief eventuele sleutels erin, via de versleutelde verbinding naar { $name }.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } bron op deze computer zelf wordt overgeslagen.
       *[other] { $count } bronnen op deze computer zelf worden overgeslagen.
    }
settings-link-sources-added =
    { $count ->
        [one] { $count } bron van { $name } toegevoegd. Deze staat aan, maar wordt niet gebruikt voor downloads.
       *[other] { $count } bronnen van { $name } toegevoegd. Deze staan aan, maar worden niet gebruikt voor downloads.
    }
settings-link-share-plays = Mijn luistergeschiedenis delen met { $name }
settings-link-share-plays-desc = Stuurt de afgespeelde nummers uit je geschiedenis naar { $name } en neemt die van daar over via de versleutelde verbinding. Staat uit totdat je dit hier en op { $name } aanzet, omdat een samengevoegde geschiedenis lastig weer te scheiden is.
settings-link-sync = Nu synchroniseren
settings-link-sync-desc = Stuur telefoons nu wat hier is gewijzigd en vraag op wat daar is gewijzigd, in plaats van te wachten.
settings-link-sync-done = Alles wat synchroniseert is nagelopen en doorgegeven aan de telefoons.
settings-lastfm-connected = Je afgespeelde nummers worden naar het profiel van { $name } gescrobbeld.
settings-lastfm-allow = Geef Aeri toestemming op de Last.fm-pagina in je browser.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm is niet op tijd toegestaan
settings-lastfm-desc = Scrobble wat je afspeelt naar je Last.fm-profiel.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm is niet beschikbaar in deze build van Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm heeft je afgemeld. Verbind het opnieuw in Instellingen om te blijven scrobblen.
settings-disconnect = Verbinding verbreken
settings-connect = Verbinden
settings-listenbrainz-connected = Je afgespeelde nummers worden naar het profiel van { $name } gestuurd.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Wat je afspeelt wordt naar het profiel van { $name } op { $server } gestuurd.
settings-listenbrainz-desc = Stuur wat je afspeelt naar je ListenBrainz-profiel.
settings-user-token = Gebruikerstoken
settings-listenbrainz-token-hint = Plak je ListenBrainz-gebruikerstoken
settings-listenbrainz-token-link = Haal je token op bij listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = plak eerst je gebruikerstoken
settings-listenbrainz-token-refused = ListenBrainz heeft dat token niet geaccepteerd
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Laat leeg voor ListenBrainz, of plak het API-adres van een andere server
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = de server moet een webadres zijn, zoals https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = dat serveradres antwoordt niet als de ListenBrainz-API

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Systeem ({ $language })
settings-language = Taal
settings-language-desc = Taal van de app. Titels, namen en secties van YouTube Music gebruiken de hieronder gekozen taal voor nummerinformatie.
settings-language-restart-desc = De taal verandert de volgende keer dat je de app opent.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Nummerinformatie
settings-song-info-language = Taal van de nummerinformatie
settings-song-info-language-desc = Taal voor titels van nummers, namen van artiesten en albums en secties van YouTube Music, voor zover vertalingen beschikbaar zijn.
settings-song-info-country = Land voor hitlijsten en aanbevelingen
settings-song-info-country-desc = Het land waarop de hitlijsten en aanbevelingen zijn gebaseerd.
settings-sharing = Delen
settings-youtube-links = Kopiëren als YouTube-links
settings-youtube-links-desc = Gekopieerde en gedeelde links wijzen naar youtube.com in plaats van music.youtube.com.
settings-hidden-home = Verborgen op Home
settings-hidden-home-none = Er is niets verborgen. Om een sectie op Home te verbergen, gebruik je de ⋮ naast de titel.
settings-hidden-home-show = Tonen

## Window

settings-window = Venster
settings-window-on-top = Venster altijd op de voorgrond houden
settings-window-on-top-desc = Het volledige venster blijft boven andere vensters. De minispeler heeft een eigen instelling.
settings-open-on = Pagina bij opstarten
settings-open-on-desc = Kiest welke pagina bij het starten opent. Voor tabbladen in Bibliotheek moet je inloggen, behalve Downloads. Uitgelogd opent Home.
settings-home = Home
settings-close-to-tray-desc-linux = Houdt een pictogram in het systeemvak. Met × verberg je het venster en speelt de muziek door. Klik op het pictogram om het venster te tonen of te verbergen, of gebruik het menu om te tonen, te verbergen of af te sluiten. Op sommige bureaubladen, zoals GNOME, opent een klik het menu. Het muiswiel boven het pictogram verandert het volume, wanneer het bureaublad dit doorgeeft. Klik op het nummer in de mediabediening om het venster terug te halen. Ctrl+Q sluit de app.
settings-close-to-tray-desc-macos = Houdt een pictogram in de menubalk. Met × verberg je het venster daar en speelt de muziek door. Klik op het pictogram om het te tonen of te verbergen, of klik met rechts om te verbergen, te tonen of af te sluiten. Scrollen over het pictogram verandert het volume.
settings-close-to-tray-desc = Houdt een pictogram in het systeemvak. Met × verberg je het venster en speelt de muziek door. Klik op het pictogram om het venster te tonen of te verbergen, of klik met rechts om te verbergen, te tonen of af te sluiten.
settings-close-to-tray = Sluiten naar systeemvak
settings-autostart = Openen bij aanmelden
settings-autostart-desc = Start de app wanneer je je aanmeldt op je computer. ‘In het systeemvak’ schakelt ook ‘Sluiten naar systeemvak’ in.
settings-autostart-off = Uit
settings-autostart-window = In een venster
settings-autostart-minimized = Geminimaliseerd
settings-autostart-tray = In het systeemvak
settings-autostart-failed = Kon automatisch starten niet wijzigen: { $error }
settings-tray-click-plays = Klik op het systeemvakpictogram om af te spelen of te pauzeren
settings-tray-click-plays-desc = Een klik op het pictogram speelt af of pauzeert even later, in plaats van het venster te tonen of te verbergen. Dubbelklikken toont of verbergt het, net als klikken wanneer er niets af te spelen is.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Dit bureaublad heeft geen systeemvak voor het pictogram. Op GNOME voegt de AppIndicator-extensie er een toe.
settings-song-notifications-desc = Toont een melding met titel, artiest en hoes als er een nieuw nummer begint terwijl het venster geminimaliseerd is, in het systeemvak staat of achter andere vensters zit.
settings-song-notifications-unavailable = Vereist de geïnstalleerde app. Windows toont alleen meldingen van apps in het startmenu.
settings-song-notifications = Nummermeldingen
settings-media-controls = Mediabediening
settings-media-controls-desc = Toont het nummer in de mediabediening van het systeem, zoals de overlay die Windows toont voor de media- en volumetoetsen. Uit bereiken de mediatoetsen van het toetsenbord de app niet meer.
settings-close-to-tray-restart-desc = Op Wayland kun je het venster na een herstart verbergen in het systeemvak en weer terughalen. Tot die tijd minimaliseert × het venster.
settings-title-bar = Titelbalk
settings-title-bar-desc = Bepaalt wie de titelbalk en knoppen tekent. Automatisch gebruikt die van Aeri als de desktop er geen biedt, zoals GNOME op Wayland.
settings-title-bar-restart-desc = De titelbalk verandert bij de volgende start.
settings-collapse-sidebar = Zijbalk inklappen
settings-collapse-sidebar-desc = Toont alleen pictogrammen in de zijbalk voor smalle vensters. De menuknop bovenaan doet hetzelfde.
settings-draw-with = Weergeven met { $api }
settings-renderer-restart-desc = De app gebruikt de nieuwe renderer bij de volgende start.
settings-disable-rtss = RTSS-overlay uitschakelen
settings-disable-rtss-desc = Vraag RivaTuner Statistics Server om zijn FPS- en hardware-overlay niet boven dit venster te tonen.
settings-settings-file = Instellingenbestand
settings-settings-file-desc = Sla je voorkeuren op in een bestand, of haal ze daaruit, bijvoorbeeld op een andere computer. Je aanmelding en account staan er niet in, en ook niet het venster, het audioapparaat en de downloadmap van deze computer. Importeren herstart de app.
settings-export-settings = Exporteren…
settings-import-settings = Importeren…
settings-export-settings-title = Instellingen exporteren
settings-import-settings-title = Instellingen importeren
settings-rtss-restart-desc = De instelling voor de RTSS-overlay wordt actief vanaf de volgende start.

## Downloads

settings-downloads = Downloads
settings-downloads-note = Download nummers via hun menu of hele albums en afspeellijsten via hun pagina. Ze worden met hoes opgeslagen in de beste kwaliteit voor je account en spelen ook offline af.
settings-download-folder = Downloadmap
settings-change = Wijzigen
settings-open = Openen
settings-download-liked = Gelikete nummers downloaden
settings-download-liked-desc = Nummers die je leuk vindt worden meteen gedownload. Bij het aanzetten, en telkens als de app start, ook de gelikete nummers die er nog niet zijn. Alleen ingelogd; ongeveer 4 MB per nummer.
settings-keep-downloaded-playlists = Gedownloade afspeellijsten gesynchroniseerd houden
settings-keep-downloaded-playlists-desc = Een afspeellijst downloaden zet ook Gedownload houden aan, zodat nummers die er later bij komen ook worden gedownload. Alleen ingelogd.
settings-kept-cleanup = Nummers verwijderen die bewaarde afspeellijsten verlaten
settings-kept-cleanup-desc = Verwijdert het bestand van een nummer als het een afspeellijst verlaat die gedownload wordt gehouden, of als de like wordt ingetrokken terwijl Gelikete nummers downloaden aan staat. Nummers die je zelf hebt gedownload of die een andere bewaarde afspeellijst heeft, blijven, net als nummers die zijn gedownload voordat dit aan stond.
settings-folder-per-list = Elk album en elke afspeellijst in een eigen map opslaan
settings-folder-per-list-desc = Als je een album of afspeellijst via de pagina of het menu downloadt, worden de nummers in een map met die naam opgeslagen. Eerder gedownloade nummers blijven op hun plek.
settings-folder-per-artist = Albums in een map voor hun artiest zetten
settings-folder-per-artist-desc = Met de instelling hierboven aan komt de map van een album in een map met de naam van de artiest. Albums zonder dezelfde artiest op elk nummer, en afspeellijsten, blijven in de downloadmap. Albums die al gedownload zijn, blijven waar ze staan.
settings-file-lyrics = Songtekst in het bestand
settings-file-lyrics-desc = Gedownloade nummers bevatten de songtekst die je ziet, voor andere spelers. Gesynchroniseerde tekst wordt als LRC opgeslagen.
settings-file-lyrics-synced = Gesynchroniseerd
settings-file-lyrics-plain = Alleen tekst
settings-file-lyrics-off = Geen
settings-file-format = Bestandsformaat
settings-file-format-desc = Voor nummers die je vanaf nu downloadt. AAC speelt bijna overal af. Opus klinkt bij dezelfde grootte iets beter, maar sommige spelers en apparaten spelen het niet af.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (geconverteerd)
settings-file-format-mp3-desc = Voor nummers die je vanaf nu downloadt. MP3 speelt op elke speler en elk apparaat, maar wordt geconverteerd uit de stream van YouTube, dus klinkt het iets slechter dan AAC of Opus en zijn de bestanden groter.
settings-no-opus = Als een nummer geen Opus heeft
settings-no-opus-desc = Een paar nummers zijn er alleen als AAC.
settings-no-opus-aac = Opslaan als AAC
settings-no-opus-skip = Overslaan
settings-opus-as-ogg = Opus-downloads opslaan als .ogg
settings-opus-as-ogg-desc = Gebruik de bestandsextensie .ogg in plaats van .opus voor betere compatibiliteit met andere spelers. Er vindt geen conversie plaats; audio, hoesafbeelding, metadata en songteksten blijven identiek.
settings-opus-as-ogg-prompt = Ook { $count } bestaande .opus-bestand(en) hernoemen naar .ogg?
settings-opus-as-ogg-rename = Nu hernoemen
settings-opus-as-ogg-keep = Houden als .opus
settings-opus-as-ogg-renamed = { $count } .opus-bestand(en) hernoemd naar .ogg.

## Network

settings-network = Netwerk
settings-backup-stream = Reservestream als de muziek stopt
settings-backup-stream-desc = Als je bent ingelogd en YouTube een nummer stopt voor een botcontrole (dit kan met een VPN gebeuren), wordt een stream met video gebruikt. Verbruikt meer data.
settings-local-network = Speakers op je netwerk zoeken
settings-local-network-desc = Zoek naar AirPlay-, Chromecast- en DLNA-luidsprekers (veel tv's en slimme monitors zijn dat) op je netwerk om er muziek op af te spelen. Je firewall kan eenmalig om toestemming vragen.
settings-local-network-hint = Je firewall kan vragen om de app toe te laten
settings-airplay-searching = Speakers zoeken…
settings-speakers-searching-more = Meer zoeken…
settings-speakers-none = Geen speakers gevonden
settings-backup-stream-prompt-title = Afspelen gestopt
settings-backup-stream-prompt-body = YouTube heeft dit nummer gestopt voor een botcontrole. Dit kan met een VPN gebeuren. Je kunt het met een reservestream afspelen. Die bevat ook video en verbruikt meer data.
settings-backup-stream-prompt-enable = Inschakelen en opnieuw proberen
settings-backup-stream-prompt-settings = Instellingen
settings-backup-stream-prompt-dismiss = Nu niet
settings-proxy = Proxy
settings-proxy-use-system = Windows-instellingen gebruiken
settings-proxy-use-system-system = Systeeminstellingen gebruiken
settings-proxy-off = Geen proxy
settings-proxy-desc = Stuurt al het verkeer van Aeri via een proxy, inclusief nummers, songteksten, inloggen en Samen luisteren.
settings-proxy-windows-uses = Windows is ingesteld om { $proxy } te gebruiken.
settings-proxy-windows-none = Windows heeft geen proxy ingesteld. Aeri maakt rechtstreeks verbinding.
settings-proxy-environment-sets = De omgeving stelt { $proxy } in.
settings-proxy-environment-none = HTTPS_PROXY en ALL_PROXY zijn niet ingesteld. Aeri maakt rechtstreeks verbinding.
settings-windows-proxy = Windows-proxy
settings-system-proxy = Systeemproxy
settings-proxy-address = Proxyadres
settings-address = Adres
settings-saved = Opgeslagen
settings-save = Opslaan
settings-proxy-password-note = Een wachtwoord in het adres wordt opgeslagen in Windows Referentiebeheer.
settings-proxy-password-note-system = Een wachtwoord in het adres wordt bewaard in de sleutelbos van het systeem of, als die niet te gebruiken is, in een bestand dat alleen jij kunt lezen.
settings-checking = Controleren…
settings-proxy-test-desc = Controleert of YouTube Music met deze instelling antwoordt.
settings-test-connection = Verbinding testen
settings-test = Testen
settings-test-working = Verbinding gelukt. YouTube Music antwoordde binnen { $ms } ms.
settings-test-failed = Verbinding mislukt: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = dat is geen proxyadres, zoals http://127.0.0.1:8080
settings-proxy-scheme = gebruik een http://- of socks5://-adres
settings-proxy-no-host = het adres heeft een host nodig
settings-proxy-no-port = het adres heeft een poort nodig, zoals :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = er antwoordt niets op { $address }. Draait de proxy?
settings-proxy-timed-out = de proxy antwoordde niet op tijd.
settings-proxy-sign-in-refused = de proxy accepteerde de gebruikersnaam of het wachtwoord niet.
settings-proxy-not-found = kan het adres van die proxy niet vinden.
settings-proxy-restart-desc = De nieuwe proxy-instelling geldt vanaf de volgende start.
settings-dns = DNS over HTTPS
settings-dns-desc = Zoek serveradressen op via HTTPS in plaats van de systeem-DNS. Wordt genegeerd wanneer een proxy actief is.
settings-dns-desc-macos = Zoek serveradressen op via HTTPS in plaats van de systeem-DNS. Wordt genegeerd wanneer een proxy actief is; aanmeldvensters op macOS gebruiken nog steeds de systeem-DNS.
settings-dns-system = Systeem-DNS gebruiken
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = DNS-over-HTTPS-URL
settings-dns-custom-note = Elk RFC 8484 DNS-over-HTTPS-serveradres (https://).
settings-dns-not-an-address = dat is geen DNS-over-HTTPS-URL, zoals https://1.1.1.1/dns-query
settings-dns-scheme = gebruik een https://-adres
settings-dns-no-host = het adres heeft een host nodig
settings-dns-restart-desc = De nieuwe DNS-instelling wordt vanaf de volgende start gebruikt.

## Storage

settings-cache-cleared = Cache gewist. { $size } vrijgemaakt.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Minder dan 1 MB
settings-storage = Opslag
settings-clearing = Wissen…
settings-measuring = Berekenen…
settings-cache = Cache
settings-clear-cache = Cache wissen
settings-audio-cache = Afgespeelde nummers op schijf bewaren
settings-audio-cache-desc = Nummers die je afspeelt blijven in de cache, zodat opnieuw afspelen ze niet opnieuw downloadt. Downloads gaan nog steeds voor. Uit blijven de bewaarde nummers tot je de cache wist.
settings-audio-cache-limit = Ruimte voor afgespeelde nummers
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } van { $limit } gebruikt
settings-history = Luistergeschiedenis bewaren
settings-history-desc = Houdt voor je luisterstatistieken bij wat je afspeelt en hoeveel je ervan hoort. Blijft op deze computer, tenzij je dit deelt met een telefoon via Aeri Link. Uitgeschakeld wordt er niets nieuws bijgehouden.
settings-history-data = Luistergeschiedenis
settings-clear-history = Geschiedenis wissen
settings-export-history = Geschiedenis exporteren
settings-history-cleared = Luistergeschiedenis gewist
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] { $count } afspeelbeurt geëxporteerd
   *[other] { $count } afspeelbeurten geëxporteerd
    }

## Keyboard shortcuts

settings-play-pause = Afspelen / pauzeren
settings-space = Spatie
settings-next-previous-song = Volgend / vorig nummer
settings-ctrl = Ctrl
settings-volume-up-down = Volume hoger / lager
settings-shortcut-seek = 5 seconden terug / vooruit in het nummer
settings-shortcut-jump = Springen naar 0%, 10% … 90% van het nummer
settings-shortcut-now-playing = Speelt nu openen / sluiten
settings-shortcut-device = Wisselen tussen de twee vastgemaakte uitvoerapparaten
settings-shortcut-like = Het spelende nummer liken, of de like intrekken
settings-shortcut-command-palette = Opdrachtenpalet (pagina’s, instellingen, afspeellijsten en acties)
settings-shortcut-open-settings = Instellingen openen
settings-shortcut-toggle-window = Venster tonen of verbergen
settings-other-keyboard-shortcuts = Andere sneltoetsen in de app
settings-search = Zoeken
settings-shortcut-find-in-list = Zoeken in een nummerlijst
settings-shift = Shift
settings-lyrics-and-now-playing = Songteksten en Speelt nu
settings-shortcut-queue = Wachtrij tonen / verbergen
settings-shortcut-full-screen = Songtekst of video op volledig scherm
settings-shortcut-video-fill = Volledig scherm vullen of video passend maken
settings-mini-player-on-off = Minispeler aan / uit
settings-back-forward = Terug / vooruit
settings-alt = Alt
settings-shortcut-back-forward-mouse = Terug / vooruit met de muis
settings-side-buttons = Zijknoppen
settings-refresh-the-page = Pagina vernieuwen
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Inzoomen / uitzoomen
settings-shortcut-zoom-reset = Zoom terugzetten op 100%
settings-shortcut-leave = Volledig scherm, Speelt nu of selectie verlaten
settings-shortcut-undo = Ongedaan maken wat het laatste bericht aanbiedt
settings-shortcut-quit = Afsluiten, ook met Sluiten naar systeemvak aan
settings-esc = Esc

## Updates

settings-updates = Updates
settings-updates-dev-build = Updates werken alleen in de geïnstalleerde of draagbare app. Dit is een ontwikkelbuild.
settings-checking-for-updates = Zoeken naar updates…
settings-up-to-date = Je gebruikt de nieuwste versie ({ $version }).
settings-update-downloading = { $version } downloaden… { $percent }%
settings-update-ready = Versie { $version } is klaar. De installatie begint als je Aeri sluit.
settings-update-available = Versie { $version } is beschikbaar. { $step }
settings-update-failed = Controleren op updates is mislukt: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub beperkt het zoeken naar updates vanaf je netwerk. Probeer het opnieuw over { $minutes } minuut.
   *[other] GitHub beperkt het zoeken naar updates vanaf je netwerk. Probeer het opnieuw over { $minutes } minuten.
}
settings-version = Versie { $version }.
settings-automatic-updates-desc-packaged = Zoekt naar nieuwe versies en meldt wanneer er een verschijnt.
settings-automatic-updates-desc = Downloadt nieuwe versies op de achtergrond en installeert ze als je de app sluit.
settings-automatic-updates = Automatische updates
settings-update-channel = Updatekanaal
settings-nightly = Nachtelijke builds
settings-stable = Stabiel
settings-status = Status
settings-restart-to-update = Herstarten om bij te werken
settings-download = Downloaden
settings-check-now = Nu controleren
settings-another-copy = Andere installatie
settings-another-copy-desc = Aeri is ook geïnstalleerd via { $kind }. Verwijderopdracht: { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = het .deb-pakket
settings-another-copy-arch = het Arch-pakket
settings-another-copy-rpm = het .rpm-pakket
settings-whats-new = Nieuw in deze versie
settings-whats-new-in = Nieuw in { $version }

## About

settings-about-tagline = Een snelle, native client voor YouTube Music.
settings-copy = Kopiëren
settings-copy-version-tip = Dubbelklik om de versie te kopiëren
settings-version-copied = Versie gekopieerd
settings-log-files = Logbestanden
settings-log-files-desc = aeri.log van deze sessie en aeri.prev.log van de vorige sessie, om bij een bugrapport te voegen.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou en Better Lyrics TTML
settings-about-themes-credit = Gemaakt door de community, veel aangepast uit de Better Lyrics-themawinkel; elke kaart vermeldt de makers
settings-background = Achtergrond
settings-about-background-credit = Een port van Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Lettertypen en pictogrammen
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] Al { $shown } download
   *[other] Al { $shown } downloads
}
settings-counting-downloads = Downloads tellen…
settings-sing-desc = Download van Meezingen: { $size }
settings-sing-none = Niet gedownload
settings-sing-remove = Verwijderen
settings-sing-removed = Download van Meezingen verwijderd
settings-sing-remove-failed = Kan niet de hele download van Meezingen verwijderen: { $error }
