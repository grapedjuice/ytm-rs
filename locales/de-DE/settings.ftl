### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Wiedergabe
settings-lyrics = Liedtexte
settings-appearance = Darstellung
settings-connections = Verbindungen
settings-account = Konto
settings-general = Allgemein
settings-keyboard-shortcuts = Tastenkürzel
settings-about = Über die App
settings-content-and-ratings = Inhalte & Bewertungen
settings-advanced = Erweitert
# The headings the categories are grouped under, down the side.
settings-group-listening = Hören
settings-group-look = Aussehen
settings-group-accounts = Konten
settings-group-app = App
settings-group-more = Mehr
settings-section-text = Text und Größe
settings-section-layout = Anordnung
settings-section-motion = Bewegung
settings-section-between-songs = Zwischen Songs
settings-section-translation = Übersetzung und Umschrift
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Suchergebnisse
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Inhalte
settings-colours = Farben
settings-no-match = Keine Einstellung für „{ $query }“ gefunden
settings-title = Einstellungen
settings-search-box = Einstellungen suchen
settings-clear = Leeren
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Zum Übernehmen neu starten

## Account

settings-signed-in-desc = Über Google angemeldet. Startseite, Mediathek und Likes stammen aus diesem Konto. Die Anmeldung wird verschlüsselt in der Windows-Anmeldeinformationsverwaltung gespeichert.
settings-signed-in-desc-system = Über Google angemeldet. Startseite, Mediathek und Likes stammen aus diesem Konto. Die Anmeldung liegt im Schlüsselbund des Systems oder, wenn der nicht benutzt werden kann, in einer Datei, die nur du lesen kannst.
settings-sign-out = Abmelden
settings-channel = Kanal
settings-channel-desc = Dein Google-Konto und jeder darüber verwaltete YouTube-Kanal haben eine eigene Mediathek, eigene Likes, einen eigenen Verlauf und eigene Empfehlungen.
settings-not-signed-in = Nicht angemeldet
settings-not-signed-in-desc = Melde dich an, um deine Startseite, Mediathek und Likes zu sehen.
settings-sign-in-with-google = Mit Google anmelden
settings-sign-in-finish = Schließe die Anmeldung im geöffneten Fenster ab.
settings-sign-in-with-cookies = Mit Cookies anmelden
settings-sign-in-with-cookies-desc = Füge den Cookie-Header von youtube.com oder music.youtube.com aus deinem Browser ein.
settings-paste-cookies = Cookies einfügen
settings-open-in-browser = Im Browser öffnen
settings-cookie-instructions = Melde dich in einem privaten Browserfenster bei youtube.com oder music.youtube.com an und öffne die Entwicklertools (F12 oder ⌥⌘I auf einem Mac). Lade unter Netzwerk die Seite neu, klicke auf eine beliebige Anfrage und kopiere deren Cookie-Header. Schließe danach das private Fenster, ohne dich abzumelden, damit der Browser diese Anmeldung nicht weiter verwendet.
settings-cookie-hint = Cookie-Header (SAPISID=…; SID=…)
settings-sign-in = Anmelden
settings-no-channel = { $name } (kein Kanal)
settings-another-channel = Anderer Kanal
settings-channel-not-during-transfer = Während der Übertragung nicht verfügbar
settings-switching = Wird gewechselt…
settings-music-premium = Mein Konto hat YouTube Music Premium
settings-music-premium-desc = Aktivieren, wenn Titel mit Music Premium langsam starten. Sie starten dann über den schnelleren integrierten Player; lehnt YouTube einen Titel ab, wird er wie gewohnt abgespielt.

## Playback

settings-autoplay = Automatische Wiedergabe
settings-autoplay-desc = Spielt ähnliche Titel weiter, wenn die Warteschlange zu Ende ist.
settings-autoplay-from = Automatische Wiedergabe aus
settings-autoplay-from-desc = „Radio“ spielt Titel im selben Stil. „Ähnliche Titel“ fügt jeweils einen Titel aus „Könnte dir auch gefallen“ hinzu, sodass die Musik abwechslungsreicher ist.
settings-pick-up-queue = Warteschlange von anderen Geräten übernehmen
settings-pick-up-queue-desc = Wenn hier nichts spielt, die Warteschlange holen, die du zuletzt auf dem Telefon oder woanders abgespielt hast, pausiert. Braucht Premium.
settings-resume-on-open = Wiedergabe beim Öffnen der App fortsetzen
settings-resume-on-open-desc = Spielt den letzten Titel dort weiter, wo du aufgehört hast, auch wenn die App bei der Anmeldung im Infobereich startet.
settings-shuffle-mode = Zufallsmodus
settings-shuffle-mode-desc = „Ausgewogen“ verteilt Künstler und Alben gleichmäßig über die Warteschlange. „Echter Zufall“ mischt rein zufällig ohne Abstand zwischen Künstlern.
settings-shuffle-mode-balanced = Ausgewogen
settings-shuffle-mode-random = Echter Zufall
settings-shuffle-unplayed-albums = Nur noch nicht gespielte Albumtitel mischen
settings-shuffle-unplayed-albums-desc = Wenn du während eines Albums den Zufallsmodus einschaltest, werden als Nächstes nur Titel gemischt, die in dieser Warteschlange noch nicht begonnen haben.
settings-smart-shuffle = Smart Shuffle
settings-smart-shuffle-desc = Ermöglicht das Wechseln zu Smart Shuffle, das in einem festgelegten Abstand ähnliche Titel einmischt. Ausgeschaltet werden Empfehlungen entfernt und die Zufallswiedergabe bleibt zweistufig.
settings-shuffle-off = Zufallswiedergabe aus
settings-shuffle-tip-off = Zufallswiedergabe aus (klicken zum Einschalten)
settings-shuffle-tip-off-menu = Klicken für Zufallswiedergabe · Rechtsklick für Optionen
settings-shuffle-tip-on = Zufallswiedergabe an (klicken zum Ausschalten)
settings-shuffle-tip-on-smart = Zufallswiedergabe an (klicken für Smart Shuffle)
settings-shuffle-tip-smart = Smart Shuffle an (klicken zum Ausschalten)
settings-smart-shuffle-interval = Smart-Shuffle-Abstand
settings-smart-shuffle-interval-desc = Anzahl der Titel aus der Warteschlange, bevor ein empfohlener Titel eingemischt wird (Standard: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } Titel
       *[other] { $count } Titel
    }
settings-gapless-playback = Lückenlose Wiedergabe
settings-gapless-playback-desc = Spielt aufeinanderfolgende Titel ohne Pause, für Alben und Live-Aufnahmen, die ineinander übergehen.
settings-crossfade-songs = Titel überblenden
settings-crossfade-songs-desc = Der nächste Titel setzt ein, während der aktuelle ausklingt.
settings-crossfade-length = Überblenddauer
settings-crossfade-style = Überblendstil
settings-crossfade-style-desc = Gleichmäßig überblenden, sanft in die Überblendung hinein- und herausgehen oder den Bass etwa in der Mitte wechseln.
settings-crossfade-linear = Linear
settings-crossfade-smooth = Sanft
settings-crossfade-bass-swap = Basswechsel
settings-crossfade-when-skipping = Beim Überspringen überblenden
settings-crossfade-when-skipping-desc = Blendet auch beim Sprung zum nächsten Titel über. Zurückspringen oder Auswählen eines Titels wechselt sofort.
settings-skip-silence = Stille am Ende überspringen
settings-skip-silence-desc = Wird ein Titel in seiner zweiten Hälfte für ein paar Sekunden still, geht es mit dem nächsten weiter. Überspringt lange stille Enden und versteckte Titel danach.
settings-keep-screen-on = Bildschirm während der Musikwiedergabe eingeschaltet lassen
settings-keep-screen-on-desc = Während ein Titel läuft, bittet die App das System, den Bildschirm eingeschaltet zu lassen, wie bei einem Musikvideo. In jedem Fall verhindert laufende Musik, dass der Computer in den Ruhezustand wechselt.
settings-double-click-play = Titel per Doppelklick abspielen
settings-double-click-play-desc = Ein einfacher Klick hebt eine Titelzeile hervor, ohne in den Auswahlmodus zu wechseln; Doppelklick (oder ein Klick auf das Wiedergabesymbol auf dem Cover) startet die Wiedergabe. Strg-Klick, Umschalt-Klick oder Auswählen markieren weiterhin Zeilen.
settings-queue-up-next = „Zur Warteschlange“ als Nächstes abspielen
settings-queue-up-next-desc = Reiht zur Warteschlange hinzugefügte Titel vor den verbleibenden Playlist- und Autoplay-Titeln ein, in der Reihenfolge, in der du sie hinzufügst. Ist dies deaktiviert, landen sie vor dem nächsten Autoplay-Titel oder ganz am Ende, wenn es keine gibt.
settings-keep-queued-on-play = Warteschlange beim Abspielen von etwas anderem behalten
settings-keep-queued-on-play-desc = Behält mit „Als Nächstes abspielen“ oder „Zur Warteschlange hinzufügen“ ergänzte Titel vor der neuen Playlist, dem Album oder dem Titel, statt sie zu leeren.
settings-hide-disconnected-outputs = Nicht verfügbare Audioausgänge ausblenden
settings-hide-disconnected-outputs-desc = Blendet getrennte HDMI- und DisplayPort-Audioausgänge aus, an denen kein Monitor angeschlossen ist.
settings-hide-explicit-songs = Explizite Titel ausblenden
settings-hide-explicit-songs-desc = Blendet Titel mit E in Listen, Suche, Warteschlange und automatischer Wiedergabe aus. Laufende Titel werden zu Ende gespielt.
settings-hidden-artists = Ausgeblendete Interpreten
settings-hidden-artists-none = Keine Interpreten sind ausgeblendet. Zum Ausblenden nutze „Interpret ausblenden“ auf ihrer Seite oder im Menü eines Titels.
settings-hidden-songs = Ausgeblendete Titel
settings-hidden-songs-none = Keine Titel sind ausgeblendet. Zum Ausblenden nutze „Titel ausblenden“ im Menü.
settings-personal-search = Personalisierte Suchergebnisse
settings-personal-search-desc = YouTube Music sortiert Titel, Videos und das Top-Ergebnis für dein Konto. Ausgeschaltet erscheinen sie wie abgemeldet, wodurch exakte Titel oft besser gefunden werden.
settings-playlist-suggestions = Vorgeschlagene Titel in Playlists
settings-playlist-suggestions-desc = Unter deinen eigenen Playlists stehen Titel, die YouTube Music dafür vorschlägt, jeweils mit einer Schaltfläche zum Hinzufügen.
settings-show-podcasts = Podcasts anzeigen
settings-show-podcasts-desc = Zeigt Sendungen und Folgen in der Suche, einen Podcastfilter auf der Startseite und gespeicherte Podcasts in der Mediathek.
settings-show-comments = Kommentare anzeigen
settings-show-comments-desc = Zeigt neben „Als Nächstes“ und „Liedtexte“ den Tab „Kommentare“ mit Antworten und Sortierung nach „Top“ oder „Neueste“. Nach der Anmeldung kannst du kommentieren, antworten und Likes vergeben.
settings-use-youtubes-restricted-mode = Eingeschränkten Modus von YouTube verwenden
settings-use-youtubes-restricted-mode-desc = YouTube blendet zusätzlich Inhalte aus, die es als nicht jugendfrei einstuft. Gilt für alle danach geladenen Seiten.

