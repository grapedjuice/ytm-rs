### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Odtwarzanie
settings-lyrics = Teksty utworów
settings-appearance = Wygląd
settings-connections = Połączenia
settings-account = Konto
settings-general = Ogólne
settings-keyboard-shortcuts = Skróty klawiszowe
settings-about = O aplikacji
settings-content-and-ratings = Treści i oceny
settings-advanced = Zaawansowane
# The headings the categories are grouped under, down the side.
settings-group-listening = Słuchanie
settings-group-look = Wygląd
settings-group-accounts = Konta
settings-group-app = Aplikacja
settings-group-more = Więcej
settings-section-text = Tekst i rozmiar
settings-section-layout = Układ
settings-section-motion = Ruch
settings-section-between-songs = Między utworami
settings-section-translation = Tłumaczenie i romanizacja
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Wyniki wyszukiwania
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Treści
settings-colours = Kolory
settings-no-match = Brak ustawień pasujących do „{ $query }”
settings-title = Ustawienia
settings-search-box = Szukaj w ustawieniach
settings-clear = Wyczyść
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Uruchom ponownie, aby zastosować

## Account

settings-signed-in-desc = Zalogowano przez Google. Strona główna, biblioteka i polubienia pochodzą z tego konta. Dane logowania są szyfrowane w Menedżerze poświadczeń Windows.
settings-signed-in-desc-system = Zalogowano przez Google. Strona główna, biblioteka i polubienia pochodzą z tego konta. Dane logowania są w pęku kluczy systemu albo, jeśli nie da się go użyć, w pliku, który możesz czytać tylko ty.
settings-sign-out = Wyloguj się
settings-channel = Kanał
settings-channel-desc = Konto Google i każdy zarządzany przez nie kanał YouTube mają własną bibliotekę, polubienia, historię i rekomendacje.
settings-not-signed-in = Nie zalogowano
settings-not-signed-in-desc = Zaloguj się, aby zobaczyć swoją stronę główną, bibliotekę i polubienia.
settings-sign-in-with-google = Zaloguj się przez Google
settings-sign-in-finish = Dokończ logowanie w otwartym oknie.
settings-sign-in-with-cookies = Zaloguj się ciasteczkami
settings-sign-in-with-cookies-desc = Wklej nagłówek Cookie z youtube.com lub music.youtube.com w przeglądarce.
settings-paste-cookies = Wklej ciasteczka
settings-open-in-browser = Otwórz w przeglądarce
settings-cookie-instructions = Zaloguj się na youtube.com lub music.youtube.com w prywatnym oknie przeglądarki i otwórz narzędzia deweloperskie (F12 albo ⌥⌘I na Macu). W sekcji Sieć odśwież stronę, kliknij dowolne żądanie i skopiuj nagłówek Cookie. Potem zamknij prywatne okno bez wylogowania, żeby przeglądarka przestała używać tego logowania.
settings-cookie-hint = Nagłówek Cookie (SAPISID=…; SID=…)
settings-sign-in = Zaloguj się
settings-no-channel = { $name } (brak kanału)
settings-another-channel = Inny kanał
settings-channel-not-during-transfer = Niedostępne podczas przenoszenia
settings-switching = Przełączanie…
settings-music-premium = Moje konto ma YouTube Music Premium
settings-music-premium-desc = Włącz, jeśli utwory uruchamiają się wolno po zalogowaniu z Music Premium. Będą startować przez szybszy wbudowany odtwarzacz, a jeśli YouTube odrzuci utwór, odtworzy się jak zwykle.

## Playback

settings-autoplay = Autoodtwarzanie
settings-autoplay-desc = Odtwarza podobne utwory po zakończeniu kolejki.
settings-autoplay-from = Źródło autoodtwarzania
settings-autoplay-from-desc = Radio odtwarza utwory w podobnym stylu. Powiązane dodaje po jednym utworze z sekcji „Może Ci się też spodobać”, więc muzyka jest bardziej różnorodna.
settings-pick-up-queue = Przejmij kolejkę z innych urządzeń
settings-pick-up-queue-desc = Gdy tutaj nic nie jest odtwarzane, pobierz kolejkę, którą ostatnio odtwarzałeś na telefonie lub gdzie indziej, wstrzymaną. Wymaga Premium.
settings-resume-on-open = Wznów odtwarzanie po otwarciu aplikacji
settings-resume-on-open-desc = Odtwarza ostatni utwór od miejsca, w którym go przerwano, także gdy aplikacja uruchamia się w zasobniku przy logowaniu.
settings-shuffle-mode = Tryb losowania
settings-shuffle-mode-desc = Zrównoważony rozkłada wykonawców i albumy równomiernie w kolejce. Czysto losowy używa zwykłego tasowania bez rozdzielania wykonawców.
settings-shuffle-mode-balanced = Zrównoważony
settings-shuffle-mode-random = Czysto losowy
settings-shuffle-unplayed-albums = Losuj tylko nieodtworzone utwory albumu
settings-shuffle-unplayed-albums-desc = Gdy włączysz losowanie w trakcie albumu, dalej losowane są tylko utwory, które jeszcze nie zaczęły grać w tej kolejce.
settings-smart-shuffle = Inteligentne losowanie
settings-smart-shuffle-desc = Pozwala przełączać losowanie na Inteligentne losowanie, wplatające podobne utwory w ustalonym odstępie. Wyłączenie usuwa wplecione rekomendacje i zostawia przełącznik 2-stanowy.
settings-shuffle-off = Losowanie wyłączone
settings-shuffle-tip-off = Losowanie wyłączone (kliknij, aby włączyć)
settings-shuffle-tip-off-menu = Kliknij, aby włączyć losowanie · Kliknij prawym przyciskiem, aby otworzyć opcje
settings-shuffle-tip-on = Losowanie włączone (kliknij, aby wyłączyć)
settings-shuffle-tip-on-smart = Losowanie włączone (kliknij, aby włączyć Inteligentne losowanie)
settings-shuffle-tip-smart = Inteligentne losowanie włączone (kliknij, aby wyłączyć)
settings-smart-shuffle-interval = Odstęp inteligentnego losowania
settings-smart-shuffle-interval-desc = Liczba utworów z kolejki odtwarzanych przed wpleceniem polecanego utworu (domyślnie: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } utwór
        [few] { $count } utwory
        [many] { $count } utworów
       *[other] { $count } utworów
    }
settings-gapless-playback = Odtwarzanie bez przerw
settings-gapless-playback-desc = Odtwarza kolejne utwory bez przerwy, przy albumach i nagraniach na żywo, które przechodzą jedno w drugie.
settings-crossfade-songs = Płynne przejścia między utworami
settings-crossfade-songs-desc = Łączy koniec utworu z początkiem następnego.
settings-crossfade-length = Czas przejścia
settings-crossfade-style = Styl przenikania
settings-crossfade-style-desc = Miesza w stałym tempie, łagodnie wchodzi i wychodzi z przenikania albo przełącza bas blisko środka.
settings-crossfade-linear = Liniowy
settings-crossfade-smooth = Płynny
settings-crossfade-bass-swap = Zamiana basu
settings-crossfade-when-skipping = Płynne przejście przy pomijaniu
settings-crossfade-when-skipping-desc = Stosuje płynne przejście także podczas pomijania utworu. Cofnięcie lub wybranie utworu przełącza od razu.
settings-skip-silence = Pomiń ciszę na końcu
settings-skip-silence-desc = Gdy utwór w drugiej połowie milknie na kilka sekund, leci następny. Pomija długie ciche zakończenia i ukryte utwory po nich.
settings-keep-screen-on = Nie wygaszaj ekranu podczas odtwarzania muzyki
settings-keep-screen-on-desc = Podczas odtwarzania utworu aplikacja prosi system o utrzymanie włączonego ekranu, tak jak przy teledysku. Tak czy inaczej muzyka zapobiega uśpieniu komputera.
settings-double-click-play = Dwuklik, aby odtworzyć utwory
settings-double-click-play-desc = Pojedyncze kliknięcie podświetla wiersz utworu bez przechodzenia w tryb zaznaczania; kliknij dwukrotnie (lub kliknij ikonę odtwarzania na okładce), aby odtworzyć. Ctrl+kliknięcie, Shift+kliknięcie lub Wybierz nadal zaznaczają wiersze.
settings-queue-up-next = Dodaj do kolejki jako następne
settings-queue-up-next-desc = Umieszcza utwory dodane do kolejki przed pozostałymi utworami z playlisty i autoodtwarzania, w kolejności dodawania. Gdy ta opcja jest wyłączona, trafiają przed pierwszy nadchodzący utwór z autoodtwarzania lub na koniec, jeśli takich nie ma.
settings-keep-queued-on-play = Zachowaj kolejkę przy odtwarzaniu czegoś innego
settings-keep-queued-on-play-desc = Zachowuje utwory dodane przez Odtwórz jako następny lub Dodaj do kolejki przed nową playlistą, albumem albo utworem zamiast je czyścić.
settings-hide-disconnected-outputs = Ukryj niedostępne wyjścia audio
settings-hide-disconnected-outputs-desc = Ukrywa odłączone wyjścia audio HDMI i DisplayPort, do których nie jest podłączony żaden monitor.
settings-hide-explicit-songs = Ukryj utwory z oznaczeniem E
settings-hide-explicit-songs-desc = Ukrywa utwory oznaczone E na listach, w wynikach wyszukiwania, kolejce i autoodtwarzaniu. Bieżący utwór zostanie odtworzony do końca.
settings-hidden-artists = Ukryci wykonawcy
settings-hidden-artists-none = Brak ukrytych wykonawców. Aby ukryć wykonawcę, użyj opcji Ukryj wykonawcę na jego stronie lub w menu utworu.
settings-hidden-songs = Ukryte utwory
settings-hidden-songs-none = Brak ukrytych utworów. Aby ukryć utwór, użyj opcji Ukryj utwór w jego menu.
settings-personal-search = Spersonalizowane wyniki wyszukiwania
settings-personal-search-desc = YouTube Music układa utwory, filmy i najlepszy wynik pod Twoje konto. Po wyłączeniu wyniki są jak po wylogowaniu, co często lepiej znajduje dokładne tytuły.
settings-playlist-suggestions = Proponowane utwory na playlistach
settings-playlist-suggestions-desc = Pod Twoimi playlistami utwory, które YouTube Music dla nich proponuje, każdy z przyciskiem dodania.
settings-show-podcasts = Pokazuj podcasty
settings-show-podcasts-desc = Pokazuje programy i odcinki w wynikach wyszukiwania, dodaje filtr podcastów na stronie głównej i pokazuje zapisane podcasty w bibliotece.
settings-show-comments = Pokazuj komentarze
settings-show-comments-desc = Dodaje kartę Komentarze obok kolejki i tekstu na ekranie odtwarzania. Pokazuje najpopularniejsze lub najnowsze komentarze i odpowiedzi. Zaloguj się, aby komentować, odpowiadać i polubić komentarz.
settings-use-youtubes-restricted-mode = Używaj trybu ograniczonego YouTube
settings-use-youtubes-restricted-mode-desc = YouTube ukrywa też inne treści uznane za przeznaczone dla dorosłych. Dotyczy stron wczytanych od tej chwili.