## Song ratings

settings-song-ratings = Titelbewertungen
settings-ratings-player-button = „Mag ich nicht“ im Player
settings-ratings-player-button-desc = Zeigt den Daumen nach unten neben dem Herz an.
settings-ratings-list-icons = Bewertungen in Titellisten
settings-ratings-list-icons-desc = Zeigt Bewertungen neben der Dauer. Zeige mit der Maus auf einen unbewerteten Titel, um den Like-Button einzublenden.
settings-ratings-dim-disliked = Titel mit „Mag ich nicht“ abblenden
settings-ratings-dim-disliked-desc = Zeigt Titel mit „Mag ich nicht“ in Listen in gedämpften Farben an.
settings-ratings-skip-disliked = Bei „Mag ich nicht“ weiterschalten
settings-ratings-skip-disliked-desc = Springt weiter, sobald YouTube Music die Bewertung bestätigt. Beim gemeinsamen Hören folgen Gäste der Wiedergabe des Gastgebers.
settings-ratings-dislike-notices = Hinweise zu „Mag ich nicht“
settings-ratings-dislike-notices-desc = Zeigt beim Speichern oder Entfernen von „Mag ich nicht“ einen Hinweis an.
settings-ratings-unlike-notices = Hinweise beim Entfernen von Likes
settings-ratings-unlike-notices-desc = Bietet „Rückgängig“ an, bevor das Entfernen an YouTube Music gesendet wird.
settings-ratings-safe-likes = Likes vor versehentlichem Entfernen schützen
settings-ratings-safe-likes-desc = Halte den Like-Button gedrückt, um ein Like zu entfernen.
settings-ratings-hold-to-remove = Zum Entfernen des Likes gedrückt halten

## Sound

settings-sound = Ton
settings-volume-normalization = Lautstärke normalisieren
settings-logarithmic-volume = Logarithmische Lautstärke
settings-logarithmic-volume-desc = Passt den Lautstärkeregler dem menschlichen Gehör an und gibt leisen Stufen mehr Platz.
settings-volume-step = Lautstärkeschritt
settings-volume-step-desc = Wie weit eine Raststufe des Mausrads oder Lauter / leiser die Lautstärke bewegt.
settings-fade-when-pausing = Sanftes Ausblenden beim Pausieren
settings-fade-when-pausing-desc = Blendet die Musik beim Pausieren innerhalb von 0,2 Sekunden aus und beim Fortsetzen wieder ein. Ausgeschaltet stoppt und startet sie sofort.
settings-high-quality-audio = Hohe Audioqualität
settings-high-quality-audio-desc = 256 statt 128 kbit/s für Konten mit YouTube Premium. Gilt ab dem nächsten Titel.
settings-output-device = Wiedergabe auf
settings-output-device-desc = Wo die Musik spielt: die Lautsprecher oder Kopfhörer dieses Computers oder ein Lautsprecher im Netzwerk (mit Lautsprecher im Netzwerk suchen an). Ein gewähltes, das nicht da ist, überlässt es bis zur Rückkehr dem Windows-Standard.
settings-output-device-desc-system = Wo die Musik spielt: die Lautsprecher oder Kopfhörer dieses Computers oder ein Lautsprecher im Netzwerk (mit Lautsprecher im Netzwerk suchen an). Ein gewähltes, das nicht da ist, überlässt es bis zur Rückkehr dem Systemstandard.
settings-pinned-devices = Angeheftete Geräte
settings-pinned-devices-desc = Heftet zwei Soundkarten an; das Tastenkürzel wechselt die Wiedergabe zwischen ihnen. Lege das Kürzel unter Einstellungen › Tastenkürzel fest.
settings-pin-a = A anheften
settings-pin-b = B anheften
settings-pin-none = Nichts angeheftet
settings-this-computer = Dieser Computer
settings-on-your-network = In deinem Netzwerk
settings-playing-on = Wiedergabe auf { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Wiedergabe auf: { $name }
settings-connecting-to = Verbinden mit { $name }…
settings-couldnt-play-on = Wiedergabe auf { $name } nicht möglich: Wiedergabe auf diesem Computer
settings-windows-default = Windows-Standard
settings-system-default = Systemstandard
settings-not-connected = { $name } (nicht verbunden)
settings-normalization-off-desc = Titel behalten ihre ursprüngliche Lautstärke. „Normal“ bringt sie alle auf denselben Pegel, „Laut“ auf denselben, höheren, und „Leise“ auf denselben, niedrigeren.
settings-normalization-loud-desc = Titel klingen auf demselben, höheren Pegel, 3 dB über „Normal“: laute werden weniger abgesenkt, leise um bis zu 6 dB angehoben.
settings-normalization-normal-desc = Titel klingen gleich laut. Laute werden wie bei YouTube Music abgesenkt, leise um bis zu 6 dB angehoben.
settings-normalization-quiet-desc = Titel klingen gleich laut auf niedrigerem Niveau. Laute werden stärker abgesenkt, sodass leise selten angehoben werden müssen.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Dieser Titel: keine Lautheitsangabe von YouTube, er wird unverändert abgespielt.
settings-normalization-song-level = Dieser Titel: bereits auf dem Zielpegel.
settings-normalization-song-up = Dieser Titel: um { $db } dB lauter.
settings-normalization-song-down = Dieser Titel: um { $db } dB leiser.
settings-headphone-crossfeed = Crossfeed für Kopfhörer
settings-headphone-crossfeed-desc = Mischt etwas Bass des jeweils anderen Kanals hinzu, ähnlich wie bei Lautsprechern vor dir. Das macht stark seitlich gemischte Titel über Kopfhörer angenehmer.
settings-mono-audio = Mono-Audio
settings-mono-audio-desc = Gibt beide Kanäle auf beiden Seiten wieder, etwa für einen einzelnen Ohrhörer oder einseitiges Hören.
settings-balance = Balance
settings-balance-desc = Verschiebt den Ton nach links oder rechts. Eine Seite wird lauter, die andere leiser, bei gleicher Gesamtlautstärke.
settings-centre = Mitte

## Equalizer

settings-equalizer = Equalizer
settings-equalizer-desc = Passt den Klang von tiefen Bässen bis zu den Höhen an. Das wirkt nur auf deinen Ton. Downloads und andere Teilnehmer einer gemeinsamen Sitzung bleiben unberührt.
settings-preset = Voreinstellung
settings-custom = Benutzerdefiniert
settings-equalizer-preset = Equalizer-Voreinstellung
# The equalizer's presets.
settings-eq-flat = Neutral
settings-eq-bass-boost = Bass-Boost
settings-eq-treble-boost = Höhen-Boost
settings-eq-vocal = Gesang
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Elektronisch
settings-eq-acoustic = Akustisch
settings-eq-classical = Klassik
settings-eq-late-night = Spätabends
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Equalizer Bänder Bass Mitten Höhen Frequenz
settings-prevent-clipping = Übersteuerung verhindern
settings-prevent-clipping-desc = Senkt den Gesamtpegel entsprechend der Anhebung der Frequenzbänder. So verzerren laute Titel seltener.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Geschwindigkeit und Effekte
settings-playback-speed-desc = Titel schneller oder langsamer, in einer anderen Tonart, mit Hall oder mehr Bass abspielen, auch über eine Schaltfläche in der Playerleiste. Liedtexte bleiben synchron. Bei jedem Start von Aeri wieder normal, außer bei Titeln, für die du es gemerkt hast.
settings-speed = Geschwindigkeit
settings-podcast-speed = Podcast-Geschwindigkeit
settings-podcast-speed-desc = Podcast-Folgen werden stattdessen mit dieser Geschwindigkeit abgespielt und sie bleibt beim nächsten Start von Aeri erhalten. Die Geschwindigkeit in der Playerleiste ändert sie während einer Folge.
settings-keep-pitch = Tonhöhe beibehalten
settings-keep-pitch-desc = Schneller oder langsamer, ohne dass es höher oder tiefer klingt. Ausgeschaltet ändert sich die Tonhöhe mit der Geschwindigkeit, wie bei einer Schallplatte.
settings-transpose = Transponieren
settings-transpose-desc = Höher oder tiefer in Halbtönen bei gleicher Geschwindigkeit. 12 ist eine Oktave.
settings-reverb = Hall
settings-reverb-desc = Titel klingen, als würden sie in einem Raum oder einer Halle gespielt. Nur du hörst es: Downloads erhalten ihn nicht.
settings-reverb-room-size = Raumgröße
settings-reverb-room = Raum
settings-reverb-hall = Halle
settings-reverb-big-hall = Große Halle
settings-bass-desc = Hebt die Tiefen zusätzlich zum Equalizer an. Nur für dich hörbar: Downloads bleiben unverändert.
settings-playback-speed-jam-note = Beim gemeinsamen Hören gilt die normale Geschwindigkeit, damit alle dasselbe hören.
settings-playback-speed-phone-note = Dein Handy spielt ab, in eigenem Tempo und ohne diese Effekte. Sie sind wieder aktiv, sobald die Musik auf diesem Computer läuft.
settings-remembered-songs = Gemerkte Titel
settings-remembered-eq = Equalizer: { $preset }
settings-remembered-forget = Vergessen
settings-remembered-forget-all = Alle vergessen
settings-remembered-count =
    { $count ->
        [one] { $count } Titel
       *[other] { $count } Titel
    }
settings-sources = Quellen
settings-sources-empty = Füge eine eigene Audioquelle hinzu, dann spielen Titel von dort, wenn sie sie hat. Aeri stellt keine Quellen bereit.
settings-sources-note = Sie werden in dieser Reihenfolge vor YouTube Music gefragt. Änderungen gelten ab dem nächsten Titel.
settings-sources-downloads = Von Quellen herunterladen
settings-sources-downloads-desc = Titel, die du herunterlädst, kommen von deinen Quellen, wenn sie sie haben. Die Originaldatei bleibt erhalten, außer Downloads sind auf MP3 gestellt. Verlustfreie Dateien können zehnmal so groß oder größer sein, auch bei automatisch heruntergeladenen Titeln.
settings-source-address = Quelladresse
settings-source-add = Hinzufügen
settings-source-kept-note = Die Adresse wird in der Windows-Anmeldeinformationsverwaltung gespeichert oder, wenn die nicht benutzt werden kann, in einer Datei, die nur du lesen kannst.
settings-source-kept-note-system = Die Adresse liegt im Schlüsselbund des Systems oder, wenn der nicht benutzt werden kann, in einer Datei, die nur du lesen kannst.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) hinzugefügt.
# Under the source address, when it can't be added.
settings-source-bad-address = Das ist keine Adresse, die eine Quelle haben kann.
settings-source-insecure = Verwende eine https://-Adresse. Einfaches http:// funktioniert nur auf diesem Computer oder in deinem Heimnetzwerk.
settings-source-unreachable = Zu dieser Adresse konnte keine Verbindung hergestellt werden. Sie ist vielleicht nicht erreichbar oder von deinem Netzwerk oder Internetanbieter blockiert.
settings-source-not-a-source = Diese Adresse hat nicht wie eine Quelle geantwortet.
settings-source-no-search = Diese Quelle kann keine Titel nachschlagen und kann daher nicht verwendet werden.
settings-source-declined = Diese Quelle nimmt keine Anfragen von Aeri an.
settings-source-already-added = Diese Quelle ist schon in deiner Liste.
settings-source-save-failed = Deine Quellen konnten nicht gespeichert werden: { $error }
settings-source-answered = Diese Quelle hat geantwortet.

## Music videos

settings-music-videos = Musikvideos
settings-songs-not-videos = Songs statt Musikvideos abspielen
settings-songs-not-videos-desc = Wenn YouTube Music eine Albumaufnahme hat, spielt sie anstelle des offiziellen Videos, ohne dessen Intros, Einlagen oder Extraschnitte. Die Listen behalten ihre Einträge.
settings-show-music-videos = Musikvideos anzeigen
settings-show-music-videos-desc = Musikvideos laufen als Bewegtbild mit eigenem Ton und ohne Liedtext. Ist das aus und werden Songs bevorzugt, fehlt bei Songs der Umschalter „Titel / Video“. Musikvideos behalten ihn.
settings-video-quality = Videoqualität
settings-video-quality-desc = Musikvideos nutzen diese Auflösung oder die nächstniedrigere verfügbare. 1080p benötigt etwa dreimal so viel Leistung wie 720p und kann langsamere Rechner überfordern.
settings-ambient-light = Umgebungsbeleuchtung
settings-ambient-light-desc = Lässt die aktuelle Wiedergabe in den Farben des Videos leuchten.
settings-animated-covers = Animierte Cover
settings-animated-covers-desc = Animiert Albumcover in der aktuellen Wiedergabe, wenn Apple Music einen Clip hat. Dafür werden Titel und Interpret jedes Songs an Apple Music gesendet.
settings-hide-videos-in-search = Videos in der Suche ausblenden
settings-hide-videos-in-search-desc = Zeigt in der Suche nur Titel, Alben, Interpreten und Playlists.
settings-home-music-videos = Musikvideos auf der Startseite anzeigen
settings-home-music-videos-desc = Musikvideo-Bereiche und Videos in deinem Startseiten-Feed anzeigen, statt sie auszublenden.
settings-widescreen-home-videos = Breitbild-Vorschaubilder auf der Startseite
settings-widescreen-home-videos-desc = Musikvideos auf der Startseite im 16:9-Breitbild zeigen, statt sie zu Quadraten zuzuschneiden.
settings-skip-non-music-parts = Passagen ohne Musik überspringen
settings-skip-non-music-parts-desc = Überspringt von der SponsorBlock-Community markierte Gespräche, Einlagen und Werbepausen in Musikvideos. Albumaufnahmen enthalten solche Passagen nicht.

## Lyrics