## Song ratings

settings-song-ratings = Oceny utworów
settings-ratings-player-button = Przycisk „Nie podoba mi się” w odtwarzaczu
settings-ratings-player-button-desc = Pokazuje przycisk z kciukiem w dół obok serca.
settings-ratings-list-icons = Ikony ocen na listach utworów
settings-ratings-list-icons-desc = Pokazuje oceny obok czasu trwania. Najedź na nieoceniony utwór, aby zobaczyć przycisk polubienia.
settings-ratings-dim-disliked = Przygaszaj utwory z oceną negatywną
settings-ratings-dim-disliked-desc = Wyświetla na listach utwory z oceną negatywną w przygaszonych kolorach.
settings-ratings-skip-disliked = Pomijaj utwór po ocenie negatywnej
settings-ratings-skip-disliked-desc = Przechodzi dalej po potwierdzeniu oceny przez YouTube Music. Podczas wspólnego słuchania goście słuchają tego, co odtwarza gospodarz.
settings-ratings-dislike-notices = Powiadomienia o ocenach negatywnych
settings-ratings-dislike-notices-desc = Wyświetla komunikat po zapisaniu lub cofnięciu oceny negatywnej.
settings-ratings-unlike-notices = Powiadomienia o cofnięciu polubienia
settings-ratings-unlike-notices-desc = Pokazuje przycisk Cofnij przed wysłaniem zmiany do YouTube Music.
settings-ratings-safe-likes = Chroń polubienia
settings-ratings-safe-likes-desc = Przytrzymaj przycisk polubienia, aby je cofnąć.
settings-ratings-hold-to-remove = Przytrzymaj, aby cofnąć polubienie

## Sound

settings-sound = Dźwięk
settings-volume-normalization = Normalizacja głośności
settings-logarithmic-volume = Logarytmiczna regulacja głośności
settings-logarithmic-volume-desc = Dopasowuje suwak do ludzkiego słuchu i daje więcej miejsca na ustawienie niskiej głośności.
settings-volume-step = Krok głośności
settings-volume-step-desc = O ile jedno kliknięcie kółka myszy albo Głośniej / ciszej przesuwa głośność.
settings-fade-when-pausing = Wyciszaj stopniowo przy pauzie
settings-fade-when-pausing-desc = Stopniowo wycisza muzykę przy pauzie i przywraca głośność przy wznowieniu, w ciągu 0,2 sekundy. Po wyłączeniu muzyka zatrzymuje się i wznawia natychmiast.
settings-high-quality-audio = Dźwięk wysokiej jakości
settings-high-quality-audio-desc = 256 kb/s zamiast 128 kb/s dla kont z YouTube Premium. Działa od następnego utworu.
settings-output-device = Odtwarzaj na
settings-output-device-desc = Gdzie gra muzyka: głośniki lub słuchawki tego komputera albo głośnik w twojej sieci (przy włączonym Szukaj głośników w twojej sieci). Wybrane, którego nie ma, zostawia odtwarzanie urządzeniu domyślnemu Windows, aż wróci.
settings-output-device-desc-system = Gdzie gra muzyka: głośniki lub słuchawki tego komputera albo głośnik w twojej sieci (przy włączonym Szukaj głośników w twojej sieci). Wybrane, którego nie ma, zostawia odtwarzanie urządzeniu domyślnemu systemu, aż wróci.
settings-pinned-devices = Przypięte urządzenia
settings-pinned-devices-desc = Przypina dwie karty dźwiękowe; skrót klawiszowy przełącza odtwarzanie między nimi. Ustaw skrót w Ustawienia > Skróty klawiszowe.
settings-pin-a = Przypnij A
settings-pin-b = Przypnij B
settings-pin-none = Nic nie przypięto
settings-this-computer = Ten komputer
settings-on-your-network = W twojej sieci
settings-playing-on = Odtwarzanie na { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Odtwarzaj na: { $name }
settings-connecting-to = Łączenie z { $name }…
settings-couldnt-play-on = Nie można odtworzyć na { $name }: odtwarzanie na tym komputerze
settings-windows-default = Domyślne w Windows
settings-system-default = Domyślne w systemie
settings-not-connected = { $name } (niepodłączone)
settings-normalization-off-desc = Utwory grają z oryginalną głośnością. Normalny ustawia je na tym samym poziomie, Głośny na tym samym, wyższym, a Cichy na tym samym, niższym.
settings-normalization-loud-desc = Utwory grają na tym samym, wyższym poziomie, 3 dB powyżej Normalnego: głośne są ściszane mniej, a ciche podgłaśniane nawet o 6 dB.
settings-normalization-normal-desc = Utwory grają z jednakową głośnością. Głośniejsze są ściszane jak w YouTube Music, a cichsze wzmacniane maksymalnie o 6 dB.
settings-normalization-quiet-desc = Utwory grają na tym samym, niższym poziomie. Głośniejsze są mocniej ściszane, więc cichsze rzadko wymagają wzmocnienia.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Ten utwór: brak danych o głośności z YouTube, więc odtwarzany jest bez zmian.
settings-normalization-song-level = Ten utwór: już na właściwym poziomie.
settings-normalization-song-up = Ten utwór: podgłośniony o { $db } dB.
settings-normalization-song-down = Ten utwór: przyciszony o { $db } dB.
settings-headphone-crossfeed = Crossfeed w słuchawkach
settings-headphone-crossfeed-desc = Domiesza część basu z drugiego kanału, tak jak przy głośnikach ustawionych z przodu. Dzięki temu w słuchawkach przyjemniej brzmią utwory z dźwiękiem skupionym po jednej stronie.
settings-mono-audio = Dźwięk mono
settings-mono-audio-desc = Odtwarza oba kanały w każdym uchu. Przydatne przy jednej słuchawce lub słyszeniu jednym uchem.
settings-balance = Balans
settings-balance-desc = Przesuwa dźwięk w lewo lub w prawo przy tej samej głośności ogólnej. Jedna strona gra głośniej, a druga ciszej.
settings-centre = Środek

## Equalizer

settings-equalizer = Korektor
settings-equalizer-desc = Reguluje dźwięk od głębokiego basu po wysokie tony. Zmiana dotyczy tylko Twojego odsłuchu. Pobrane pliki i odsłuch innych uczestników pozostają bez zmian.
settings-preset = Ustawienie wstępne
settings-custom = Własne
settings-equalizer-preset = Ustawienie korektora
# The equalizer's presets.
settings-eq-flat = Płaski
settings-eq-bass-boost = Podbicie basu
settings-eq-treble-boost = Podbicie tonów wysokich
settings-eq-vocal = Wokal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Elektroniczna
settings-eq-acoustic = Akustyczna
settings-eq-classical = Klasyczna
settings-eq-late-night = Późna noc
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = korektor pasma basy średnie wysokie częstotliwość
settings-prevent-clipping = Zapobiegaj przesterowaniu
settings-prevent-clipping-desc = Obniża głośność ogólną o wartość podbicia pasm, aby głośne utwory rzadziej trzeszczały.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Prędkość i efekty
settings-playback-speed-desc = Odtwarzaj utwory szybciej lub wolniej, w innej tonacji, z pogłosem albo mocniejszym basem, także przyciskiem na pasku odtwarzacza. Tekst pozostaje zsynchronizowany. Wraca do normy przy każdym uruchomieniu Aeri, z wyjątkiem zapamiętanych utworów.
settings-speed = Szybkość
settings-podcast-speed = Prędkość podcastów
settings-podcast-speed-desc = Odcinki podcastów odtwarzają się z tą prędkością i pozostaje ona zapisana po ponownym uruchomieniu Aeri. Prędkość na pasku odtwarzacza zmienia ją podczas słuchania odcinka.
settings-keep-pitch = Zachowaj wysokość
settings-keep-pitch-desc = Szybciej albo wolniej, bez podnoszenia i obniżania dźwięku. Wyłączone: wysokość zmienia się z prędkością, jak na płycie.
settings-transpose = Transpozycja
settings-transpose-desc = Wyżej lub niżej o półtony, w tym samym tempie. 12 to oktawa.
settings-reverb = Pogłos
settings-reverb-desc = Utwory brzmią, jakby były grane w pokoju lub sali. Słyszysz go tylko ty: pobrane pliki go nie mają.
settings-reverb-room-size = Rozmiar pomieszczenia
settings-reverb-room = Pokój
settings-reverb-hall = Sala
settings-reverb-big-hall = Duża sala
settings-bass-desc = Podbija niskie tony ponad korektor. Słyszysz to tylko Ty — pobrane pliki pozostają bez zmian.
settings-playback-speed-jam-note = Podczas wspólnego słuchania prędkość wraca do normalnej, aby wszyscy słyszeli ten sam utwór.
settings-playback-speed-phone-note = Muzyka gra teraz na telefonie, z jego własną prędkością i bez tych efektów. Wrócą, gdy odtwarzanie przełączy się na ten komputer.
settings-remembered-songs = Zapamiętane utwory
settings-remembered-eq = Korektor: { $preset }
settings-remembered-forget = Zapomnij
settings-remembered-forget-all = Zapomnij wszystkie
settings-remembered-count =
    { $count ->
        [one] { $count } utwór
        [few] { $count } utwory
        [many] { $count } utworów
       *[other] { $count } utworów
    }
settings-sources = Źródła
settings-sources-empty = Dodaj własne źródło dźwięku, a utwory będą z niego grać, gdy je ma. Aeri nie udostępnia żadnych źródeł.
settings-sources-note = Odpytywane w tej kolejności, przed YouTube Music. Zmiany działają od następnego utworu.
settings-sources-downloads = Pobieraj ze źródeł
settings-sources-downloads-desc = Pobierane utwory pochodzą z Twoich źródeł, gdy je mają. Oryginalny plik zostaje, chyba że pobieranie jest ustawione na MP3. Pliki bezstratne mogą być dziesięć razy większe lub więcej, także przy utworach pobieranych automatycznie.
settings-source-address = Adres źródła
settings-source-add = Dodaj
settings-source-kept-note = Adres jest przechowywany w Menedżerze poświadczeń Windows albo, jeśli nie da się go użyć, w pliku, który możesz odczytać tylko Ty.
settings-source-kept-note-system = Adres jest przechowywany w systemowym pęku kluczy albo, jeśli nie da się go użyć, w pliku, który możesz odczytać tylko Ty.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = Dodano { $name } ({ $host }).
# Under the source address, when it can't be added.
settings-source-bad-address = To nie jest adres, jaki może mieć źródło.
settings-source-insecure = Użyj adresu https://. Zwykłe http:// działa tylko na tym komputerze albo w sieci domowej.
settings-source-unreachable = Nie udało się połączyć z tym adresem. Może być niedostępny albo zablokowany przez sieć lub dostawcę.
settings-source-not-a-source = Ten adres nie odpowiedział tak, jak odpowiada źródło.
settings-source-no-search = To źródło nie potrafi wyszukiwać utworów, więc nie da się go użyć.
settings-source-declined = To źródło nie przyjmuje żądań od Aeri.
settings-source-already-added = To źródło jest już na liście.
settings-source-save-failed = Nie udało się zapisać źródeł: { $error }
settings-source-answered = To źródło odpowiedziało.

## Music videos

settings-music-videos = Teledyski
settings-songs-not-videos = Preferuj utwory zamiast teledysków
settings-songs-not-videos-desc = Jeśli YouTube Music ma wersję albumową, odtwarza ją zamiast oficjalnego teledysku, bez jego wstępów, scenek i dodatkowego montażu. Zawartość list pozostaje taka sama.
settings-show-music-videos = Pokazuj teledyski
settings-show-music-videos-desc = Teledyski są odtwarzane jako ruchomy obraz z własnym dźwiękiem i bez tekstu. Gdy opcja jest wyłączona i preferujesz wersje audio, przełącznik Utwór / Wideo pozostaje na ekranie odtwarzania tylko dla teledysków.
settings-video-quality = Jakość wideo
settings-video-quality-desc = Teledyski używają tej rozdzielczości lub najwyższej dostępnej poniżej niej. 1080p wymaga około trzykrotnie więcej mocy niż 720p, co może obciążyć wolniejsze komputery.
settings-ambient-light = Oświetlenie otoczenia
settings-ambient-light-desc = Podświetla otoczenie ekranu odtwarzania kolorami wideo.
settings-animated-covers = Animowane okładki
settings-animated-covers-desc = Animuje niektóre okładki podczas odtwarzania, jeśli Apple Music ma odpowiedni klip. Wyszukiwanie wysyła tytuł i wykonawcę każdego utworu do Apple Music.
settings-hide-videos-in-search = Ukryj filmy w wynikach wyszukiwania
settings-hide-videos-in-search-desc = Wyniki wyszukiwania pokazują tylko utwory, albumy, wykonawców i playlisty.
settings-home-music-videos = Pokazuj teledyski na stronie głównej
settings-home-music-videos-desc = Dołącza półki i filmy z teledyskami do strony głównej, zamiast je ukrywać.
settings-widescreen-home-videos = Panoramiczne miniatury na stronie głównej
settings-widescreen-home-videos-desc = Pokazuje teledyski na stronie głównej w formacie 16:9, zamiast przycinać je do kwadratów.
settings-skip-non-music-parts = Pomijaj fragmenty bez muzyki
settings-skip-non-music-parts-desc = Pomija rozmowy, scenki i reklamy oznaczone przez społeczność SponsorBlock w teledyskach. Wersje albumowe nie mają takich fragmentów.

## Lyrics

settings-romanization = Romanizacja
settings-romanization-desc = Zapisuje pismo japońskie, koreańskie, chińskie, cyrylicę i inne pisma alfabetem łacińskim. Synchronizuje się z tekstem, jeśli źródło udostępnia dane czasowe.
settings-skip-romanization = Nie transkrybuj tych języków na alfabet łaciński
settings-skip-romanization-desc = Zachowaj oryginalny zapis dla tych języków, nawet gdy źródło tekstu nie podaje języka. Tłumaczenie nadal działa.
settings-roman-only = Tylko zlatynizowane teksty
settings-roman-only-desc = Pokazuje latynizację zamiast każdego wersu. Zostawia oryginał tam, gdzie latynizacji nie ma.
settings-translation = Tłumaczenie
settings-translation-desc = Pierwszeństwo ma tłumaczenie dostarczone z tekstem. W przeciwnym razie tłumaczy Unison, a gdy to niemożliwe, Google.
settings-translate-into = Tłumacz na
settings-translate-fallback = Zapasowy język tłumaczenia
settings-translate-fallback-desc = Używany, gdy tekst utworu jest już w głównym języku tłumaczenia.
settings-translate-fallback-none = Brak
settings-skip-translation = Nie tłumacz tych języków
settings-skip-translation-desc = Zostawia oryginalny tekst w tych językach. Latynizacja nadal działa.
settings-lyrics-look = Styl tekstu
settings-lyrics-look-desc = Tekst z innego zainstalowanego motywu, podczas gdy reszta aplikacji zachowuje twój.
settings-text-size = Rozmiar tekstu
settings-text-size-desc = Powiększa lub pomniejsza tekst względem rozmiaru określonego przez motyw.
settings-larger = Większy
settings-smaller = Mniejszy
settings-line-weight = Grubość pisma
settings-line-weight-desc = Jak pogrubiony jest tekst, zamiast ustawienia motywu.
settings-theme-default = Domyślne motywu
settings-lyrics-font = Czcionka tekstów
settings-lyrics-font-desc = Tylko dla wersów tekstu. Latynizacja i tłumaczenie zostają przy czcionce aplikacji.
settings-lyrics-font-app = Czcionka aplikacji
settings-weight-light = Lekka
settings-weight-regular = Zwykła
settings-weight-medium = Średnia
settings-weight-semibold = Półgruba
settings-weight-bold = Pogrubiona
settings-weight-extra-bold = Bardzo pogrubiona
settings-translation-size = Rozmiar tłumaczenia
settings-translation-size-desc = Powiększa lub pomniejsza przetłumaczone i zlatynizowane wersy obok tekstu. 100% to wartość motywu.
settings-quick-line-changes = Szybka zmiana wierszy
settings-quick-line-changes-desc = Następny wiersz szybko wskakuje na miejsce, jak w Better Lyrics. Po wyłączeniu tempo zależy od motywu.
settings-lyrics-full-frame-rate = Tekst z częstotliwością odświeżania ekranu
settings-lyrics-full-frame-rate-desc = Animuje zsynchronizowany tekst z częstotliwością ekranu, np. 144 kl./s na monitorze 144 Hz zamiast 60 kl./s. Animacja jest płynniejsza i bardziej obciąża procesor oraz grafikę.

## Lyrics timing

settings-lyrics-timing = Synchronizacja tekstów
settings-timing-offset = Przesunięcie
settings-timing-offset-desc = Opóźnia (+) lub przyspiesza (−) wyświetlanie wszystkich tekstów.
settings-word-synced-trim = Korekta synchronizacji słów
settings-word-synced-trim-desc = Dodatkowe przesunięcie dla tekstów synchronizowanych według sylab lub słów.
settings-line-synced-trim = Korekta synchronizacji wierszy
settings-line-synced-trim-desc = Dodatkowe przesunięcie dla tekstów synchronizowanych według wierszy.
settings-later = Później
settings-earlier = Wcześniej

## Lyrics sources

settings-netease-source-desc = Wyszukuje utwór w NetEase Cloud Music według tytułu, wykonawcy i czasu trwania. Świetne dla chińskich utworów, często z chińskim tłumaczeniem i latynizacją.
settings-lyrics-sources = Źródła tekstów
settings-lyrics-sources-note = Źródła są sprawdzane w tej kolejności. Wyłącz źródło, aby je pominąć. Menu ⋯ w Teraz odtwarzane pozwala wybrać inne źródło dla danego utworu.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) i KuGou (Legato) działają tylko w oficjalnych wydaniach Aeri. Pozostałe źródła działają także tutaj.
settings-lower = Niżej
settings-higher = Wyżej