settings-romanization = Umschrift
settings-romanization-desc = Schreibt Japanisch, Koreanisch, Chinesisch, Kyrillisch und andere Schriften in lateinischen Buchstaben. Läuft synchron zum Liedtext, wenn die Quelle Zeitdaten liefert.
settings-skip-romanization = Diese Sprachen nicht romanisieren
settings-skip-romanization-desc = Behält die Originalschrift für diese Sprachen bei, auch wenn die Liedtextquelle keine Sprache angibt. Übersetzungen funktionieren weiterhin.
settings-roman-only = Nur umgeschriebene Liedtexte
settings-roman-only-desc = Zeigt die Umschrift anstelle jeder Zeile. Wo keine Umschrift verfügbar ist, bleibt das Original.
settings-translation = Übersetzung
settings-translation-desc = Übersetzungen stammen von Unison oder ersatzweise von Google. Mitgelieferte Übersetzungen haben Vorrang.
settings-translate-into = Übersetzen in
settings-translate-fallback = Ausweichsprache für Übersetzungen
settings-translate-fallback-desc = Wird verwendet, wenn der Liedtext bereits in der Haupt-Übersetzungssprache vorliegt.
settings-translate-fallback-none = Keine
settings-skip-translation = Diese Sprachen nicht übersetzen
settings-skip-translation-desc = Behält den Original-Liedtext in diesen Sprachen bei. Die Umschrift funktioniert weiterhin.
settings-lyrics-look = Liedtextstil
settings-lyrics-look-desc = Liedtexte eines anderen installierten Designs, während der Rest der App deines behält.
settings-text-size = Textgröße
settings-text-size-desc = Vergrößert oder verkleinert den Liedtext ausgehend von der Größe des Designs.
settings-larger = Größer
settings-smaller = Kleiner
settings-line-weight = Schriftstärke
settings-line-weight-desc = Wie fett der Liedtext erscheint, statt der Vorgabe des Designs.
settings-theme-default = Wie im Design
settings-lyrics-font = Liedtext-Schriftart
settings-lyrics-font-desc = Nur für die Liedtextzeilen. Umschrift und Übersetzung behalten die Schriftart der App.
settings-lyrics-font-app = Schriftart der App
settings-weight-light = Leicht
settings-weight-regular = Normal
settings-weight-medium = Mittel
settings-weight-semibold = Halbfett
settings-weight-bold = Fett
settings-weight-extra-bold = Extrafett
settings-translation-size = Größe der Übersetzung
settings-translation-size-desc = Zeigt übersetzte und lateinisch umschriebene Zeilen neben dem Liedtext größer oder kleiner an. 100 % entspricht dem Design.
settings-quick-line-changes = Schneller Zeilenwechsel
settings-quick-line-changes-desc = Die nächste Zeile rückt schnell nach, wie bei Better Lyrics. Ausgeschaltet bestimmt das Design das Tempo.
settings-lyrics-full-frame-rate = Liedtexte mit Bildschirm-Bildrate
settings-lyrics-full-frame-rate-desc = Animiert synchrone Texte mit der Bildwiederholrate des Monitors, etwa 144 statt 60 FPS bei 144 Hz. Das ist flüssiger, belastet aber Prozessor und Grafikkarte stärker.

## Lyrics timing

settings-lyrics-timing = Liedtext-Synchronisierung
settings-timing-offset = Zeitversatz
settings-timing-offset-desc = Verschiebt alle Liedtexte nach hinten (+) oder vorn (−).
settings-word-synced-trim = Feinabgleich für Wörter
settings-word-synced-trim-desc = Zusätzlicher Versatz für silben- und wortsynchrone Liedtexte.
settings-line-synced-trim = Feinabgleich für Zeilen
settings-line-synced-trim-desc = Zusätzlicher Versatz für zeilensynchrone Liedtexte.
settings-later = Später
settings-earlier = Früher

## Lyrics sources

settings-netease-source-desc = Sucht den Titel bei NetEase Cloud Music nach Titel, Interpret und Länge. Stark bei chinesischen Titeln und oft mit chinesischer Übersetzung und Umschrift.
settings-lyrics-sources = Liedtextquellen
settings-lyrics-sources-note = Die Quellen werden in dieser Reihenfolge geprüft. Deaktiviere eine, um sie zu überspringen. Für einzelne Titel kannst du im ⋯-Menü der aktuellen Wiedergabe eine andere wählen.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) und KuGou (Legato) funktionieren nur in offiziellen Aeri-Releases. Die anderen Quellen funktionieren auch hier.
settings-lower = Nach unten
settings-higher = Nach oben

## Appearance

settings-mode-desc-windows = Helle oder dunkle Seiten in jedem Design. „System“ folgt dem App-Modus von Windows. Die aktuelle Wiedergabe bleibt dunkel über dem Cover.
settings-mode-desc = Helle oder dunkle Seiten in jedem Design. „System“ folgt der Systemeinstellung. Die aktuelle Wiedergabe bleibt dunkel über dem Cover.
settings-mode = Modus
settings-accent-desc-file = Übernimmt Akzent- und Textfarbe sowie optional den Hintergrund aus theme.conf. Änderungen greifen wenige Sekunden nach dem Speichern. Auch wallust oder pywal können die Datei schreiben.
settings-accent-desc-windows = Verwendet die Farbe des Designs, die Windows-Akzentfarbe, eine Farbdatei oder deine eigene Farbe.
settings-accent-desc = Verwendet die Farbe des Designs, eine Farbdatei oder deine eigene Farbe.
settings-accent-colour = Akzentfarbe
settings-edit-file = Datei bearbeiten
settings-custom-accent-colour = Eigene Akzentfarbe
settings-accent-coloured-controls = Bedienelemente in Akzentfarbe
settings-accent-coloured-controls-desc = Färbt Wiedergabeknopf und Lautstärkeregler wie die Fortschrittsleiste in der Akzentfarbe.
settings-always-show-seek-knob = Positionsregler immer anzeigen
settings-always-show-seek-knob-desc = In Designs mit Positionsregler bleibt dieser auch ohne Mauszeiger auf der Fortschrittsleiste sichtbar.
settings-waveform-seek-bar = Wellenform-Fortschrittsleiste
settings-waveform-seek-bar-desc = Zeigt über der Fortschrittslinie in „Aktuelle Wiedergabe“ – und sonst beim Zeigen auf die Linie – wie laut der Titel verläuft. Erscheint, sobald der Titel heruntergeladen ist.
settings-quality-badge = Qualität neben dem Titelnamen
settings-quality-badge-desc = Zeigt das Audioqualitäts-Abzeichen neben dem Titelnamen statt in der Kopfzeile von Aktuelle Wiedergabe.
settings-centered-search-bar = Zentrierte Suchleiste
settings-centered-search-bar-desc = Platziert das Suchfeld in der Mitte der oberen Leiste statt neben den Navigationsschaltflächen.
settings-artist-column = Interpretenspalte in Titellisten
settings-artist-column-desc = Zeigt Interpreten in breiten Titellisten in einer eigenen Spalte statt unter dem Titel.
settings-playlist-track-numbers = Titelnummern in Playlists
settings-playlist-track-numbers-desc = Zeigt in Playlists die Positionsnummer jedes Titels links neben dem Cover an.
settings-hide-covers = Cover ausblenden
settings-hide-covers-desc = Lässt jedes Cover als neutrale Kachel und lädt keine Bilder, sodass Hintergrund- und Akzentfarben vom Design statt vom Titel kommen.
settings-animated-background = Animierter Hintergrund
settings-animated-background-desc = In Designs mit bewegtem Hintergrund driftet das Albumcover langsam im Hintergrund.
settings-background-speed = Tempo des Hintergrunds
settings-background-speed-desc = Wie schnell sich der Hintergrund bewegt, bei Designs mit bewegtem Hintergrund. 100 % entspricht dem Design.
settings-faster = Schneller
settings-slower = Langsamer
settings-background-brightness = Helligkeit des Hintergrunds
settings-background-brightness-desc = Macht das Cover hinter der aktuellen Wiedergabe und den Seiten heller oder dunkler. 100 % entspricht dem Design.
settings-brighter = Heller
settings-darker = Dunkler
settings-animation-speed = Animationsgeschwindigkeit
settings-animation-speed-desc = Wie schnell Seiten, Menüs und Bereiche sich bewegen und einblenden. Liedtexte bleiben synchron zum Titel. 100 % ist die Geschwindigkeit des Designs.
settings-high-refresh = Hohe Bildwiederholrate
settings-high-refresh-desc = Wiedergabe und Animationen laufen so schnell wie dein Bildschirm aktualisiert, z. B. mit 120 fps. Verbraucht mehr Strom, solange das Fenster sichtbar ist.
settings-smooth-scrolling = Sanftes Scrollen
settings-smooth-scrolling-desc = Raststufen des Mausrads gleiten weich. Ausgeschaltet springt jede Stufe sofort. Touchpads scrollen in beiden Fällen gleich.
settings-always-show-scrollbars = Bildlaufleisten immer anzeigen
settings-always-show-scrollbars-desc = Zeigt Bildlaufleisten auch in Designs an, die sie ausblenden.
settings-compact-collection-actions = Kompakte Playlist-Kopfzeilenaktionen
settings-compact-collection-actions-desc = Nutzt Symbolschaltflächen für Bibliothek und Herunterladen, verschiebt Auswählen und Radio ins Überlaufmenü und setzt Suche und Sortieren in eine eigene Zeile über den Titeln.
settings-rubber-band-scrolling = Gummiband-Scrollen
settings-rubber-band-scrolling-desc = Eine Seite lässt sich über den oberen oder unteren Rand ziehen und springt zurück. Ausgeschaltet stoppt sie an ihren Enden.
settings-flat-background = Flacher Hintergrund
settings-flat-background-desc = Eine Farbe hinter den Seiten und „Jetzt läuft“, ohne Albumcover und ohne Farbverlauf.
settings-flat-background-colour = Hintergrundfarbe
settings-frosted-glass = Milchglas
settings-frosted-glass-desc = In Designs mit diesem Effekt wird der Hintergrund von Menüs und schwebenden Leisten weichgezeichnet. Ausgeschaltet sind sie etwas undurchsichtiger.
settings-np-playlist = Playlist-Link in „Aktuelle Wiedergabe“
settings-np-playlist-desc = Wenn „Als Nächstes“ ausgeblendet ist, wird die Playlist in der Kopfzeile angezeigt. Klicke auf ihren Namen, um den aktuellen Titel zu finden.
settings-up-next-beside-lyrics = Warteschlange neben Liedtexten
settings-up-next-beside-lyrics-desc = In „Aktuelle Wiedergabe“ können die Schaltflächen für Liedtexte und Warteschlange (sowie L und Q) gleichzeitig aktiv sein, mit der Warteschlange in einer Spalte neben dem Liedtext. Benötigt ein breites Fenster und ein Design, das das Cover neben dem Liedtext zeigt.
settings-np-look = Ansicht von „Aktuelle Wiedergabe“
settings-np-look-desc = Wie „Aktuelle Wiedergabe“ den Titel darstellt. Die Punkte unter dem Cover ändern sie ebenfalls.
settings-np-rest = Steuerelemente ausblenden
settings-np-rest-desc = In „Aktuelle Wiedergabe“ blenden sich Schaltflächen, Player-Leiste und Mauszeiger aus, während Musik läuft und nichts bewegt wird. Bewege die Maus, um sie wieder einzublenden.
settings-lyrics-hide-bar = Playerleiste bei Liedtexten ausblenden
settings-lyrics-hide-bar-desc = In der Aktuellen Wiedergabe fährt die Leiste weg, während Liedtexte angezeigt werden. Zeige an den unteren Fensterrand, um sie zurückzuholen.
settings-lyrics-hide-title = Titel und Interpret bei Liedtexten ausblenden
settings-lyrics-hide-title-desc = In „Aktuelle Wiedergabe“ steht das Cover für sich allein, während Liedtexte angezeigt werden.
settings-classic-title-bar = Klassische Titelleiste
settings-classic-title-bar-desc = Eckige Fensterschaltflächen oben rechts, statt in einer Aussparung. Die Schaltflächen der aktuellen Wiedergabe und die Kontoschaltfläche liegen daneben.
settings-pulse-with-the-music = Im Takt pulsieren
settings-pulse-with-the-music-desc = In Designs mit bewegtem Hintergrund dehnt er sich im Takt der Musik aus.
settings-visualizer = Visualizer
settings-visualizer-desc = Balken am unteren Rand der aktuellen Wiedergabe bewegen sich mit der Musik, in der Akzentfarbe.
settings-dim-bright-covers = Helle Cover abdunkeln
settings-dim-bright-covers-desc = Dunkelt den Hintergrund heller Cover ab, damit Texte und Titel lesbar bleiben. Dunkle Cover behalten ihre Helligkeit.
settings-font = Schriftart
settings-font-desc = Schriftart für die App und die Liedtexte. Jede installierte Schriftart ist verfügbar, etwa eine für deine Sprache.
settings-themes = Designs
settings-themes-included-note = Jedes Design gestaltet Hintergrund, Liedtexte, Cover, Playerleiste und den Rest der App neu, und alle Einstellungen oben funktionieren in jedem davon. Aeri enthält diese beiden, und unten kannst du weitere installieren.
settings-zoom = Zoom
settings-zoom-desc = Ändert die Größe der Oberfläche. Strg + Plus und Strg + Minus tun dasselbe. Strg + 0 stellt 100 % wieder her.
settings-window-material-desc = Verwendet das Material von Windows 11 als Seitenhintergrund.
settings-window-material-desc-needs-opengl = Verwendet hinter den Seiten das Material von Windows 11. Benötigt OpenGL.
settings-window-material = Fenstermaterial
settings-window-material-restart-desc = Das Fenstermaterial ändert sich beim nächsten Start.
settings-themes-font = Schriftart des Designs
settings-installed-on-this-pc = Auf diesem PC installiert
settings-looking-for-fonts = Schriftarten werden gesucht…

## Mini player

settings-pill-mini-player-desc = Experimentell. Zeigt die Bedienelemente an, wenn du auf die kleine Kapsel zeigst. Ein Doppelklick öffnet das ganze Fenster.
settings-pill-mini-player-desc-needs-opengl = Experimentell. Zeigt die Bedienelemente an, wenn du auf die kleine Kapsel zeigst. Benötigt OpenGL.
settings-mini-player = Miniplayer
settings-auto-mini-player = Bei Fokusverlust zum Miniplayer wechseln
settings-auto-mini-player-desc = Wenn du zu einer anderen App wechselst, wird das Fenster zum Miniplayer. Kehrst du zu Aeri zurück, kommt das volle Fenster wieder; ein Klick auf den Miniplayer behält ihn.
settings-pill-mini-player = Kapselförmiger Miniplayer
settings-mini-autohide = Steuerung automatisch ausblenden
settings-mini-scroll-action = Scroll-Aktion
settings-mini-scroll-action-desc = Was das Scrollen über dem Miniplayer bewirkt.
settings-mini-scroll-volume = Lautstärke
settings-mini-scroll-seek = Im Titel spulen
settings-mini-swipe = In eine Ecke wischen
settings-mini-autohide-desc = Im Liedtextmodus gleiten die obere Leiste und die Steuerung weg, und nur der Liedtext bleibt. Sie kommen zurück, wenn du auf den Miniplayer zeigst.
settings-mini-next-line = Nächste Textzeile anzeigen
settings-mini-next-line-desc = Zeigt die nächste Zeile gedimmt unter der aktuellen an, wenn beide Zeilen passen.
settings-mini-translation = Liedtextübersetzungen anzeigen
settings-mini-translation-desc = Wenn die Übersetzung unter Liedtexte an ist, die Übersetzung unter jeder Zeile auf der Karte oder an ihrer Stelle auf der Kapsel zeigen.
settings-mini-pill-extended = Kapsel im Liedtextmodus ausgeklappt lassen
settings-mini-pill-extended-desc = Der Miniplayer bleibt auf der Breite beim Daraufzeigen, solange der Liedtext zu sehen ist, und die Zeile hat mehr Platz. Daraufzeigen zeigt weiter die Steuerung.
settings-mini-pill-snap = Nach dem Ziehen einrasten
settings-mini-pill-snap-desc = Eine Kapsel, die du nahe einer Bildschirmecke oder nahe der Mitte des oberen oder unteren Rands loslässt, gleitet an diese Stelle. Überall sonst bleibt sie liegen.
settings-mini-cover-bg = Hintergrund mit dem Cover
settings-mini-cover-bg-desc = Das Cover des Titels füllt die Karte des Miniplayers, abgedunkelt hinter Liedtext und Steuerung.
settings-mini-cover-blur = Weichzeichner des Covers
settings-mini-cover-opacity = Deckkraft des Covers
settings-mini-pill-opacity = Deckkraft der Kapsel
settings-mini-pill-opacity-desc = Wie deckend der Hintergrund der Kapsel ist und der der Karte ohne Cover. Text, Cover und Schaltflächen bleiben deckend.
settings-mini-scale = Miniplayer-Skalierung
settings-mini-scale-desc = Größe von Text, Cover und Steuerelementen im Miniplayer, unabhängig vom Zoom des Hauptfensters. Strg + Plus / Minus / 0 passt sie ebenfalls an, solange der Miniplayer geöffnet ist.
settings-keep-on-top = Immer im Vordergrund
settings-keep-on-top-desc = Der Miniplayer bleibt vor anderen Fenstern.
settings-mini-all-spaces = Auf allen Desktops anzeigen
settings-mini-all-spaces-desc = Schalte das aus, damit der angeheftete Miniplayer auf einem Desktop bleibt.
settings-pill-mini-player-restart-desc = Der Stil des Miniplayers ändert sich beim nächsten Start.
settings-keep-on-top-wayland = Immer im Vordergrund unter Wayland
settings-keep-on-top-wayland-desc = Wayland lässt Apps ihr Fenster nicht über anderen halten, deshalb öffnet sich die App über XWayland. Dort rollt das Touchpad nicht nach, und Text kann bei gebrochener Skalierung weicher aussehen.
settings-keep-on-top-wayland-restart-desc = Das Fenster ändert sich beim nächsten Start.

## App icon

settings-app-icon-note-linux = Ändert das Symbol im Anwendungsmenü, im Fenster und im Infobereich.
settings-app-icon-note = Ändert das Symbol im Fenster, in der Taskleiste, im Infobereich und im Startmenü.
settings-app-icon-note-desktop = Die Desktop-Verknüpfung wurde für alle Benutzer installiert, deshalb behält sie das Symbol, mit dem sie installiert wurde
settings-app-icon = App-Symbol
settings-preview = Vorschau
settings-preview-desc = So sieht das Symbol in der Taskleiste und im Infobereich aus.
settings-app-icon-named = App-Symbol: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Klassisch
settings-app-icon-smile-ring = Lächelnder Ring
settings-app-icon-rust-gear = Rust-Zahnrad
settings-app-icon-waveform = Wellenform
settings-app-icon-record = Schallplatte
settings-app-icon-lit-line = Leuchtlinie
settings-app-icon-duet = Duett
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Erlaubt einem Stream-Deck-Plug-in oder einer anderen App auf diesem Computer, die Wiedergabe zu steuern und den Liedtext anzuzeigen.
settings-stream-deck-playlists = Playlists verwalten
settings-stream-deck-playlists-desc = Erlaubt einem Stream-Deck-Plugin oder einem anderen Controller, deine Playlists aufzulisten und Titel hinzuzufügen.
settings-link-phone = Aeri auf deinem Handy
settings-link = Aeri Link
settings-link-desc = Spiele auf diesem Computer oder einem gekoppelten Handy ab, steuere beide gegenseitig und halte sie im Heimnetzwerk synchron.
settings-link-pair = Handy koppeln
settings-link-pair-desc = Erhalte einen Code zum Eingeben auf dem Handy. Beide Geräte müssen im selben Netzwerk sein.
settings-link-show-code = Code anzeigen
settings-link-paired = Gekoppelt mit { $name }.
settings-link-here-now = Jetzt verbunden
settings-link-here-moment = Zuletzt vor einem Moment hier
settings-link-here-minutes =
    { $count ->
        [one] Zuletzt vor { $count } Minute hier
       *[other] Zuletzt vor { $count } Minuten hier
    }