## Appearance

settings-mode-desc-windows = Jasne lub ciemne strony w każdym motywie. Tryb systemowy używa ustawienia aplikacji Windows. Ekran odtwarzania pozostaje ciemny na tle okładki.
settings-mode-desc = Jasne lub ciemne strony w każdym motywie. Tryb systemowy używa ustawienia systemu. Ekran odtwarzania pozostaje ciemny na tle okładki.
settings-mode = Tryb
settings-accent-desc-file = Używa koloru akcentu, tekstu i opcjonalnie tła z theme.conf. Zmiany są widoczne po kilku sekundach od zapisu. Plik mogą zapisać również wallust lub pywal.
settings-accent-desc-windows = Użyj koloru motywu, akcentu Windows, koloru z pliku lub własnego koloru.
settings-accent-desc = Użyj koloru motywu, koloru z pliku lub własnego koloru.
settings-accent-colour = Kolor akcentu
settings-edit-file = Edytuj plik
settings-custom-accent-colour = Własny kolor akcentu
settings-accent-coloured-controls = Elementy sterujące w kolorze akcentu
settings-accent-coloured-controls-desc = Nadaje przyciskowi odtwarzania i suwakowi głośności kolor akcentu, taki sam jak na pasku postępu.
settings-always-show-seek-knob = Zawsze pokazuj uchwyt paska postępu
settings-always-show-seek-knob-desc = W motywach z uchwytem pozostaje on widoczny, nawet gdy kursor nie wskazuje paska postępu.
settings-waveform-seek-bar = Pasek postępu z falą dźwiękową
settings-waveform-seek-bar-desc = Pokazuje głośność utworu na całej długości nad paskiem postępu w widoku Teraz odtwarzane oraz w innych miejscach po najechaniu na pasek. Pojawia się po pobraniu utworu.
settings-quality-badge = Jakość obok tytułu utworu
settings-quality-badge-desc = Pokazuj plakietkę jakości dźwięku obok tytułu utworu zamiast w nagłówku Teraz odtwarzane.
settings-centered-search-bar = Wyśrodkowany pasek wyszukiwania
settings-centered-search-bar-desc = Umieść pole wyszukiwania na środku górnego paska zamiast obok przycisków nawigacji.
settings-artist-column = Kolumna wykonawcy na listach utworów
settings-artist-column-desc = Pokazuje wykonawców w osobnej kolumnie na szerokich listach, zamiast pod tytułem.
settings-playlist-track-numbers = Numery utworów na playlistach
settings-playlist-track-numbers-desc = Pokazuje numer pozycji każdego utworu po lewej stronie jego okładki na playlistach.
settings-hide-covers = Ukryj okładki
settings-hide-covers-desc = Zostawia każdą okładkę jako neutralny kafelek i nie pobiera żadnych, dzięki czemu tło i kolory akcentów pochodzą z motywu zamiast z utworu.
settings-animated-background = Animowane tło
settings-animated-background-desc = W motywach z animowanym tłem okładka albumu powoli przemieszcza się w tle.
settings-background-speed = Prędkość tła
settings-background-speed-desc = Jak szybko przesuwa się tło w motywach z ruchomym tłem. 100% to wartość motywu.
settings-faster = Szybciej
settings-slower = Wolniej
settings-background-brightness = Jasność tła
settings-background-brightness-desc = Rozjaśnia lub przyciemnia okładkę za Teraz odtwarzane i stronami. 100% to wartość motywu.
settings-brighter = Jaśniej
settings-darker = Ciemniej
settings-animation-speed = Prędkość animacji
settings-animation-speed-desc = Jak szybko przesuwają się i pojawiają strony, menu i panele. Tekst utworu pozostaje zsynchronizowany z muzyką. 100% to wartość domyślna motywu.
settings-high-refresh = Wysoka częstotliwość odświeżania
settings-high-refresh-desc = Odtwarzanie i animacje działają tak szybko, jak odświeża się ekran, np. 120 kl./s. Zużywa więcej energii, gdy okno jest widoczne.
settings-smooth-scrolling = Płynne przewijanie
settings-smooth-scrolling-desc = Skoki kółka myszy przesuwają się płynnie. Po wyłączeniu każdy skok przewija natychmiast. Touchpady przewijają tak samo w obu przypadkach.
settings-always-show-scrollbars = Zawsze pokazuj paski przewijania
settings-always-show-scrollbars-desc = Pokazuje paski przewijania nawet w motywach, które je ukrywają.
settings-compact-collection-actions = Kompaktowe akcje w nagłówku playlisty
settings-compact-collection-actions-desc = Używa przycisków z ikonami dla Biblioteki i Pobierania, przenosi Wybierz i Radio do menu dodatkowego, a pole wyszukiwania i Sortuj umieszcza w osobnym wierszu nad utworami.
settings-rubber-band-scrolling = Elastyczne przewijanie
settings-rubber-band-scrolling-desc = Strona wychodzi poza górę lub dół i wraca. Wyłączone, zatrzymuje się na końcach.
settings-flat-background = Płaskie tło
settings-flat-background-desc = Jeden kolor za stronami i Teraz odtwarzane, bez okładki i bez gradientu.
settings-flat-background-colour = Kolor tła
settings-frosted-glass = Matowe szkło
settings-frosted-glass-desc = W obsługiwanych motywach menu i pływające paski rozmywają tło. Po wyłączeniu efektu są nieco mniej przezroczyste.
settings-np-playlist = Link do playlisty w Teraz odtwarzane
settings-np-playlist-desc = Gdy sekcja Następne jest ukryta, pokazuje playlistę w nagłówku. Kliknij jej nazwę, aby znaleźć bieżący utwór.
settings-up-next-beside-lyrics = Następne utwory obok tekstu
settings-up-next-beside-lyrics-desc = W widoku Teraz odtwarzane przyciski Tekst i Kolejka (oraz klawisze L i Q) mogą być włączone jednocześnie, wyświetlając kolejkę w kolumnie obok tekstu. Wymaga szerokiego okna i motywu pokazującego okładkę obok tekstu.
settings-np-look = Wygląd Teraz odtwarzane
settings-np-look-desc = Sposób wyświetlania utworu w Teraz odtwarzane. Kropki pod okładką również go zmieniają.
settings-np-rest = Wygaszaj elementy sterujące
settings-np-rest-desc = W Teraz odtwarzane przyciski, pasek odtwarzacza i kursor myszy znikają, gdy gra muzyka i nic się nie rusza. Porusz myszą, aby je przywrócić.
settings-lyrics-hide-bar = Ukryj pasek odtwarzacza w widoku tekstu
settings-lyrics-hide-bar-desc = W widoku Teraz odtwarzane pasek chowa się, gdy widoczny jest tekst. Wskaż dół okna, aby go przywrócić.
settings-lyrics-hide-title = Ukryj tytuł i wykonawcę w tekście
settings-lyrics-hide-title-desc = W Teraz odtwarzane okładka wyświetla się sama, gdy widoczny jest tekst utworu.
settings-classic-title-bar = Klasyczny pasek tytułu
settings-classic-title-bar-desc = Kwadratowe przyciski okna w prawym górnym rogu, zamiast we wcięciu. Przyciski Teraz odtwarzane i przycisk konta są obok.
settings-pulse-with-the-music = Pulsuj w rytm muzyki
settings-pulse-with-the-music-desc = W motywach z animowanym tłem tło powiększa się w rytm muzyki.
settings-visualizer = Wizualizer
settings-visualizer-desc = Paski u dołu Teraz odtwarzane poruszają się z muzyką, w kolorze akcentu.
settings-dim-bright-covers = Przyciemniaj jasne okładki
settings-dim-bright-covers-desc = Przyciemnia tło jasnych okładek, aby teksty i tytuły były czytelne. Ciemne okładki zachowują jasność.
settings-font = Czcionka
settings-font-desc = Czcionka całej aplikacji i tekstów utworów. Możesz wybrać dowolną zainstalowaną czcionkę, np. przeznaczoną dla Twojego języka.
settings-themes = Motywy
settings-themes-included-note = Każdy motyw zmienia styl tła, tekstu, okładki, paska odtwarzacza i reszty aplikacji, a wszystkie powyższe ustawienia działają w każdym z nich. Aeri zawiera te dwa motywy, a poniżej możesz zainstalować więcej.
settings-zoom = Skala
settings-zoom-desc = Zmienia rozmiar interfejsu. Ctrl + plus i Ctrl + minus robią to samo. Ctrl + 0 przywraca 100%.
settings-window-material-desc = Używa materiału Windows 11 za stronami zamiast tła motywu.
settings-window-material-desc-needs-opengl = Używa materiału Windows 11 za stronami. Wymaga OpenGL.
settings-window-material = Materiał okna
settings-window-material-restart-desc = Materiał okna zmieni się przy następnym uruchomieniu.
settings-themes-font = Czcionka motywu
settings-installed-on-this-pc = Zainstalowane na tym komputerze
settings-looking-for-fonts = Wyszukiwanie czcionek…

## Mini player

settings-pill-mini-player-desc = Eksperymentalne. Mała kapsuła pokazuje przyciski po najechaniu kursorem. Kliknij dwukrotnie, aby wrócić do pełnego okna.
settings-pill-mini-player-desc-needs-opengl = Eksperymentalne. Mała kapsuła pokazuje przyciski po najechaniu kursorem. Wymaga OpenGL.
settings-mini-player = Miniplayer
settings-auto-mini-player = Przełącz na mini odtwarzacz po utracie fokusu
settings-auto-mini-player-desc = Gdy przełączysz się na inną aplikację, okno staje się mini odtwarzaczem. Powrót do Aeri przywraca pełne okno; kliknięcie mini odtwarzacza zostawia go.
settings-pill-mini-player = Miniplayer w kształcie kapsuły
settings-mini-autohide = Ukrywaj sterowanie automatycznie
settings-mini-scroll-action = Akcja przewijania
settings-mini-scroll-action-desc = Co robi przewijanie nad miniplayerem.
settings-mini-scroll-volume = Głośność
settings-mini-scroll-seek = Przewijanie utworu
settings-mini-swipe = Przesuń do rogu
settings-mini-autohide-desc = W trybie tekstu górny pasek i sterowanie miniplayera znikają, zostaje sam tekst. Wracają, gdy wskażesz miniplayer.
settings-mini-next-line = Pokaż następną linijkę tekstu
settings-mini-next-line-desc = Pokazuje następną linijkę pod bieżącą w przygaszonym kolorze, gdy obie się mieszczą.
settings-mini-translation = Pokazuj tłumaczenie tekstów
settings-mini-translation-desc = Gdy tłumaczenie jest włączone w Tekstach, pokazuje tłumaczenie pod każdym wersem na karcie albo zamiast niego na pigułce.
settings-mini-pill-extended = Zostaw kapsułę rozwiniętą w trybie tekstu
settings-mini-pill-extended-desc = Miniplayer zostaje w szerokości po najechaniu, gdy widać tekst, i wers ma więcej miejsca. Najechanie nadal pokazuje sterowanie.
settings-mini-pill-snap = Przyciągaj na miejsce po przeciągnięciu
settings-mini-pill-snap-desc = Pigułka upuszczona blisko rogu ekranu albo środka górnej lub dolnej krawędzi wsuwa się w to miejsce. Upuszczona gdzie indziej zostaje tam, gdzie ją położysz.
settings-mini-cover-bg = Tło z okładką
settings-mini-cover-bg-desc = Okładka utworu wypełnia kartę miniplayera, przyciemniona za tekstem i sterowaniem.
settings-mini-cover-blur = Wskaźnik rozmycia okładki
settings-mini-cover-opacity = Krycie okładki
settings-mini-pill-opacity = Krycie pigułki
settings-mini-pill-opacity-desc = Jak bardzo nieprzezroczyste jest tło pigułki oraz karty bez okładki. Tekst, okładka i przyciski zostają nieprzezroczyste.
settings-mini-scale = Skala miniplayera
settings-mini-scale-desc = Rozmiar tekstu, okładki i przycisków miniplayera, niezależny od powiększenia głównego okna. Skróty Ctrl + plus / minus / 0 również go zmieniają, gdy miniplayer jest otwarty.
settings-keep-on-top = Zawsze na wierzchu
settings-keep-on-top-desc = Miniplayer pozostaje nad innymi oknami.
settings-mini-all-spaces = Pokazuj na wszystkich pulpitach
settings-mini-all-spaces-desc = Wyłącz to, aby przypięty mini odtwarzacz zostawał na jednym pulpicie.
settings-pill-mini-player-restart-desc = Styl miniplayera zmieni się przy następnym uruchomieniu.
settings-keep-on-top-wayland = Zawsze na wierzchu na Waylandzie
settings-keep-on-top-wayland-desc = Wayland nie pozwala aplikacjom trzymać okna nad innymi, więc aplikacja otwiera się przez XWayland. Przewijanie touchpadem nie toczy się tam dalej, a tekst może wyglądać miękcej przy skalowaniu ułamkowym.
settings-keep-on-top-wayland-restart-desc = Okno zmieni się przy następnym uruchomieniu.

## App icon

settings-app-icon-note-linux = Zmienia ikonę w menu aplikacji, w oknie i w zasobniku systemowym.
settings-app-icon-note = Zmienia ikonę w oknie, na pasku zadań, w zasobniku i w menu Start.
settings-app-icon-note-desktop = Skrót na pulpicie zainstalowano dla wszystkich użytkowników, więc zachowuje ikonę, z którą go zainstalowano
settings-app-icon = Ikona aplikacji
settings-preview = Podgląd
settings-preview-desc = Tak wygląda ikona na pasku zadań i w zasobniku.
settings-app-icon-named = Ikona aplikacji: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Klasyczna
settings-app-icon-smile-ring = Pierścień uśmiechu
settings-app-icon-rust-gear = Zębatka Rust
settings-app-icon-waveform = Fala dźwiękowa
settings-app-icon-record = Płyta
settings-app-icon-lit-line = Świecąca linia
settings-app-icon-duet = Duet
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Pozwala wtyczce Stream Deck lub innej aplikacji na tym komputerze sterować odtwarzaniem i wyświetlać tekst utworu.
settings-stream-deck-playlists = Zarządzaj playlistami
settings-stream-deck-playlists-desc = Pozwól wtyczce Stream Deck lub innemu kontrolerowi pobierać listę Twoich playlist i dodawać do nich utwory.
settings-link-phone = Aeri na Twoim telefonie
settings-link = Aeri Link
settings-link-desc = Odtwarzaj muzykę na tym komputerze lub sparowanym telefonie, steruj jednym urządzeniem z drugiego i utrzymuj synchronizację w sieci domowej.
settings-link-pair = Sparuj telefon
settings-link-pair-desc = Wygeneruj kod do wpisania na telefonie. Oba urządzenia muszą być w tej samej sieci.
settings-link-show-code = Pokaż kod
settings-link-paired = Sparowano z: { $name }.
settings-link-here-now = Połączono teraz
settings-link-here-moment = Ostatnio widziano przed chwilą
settings-link-here-minutes =
    { $count ->
        [one] Ostatnio widziano { $count } minutę temu
        [few] Ostatnio widziano { $count } minuty temu
        [many] Ostatnio widziano { $count } minut temu
       *[other] Ostatnio widziano { $count } minuty temu
    }
settings-link-here-hours =
    { $count ->
        [one] Ostatnio widziano { $count } godzinę temu
        [few] Ostatnio widziano { $count } godziny temu
        [many] Ostatnio widziano { $count } godzin temu
       *[other] Ostatnio widziano { $count } godziny temu
    }