settings-link-here-hours =
    { $count ->
        [one] Zuletzt vor { $count } Stunde hier
       *[other] Zuletzt vor { $count } Stunden hier
    }
settings-link-here-days =
    { $count ->
        [one] Zuletzt vor { $count } Tag hier
       *[other] Zuletzt vor { $count } Tagen hier
    }
settings-link-forget = Entfernen
settings-link-not-forgotten = { $name } konnte nicht dauerhaft entfernt werden und erscheint beim nächsten Start von Aeri wieder.
settings-link-your-phone = Dein Handy
settings-link-open-there = Öffne Aeri darauf zum Verbinden
settings-link-reconnecting = Verbindung wird wiederhergestellt…
settings-link-reconnecting-to = Verbindung zu { $name } wird wiederhergestellt…
settings-link-not-moved = Musik konnte nicht auf { $name } übertragen werden
settings-link-not-back = Musik konnte nicht von { $name } zurückgeholt werden
settings-link-cant-play = { $name } kann keine Dateien von diesem Computer abspielen
settings-link-their-song = Ein Titel auf { $name }
settings-link-share-sources = Meine Quellen mit { $name } teilen
settings-link-share-sources-desc = Sendet die Adressen deiner Quellen samt enthaltenen Schlüsseln über die verschlüsselte Verbindung an { $name }.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } Quelle auf diesem Computer selbst wird ausgelassen.
       *[other] { $count } Quellen auf diesem Computer selbst werden ausgelassen.
    }
settings-link-sources-added =
    { $count ->
        [one] { $count } Quelle von { $name } hinzugefügt. Sie ist aktiv, wird aber nicht für Downloads verwendet.
       *[other] { $count } Quellen von { $name } hinzugefügt. Sie sind aktiv, werden aber nicht für Downloads verwendet.
    }
settings-link-share-plays = Meinen Hörverlauf mit { $name } teilen
settings-link-share-plays-desc = Sendet die Wiedergaben deines Verlaufs über die verschlüsselte Verbindung an { $name } und übernimmt dessen Verlauf. Standardmäßig aus, bis es hier und auf { $name } aktiviert wird, da zusammengeführte Verläufe schwer wieder zu trennen sind.
settings-link-sync = Jetzt synchronisieren
settings-link-sync-desc = Sendet Änderungen von hier sofort an verbundene Handys und fragt dortige Änderungen ab.
settings-link-sync-done = Alles Synchronisierbare wurde geprüft und an die Handys gemeldet.
settings-lastfm-connected = Deine Wiedergaben werden an das Profil von { $name } gescrobbelt.
settings-lastfm-allow = Erlaube Aeri den Zugriff auf der Last.fm-Seite, die sich im Browser geöffnet hat.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Der Zugriff wurde auf Last.fm nicht rechtzeitig erlaubt
settings-lastfm-desc = Scrobbelt deine Wiedergaben an dein Last.fm-Profil.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm ist in diesem Build von Aeri nicht verfügbar.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm hat dich abgemeldet. Verbinde es in den Einstellungen erneut, um weiter zu scrobblen.
settings-disconnect = Verbindung trennen
settings-connect = Verbinden
settings-listenbrainz-connected = Deine Wiedergaben werden an das Profil von { $name } gesendet.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Wiedergaben werden an das Profil von { $name } auf { $server } gesendet.
settings-listenbrainz-desc = Sendet deine Wiedergaben an dein ListenBrainz-Profil.
settings-user-token = Benutzertoken
settings-listenbrainz-token-hint = ListenBrainz-Benutzertoken einfügen
settings-listenbrainz-token-link = Token auf listenbrainz.org abrufen
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = füge zuerst dein Benutzertoken ein
settings-listenbrainz-token-refused = ListenBrainz hat dieses Token nicht akzeptiert
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Leer lassen für ListenBrainz, oder die API-Adresse eines anderen Servers einfügen
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = der Server sollte eine Webadresse sein, z. B. https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = diese Serveradresse antwortet nicht wie die ListenBrainz-API

## Language

# { $language } is the system's language, in its own name.
settings-language-system = System ({ $language })
settings-language = Sprache
settings-language-desc = Sprache der App-Oberfläche. Titel, Namen und Inhaltsbereiche von YouTube Music verwenden die unten gewählte Sprache der Songinformationen.
settings-language-restart-desc = Die Sprache ändert sich beim nächsten Start.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Songinformationen
settings-song-info-language = Sprache der Songinformationen
settings-song-info-language-desc = Sprache für Songtitel, Künstler- und Albumnamen und Inhaltsbereiche von YouTube Music, soweit Übersetzungen verfügbar sind.
settings-song-info-country = Land für Charts und Empfehlungen
settings-song-info-country-desc = Das Land, für das Charts und Empfehlungen angezeigt werden.
settings-sharing = Teilen
settings-youtube-links = Als YouTube-Links kopieren
settings-youtube-links-desc = Kopierte und geteilte Links zeigen auf youtube.com statt auf music.youtube.com.
settings-hidden-home = Auf der Startseite ausgeblendet
settings-hidden-home-none = Nichts ist ausgeblendet. Um einen Bereich auf der Startseite auszublenden, nutze das ⋮ neben seinem Titel.
settings-hidden-home-show = Anzeigen

## Window

settings-window = Fenster
settings-window-on-top = Fenster immer im Vordergrund
settings-window-on-top-desc = Das Hauptfenster bleibt über anderen Fenstern. Der Miniplayer hat eine eigene Einstellung.
settings-open-on = Startseite beim Öffnen
settings-open-on-desc = Wählt die Seite beim Start. Bibliotheks-Tabs außer „Downloads“ erfordern eine Anmeldung. Ohne Anmeldung öffnet sich die Startseite.
settings-home = Startseite
settings-close-to-tray-desc-linux = Behält ein Symbol im Infobereich. × blendet das Fenster aus, während die Musik weiterspielt. Klicke auf das Symbol, um das Fenster anzuzeigen oder auszublenden, oder nutze das Menü zum Anzeigen, Ausblenden oder Beenden. Auf manchen Desktops wie GNOME öffnet ein Klick das Menü. Das Mausrad über dem Symbol ändert die Lautstärke, sofern der Desktop es weiterleitet. Ein Klick auf den Titel in der Mediensteuerung zeigt das Fenster ebenfalls an. Strg+Q beendet die App.
settings-close-to-tray-desc-macos = Behält ein Symbol in der Menüleiste. Ein Klick auf × blendet das Fenster dorthin aus und die Musik läuft weiter. Klicke auf das Symbol, um es anzuzeigen oder auszublenden, oder rechtsklicke darauf, um auszublenden, anzuzeigen oder zu beenden. Scrollen über dem Symbol ändert die Lautstärke.
settings-close-to-tray-desc = Behält ein Symbol im Infobereich. × blendet das Fenster aus, während die Musik weiterspielt. Klicke auf das Symbol, um das Fenster anzuzeigen oder auszublenden, oder mit der rechten Maustaste, um es aus- oder einzublenden oder die App zu beenden.
settings-close-to-tray = In den Infobereich schließen
settings-autostart = Bei der Anmeldung öffnen
settings-autostart-desc = Startet die App, wenn du dich am Computer anmeldest. „Im Infobereich“ aktiviert auch „In den Infobereich schließen“.
settings-autostart-off = Aus
settings-autostart-window = In einem Fenster
settings-autostart-minimized = Minimiert
settings-autostart-tray = Im Infobereich
settings-autostart-failed = Autostart konnte nicht geändert werden: { $error }
settings-tray-click-plays = Klick auf das Symbol spielt ab oder pausiert
settings-tray-click-plays-desc = Ein Klick auf das Symbol startet oder pausiert die Wiedergabe kurz darauf, statt das Fenster anzuzeigen oder auszublenden. Ein Doppelklick zeigt oder verbirgt es, ebenso ein Klick, wenn nichts zum Abspielen da ist.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Dieser Desktop hat keinen Infobereich für das Symbol. Unter GNOME fügt die AppIndicator-Erweiterung einen hinzu.
settings-song-notifications-desc = Meldet Titel, Interpret und Cover des neuen Songs, wenn das Fenster minimiert, im Infobereich oder hinter anderen Fenstern ist.
settings-song-notifications-unavailable = Erfordert die installierte App. Windows zeigt nur Benachrichtigungen von Apps im Startmenü.
settings-song-notifications = Titelbenachrichtigungen
settings-media-controls = Mediensteuerung
settings-media-controls-desc = Zeigt den Titel in der Mediensteuerung des Systems, etwa in der Einblendung, die Windows für die Medien- und Lautstärketasten zeigt. Ausgeschaltet erreichen die Medientasten der Tastatur die App nicht mehr.
settings-close-to-tray-restart-desc = Unter Wayland ist das Aus- und Einblenden über den Infobereich nach einem Neustart verfügbar. Bis dahin minimiert × das Fenster.
settings-title-bar = Titelleiste
settings-title-bar-desc = Legt fest, wer Titelleiste und Fensterschaltflächen zeichnet. „Automatisch“ nutzt die von Aeri, wenn die Desktop-Umgebung keine zeichnet, etwa bei GNOME unter Wayland.
settings-title-bar-restart-desc = Die Titelleiste ändert sich beim nächsten Start.
settings-collapse-sidebar = Seitenleiste einklappen
settings-collapse-sidebar-desc = Zeigt in der Seitenleiste nur Symbole an, etwa für schmale Fenster. Das Menü oben in der Leiste tut dasselbe.
settings-draw-with = Mit { $api } rendern
settings-renderer-restart-desc = Die App rendert beim nächsten Start mit dem neu gewählten Renderer.
settings-disable-rtss = RTSS-Overlay deaktivieren
settings-disable-rtss-desc = Bittet RivaTuner Statistics Server, sein FPS- und Hardware-Overlay nicht über diesem Fenster anzuzeigen.
settings-settings-file = Einstellungsdatei
settings-settings-file-desc = Speichere deine Einstellungen in einer Datei oder hole sie daraus, z. B. auf einem anderen Computer. Deine Anmeldung und dein Konto sind nicht darin, ebenso wenig Fenster, Audiogerät und Downloadordner dieses Computers. Beim Importieren startet die App neu.
settings-export-settings = Exportieren…
settings-import-settings = Importieren…
settings-export-settings-title = Einstellungen exportieren
settings-import-settings-title = Einstellungen importieren
settings-rtss-restart-desc = Die Einstellung für das RTSS-Overlay wird beim nächsten Start wirksam.