settings-link-here-days =
    { $count ->
        [one] Ostatnio widziano { $count } dzień temu
        [few] Ostatnio widziano { $count } dni temu
        [many] Ostatnio widziano { $count } dni temu
       *[other] Ostatnio widziano { $count } dnia temu
    }
settings-link-forget = Zapomnij
settings-link-not-forgotten = Nie udało się trwale zapomnieć urządzenia { $name }, więc pojawi się ponownie przy kolejnym uruchomieniu Aeri.
settings-link-your-phone = Twój telefon
settings-link-open-there = Otwórz na nim Aeri, aby się połączyć
settings-link-reconnecting = Ponowne łączenie…
settings-link-reconnecting-to = Ponowne łączenie z { $name }…
settings-link-not-moved = Nie udało się przenieść muzyki na { $name }
settings-link-not-back = Nie udało się przenieść muzyki z powrotem z { $name }
settings-link-cant-play = { $name } nie może odtwarzać plików z tego komputera
settings-link-their-song = Utwór na urządzeniu { $name }
settings-link-share-sources = Udostępnij moje źródła urządzeniu { $name }
settings-link-share-sources-desc = Wysyła adresy Twoich źródeł wraz z zawartymi w nich kluczami do urządzenia { $name } przez szyfrowane połączenie.
settings-link-share-sources-left-out =
    { $count ->
        [one] Pominięto { $count } źródło znajdujące się na tym komputerze.
        [few] Pominięto { $count } źródła znajdujące się na tym komputerze.
        [many] Pominięto { $count } źródeł znajdujących się na tym komputerze.
       *[other] Pominięto { $count } źródła znajdujące się na tym komputerze.
    }
settings-link-sources-added =
    { $count ->
        [one] Dodano { $count } źródło z urządzenia { $name }. Jest włączone, ale nie służy do pobierania.
        [few] Dodano { $count } źródła z urządzenia { $name }. Są włączone, ale nie służą do pobierania.
        [many] Dodano { $count } źródeł z urządzenia { $name }. Są włączone, ale nie służą do pobierania.
       *[other] Dodano { $count } źródła z urządzenia { $name }. Są włączone, ale nie służą do pobierania.
    }
settings-link-share-plays = Udostępniaj moją historię słuchania urządzeniu { $name }
settings-link-share-plays-desc = Wysyła odtworzenia z Twojej historii do { $name } i pobiera jego odtworzenia przez szyfrowane połączenie. Pozostaje wyłączone, dopóki nie włączysz go tutaj i na { $name }, ponieważ połączoną historię trudno później rozdzielić.
settings-link-sync = Synchronizuj teraz
settings-link-sync-desc = Wyślij telefonom zmiany stąd i poproś o zmiany stamtąd od razu, zamiast czekać na bieżącą synchronizację.
settings-link-sync-done = Sprawdzono wszystko, co podlega synchronizacji, i powiadomiono telefony.
settings-lastfm-connected = Odsłuchy są scrobblowane na profil użytkownika { $name }.
settings-lastfm-allow = Autoryzuj Aeri na stronie Last.fm otwartej w przeglądarce.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm nie uzyskało zgody na czas
settings-lastfm-desc = Scrobbluj odsłuchy na swój profil Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm jest niedostępne w tej kompilacji Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm Cię wylogowało. Połącz je ponownie w Ustawieniach, aby dalej scrobblować.
settings-disconnect = Rozłącz
settings-connect = Połącz
settings-listenbrainz-connected = Odsłuchy są wysyłane na profil użytkownika { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Odtwarzane utwory są wysyłane na profil użytkownika { $name } na serwerze { $server }.
settings-listenbrainz-desc = Wysyłaj odsłuchy na swój profil ListenBrainz.
settings-user-token = Token użytkownika
settings-listenbrainz-token-hint = Wklej token użytkownika ListenBrainz
settings-listenbrainz-token-link = Pobierz token z listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = najpierw wklej swój token użytkownika
settings-listenbrainz-token-refused = ListenBrainz odrzuciło ten token
settings-listenbrainz-server = Serwer
settings-listenbrainz-server-hint = Zostaw puste dla ListenBrainz lub wklej adres API innego serwera
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = serwer powinien być adresem internetowym, np. https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = ten adres serwera nie odpowiada jak API ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Systemowy ({ $language })
settings-language = Język
settings-language-desc = Język interfejsu aplikacji. Tytuły, nazwy i sekcje YouTube Music są wyświetlane w języku informacji o utworach wybranym poniżej.
settings-language-restart-desc = Język zmieni się przy następnym uruchomieniu aplikacji.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informacje o utworach
settings-song-info-language = Język informacji o utworach
settings-song-info-language-desc = Język tytułów utworów, nazw wykonawców i albumów oraz sekcji YouTube Music, jeśli dostępne jest tłumaczenie.
settings-song-info-country = Kraj list przebojów i rekomendacji
settings-song-info-country-desc = Kraj, dla którego wyświetlane są listy przebojów i rekomendacje.
settings-sharing = Udostępnianie
settings-youtube-links = Kopiuj jako linki YouTube
settings-youtube-links-desc = Skopiowane i udostępnione linki prowadzą do youtube.com zamiast music.youtube.com.
settings-hidden-home = Ukryte na stronie głównej
settings-hidden-home-none = Nic nie jest ukryte. Aby ukryć sekcję na stronie głównej, użyj ⋮ obok jej tytułu.
settings-hidden-home-show = Pokaż

## Window

settings-window = Okno
settings-window-on-top = Zawsze na wierzchu
settings-window-on-top-desc = Pełne okno pozostaje nad innymi oknami. Miniodtwarzacz ma własne ustawienie.
settings-open-on = Strona po uruchomieniu
settings-open-on-desc = Wybiera stronę startową. Karty biblioteki oprócz pobranych wymagają zalogowania. Bez logowania otwiera się strona główna.
settings-home = Główna
settings-close-to-tray-desc-linux = Zostawia ikonę w zasobniku. Kliknięcie × ukrywa okno, a muzyka gra dalej. Kliknij ikonę, by pokazać lub ukryć okno, albo użyj menu, by pokazać lub ukryć okno albo zamknąć aplikację. Na niektórych pulpitach, na przykład w GNOME, kliknięcie otwiera menu. Kółko myszy nad ikoną zmienia głośność, jeśli środowisko pulpitu przekazuje to zdarzenie. Kliknięcie utworu w systemowych kontrolkach multimediów też przywraca okno. Ctrl+Q zamyka aplikację.
settings-close-to-tray-desc-macos = Zostawia ikonę na pasku menu. Kliknięcie × ukrywa tam okno, a muzyka gra dalej. Kliknij ikonę, by pokazać lub ukryć okno, lub kliknij prawym przyciskiem, by je ukryć, pokazać albo zamknąć aplikację. Przewijanie nad ikoną zmienia głośność.
settings-close-to-tray-desc = Zostawia ikonę w zasobniku. Kliknięcie × ukrywa okno, a muzyka gra dalej. Kliknij ikonę, by pokazać lub ukryć okno, lub kliknij prawym przyciskiem, by ukryć lub pokazać okno albo zamknąć aplikację.
settings-close-to-tray = Zamykaj do zasobnika
settings-autostart = Otwieraj po zalogowaniu
settings-autostart-desc = Uruchamia aplikację po zalogowaniu na komputerze. „W zasobniku” włącza też „Zamykaj do zasobnika”.
settings-autostart-off = Wyłączone
settings-autostart-window = W oknie
settings-autostart-minimized = Zminimalizowane
settings-autostart-tray = W zasobniku
settings-autostart-failed = Nie udało się zmienić uruchamiania z systemem: { $error }
settings-tray-click-plays = Kliknij ikonę w zasobniku, aby odtworzyć lub wstrzymać
settings-tray-click-plays-desc = Kliknięcie ikony po chwili odtwarza lub wstrzymuje zamiast pokazywać lub ukrywać okno. Podwójne kliknięcie pokazuje lub ukrywa okno, podobnie jak kliknięcie, gdy nic nie jest odtwarzane.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Ten pulpit nie ma zasobnika na ikonę. W GNOME dodaje go rozszerzenie AppIndicator.
settings-song-notifications-desc = Pokazuje tytuł, wykonawcę i okładkę nowego utworu, gdy okno jest zminimalizowane, w zasobniku lub za innymi oknami.
settings-song-notifications-unavailable = Wymaga zainstalowanej aplikacji. Windows pokazuje powiadomienia tylko z aplikacji w menu Start.
settings-song-notifications = Powiadomienia o utworach
settings-media-controls = Sterowanie multimediami
settings-media-controls-desc = Pokazuje utwór w systemowym sterowaniu multimediami, na przykład w nakładce, którą Windows pokazuje dla klawiszy multimediów i głośności. Po wyłączeniu klawisze multimediów klawiatury nie trafiają już do aplikacji.
settings-close-to-tray-restart-desc = W Wayland ukrywanie i przywracanie okna z zasobnika działa po ponownym uruchomieniu. Do tego czasu × minimalizuje okno.
settings-title-bar = Pasek tytułu
settings-title-bar-desc = Wybiera, kto rysuje pasek tytułu i przyciski. Tryb automatyczny używa paska Aeri, jeśli środowisko go nie rysuje, np. GNOME w Wayland.
settings-title-bar-restart-desc = Pasek tytułu zmieni się przy następnym uruchomieniu.
settings-collapse-sidebar = Zwiń panel boczny
settings-collapse-sidebar-desc = Pokazuje tylko ikony na panelu bocznym, co przydaje się w wąskich oknach. Przycisk menu u góry robi to samo.
settings-draw-with = Renderuj przez { $api }
settings-renderer-restart-desc = Aplikacja użyje nowego mechanizmu renderowania przy następnym uruchomieniu.
settings-disable-rtss = Wyłącz nakładkę RTSS
settings-disable-rtss-desc = Poproś RivaTuner Statistics Server, aby nie wyświetlał nakładki FPS i sprzętu nad tym oknem.
settings-settings-file = Plik ustawień
settings-settings-file-desc = Zapisz preferencje do pliku albo wczytaj je z pliku, na przykład na innym komputerze. Logowanie i konto nie są w nim zapisane, podobnie jak okno, urządzenie audio i folder pobierania tego komputera. Import uruchamia aplikację ponownie.
settings-export-settings = Eksportuj…
settings-import-settings = Importuj…
settings-export-settings-title = Eksportuj ustawienia
settings-import-settings-title = Importuj ustawienia
settings-rtss-restart-desc = Ustawienie nakładki RTSS zacznie obowiązywać od następnego uruchomienia.

## Downloads

settings-downloads = Pobrane
settings-downloads-note = Pobieraj utwory z ich menu, a całe albumy i playlisty z ich stron. Pliki są zapisywane z okładką w najlepszej jakości dostępnej dla konta. Można je odtwarzać również offline.
settings-download-folder = Folder pobierania
settings-change = Zmień
settings-open = Otwórz
settings-download-liked = Pobierz polubione utwory
settings-download-liked-desc = Polubione utwory pobierają się od razu. Po włączeniu i przy każdym uruchomieniu aplikacji także te, których jeszcze nie ma. Tylko po zalogowaniu; około 4 MB na utwór.
settings-keep-downloaded-playlists = Synchronizuj pobrane playlisty
settings-keep-downloaded-playlists-desc = Pobranie playlisty włącza też Zachowaj pobrane, więc utwory dodane później też są pobierane. Tylko po zalogowaniu.
settings-kept-cleanup = Usuwaj utwory, które znikają z zachowanych playlist
settings-kept-cleanup-desc = Usuwa plik utworu, gdy znika on z playlisty zachowanej jako pobrana albo gdy przestaje być polubiony przy włączonym Pobieraj polubione utwory. Utwory pobrane samodzielnie albo będące na innej zachowanej playliście zostają, podobnie jak pobrane przed włączeniem tej opcji.
settings-folder-per-list = Zapisuj każdy album i playlistę w osobnym folderze
settings-folder-per-list-desc = Pobranie albumu lub playlisty z jej strony albo menu zapisuje utwory w folderze o tej samej nazwie. Wcześniej pobrane utwory pozostają na swoim miejscu.
settings-folder-per-artist = Umieszczaj albumy w folderze wykonawcy
settings-folder-per-artist-desc = Przy włączonej powyższej opcji folder albumu trafia do folderu nazwanego od wykonawcy. Albumy bez jednego wykonawcy we wszystkich utworach oraz playlisty zostają w folderze pobierania. Już pobrane albumy zostają na miejscu.
settings-file-lyrics = Tekst w pliku
settings-file-lyrics-desc = Pobrane utwory mają tekst, który widzisz, dla innych odtwarzaczy. Tekst z czasem jest zapisywany jako LRC.
settings-file-lyrics-synced = Z czasem
settings-file-lyrics-plain = Tylko tekst
settings-file-lyrics-off = Brak
settings-file-format = Format pliku
settings-file-format-desc = Dla utworów pobieranych od teraz. AAC działa prawie wszędzie. Opus brzmi trochę lepiej przy tym samym rozmiarze, ale niektóre odtwarzacze i urządzenia go nie odtwarzają.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (przekonwertowany)
settings-file-format-mp3-desc = Dla utworów pobieranych od teraz. MP3 gra na każdym odtwarzaczu i urządzeniu, ale jest konwertowany ze strumienia YouTube, więc brzmi trochę gorzej niż AAC lub Opus, a pliki są większe.
settings-no-opus = Gdy utwór nie ma wersji Opus
settings-no-opus-desc = Niektóre utwory są dostępne tylko w AAC.
settings-no-opus-aac = Zapisz jako AAC
settings-no-opus-skip = Pomiń
settings-opus-as-ogg = Zapisuj pobrane pliki Opus jako .ogg
settings-opus-as-ogg-desc = Używa rozszerzenia .ogg zamiast .opus dla lepszej zgodności z innymi odtwarzaczami. Nie odbywa się żadna konwersja — dźwięk, okładka, metadane i tekst pozostają identyczne.
settings-opus-as-ogg-prompt =
    { $count ->
        [one] Zmienić też nazwę { $count } istniejącego pliku .opus na .ogg?
        [few] Zmienić też nazwy { $count } istniejących plików .opus na .ogg?
        [many] Zmienić też nazwy { $count } istniejących plików .opus na .ogg?
       *[other] Zmienić też nazwy { $count } istniejących plików .opus na .ogg?
    }
settings-opus-as-ogg-rename = Zmień nazwy teraz
settings-opus-as-ogg-keep = Zachowaj jako .opus
settings-opus-as-ogg-renamed =
    { $count ->
        [one] Zmieniono nazwę { $count } pliku .opus na .ogg.
        [few] Zmieniono nazwy { $count } plików .opus na .ogg.
        [many] Zmieniono nazwy { $count } plików .opus na .ogg.
       *[other] Zmieniono nazwy { $count } plików .opus na .ogg.
    }

## Network

settings-network = Sieć
settings-backup-stream = Zapasowy strumień przy przerwaniu odtwarzania
settings-backup-stream-desc = Po zalogowaniu, gdy YouTube zatrzyma utwór, aby sprawdzić, czy nie jesteś botem (może się to zdarzyć przy VPN), używa strumienia z wideo. Zużywa więcej danych.
settings-local-network = Szukaj głośników w twojej sieci
settings-local-network-desc = Szuka głośników AirPlay, Chromecast i DLNA (wiele telewizorów i monitorów smart obsługuje DLNA) w Twojej sieci, aby odtwarzać na nich muzykę. Zapora może raz poprosić o zezwolenie aplikacji.
settings-local-network-hint = Zapora może raz zapytać, czy przepuścić aplikację
settings-airplay-searching = Szukanie głośników…
settings-speakers-searching-more = Szukanie kolejnych…
settings-speakers-none = Nie znaleziono głośników
settings-backup-stream-prompt-title = Odtwarzanie przerwane
settings-backup-stream-prompt-body = YouTube zatrzymał ten utwór, aby sprawdzić, czy nie jesteś botem. Może się to zdarzyć przy korzystaniu z VPN. Zapasowy strumień umożliwia odtwarzanie. Zawiera wideo, więc zużywa więcej danych.
settings-backup-stream-prompt-enable = Włącz i spróbuj ponownie
settings-backup-stream-prompt-settings = Ustawienia
settings-backup-stream-prompt-dismiss = Nie teraz
settings-proxy = Proxy
settings-proxy-use-system = Użyj ustawień Windows
settings-proxy-use-system-system = Użyj ustawień systemu
settings-proxy-off = Bez proxy
settings-proxy-desc = Kieruje cały ruch Aeri przez proxy, w tym utwory, teksty, logowanie i wspólne słuchanie.
settings-proxy-windows-uses = Windows używa proxy { $proxy }.
settings-proxy-windows-none = W Windows nie skonfigurowano proxy, więc Aeri łączy się bezpośrednio.
settings-proxy-environment-sets = Środowisko ustawia proxy { $proxy }.
settings-proxy-environment-none = Nie ustawiono HTTPS_PROXY ani ALL_PROXY, więc Aeri łączy się bezpośrednio.
settings-windows-proxy = Proxy Windows
settings-system-proxy = Proxy systemowe
settings-proxy-address = Adres proxy
settings-address = Adres
settings-saved = Zapisano
settings-save = Zapisz
settings-proxy-password-note = Hasło w adresie jest zapisywane w Menedżerze poświadczeń Windows.
settings-proxy-password-note-system = Hasło w adresie jest w pęku kluczy systemu albo, jeśli nie da się go użyć, w pliku, który możesz czytać tylko ty.
settings-checking = Sprawdzanie…
settings-proxy-test-desc = Sprawdza, czy YouTube Music odpowiada przy tym ustawieniu.
settings-test-connection = Sprawdź połączenie
settings-test = Sprawdź
settings-test-working = Połączenie działa. YouTube Music odpowiedział w { $ms } ms.
settings-test-failed = Nie udało się połączyć: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = to nie jest adres proxy, np. http://127.0.0.1:8080
settings-proxy-scheme = użyj adresu http:// lub socks5://
settings-proxy-no-host = adres wymaga hosta
settings-proxy-no-port = adres wymaga portu, np. :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nic nie odpowiada pod adresem { $address }. Czy proxy jest uruchomione?
settings-proxy-timed-out = proxy nie odpowiedziało na czas.
settings-proxy-sign-in-refused = proxy nie zaakceptowało nazwy użytkownika lub hasła.
settings-proxy-not-found = nie znaleziono adresu tego proxy.
settings-proxy-restart-desc = Nowe ustawienie proxy zacznie działać przy następnym uruchomieniu.
settings-dns = DNS over HTTPS
settings-dns-desc = Rozwiązuj adresy serwerów przez HTTPS zamiast systemowego DNS. Ignorowane, gdy aktywne jest proxy.
settings-dns-desc-macos = Rozwiązuj adresy serwerów przez HTTPS zamiast systemowego DNS. Ignorowane, gdy aktywne jest proxy; okna logowania w systemie macOS nadal używają systemowego DNS.
settings-dns-system = Użyj systemowego DNS
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = Adres URL DNS-over-HTTPS
settings-dns-custom-note = Dowolny adres serwera DNS-over-HTTPS zgodny z RFC 8484 (https://).
settings-dns-not-an-address = to nie jest adres URL DNS-over-HTTPS, np. https://1.1.1.1/dns-query
settings-dns-scheme = użyj adresu https://
settings-dns-no-host = adres musi zawierać nazwę hosta
settings-dns-restart-desc = Nowe ustawienie DNS zacznie obowiązywać przy następnym uruchomieniu.

## Storage

settings-cache-cleared = Wyczyszczono pamięć podręczną. Zwolniono { $size }.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Mniej niż 1 MB
settings-storage = Pamięć
settings-clearing = Czyszczenie…
settings-measuring = Obliczanie…
settings-cache = Pamięć podręczna
settings-clear-cache = Wyczyść pamięć podręczną
settings-audio-cache = Trzymaj odtworzone utwory na dysku
settings-audio-cache-desc = Utwory, które odtwarzasz, zostają w pamięci podręcznej, więc ponowne odtworzenie nie pobiera ich jeszcze raz. Pobrane utwory nadal mają pierwszeństwo. Po wyłączeniu zachowane utwory zostają, dopóki nie wyczyścisz pamięci podręcznej.
settings-audio-cache-limit = Miejsce na odtworzone utwory
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = Wykorzystano { $used } z { $limit }
settings-history = Zachowuj historię słuchania
settings-history-desc = Zapisuje, czego słuchasz i jak długo, na potrzeby statystyk. Pozostaje na tym komputerze, chyba że udostępnisz ją telefonowi przez Aeri Link. Po wyłączeniu nic nowego nie jest zapisywane.
settings-history-data = Historia słuchania
settings-clear-history = Wyczyść historię
settings-export-history = Eksportuj historię
settings-history-cleared = Historia słuchania wyczyszczona
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] Wyeksportowano { $count } odtworzenie
    [few] Wyeksportowano { $count } odtworzenia
    [many] Wyeksportowano { $count } odtworzeń
   *[other] Wyeksportowano { $count } odtworzenia
    }