## Downloads

settings-downloads = Downloads
settings-downloads-note = Lade Titel aus ihrem Menü oder ganze Alben und Playlists von ihrer Seite herunter. Sie werden mit Cover in der für dein Konto besten Qualität gespeichert und lassen sich auch offline abspielen.
settings-download-folder = Downloadordner
settings-change = Ändern
settings-open = Öffnen
settings-download-liked = Titel mit „Gefällt mir“ herunterladen
settings-download-liked-desc = Songs, die dir gefallen, werden sofort heruntergeladen. Beim Einschalten und bei jedem Start der App auch alle, die noch fehlen. Nur angemeldet; etwa 4 MB pro Song.
settings-keep-downloaded-playlists = Heruntergeladene Playlists synchron halten
settings-keep-downloaded-playlists-desc = Beim Herunterladen einer Playlist wird auch „Heruntergeladen behalten“ eingeschaltet, damit später hinzugefügte Titel ebenfalls heruntergeladen werden. Nur angemeldet.
settings-kept-cleanup = Titel löschen, die gespeicherte Playlists verlassen
settings-kept-cleanup-desc = Löscht die Datei eines Titels, wenn er eine heruntergeladen behaltene Playlist verlässt oder bei eingeschaltetem „Titel mit ‚Gefällt mir‘ herunterladen“ das Like verliert. Titel, die du selbst heruntergeladen hast oder die eine andere behaltene Playlist hat, bleiben, ebenso Titel, die heruntergeladen wurden, bevor das an war.
settings-folder-per-list = Alben und Playlists in eigenen Ordnern speichern
settings-folder-per-list-desc = Beim Herunterladen eines Albums oder einer Playlist über die Seite oder das Menü werden die Songs in einem gleichnamigen Ordner gespeichert. Bereits heruntergeladene Songs bleiben an ihrem bisherigen Ort.
settings-folder-per-artist = Alben in einem Ordner für ihren Interpreten ablegen
settings-folder-per-artist-desc = Ist die Einstellung darüber an, liegt der Ordner eines Albums in einem nach seinem Interpreten benannten Ordner. Alben ohne denselben Interpreten auf jedem Titel und Playlists bleiben im Downloadordner. Bereits heruntergeladene Alben bleiben, wo sie sind.
settings-file-lyrics = Liedtext in der Datei
settings-file-lyrics-desc = Heruntergeladene Titel enthalten den Liedtext, den du dazu siehst, für andere Musikplayer. Synchrone Liedtexte werden als LRC gespeichert.
settings-file-lyrics-synced = Synchron
settings-file-lyrics-plain = Nur Text
settings-file-lyrics-off = Keiner
settings-file-format = Dateiformat
settings-file-format-desc = Für Titel, die du ab jetzt herunterlädst. AAC läuft fast überall. Opus klingt bei gleicher Größe etwas besser, aber manche Player und Geräte spielen es nicht ab.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (konvertiert)
settings-file-format-mp3-desc = Für Titel, die du ab jetzt herunterlädst. MP3 läuft auf jedem Player und Gerät, wird aber aus dem Stream von YouTube konvertiert, klingt daher etwas schlechter als AAC oder Opus, und die Dateien sind größer.
settings-no-opus = Wenn ein Titel kein Opus hat
settings-no-opus-desc = Einige Titel gibt es nur als AAC.
settings-no-opus-aac = Als AAC speichern
settings-no-opus-skip = Überspringen
settings-opus-as-ogg = Opus-Downloads als .ogg speichern
settings-opus-as-ogg-desc = Verwendet die Dateiendung .ogg statt .opus für bessere Kompatibilität mit anderen Playern. Es findet keine Umwandlung statt; Audio, Cover, Metadaten und Liedtexte bleiben identisch.
settings-opus-as-ogg-prompt = { $count } vorhandene .opus-Datei(en) ebenfalls in .ogg umbenennen?
settings-opus-as-ogg-rename = Jetzt umbenennen
settings-opus-as-ogg-keep = Als .opus belassen
settings-opus-as-ogg-renamed = { $count } .opus-Datei(en) in .ogg umbenannt.

## Network