## Keyboard shortcuts

settings-play-pause = Odtwórz / wstrzymaj
settings-space = Spacja
settings-next-previous-song = Następny / poprzedni utwór
settings-ctrl = Ctrl
settings-volume-up-down = Zwiększ / zmniejsz głośność
settings-shortcut-seek = 5 sekund wstecz / do przodu w utworze
settings-shortcut-jump = Przejdź do 0%, 10% … 90% utworu
settings-shortcut-now-playing = Otwórz / zamknij Teraz odtwarzane
settings-shortcut-device = Przełącz między dwoma przypiętymi urządzeniami wyjścia
settings-shortcut-like = Polub odtwarzany utwór albo cofnij polubienie
settings-shortcut-command-palette = Paleta poleceń (strony, ustawienia, playlisty i działania)
settings-shortcut-open-settings = Otwórz Ustawienia
settings-shortcut-toggle-window = Pokaż lub ukryj okno
settings-other-keyboard-shortcuts = Inne skróty klawiszowe w aplikacji
settings-search = Szukaj
settings-shortcut-find-in-list = Szukaj na liście utworów
settings-shift = Shift
settings-lyrics-and-now-playing = Tekst i Teraz odtwarzane
settings-shortcut-queue = Pokaż / ukryj kolejkę
settings-shortcut-full-screen = Tekst lub wideo na pełnym ekranie
settings-shortcut-video-fill = Wypełnij ekran lub dopasuj wideo
settings-mini-player-on-off = Włącz / wyłącz miniplayer
settings-back-forward = Wstecz / dalej
settings-alt = Alt
settings-shortcut-back-forward-mouse = Wstecz / dalej za pomocą myszy
settings-side-buttons = Przyciski boczne
settings-refresh-the-page = Odśwież stronę
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Powiększ / pomniejsz
settings-shortcut-zoom-reset = Przywróć skalę 100%
settings-shortcut-leave = Opuść pełny ekran, Teraz odtwarzane lub zaznaczanie
settings-shortcut-undo = Cofnij to, co ostatni komunikat proponuje cofnąć
settings-shortcut-quit = Zakończ, nawet przy włączonym Zamykaj do zasobnika
settings-esc = Esc

## Updates

settings-updates = Aktualizacje
settings-updates-dev-build = Aktualizacje działają w wersji zainstalowanej lub przenośnej. To kompilacja deweloperska.
settings-checking-for-updates = Sprawdzanie aktualizacji…
settings-up-to-date = Używasz najnowszej wersji ({ $version }).
settings-update-downloading = Pobieranie wersji { $version }… { $percent }%
settings-update-ready = Wersja { $version } jest gotowa. Zainstaluje się po zamknięciu Aeri.
settings-update-available = Wersja { $version } jest dostępna. { $step }
settings-update-failed = Nie udało się sprawdzić aktualizacji: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub ogranicza sprawdzanie aktualizacji z twojej sieci. Spróbuj ponownie za { $minutes } minutę.
    [few] GitHub ogranicza sprawdzanie aktualizacji z twojej sieci. Spróbuj ponownie za { $minutes } minuty.
    [many] GitHub ogranicza sprawdzanie aktualizacji z twojej sieci. Spróbuj ponownie za { $minutes } minut.
   *[other] GitHub ogranicza sprawdzanie aktualizacji z twojej sieci. Spróbuj ponownie za { $minutes } minuty.
}
settings-version = Wersja { $version }.
settings-automatic-updates-desc-packaged = Sprawdza dostępność nowych wersji i informuje o ich wydaniu.
settings-automatic-updates-desc = Pobiera nowe wersje w tle i instaluje je po zamknięciu aplikacji.
settings-automatic-updates = Automatyczne aktualizacje
settings-update-channel = Kanał aktualizacji
settings-nightly = Kompilacje nocne
settings-stable = Stabilny
settings-status = Stan
settings-restart-to-update = Uruchom ponownie, aby zaktualizować
settings-download = Pobierz
settings-check-now = Sprawdź teraz
settings-another-copy = Inna instalacja
settings-another-copy-desc = Aeri jest też zainstalowany przez { $kind }. Polecenie usunięcia tej kopii: { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = pakiet .deb
settings-another-copy-arch = pakiet Arch
settings-another-copy-rpm = pakiet .rpm
settings-whats-new = Co nowego
settings-whats-new-in = Co nowego w wersji { $version }

## About

settings-about-tagline = Szybki, natywny klient YouTube Music.
settings-copy = Kopiuj
settings-copy-version-tip = Kliknij dwukrotnie, aby skopiować wersję
settings-version-copied = Skopiowano wersję
settings-log-files = Pliki dziennika
settings-log-files-desc = aeri.log z tego uruchomienia i aeri.prev.log z poprzedniego, do dołączenia do zgłoszenia błędu.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou i Better Lyrics TTML
settings-about-themes-credit = Stworzone przez społeczność, wiele zaadaptowanych ze sklepu motywów Better Lyrics; każda karta podaje autorów
settings-background = Tło
settings-about-background-credit = Port Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Czcionki i ikony
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] Już { $shown } pobranie
    [few] Już { $shown } pobrania
    [many] Już { $shown } pobrań
   *[other] Już { $shown } pobrania
}
settings-counting-downloads = Zliczanie pobrań…
settings-sing-desc = Pobranie Śpiewaj: { $size }
settings-sing-none = Nie pobrano
settings-sing-remove = Usuń
settings-sing-removed = Usunięto pobranie Śpiewaj
settings-sing-remove-failed = Nie udało się usunąć całego pobrania Śpiewaj: { $error }