settings-network = Netzwerk
settings-backup-stream = Ersatzstream bei Wiedergabeabbrüchen
settings-backup-stream-desc = Wenn du angemeldet bist und YouTube einen Song wegen einer Bot-Prüfung stoppt (etwa bei einer VPN-Verbindung), wird ein Stream mit Video verwendet. Verbraucht mehr Daten.
settings-local-network = Lautsprecher im Netzwerk suchen
settings-local-network-desc = Sucht nach AirPlay-, Chromecast- und DLNA-Lautsprechern (viele Fernseher und Smart-Monitore zählen dazu) in deinem Netzwerk, um Musik darauf abzuspielen. Deine Firewall fragt eventuell einmal nach, ob die App zugelassen werden soll.
settings-local-network-hint = Die Firewall fragt vielleicht, ob die App durchgelassen werden darf
settings-airplay-searching = Suche nach Lautsprechern…
settings-speakers-searching-more = Suche nach weiteren…
settings-speakers-none = Keine Lautsprecher gefunden
settings-backup-stream-prompt-title = Wiedergabe angehalten
settings-backup-stream-prompt-body = YouTube hat diesen Song wegen einer Bot-Prüfung angehalten. Das kann bei einer VPN-Verbindung passieren. Ein Ersatzstream ermöglicht die Wiedergabe. Er enthält auch das Video und verbraucht mehr Daten.
settings-backup-stream-prompt-enable = Aktivieren und erneut versuchen
settings-backup-stream-prompt-settings = Einstellungen
settings-backup-stream-prompt-dismiss = Jetzt nicht
settings-proxy = Proxy
settings-proxy-use-system = Windows-Einstellungen verwenden
settings-proxy-use-system-system = Systemeinstellungen verwenden
settings-proxy-off = Kein Proxy
settings-proxy-desc = Leitet den gesamten Datenverkehr von Aeri über einen Proxy, einschließlich Titeln, Liedtexten, Anmeldung und gemeinsamem Hören.
settings-proxy-windows-uses = Windows verwendet { $proxy }.
settings-proxy-windows-none = In Windows ist kein Proxy eingerichtet. Aeri verbindet sich direkt.
settings-proxy-environment-sets = Die Umgebung gibt { $proxy } vor.
settings-proxy-environment-none = HTTPS_PROXY und ALL_PROXY sind nicht gesetzt. Aeri verbindet sich direkt.
settings-windows-proxy = Windows-Proxy
settings-system-proxy = Systemproxy
settings-proxy-address = Proxyadresse
settings-address = Adresse
settings-saved = Gespeichert
settings-save = Speichern
settings-proxy-password-note = Ein in der Adresse enthaltenes Passwort wird in der Windows-Anmeldeinformationsverwaltung gespeichert.
settings-proxy-password-note-system = Ein Passwort in der Adresse liegt im Schlüsselbund des Systems oder, wenn der nicht benutzt werden kann, in einer Datei, die nur du lesen kannst.
settings-checking = Wird geprüft…
settings-proxy-test-desc = Prüft, ob YouTube Music mit dieser Einstellung antwortet.
settings-test-connection = Verbindung testen
settings-test = Testen
settings-test-working = Verbindung hergestellt. YouTube Music antwortete in { $ms } ms.
settings-test-failed = Keine Verbindung: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = das ist keine Proxyadresse, etwa http://127.0.0.1:8080
settings-proxy-scheme = verwende eine Adresse mit http:// oder socks5://
settings-proxy-no-host = die Adresse braucht einen Host
settings-proxy-no-port = die Adresse braucht einen Port, etwa :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = unter { $address } antwortet nichts. Läuft der Proxy?
settings-proxy-timed-out = der Proxy hat nicht rechtzeitig geantwortet.
settings-proxy-sign-in-refused = der Proxy hat den Benutzernamen oder das Passwort nicht akzeptiert.
settings-proxy-not-found = die Adresse dieses Proxys wurde nicht gefunden.
settings-proxy-restart-desc = Die neue Proxy-Einstellung gilt beim nächsten Start.
settings-dns = DNS über HTTPS
settings-dns-desc = Löst Serveradressen über HTTPS statt über das System-DNS auf. Wird bei aktivem Proxy ignoriert.
settings-dns-desc-macos = Löst Serveradressen über HTTPS statt über das System-DNS auf. Wird bei aktivem Proxy ignoriert; Anmeldefenster verwenden unter macOS weiterhin das System-DNS.
settings-dns-system = System-DNS verwenden
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = DNS-over-HTTPS-URL
settings-dns-custom-note = Jede RFC-8484-DNS-over-HTTPS-Serveradresse (https://).
settings-dns-not-an-address = das ist keine DNS-over-HTTPS-URL wie https://1.1.1.1/dns-query
settings-dns-scheme = eine https://-Adresse verwenden
settings-dns-no-host = die Adresse benötigt einen Host
settings-dns-restart-desc = Die neue DNS-Einstellung gilt ab dem nächsten Start.

## Storage

settings-cache-cleared = Cache geleert. { $size } freigegeben.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Weniger als 1 MB
settings-storage = Speicher
settings-clearing = Wird geleert…
settings-measuring = Wird berechnet…
settings-cache = Cache
settings-clear-cache = Cache leeren
settings-audio-cache = Abgespielte Titel auf der Festplatte behalten
settings-audio-cache-desc = Titel, die du abspielst, bleiben im Cache, damit ein erneutes Abspielen sie nicht noch einmal herunterlädt. Downloads haben weiter Vorrang. Ausgeschaltet bleiben die behaltenen Titel, bis du den Cache leerst.
settings-audio-cache-limit = Speicherplatz für abgespielte Titel
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } von { $limit } belegt
settings-history = Hörverlauf behalten
settings-history-desc = Merkt sich, was du hörst und wie lange, für deine Hörstatistiken. Bleibt auf diesem Computer, solange du es nicht über Aeri Link mit einem Handy teilst. Ausgeschaltet wird nichts Neues erfasst.
settings-history-data = Hörverlauf
settings-clear-history = Verlauf löschen
settings-export-history = Verlauf exportieren
settings-history-cleared = Hörverlauf gelöscht
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] { $count } Wiedergabe exportiert
   *[other] { $count } Wiedergaben exportiert
    }

## Keyboard shortcuts

settings-play-pause = Wiedergabe / Pause
settings-space = Leertaste
settings-next-previous-song = Nächster / vorheriger Titel
settings-ctrl = Strg
settings-volume-up-down = Lauter / leiser
settings-shortcut-seek = Im Titel 5 Sekunden zurück / vorspulen
settings-shortcut-jump = Zu 0 %, 10 % … 90 % des Titels springen
settings-shortcut-now-playing = Aktuelle Wiedergabe öffnen / schließen
settings-shortcut-device = Zwischen den beiden angehefteten Ausgabegeräten wechseln
settings-shortcut-like = Laufenden Titel liken oder Like entfernen
settings-shortcut-command-palette = Befehlspalette für Seiten, Einstellungen, Playlists und Aktionen
settings-shortcut-open-settings = Einstellungen öffnen
settings-shortcut-toggle-window = Fenster anzeigen oder ausblenden
settings-other-keyboard-shortcuts = Weitere Tastenkürzel in der App
settings-search = Suchen
settings-shortcut-find-in-list = In einer Titelliste suchen
settings-shift = Umschalt
settings-lyrics-and-now-playing = Liedtexte und aktuelle Wiedergabe
settings-shortcut-queue = Warteschlange ein- / ausblenden
settings-shortcut-full-screen = Vollbild für Liedtext oder Video
settings-shortcut-video-fill = Vollbildvideo ausfüllen / einpassen
settings-mini-player-on-off = Miniplayer ein / aus
settings-back-forward = Zurück / vor
settings-alt = Alt
settings-shortcut-back-forward-mouse = Zurück / vor mit der Maus
settings-side-buttons = Seitentasten
settings-refresh-the-page = Seite aktualisieren
settings-f5-ctrl-r = F5 / Strg + R
settings-zoom-in-out = Vergrößern / verkleinern
settings-shortcut-zoom-reset = Zoom auf 100 % zurücksetzen
settings-shortcut-leave = Vollbild, aktuelle Wiedergabe oder Auswahl verlassen
settings-shortcut-undo = Rückgängig machen, was die letzte Meldung anbietet
settings-shortcut-quit = Beenden, auch wenn „In den Infobereich schließen“ an ist
settings-esc = Esc

## Updates

settings-updates = Updates
settings-updates-dev-build = Updates funktionieren nur in der installierten oder portablen App. Dies ist ein Entwicklungs-Build.
settings-checking-for-updates = Suche nach Updates…
settings-up-to-date = Du verwendest die neueste Version ({ $version }).
settings-update-downloading = { $version } wird geladen… { $percent } %
settings-update-ready = Version { $version } ist bereit. Die Installation startet beim Schließen von Aeri.
settings-update-available = Version { $version } ist verfügbar. { $step }
settings-update-failed = Update-Suche fehlgeschlagen: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub begrenzt gerade die Update-Suche aus deinem Netzwerk. Versuch es in { $minutes } Minute erneut.
   *[other] GitHub begrenzt gerade die Update-Suche aus deinem Netzwerk. Versuch es in { $minutes } Minuten erneut.
}
settings-version = Version { $version }.
settings-automatic-updates-desc-packaged = Sucht nach neuen Versionen und meldet, wenn eine verfügbar ist.
settings-automatic-updates-desc = Lädt neue Versionen im Hintergrund und installiert sie beim Schließen der App.
settings-automatic-updates = Automatische Updates
settings-update-channel = Updatekanal
settings-nightly = Nightly
settings-stable = Stabil
settings-status = Status
settings-restart-to-update = Zum Aktualisieren neu starten
settings-download = Herunterladen
settings-check-now = Jetzt prüfen
settings-another-copy = Weitere Installation
settings-another-copy-desc = Aeri wurde auch über { $kind } installiert. Befehl zum Entfernen dieser Installation: { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = das .deb-Paket
settings-another-copy-arch = das Arch-Paket
settings-another-copy-rpm = das .rpm-Paket
settings-whats-new = Neuerungen
settings-whats-new-in = Neu in { $version }

## About

settings-about-tagline = Ein schneller, nativer Client für YouTube Music.
settings-copy = Kopieren
settings-copy-version-tip = Doppelklicken, um die Version zu kopieren
settings-version-copied = Version kopiert
settings-log-files = Protokolldateien
settings-log-files-desc = aeri.log dieses Starts und aeri.prev.log des vorherigen Starts zum Anhängen an einen Fehlerbericht.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou und Better Lyrics TTML
settings-about-themes-credit = Von der Community erstellt, viele aus dem Better-Lyrics-Design-Store übernommen; jede Karte nennt die Ersteller
settings-background = Hintergrund
settings-about-background-credit = Portierung von Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Schriften und Symbole
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] Schon { $shown } Download
   *[other] Schon { $shown } Downloads
}
settings-counting-downloads = Downloads werden gezählt…
settings-sing-desc = Download von Mitsingen: { $size }
settings-sing-none = Nicht heruntergeladen
settings-sing-remove = Entfernen
settings-sing-removed = Download von Mitsingen entfernt
settings-sing-remove-failed = Der Download von Mitsingen konnte nicht vollständig entfernt werden: { $error }
