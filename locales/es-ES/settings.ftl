### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Reproducción
settings-lyrics = Letras
settings-appearance = Apariencia
settings-connections = Conexiones
settings-account = Cuenta
settings-general = General
settings-keyboard-shortcuts = Atajos de teclado
settings-about = Acerca de
settings-content-and-ratings = Contenido y clasificaciones
settings-advanced = Avanzado
# The headings the categories are grouped under, down the side.
settings-group-listening = Escucha
settings-group-look = Aspecto
settings-group-accounts = Cuentas
settings-group-app = Aplicación
settings-group-more = Más
settings-section-text = Texto y tamaño
settings-section-layout = Disposición
settings-section-motion = Movimiento
settings-section-between-songs = Entre canciones
settings-section-translation = Traducción y romanización
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Resultados de búsqueda
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Contenido
settings-colours = Colores
settings-no-match = Ningún ajuste coincide con «{ $query }»
settings-title = Ajustes
settings-search-box = Buscar ajustes
settings-clear = Borrar
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Reinicia para aplicar

## Account

settings-signed-in-desc = Sesión iniciada con Google. Tu feed de inicio, biblioteca y Me gusta vienen de esta cuenta. Guardados cifrados en el Administrador de credenciales de Windows.
settings-signed-in-desc-system = Sesión iniciada con Google. Tu feed de inicio, biblioteca y Me gusta vienen de esta cuenta. Guardados en el llavero del sistema o, si no se puede usar, en un archivo que solo tú puedes leer.
settings-sign-out = Cerrar sesión
settings-channel = Canal
settings-channel-desc = Tu cuenta de Google y cada canal de YouTube que gestiona tienen su propia biblioteca, Me gusta, historial y recomendaciones.
settings-not-signed-in = Sin iniciar sesión
settings-not-signed-in-desc = Inicia sesión para obtener tu feed de inicio, biblioteca y Me gusta.
settings-sign-in-with-google = Iniciar sesión con Google
settings-sign-in-with-cookies = Iniciar sesión con cookies
settings-sign-in-with-cookies-desc = Pega el encabezado Cookie de youtube.com o music.youtube.com desde tu navegador.
settings-paste-cookies = Pegar cookies
settings-open-in-browser = Abrir en el navegador
settings-cookie-instructions = Inicia sesión en youtube.com o music.youtube.com en una ventana privada del navegador y abre las herramientas de desarrollo (F12, o ⌥⌘I en Mac). En Red, recarga la página, haz clic en cualquier petición y copia su encabezado Cookie. Luego cierra la ventana privada sin cerrar sesión, para que el navegador deje de usarla.
settings-cookie-hint = Encabezado Cookie (SAPISID=…; SID=…)
settings-sign-in = Iniciar sesión
settings-sign-in-finish = Termina de iniciar sesión en la ventana que se abrió.
settings-no-channel = { $name } (Sin canal)
settings-another-channel = Otro canal
settings-channel-not-during-transfer = No mientras hay una transferencia
settings-switching = Cambiando…
settings-music-premium = Mi cuenta tiene YouTube Music Premium
settings-music-premium-desc = Actívalo si las canciones tardan en empezar con sesión iniciada en Music Premium. Se inician con el reproductor integrado más rápido y, si YouTube rechaza alguna, se reproduce del modo habitual.

## Playback

settings-autoplay = Reproducción automática
settings-autoplay-desc = Sigue reproduciendo canciones similares cuando la cola termina.
settings-autoplay-from = Origen de la reproducción automática
settings-autoplay-from-desc = Radio reproduce canciones del mismo estilo. Para que haya más variedad, Relacionado añade de una en una las canciones de «También te puede gustar».
settings-pick-up-queue = Recuperar la cola de otros dispositivos
settings-pick-up-queue-desc = Cuando aquí no se reproduce nada, trae la cola que reproduciste por última vez en el teléfono o en otro sitio, en pausa. Requiere Premium.
settings-resume-on-open = Reanudar la reproducción al abrir la aplicación
settings-resume-on-open-desc = Reproduce la última canción desde donde la dejaste, también cuando la aplicación se inicia en la bandeja al iniciar sesión.
settings-shuffle-mode = Modo aleatorio
settings-shuffle-mode-desc = Equilibrado reparte artistas y álbumes de forma uniforme por la cola. Aleatorio puro mezcla totalmente al azar sin separar artistas.
settings-shuffle-mode-balanced = Equilibrado
settings-shuffle-mode-random = Aleatorio puro
settings-shuffle-unplayed-albums = Mezclar solo las canciones no reproducidas del álbum
settings-shuffle-unplayed-albums-desc = Al activar el modo aleatorio durante un álbum, solo se mezclan a continuación las pistas que aún no han empezado a sonar en esta cola.
settings-smart-shuffle = Aleatorio inteligente
settings-smart-shuffle-desc = Permite cambiar al modo aleatorio inteligente, mezclando canciones similares a la actual cada cierto intervalo. Al desactivarlo se quitan las recomendaciones mezcladas y el botón vuelve a tener 2 estados.
settings-shuffle-off = Aleatorio desactivado
settings-shuffle-tip-off = Aleatorio desactivado (pulsa para activar)
settings-shuffle-tip-off-menu = Pulsa para aleatorio · Clic derecho para opciones
settings-shuffle-tip-on = Aleatorio activado (pulsa para desactivar)
settings-shuffle-tip-on-smart = Aleatorio activado (pulsa para Aleatorio inteligente)
settings-shuffle-tip-smart = Aleatorio inteligente activado (pulsa para desactivar)
settings-smart-shuffle-interval = Intervalo de aleatorio inteligente
settings-smart-shuffle-interval-desc = Número de canciones de la cola que suenan antes de mezclar una pista recomendada (predeterminado: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } canción
       *[other] { $count } canciones
    }
settings-gapless-playback = Reproducción sin pausas
settings-gapless-playback-desc = Reproduce canciones seguidas sin pausa entre ellas, para álbumes y directos que van encadenados.
settings-crossfade-songs = Crossfade entre canciones
settings-crossfade-songs-desc = Mezcla el final de cada canción con el inicio de la siguiente.
settings-crossfade-length = Duración del crossfade
settings-crossfade-style = Estilo de crossfade
settings-crossfade-style-desc = Mezcla a ritmo constante, entra y sale suavemente de la transición, o cambia los graves cerca de la mitad.
settings-crossfade-linear = Lineal
settings-crossfade-smooth = Suave
settings-crossfade-bass-swap = Cambio de graves
settings-crossfade-when-skipping = Crossfade al saltar
settings-crossfade-when-skipping-desc = También hace crossfade a la siguiente canción al saltar. Volver o elegir una canción sigue cambiando al instante.
settings-skip-silence = Saltar el silencio del final
settings-skip-silence-desc = Si una canción se queda en silencio unos segundos en su segunda mitad, pasa a la siguiente. Se salta finales largos en silencio y las pistas ocultas que van detrás.
settings-keep-screen-on = Mantener la pantalla encendida mientras suena música
settings-keep-screen-on-desc = Mientras suena una canción, la aplicación pide al sistema que mantenga la pantalla encendida, como con un vídeo musical. De todos modos, la música pide al equipo que no entre en suspensión.
settings-double-click-play = Doble clic para reproducir canciones
settings-double-click-play-desc = Un solo clic resalta la fila de una canción sin entrar en modo de selección; haz doble clic (o pulsa el icono de reproducción de la portada) para reproducirla. Ctrl+clic, Mayús+clic o Seleccionar siguen eligiendo filas.
settings-queue-up-next = Añadir a la cola reproduce a continuación
settings-queue-up-next-desc = Coloca las pistas añadidas a la cola antes del resto de canciones de la lista y de la reproducción automática, en el orden en que las añades.
settings-keep-queued-on-play = Mantener la cola al reproducir otra cosa
settings-keep-queued-on-play-desc = Conserva las pistas añadidas con Reproducir a continuación o Añadir a la cola antes de la nueva lista, álbum o canción en lugar de borrarlas.
settings-hide-disconnected-outputs = Ocultar salidas de audio no disponibles
settings-hide-disconnected-outputs-desc = Oculta las salidas de audio HDMI y DisplayPort desconectadas sin ningún monitor enchufado.
settings-hide-explicit-songs = Ocultar canciones explícitas
settings-hide-explicit-songs-desc = Deja fuera de listas, búsqueda, cola y reproducción automática las canciones marcadas con E. Las que ya suenan terminan.
settings-hidden-artists = Artistas ocultos
settings-hidden-artists-none = No hay artistas ocultos. Para ocultar uno, usa Ocultar artista en su página o en el menú de una canción.
settings-hidden-songs = Canciones ocultas
settings-hidden-songs-none = No hay canciones ocultas. Para ocultar una, usa Ocultar canción en su menú.
settings-personal-search = Resultados de búsqueda personalizados
settings-personal-search-desc = YouTube Music ordena las canciones, los vídeos y el resultado principal según tu cuenta. Si desactivas esta opción, verás los resultados como si no hubieras iniciado sesión. Así suele ser más fácil encontrar títulos exactos.
settings-playlist-suggestions = Canciones sugeridas en listas
settings-playlist-suggestions-desc = Debajo de tus propias listas, muestra canciones que YouTube Music sugiere para ellas, cada una con un botón para añadirla.
settings-show-podcasts = Mostrar pódcasts
settings-show-podcasts-desc = Programas y episodios de pódcast: un filtro Pódcasts en Inicio, en resultados de búsqueda y los que hayas guardado en tu biblioteca.
settings-show-comments = Mostrar comentarios
settings-show-comments-desc = Una pestaña Comentarios en reproduciendo ahora, junto a A continuación y Letras: lo que la gente dice de la canción, Principales o Más recientes, con respuestas. Con sesión iniciada también puedes comentar, responder y dar Me gusta.
settings-use-youtubes-restricted-mode = Usar el modo restringido de YouTube
settings-use-youtubes-restricted-mode-desc = Más estricto: YouTube también deja fuera lo que considere inadecuado, no solo canciones explícitas. Aplica a las páginas cargadas a partir de ahora.

## Song ratings

settings-song-ratings = Valoraciones de canciones
settings-ratings-player-button = Botón No me gusta en el reproductor
settings-ratings-player-button-desc = Muestra el botón de pulgar hacia abajo junto al corazón.
settings-ratings-list-icons = Iconos de valoración en listas
settings-ratings-list-icons-desc = Muestra las valoraciones junto a la duración. Pasa el cursor por una canción sin valorar para revelar su botón Me gusta.
settings-ratings-dim-disliked = Atenuar canciones con No me gusta
settings-ratings-dim-disliked-desc = Muestra las canciones con No me gusta en colores apagados en las listas.
settings-ratings-skip-disliked = No me gusta salta a la siguiente
settings-ratings-skip-disliked-desc = Avanza cuando YouTube Music confirma el No me gusta. Los invitados en Escuchar juntos siguen la reproducción del anfitrión.
settings-ratings-dislike-notices = Notificaciones de No me gusta
settings-ratings-dislike-notices-desc = Muestra un mensaje cuando se guarda o quita un No me gusta.
settings-ratings-unlike-notices = Notificaciones al quitar Me gusta
settings-ratings-unlike-notices-desc = Muestra un botón Deshacer antes de enviar la eliminación a YouTube Music.
settings-ratings-safe-likes = Me gusta protegidos
settings-ratings-safe-likes-desc = Mantén pulsado el botón Me gusta para quitarlo.
settings-ratings-hold-to-remove = Mantén pulsado para quitar Me gusta

## Sound

settings-sound = Sonido
settings-volume-normalization = Normalización de volumen
settings-logarithmic-volume = Volumen logarítmico
settings-logarithmic-volume-desc = Espacia el control de volumen como el oído percibe la intensidad, para que los niveles bajos no queden comprimidos en los primeros píxeles.
settings-volume-step = Incremento de volumen
settings-volume-step-desc = Cuánto cambia el volumen con cada giro de la rueda del ratón o con las teclas de subir y bajar volumen.
settings-fade-when-pausing = Atenuar el sonido al pausar
settings-fade-when-pausing-desc = Reduce el volumen gradualmente al pausar y lo restablece al reanudar, en 0,2 segundos. Si se desactiva, la música se detiene y se reanuda al instante.
settings-high-quality-audio = Audio de alta calidad
settings-high-quality-audio-desc = 256 kbps en lugar de 128 kbps, para cuentas con YouTube Premium. Aplica a partir de la siguiente canción.
settings-output-device = Reproducir en
settings-output-device-desc = Dónde suena la música: los altavoces o los auriculares de este equipo, o un altavoz de tu red (con Buscar altavoces en tu red activado). Uno elegido que no está pasa al predeterminado de Windows hasta que vuelva.
settings-output-device-desc-system = Dónde suena la música: los altavoces o los auriculares de este equipo, o un altavoz de tu red (con Buscar altavoces en tu red activado). Uno elegido que no está pasa al predeterminado del sistema hasta que vuelva.
settings-pinned-devices = Dispositivos fijados
settings-pinned-devices-desc = Fija dos tarjetas de sonido; el atajo de teclado cambia la reproducción entre ellas. Configura el atajo en Ajustes > Atajos de teclado.
settings-pin-a = Fijar A
settings-pin-b = Fijar B
settings-pin-none = Nada fijado
settings-this-computer = Este equipo
settings-on-your-network = En tu red
settings-playing-on = Reproduciendo en { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Reproducir en: { $name }
settings-connecting-to = Conectando con { $name }…
settings-couldnt-play-on = No se pudo reproducir en { $name }: reproduciendo en este equipo
settings-windows-default = Predeterminado de Windows
settings-system-default = Predeterminado del sistema
settings-not-connected = { $name } (no conectado)
settings-normalization-off-desc = Las canciones suenan al volumen original. Normal las iguala, Alto las deja al mismo nivel, más alto, y Suave al mismo nivel, más bajo.
settings-normalization-loud-desc = Las canciones suenan al mismo nivel, más alto, 3 dB por encima de Normal: las altas bajan menos y las bajas suben hasta 6 dB.
settings-normalization-normal-desc = Las canciones suenan al mismo nivel: las altas bajan, como en YouTube Music, y las bajas suben hasta 6 dB.
settings-normalization-quiet-desc = Las canciones suenan al mismo nivel, más bajo: las altas bajan más, para que las bajas casi nunca necesiten subir.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Esta canción: sin dato de volumen de YouTube, así que se reproduce tal cual.
settings-normalization-song-level = Esta canción: ya está en el nivel.
settings-normalization-song-up = Esta canción: subida { $db } dB.
settings-normalization-song-down = Esta canción: bajada { $db } dB.
settings-headphone-crossfeed = Crossfeed de auriculares
settings-headphone-crossfeed-desc = Deja que cada oído oiga un poco del grave del otro lado, como con altavoces delante, para que las canciones paneadas fuerte a un lado sean más cómodas con auriculares.
settings-mono-audio = Audio mono
settings-mono-audio-desc = Reproduce ambos canales en cada oído: para un solo auricular o audición por un oído.
settings-balance = Balance
settings-balance-desc = Mueve el sonido hacia el oído izquierdo o derecho. El volumen total se mantiene: el lado hacia el que va se hace más alto mientras el otro se hace más bajo.
settings-centre = Centro

## Equalizer

settings-equalizer = Ecualizador
settings-equalizer-desc = Da forma al sonido desde el grave profundo hasta el agudo. Solo cambia lo que oyes: no las descargas ni lo que oyen otros en un jam.
settings-preset = Preajuste
settings-custom = Personalizado
settings-equalizer-preset = Preajuste del ecualizador
# The equalizer's presets.
settings-eq-flat = Plano
settings-eq-bass-boost = Refuerzo de graves
settings-eq-treble-boost = Refuerzo de agudos
settings-eq-vocal = Vocal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Electrónica
settings-eq-acoustic = Acústica
settings-eq-classical = Clásica
settings-eq-late-night = Noche
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Ecualizador bandas graves medios agudos frecuencia
settings-prevent-clipping = Evitar clipping
settings-prevent-clipping-desc = Baja todo tanto como las bandas suben, para que las canciones fuertes tengan menos probabilidad de chirriar.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Velocidad y efectos
settings-playback-speed-desc = Reproduce canciones más rápido o más despacio, en otra tonalidad, con reverberación o más graves, también desde un botón en la barra del reproductor. Las letras siguen sincronizadas. Vuelve a la normalidad cada vez que se inicia Aeri, excepto en las canciones que pediste recordar.
settings-speed = Velocidad
settings-podcast-speed = Velocidad de pódcasts
settings-podcast-speed-desc = Los episodios de pódcast se reproducen a esta velocidad y se conserva al volver a abrir Aeri. La velocidad de la barra del reproductor la cambia mientras suena un episodio.
settings-keep-pitch = Mantener el tono
settings-keep-pitch-desc = Más rápido o más lento sin sonar más agudo o más grave. Desactivado, el tono cambia con la velocidad, como un disco.
settings-transpose = Transponer
settings-transpose-desc = Más agudo o más grave por semitonos, a la misma velocidad. 12 es una octava.
settings-reverb = Reverberación
settings-reverb-desc = Las canciones suenan como si se tocaran en una habitación o una sala. Solo tú la oyes: las descargas no la incluyen.
settings-reverb-room-size = Tamaño de la sala
settings-reverb-room = Habitación
settings-reverb-hall = Sala
settings-reverb-big-hall = Sala grande
settings-bass-desc = Refuerza los graves por encima del ecualizador. Solo lo escuchas tú: no se aplica a las descargas.
settings-playback-speed-jam-note = Vuelve a lo normal mientras estás en un jam, para que todos oigan la misma canción.
settings-playback-speed-phone-note = Tu teléfono está reproduciendo a su propia velocidad y sin estos efectos. Volverán cuando la música suene en este ordenador.
settings-remembered-songs = Canciones recordadas
settings-remembered-eq = Ecualizador: { $preset }
settings-remembered-forget = Olvidar
settings-remembered-forget-all = Olvidar todas
settings-remembered-count =
    { $count ->
        [one] { $count } canción
       *[other] { $count } canciones
    }

## Sources

settings-sources = Fuentes
settings-sources-empty = Añade una fuente de audio propia y las canciones se reproducirán desde ella cuando las tenga. Aeri no proporciona ninguna fuente.
settings-sources-note = Se consultan en este orden, antes que YouTube Music. Los cambios se aplican a partir de la siguiente canción.
settings-sources-downloads = Descargar desde fuentes
settings-sources-downloads-desc = Las canciones que descargues vendrán de tus fuentes cuando las tengan. Se conserva el archivo original salvo que las descargas estén en MP3. Los archivos sin pérdida pueden ocupar diez veces más espacio o incluso más, incluidas las canciones descargadas automáticamente.
settings-source-address = Dirección de la fuente
settings-source-add = Añadir
settings-source-kept-note = La dirección se guarda en el Administrador de credenciales de Windows o, si no se puede usar, en un archivo que solo tú puedes leer.
settings-source-kept-note-system = La dirección se guarda en el llavero del sistema o, si no se puede usar, en un archivo que solo tú puedes leer.
settings-source-added = Se añadió { $name } ({ $host }).
settings-source-bad-address = Esa no es una dirección válida para una fuente.
settings-source-insecure = Usa una dirección https://. http:// sin cifrar solo funciona en este equipo o en tu red local.
settings-source-unreachable = No se pudo conectar con esa dirección. Puede estar caída o bloqueada por tu red o tu proveedor de internet.
settings-source-not-a-source = Esa dirección no respondió como una fuente.
settings-source-no-search = Esa fuente no puede buscar canciones, así que no se puede usar.
settings-source-declined = Esta fuente no acepta peticiones de Aeri.
settings-source-already-added = Esa fuente ya está en tu lista.
settings-source-save-failed = No se pudieron guardar tus fuentes: { $error }
settings-source-answered = Esta fuente respondió.

## Music videos

settings-music-videos = Videoclips
settings-songs-not-videos = Reproducir canciones, no videoclips
settings-songs-not-videos-desc = Un videoclip oficial suena como su canción, la grabación del álbum, cuando YouTube Music la tiene: sin intros, sketches ni ediciones solo de vídeo. Las listas siguen mostrando lo que contienen.
settings-show-music-videos = Mostrar videoclips
settings-show-music-videos-desc = Los videoclips se reproducen como vídeo en movimiento, con su propio sonido y sin letras. Desactivado mientras las canciones suenan en su lugar, las canciones no tienen interruptor Canción y Vídeo en Reproduciendo ahora; los videoclips conservan el suyo.
settings-video-quality = Calidad de vídeo
settings-video-quality-desc = Los videoclips se reproducen con esta nitidez, o lo más cerca por debajo que tenga el vídeo. 1080p exige unas tres veces el trabajo de 720p, que un PC más lento puede no seguir.
settings-ambient-light = Luz ambiental
settings-ambient-light-desc = Reproduciendo ahora brilla con los colores del vídeo a su alrededor.
settings-animated-covers = Portadas animadas
settings-animated-covers-desc = Algunas portadas de álbum se mueven en Reproduciendo ahora, cuando Apple Music tiene un clip para ellas. Encontrarlas envía el título y el artista de cada canción a Apple Music.
settings-hide-videos-in-search = Ocultar vídeos en la búsqueda
settings-hide-videos-in-search-desc = Solo canciones, álbumes, artistas y listas de reproducción en los resultados de búsqueda.
settings-skip-non-music-parts = Saltar partes sin música
settings-skip-non-music-parts-desc = Salta hablado, sketches e interrupciones de patrocinio en videoclips, según marca la comunidad SponsorBlock. Las canciones de álbum no tienen.
settings-home-music-videos = Mostrar videoclips en Inicio
settings-home-music-videos-desc = Incluye secciones de videoclips y vídeos en tu feed de Inicio en lugar de ocultarlos.
settings-widescreen-home-videos = Miniaturas panorámicas en Inicio
settings-widescreen-home-videos-desc = Muestra los videoclips en Inicio en formato panorámico 16:9 en lugar de recortarlos en cuadrado.

## Lyrics

settings-romanization = Romanización
settings-romanization-desc = Japonés, coreano, chino, cirílico y otros alfabetos en letras latinas. Sincronizado con la letra cuando la fuente lo tiene.
settings-skip-romanization = No romanizar estos idiomas
settings-skip-romanization-desc = Conserva la escritura original cuando la fuente de letras identifica uno de estos idiomas. La traducción sigue funcionando.
settings-roman-only = Solo letras romanizadas
settings-roman-only-desc = Muestra la romanización en lugar de cada línea. Conserva el original cuando no haya romanización disponible.
settings-translation = Traducción
settings-translation-desc = Traducido por Unison, o por Google cuando no puede. Las letras que traen su propia traducción la usan.
settings-translate-into = Traducir a
settings-translate-fallback = Idioma de traducción alternativo
settings-translate-fallback-desc = Se usa cuando la letra de la canción ya está en el idioma de traducción principal.
settings-translate-fallback-none = Ninguno
settings-skip-translation = No traducir estos idiomas
settings-skip-translation-desc = Conserva la letra original cuando la fuente identifica alguno de estos idiomas. La romanización sigue funcionando.
settings-lyrics-look = Estilo de la letra
settings-lyrics-look-desc = La letra de otro tema instalado, mientras el resto de la app conserva el tuyo.
settings-lyrics-font = Fuente de las letras
settings-lyrics-font-desc = Solo para las líneas de la letra. La romanización y la traducción conservan la fuente de la app.
settings-lyrics-font-app = Fuente de la app
settings-text-size = Tamaño del texto
settings-text-size-desc = Hace las letras más grandes o más pequeñas. Se suma al tamaño propio del tema.
settings-larger = Más grande
settings-smaller = Más pequeño
settings-line-weight = Grosor del texto
settings-line-weight-desc = Cómo de gruesa se ve la letra, en lugar de la del tema.
settings-theme-default = Predeterminado del tema
settings-weight-light = Fina
settings-weight-regular = Normal
settings-weight-medium = Media
settings-weight-semibold = Seminegrita
settings-weight-bold = Negrita
settings-weight-extra-bold = Extra negrita
settings-translation-size = Tamaño de la traducción
settings-translation-size-desc = Hace más grandes o más pequeñas las líneas traducidas y romanizadas junto a la letra. 100 % es el del tema.
settings-quick-line-changes = Cambios rápidos de línea
settings-quick-line-changes-desc = La siguiente línea entra rápido, al estilo Better Lyrics. Desactivado, cada tema mueve sus líneas a su ritmo.
settings-lyrics-full-frame-rate = Letras a la frecuencia de actualización de la pantalla
settings-lyrics-full-frame-rate-desc = Las letras sincronizadas se animan tan rápido como refresca la pantalla, p. ej. 144 fps en un monitor de 144 Hz, en lugar de 60. Más fluido en pantallas rápidas, con más carga de CPU y gráficos.

## Lyrics timing

settings-lyrics-timing = Temporización de letras
settings-timing-offset = Desplazamiento de tiempo
settings-timing-offset-desc = Retrasa todas las letras (+) o las adelanta (−).
settings-word-synced-trim = Ajuste por palabra
settings-word-synced-trim-desc = Desplazamiento extra para letras sincronizadas por sílaba y por palabra.
settings-line-synced-trim = Ajuste por línea
settings-line-synced-trim-desc = Desplazamiento extra para letras sincronizadas por línea.
settings-later = Más tarde
settings-earlier = Más temprano

## Lyrics sources

settings-netease-source-desc = Busca la canción en NetEase Cloud Music por título, artista y duración. Destaca en canciones chinas y suele incluir traducción al chino y romanización.
settings-lyrics-sources = Fuentes de letras
settings-lyrics-sources-note = Se prueban en este orden. Desactiva una para omitirla; el menú ⋯ de Reproducción en curso permite elegir otra para una sola canción.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) y KuGou (Legato) solo funcionan en las versiones oficiales de Aeri. Las demás fuentes también funcionan aquí.
settings-lower = Más bajo
settings-higher = Más alto

## Appearance

settings-mode-desc-windows = Páginas claras u oscuras, en cualquier tema. Sistema sigue el modo de apps de Windows. Reproduciendo ahora se queda oscuro, sobre la portada del álbum.
settings-mode-desc = Páginas claras u oscuras, en cualquier tema. Sistema sigue el ajuste del sistema. Reproduciendo ahora se queda oscuro, sobre la portada del álbum.
settings-mode = Modo
settings-accent-desc-file = Sigue los colores de theme.conf: el acento, el texto y, si quieres, el fondo. Guarda el archivo y la app lo sigue en unos segundos. wallust o pywal también pueden escribirlo.
settings-accent-desc-windows = El color del tema, el color de acento de Windows, un archivo de colores o uno que elijas.
settings-accent-desc = El color del tema, un archivo de colores o uno que elijas.
settings-accent-colour = Color de acento
settings-edit-file = Editar archivo
settings-custom-accent-colour = Color de acento personalizado
settings-accent-coloured-controls = Controles con color de acento
settings-accent-coloured-controls-desc = El botón de reproducción y el control de volumen en el color de acento, como la línea de progreso.
settings-always-show-seek-knob = Mostrar siempre el control de seek
settings-always-show-seek-knob-desc = El control de la línea de progreso se queda visible, no solo al señalarlo, en temas que lo tienen.
settings-waveform-seek-bar = Barra de progreso con forma de onda
settings-waveform-seek-bar-desc = Muestra el volumen de la canción a lo largo de la barra de progreso en Reproducción en curso y en otros sitios al pasar el cursor. Aparece en cuanto se descarga la canción.
settings-quality-badge = Calidad junto al nombre de la canción
settings-quality-badge-desc = Muestra la insignia de calidad de audio junto al título de la canción en lugar de la cabecera de Reproducción en curso.
settings-centered-search-bar = Barra de búsqueda centrada
settings-centered-search-bar-desc = Coloca el cuadro de búsqueda en el centro de la barra superior, en lugar de junto a los botones de navegación.
settings-artist-column = Columna de artista en listas de canciones
settings-artist-column-desc = Muestra los artistas en su propia columna en listas anchas de canciones en lugar de debajo del título.
settings-playlist-track-numbers = Números de pista en listas
settings-playlist-track-numbers-desc = Muestra el número de posición de cada canción a la izquierda de su carátula en las listas.
settings-hide-covers = Ocultar carátulas
settings-hide-covers-desc = Deja cada carátula como un cuadro neutro sin descargarlas, para que el fondo y los colores de acento vengan del tema en lugar de la canción.
settings-animated-background = Fondo animado
settings-animated-background-desc = La portada del álbum se mueve despacio detrás de todo, en temas cuyo fondo se mueve.
settings-background-speed = Velocidad del fondo
settings-background-speed-desc = A qué velocidad se mueve el fondo, en los temas cuyo fondo se mueve. 100 % es el del tema.
settings-faster = Más rápido
settings-slower = Más lento
settings-background-brightness = Brillo del fondo
settings-background-brightness-desc = Hace más clara u oscura la carátula detrás de Reproducción en curso y de las páginas. 100 % es la del tema.
settings-brighter = Más claro
settings-darker = Más oscuro
settings-animation-speed = Velocidad de animación
settings-animation-speed-desc = Qué tan rápido se mueven y aparecen páginas, menús y paneles. Las letras siguen el ritmo de la canción. 100 % es la propia del tema.
settings-high-refresh = Alta frecuencia de actualización
settings-high-refresh-desc = La reproducción y las animaciones van a la velocidad de refresco de tu pantalla, como 120 fps. Consume más energía mientras la ventana está visible.
settings-smooth-scrolling = Desplazamiento suave
settings-smooth-scrolling-desc = Los pasos de la rueda del ratón se deslizan suavemente. Desactivado, cada paso desplaza de golpe. Los paneles táctiles se desplazan igual en ambos casos.
settings-always-show-scrollbars = Mostrar siempre las barras de desplazamiento
settings-always-show-scrollbars-desc = Muestra las barras de desplazamiento incluso en temas que las ocultan.
settings-compact-collection-actions = Acciones compactas en la cabecera de la lista
settings-compact-collection-actions-desc = Usa botones de icono para Biblioteca y Descargar, mueve Seleccionar y Radio al menú desplegable y coloca el buscador y Ordenar en su propia fila sobre las canciones.
settings-rubber-band-scrolling = Desplazamiento con rebote
settings-rubber-band-scrolling-desc = La página cede ligeramente al llegar al principio o al final y vuelve a su sitio. Desactivado, se detiene en seco en los extremos.
settings-flat-background = Fondo plano
settings-flat-background-desc = Un solo color detrás de las páginas y de Sonando ahora, sin la portada y sin degradado.
settings-flat-background-colour = Color de fondo
settings-frosted-glass = Vidrio esmerilado
settings-frosted-glass-desc = Los menús y barras flotantes desenfocan lo que hay detrás, en temas que lo usan. Desactivado, quedan un poco más sólidos.
settings-np-playlist = Enlace a la lista en Reproducción en curso
settings-np-playlist-desc = Cuando «A continuación» está oculto, muestra la lista en el encabezado. Haz clic en su nombre para localizar la canción actual.
settings-up-next-beside-lyrics = A continuación junto a la letra
settings-up-next-beside-lyrics-desc = En Reproducción en curso, los botones Letra y Cola (y las teclas L y Q) pueden estar activos a la vez, con la cola en una columna junto a la letra. Requiere una ventana ancha y un tema que muestre la portada junto a la letra.
settings-np-look = Estilo de Reproducción en curso
settings-np-look-desc = Cómo se muestra la canción en Reproducción en curso. También puedes cambiar el estilo con los puntos que hay debajo de la portada.
settings-np-rest = Ocultar los controles gradualmente
settings-np-rest-desc = En Reproducción en curso, los botones, la barra del reproductor y el puntero se desvanecen mientras suena la música si no mueves el ratón. Muévelo para que vuelvan a aparecer.
settings-lyrics-hide-bar = Ocultar la barra del reproductor con la letra
settings-lyrics-hide-bar-desc = En Reproducción en curso, la barra se oculta mientras se muestra la letra. Apunta a la parte inferior de la ventana para traerla de vuelta.
settings-lyrics-hide-title = Ocultar el título y el artista al mostrar la letra
settings-lyrics-hide-title-desc = En Reproducción en curso, solo se ve la portada junto a la letra.
settings-classic-title-bar = Barra de título clásica
settings-classic-title-bar-desc = Botones de la ventana cuadrados en la esquina superior derecha, en lugar de un recorte. Los botones de Reproducción en curso y el de la cuenta quedan a su lado.
settings-pulse-with-the-music = Pulsar con la música
settings-pulse-with-the-music-desc = El fondo se hincha con el ritmo, en temas cuyo fondo se mueve.
settings-visualizer = Visualizador
settings-visualizer-desc = Unas barras al pie de Reproducción en curso se mueven con la música, en el color de acento.
settings-dim-bright-covers = Atenuar portadas claras
settings-dim-bright-covers-desc = Oscurece el fondo cuando la portada es clara, para que letras y títulos encima sigan legibles. Las portadas oscuras se dejan igual.
settings-font = Fuente
settings-font-desc = Para toda la app y las letras. Cualquier fuente instalada en este PC vale, p. ej. una hecha para tu idioma.
settings-themes = Temas
settings-themes-included-note = Cada tema rediseña el fondo, la letra, la carátula, la barra del reproductor y el resto de la app, y todos los ajustes anteriores funcionan con todos ellos. Aeri incluye estos dos y puedes instalar más abajo.
settings-zoom = Zoom
settings-zoom-desc = Hace todo más grande o más pequeño. Ctrl + más y Ctrl + menos hacen lo mismo, y Ctrl + 0 vuelve al 100 %.
settings-window-material-desc = El material de Windows 11 detrás de las páginas, en lugar del fondo del tema.
settings-window-material-desc-needs-opengl = El material de Windows 11 detrás de las páginas. Necesita OpenGL, no Vulkan.
settings-window-material = Material de la ventana
settings-window-material-restart-desc = La ventana obtiene su nuevo material en el próximo inicio.
settings-themes-font = Fuente del tema
settings-installed-on-this-pc = Instaladas en este PC
settings-looking-for-fonts = Buscando fuentes…

## Mini player

settings-pill-mini-player-desc = Experimental. Una pastilla pequeña que muestra sus controles al pasar el cursor por encima. Haz doble clic para la ventana completa.
settings-pill-mini-player-desc-needs-opengl = Experimental. Una pastilla pequeña que muestra sus controles al pasar el cursor por encima. Necesita OpenGL, no Vulkan.
settings-mini-player = Mini reproductor
settings-pill-mini-player = Mini reproductor en pastilla
settings-auto-mini-player = Cambiar al mini reproductor al perder el foco
settings-auto-mini-player-desc = Al cambiar a otra aplicación, la ventana se convierte en el mini reproductor. Volver a Aeri restaura la ventana completa; hacer clic en el mini reproductor lo mantiene.
settings-mini-swipe = Deslizar hacia una esquina
settings-mini-autohide = Ocultar los controles automáticamente
settings-mini-scroll-action = Acción al desplazar la rueda
settings-mini-scroll-action-desc = Qué hace la rueda del ratón sobre el mini reproductor.
settings-mini-scroll-volume = Volumen
settings-mini-scroll-seek = Avanzar o retroceder en la canción
settings-mini-autohide-desc = En el modo de letras, la barra superior y los controles del reproductor se van, y quedan solo las letras. Vuelven cuando señalas el mini reproductor.
settings-mini-next-line = Mostrar la siguiente línea de letra
settings-mini-next-line-desc = Muestra la línea siguiente debajo de la actual con un color más tenue cuando caben ambas.
settings-mini-translation = Mostrar traducciones de letras
settings-mini-translation-desc = Cuando la traducción está activada en Letras, muestra la traducción debajo de cada línea en la tarjeta o en su lugar en la pastilla.
settings-mini-pill-extended = Mantener la pastilla extendida en el modo de letras
settings-mini-pill-extended-desc = El mini reproductor se queda en el ancho de cuando está señalado mientras se ven las letras, y la línea tiene más sitio. Señalarlo sigue mostrando los controles.
settings-mini-pill-snap = Ajustar al borde al soltar
settings-mini-pill-snap-desc = Si sueltas la píldora cerca de una esquina de la pantalla o del centro del borde superior o inferior, se desliza hasta ese punto. Si la sueltas en otro sitio, se queda donde la dejaste.
settings-mini-cover-bg = Fondo con la portada
settings-mini-cover-bg-desc = La portada de la canción llena la tarjeta del mini reproductor, atenuada detrás de las letras y los controles.
settings-mini-cover-blur = Índice de desenfoque de la portada
settings-mini-cover-opacity = Opacidad de la portada
settings-mini-pill-opacity = Opacidad de la pastilla
settings-mini-pill-opacity-desc = Qué tan opaco es el fondo de la pastilla y el de la tarjeta sin portada. El texto, la portada y los botones siguen opacos.
settings-mini-scale = Escala del mini reproductor
settings-mini-scale-desc = Tamaño del texto, las imágenes y los controles del mini reproductor, independiente del zoom de la ventana principal. Con el mini reproductor abierto, también puedes ajustarlo con Ctrl y las teclas +, − o 0.
settings-keep-on-top = Mantener encima
settings-keep-on-top-desc = El mini reproductor se queda por encima de otras ventanas.
settings-mini-all-spaces = Mostrar en todos los escritorios
settings-mini-all-spaces-desc = Desactívalo para mantener el mini reproductor fijado en un solo escritorio.
settings-pill-mini-player-restart-desc = El mini reproductor cambia de estilo en el próximo inicio.
settings-keep-on-top-wayland = Mantener encima en Wayland
settings-keep-on-top-wayland-desc = Wayland no permite que las aplicaciones mantengan su ventana por encima de las demás, así que la aplicación se abre a través de XWayland. El desplazamiento del panel táctil no sigue por inercia ahí, y el texto puede verse más suave con un escalado fraccionario.
settings-keep-on-top-wayland-restart-desc = La ventana cambia en el próximo inicio.

## App icon

settings-app-icon-note-linux = Cambia el icono en el menú de apps, en la ventana y en la bandeja
settings-app-icon-note = Cambia el icono en la ventana, la barra de tareas, la bandeja y el menú Inicio
settings-app-icon-note-desktop = El acceso directo del escritorio se instaló para todos los usuarios, así que conserva el icono con el que se instaló
settings-app-icon = Icono de la app
settings-preview = Vista previa
settings-preview-desc = Cómo se ve en la barra de tareas y en la bandeja.
settings-app-icon-named = Icono de la app: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Clásico
settings-app-icon-smile-ring = Anillo sonriente
settings-app-icon-rust-gear = Engranaje Rust
settings-app-icon-waveform = Forma de onda
settings-app-icon-record = Disco
settings-app-icon-lit-line = Línea iluminada
settings-app-icon-duet = Dúo
settings-app-icon-warp = Distorsión

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Deja que un plugin de Stream Deck en este equipo controle la reproducción.
settings-stream-deck-playlists = Gestionar listas
settings-stream-deck-playlists-desc = Permite que un complemento de Stream Deck u otro controlador liste tus listas de reproducción y añada canciones a ellas.
settings-link-phone = Aeri en tu teléfono
settings-link = Aeri Link
settings-link-desc = Reproduce en este ordenador o en un teléfono vinculado, controla uno desde el otro y mantén ambos sincronizados en tu red doméstica.
settings-link-pair = Vincular un teléfono
settings-link-pair-desc = Obtén un código para introducirlo en el teléfono. Ambos deben estar en la misma red.
settings-link-show-code = Mostrar código
settings-link-paired = Vinculado con { $name }.
settings-link-here-now = Conectado ahora
settings-link-here-moment = Última conexión hace un momento
settings-link-here-minutes =
    { $count ->
        [one] Última conexión hace { $count } minuto
       *[other] Última conexión hace { $count } minutos
    }
settings-link-here-hours =
    { $count ->
        [one] Última conexión hace { $count } hora
       *[other] Última conexión hace { $count } horas
    }
settings-link-here-days =
    { $count ->
        [one] Última conexión hace { $count } día
       *[other] Última conexión hace { $count } días
    }
settings-link-forget = Olvidar
settings-link-not-forgotten = No se pudo olvidar { $name } de forma permanente, así que volverá la próxima vez que se inicie Aeri.
settings-link-your-phone = Tu teléfono
settings-link-open-there = Abre Aeri ahí para conectar
settings-link-reconnecting = Reconectando…
settings-link-reconnecting-to = Reconectando con { $name }…
settings-link-not-moved = No se pudo pasar la música a { $name }
settings-link-not-back = No se pudo traer la música de vuelta desde { $name }
settings-link-cant-play = { $name } no puede reproducir archivos de este ordenador
settings-link-their-song = Una canción en { $name }
settings-link-share-sources = Compartir mis fuentes con { $name }
settings-link-share-sources-desc = Envía las direcciones de tus fuentes, junto con cualquier clave que contengan, a { $name } a través de la conexión cifrada.
settings-link-share-sources-left-out =
    { $count ->
        [one] Se omite { $count } fuente de este propio ordenador.
       *[other] Se omiten { $count } fuentes de este propio ordenador.
    }
settings-link-sources-added =
    { $count ->
        [one] Se añadió { $count } fuente desde { $name }. Está activa, pero no se usa para descargas.
       *[other] Se añadieron { $count } fuentes desde { $name }. Están activas, pero no se usan para descargas.
    }
settings-link-share-plays = Compartir mi historial de escucha con { $name }
settings-link-share-plays-desc = Envía las reproducciones de tu historial a { $name } y recibe las suyas por la conexión cifrada. Permanece desactivado hasta que lo actives aquí y en { $name }, ya que un historial combinado es difícil de separar después.
settings-link-sync = Sincronizar ahora
settings-link-sync-desc = Envía a los teléfonos lo que cambió aquí y pide lo que cambió allí ahora mismo, en lugar de esperar a que ocurra.
settings-link-sync-done = Se revisó todo lo sincronizable y se avisó a los teléfonos.
settings-lastfm-connected = Haciendo scrobble de lo que reproduces al perfil de { $name }.
settings-lastfm-allow = Autoriza Aeri en la página de Last.fm que se abrió en el navegador.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm no recibió permiso a tiempo
settings-lastfm-desc = Haz scrobble de lo que reproduces a tu perfil de Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm no está disponible en esta versión de Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm cerró tu sesión. Conéctalo de nuevo en Ajustes para seguir haciendo scrobbling.
settings-disconnect = Desconectar
settings-connect = Conectar
settings-listenbrainz-connected = Enviando lo que reproduces al perfil de { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Enviando lo que reproduces al perfil de { $name } en { $server }.
settings-listenbrainz-desc = Envía lo que reproduces a tu perfil de ListenBrainz.
settings-user-token = Token de usuario
settings-listenbrainz-token-hint = Pega tu token de usuario de ListenBrainz
settings-listenbrainz-token-link = Obtén tu token en listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = pega primero tu token de usuario
settings-listenbrainz-token-refused = ListenBrainz no aceptó ese token
settings-listenbrainz-server = Servidor
settings-listenbrainz-server-hint = Déjalo vacío para ListenBrainz, o pega la dirección API de otro servidor
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = el servidor debe ser una dirección web, como https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = esa dirección de servidor no responde como la API de ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Sistema ({ $language })
settings-language = Idioma
settings-language-desc = Las palabras propias de la app. Títulos de canciones, nombres y secciones de YouTube Music llegan como YouTube Music los envía.
settings-language-restart-desc = La app cambia de idioma en el próximo inicio.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Información de las canciones
settings-song-info-language = Idioma de la información de las canciones
settings-song-info-language-desc = Idioma de los títulos de canciones, nombres de artistas y álbumes y secciones de YouTube Music, cuando hay traducciones disponibles.
settings-song-info-country = País para listas y recomendaciones
settings-song-info-country-desc = País para el que se muestran las listas de éxitos y las recomendaciones.

## Sharing

settings-sharing = Compartir
settings-youtube-links = Copiar como enlaces de YouTube
settings-youtube-links-desc = Los enlaces copiados y compartidos apuntan a youtube.com en lugar de music.youtube.com.
settings-hidden-home = Oculto en Inicio
settings-hidden-home-none = No hay nada oculto. Para ocultar una sección en Inicio, usa el botón ⋮ junto a su título.
settings-hidden-home-show = Mostrar

## Window

settings-window = Ventana
settings-window-on-top = Mantener la ventana siempre visible
settings-window-on-top-desc = La ventana principal permanece por encima de otras ventanas. El mini reproductor tiene su propio ajuste.
settings-open-on = Abrir en
settings-open-on-desc = La página con la que arranca la app. Las pestañas de Biblioteca requieren iniciar sesión, excepto Descargas; sin sesión, la app abre en Inicio.
settings-home = Inicio
settings-close-to-tray-desc-linux = Mantiene un icono en la bandeja. Pulsar × oculta la ventana ahí y la música sigue. Pulsa el icono para mostrarla u ocultarla, o usa su menú para mostrar, ocultar o salir. En algunos escritorios, como GNOME, un clic abre el menú. La rueda del ratón sobre el icono cambia el volumen cuando el escritorio lo permite. Pulsar la canción en los controles multimedia del sistema también la trae, y Ctrl+Q cierra.
settings-close-to-tray-desc-macos = Mantiene un icono en la barra de menús. Al hacer clic en × se oculta la ventana y la música sigue sonando. Haz clic en el icono para mostrar u ocultar la ventana, o haz clic derecho para ocultarla, mostrarla o salir. Desplaza la rueda sobre el icono para ajustar el volumen.
settings-close-to-tray-desc = Mantiene un icono en la bandeja. Pulsar × oculta la ventana ahí y la música sigue. Pulsa el icono para mostrarla u ocultarla, o clic derecho para ocultar, mostrar o salir.
settings-close-to-tray = Cerrar a la bandeja
settings-autostart = Abrir al iniciar sesión
settings-autostart-desc = Inicia la aplicación al iniciar sesión en el equipo. «En la bandeja» también activa «Cerrar a la bandeja».
settings-autostart-off = Desactivado
settings-autostart-window = En una ventana
settings-autostart-minimized = Minimizado
settings-autostart-tray = En la bandeja
settings-autostart-failed = No se pudo cambiar lo que se inicia con tu equipo: { $error }
settings-tray-click-plays = Clic en el icono de la bandeja para reproducir o pausar
settings-tray-click-plays-desc = Un clic en el icono reproduce o pausa, un instante después, en lugar de mostrar u ocultar la ventana. Un doble clic la muestra u oculta, igual que un clic cuando no hay nada que reproducir.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Este escritorio no tiene una bandeja donde poner el icono. En GNOME, la extensión AppIndicator añade una.
settings-song-notifications-desc = Cuando empieza una canción nueva con la ventana minimizada, en la bandeja o detrás de otras, muestra su título, artista y portada en una notificación.
settings-song-notifications-unavailable = Necesita la app instalada: Windows solo muestra notificaciones de apps del menú Inicio.
settings-song-notifications = Notificaciones de canciones
settings-media-controls = Controles multimedia
settings-media-controls-desc = Muestra la canción en los controles multimedia del sistema, como la ventana flotante de Windows al usar las teclas multimedia o de volumen. Desactivado, las teclas multimedia del teclado dejan de llegar a la app.
settings-close-to-tray-restart-desc = En Wayland la ventana solo puede ocultarse en la bandeja y volver tras reiniciar. Hasta entonces × la minimiza.
settings-title-bar = Barra de título
settings-title-bar-desc = Quién dibuja la barra de título y los botones de la ventana. Automático usa la de Aeri donde el escritorio no dibuja ninguna (GNOME en Wayland).
settings-title-bar-restart-desc = La barra de título cambia en el próximo inicio.
settings-collapse-sidebar = Contraer barra lateral
settings-collapse-sidebar-desc = Muestra solo iconos en la barra lateral, para ventanas estrechas. El botón de menú de arriba hace lo mismo.
settings-draw-with = Dibujar con { $api }
settings-renderer-restart-desc = La app dibuja con el nuevo renderizador en el próximo inicio.
settings-disable-rtss = Desactivar la superposición de RTSS
settings-disable-rtss-desc = Pide a RivaTuner Statistics Server que no muestre su superposición de FPS y hardware sobre esta ventana.
settings-rtss-restart-desc = El ajuste de superposición de RTSS surtirá efecto en el próximo inicio.
settings-settings-file = Archivo de ajustes
settings-settings-file-desc = Guarda tus preferencias en un archivo o impórtalas desde uno, p. ej. en otro equipo. No incluye tu sesión ni tu cuenta, ni la ventana, el dispositivo de audio ni la carpeta de descargas de este equipo. Importar reinicia la app.
settings-export-settings = Exportar…
settings-import-settings = Importar…
settings-export-settings-title = Exportar ajustes
settings-import-settings-title = Importar ajustes

## Downloads

settings-downloads = Descargas
settings-downloads-note = Descarga canciones desde su menú, o álbumes y listas enteras desde su página. Se guardan a la mejor calidad de tu cuenta, etiquetadas con la portada, y se reproducen desde el archivo, incluso sin conexión.
settings-download-folder = Carpeta de descargas
settings-change = Cambiar
settings-open = Abrir
settings-download-liked = Descargar canciones con me gusta
settings-download-liked-desc = Las canciones que te gustan se descargan al momento. Al activarlo, y cada vez que se abre la app, también las que aún no están descargadas. Solo con sesión iniciada; unos 4 MB por canción.
settings-keep-downloaded-playlists = Mantener sincronizadas las listas descargadas
settings-keep-downloaded-playlists-desc = Descargar una lista también activa Mantener descargada, para que las canciones añadidas más tarde también se descarguen. Solo con sesión iniciada.
settings-kept-cleanup = Borrar canciones que salen de listas sincronizadas
settings-kept-cleanup-desc = Borra el archivo de una canción cuando sale de una lista mantenida descargada, o al quitar Me gusta con Descargar canciones con me gusta activado. Las canciones que descargaste por tu cuenta o que siguen en otra lista sincronizada se conservan, igual que las descargadas antes de activar esto.
settings-folder-per-list = Guardar cada álbum y lista en su propia carpeta
settings-folder-per-list-desc = Al descargar un álbum o una lista desde su página o menú, las canciones se guardan en una carpeta con su nombre. Las canciones ya descargadas permanecen donde están.
settings-folder-per-artist = Guardar los álbumes en una carpeta de su artista
settings-folder-per-artist-desc = Con el ajuste anterior activado, la carpeta de cada álbum va dentro de una con el nombre de su artista. Los álbumes sin un único artista en todas las canciones, y las listas, se quedan en la carpeta de descargas. Los álbumes ya descargados permanecen donde están.
settings-file-lyrics = Letra en el archivo
settings-file-lyrics-desc = Las canciones descargadas llevan la letra que ves para ellas, para otros reproductores. La letra sincronizada se guarda como LRC.
settings-file-lyrics-synced = Sincronizada
settings-file-lyrics-plain = Solo el texto
settings-file-lyrics-off = Ninguna
settings-file-format = Formato de archivo
settings-file-format-desc = Para las canciones que descargues a partir de ahora. AAC se reproduce casi en todas partes. Opus suena un poco mejor con el mismo tamaño, pero algunos reproductores y dispositivos no lo reproducen.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (convertido)
settings-file-format-mp3-desc = Para las canciones que descargues a partir de ahora. MP3 funciona en todos los reproductores y dispositivos, pero se convierte desde el flujo de YouTube, así que suena un poco peor que AAC u Opus y los archivos son más grandes.
settings-no-opus = Si una canción no tiene Opus
settings-no-opus-desc = Algunas canciones solo están en AAC.
settings-no-opus-aac = Guardarla en AAC
settings-no-opus-skip = Omitirla
settings-opus-as-ogg = Guardar descargas Opus como .ogg
settings-opus-as-ogg-desc = Usa la extensión .ogg en lugar de .opus para mejorar la compatibilidad con otros reproductores. No se realiza ninguna conversión; el audio, la portada, los metadatos y la letra permanecen idénticos.
settings-opus-as-ogg-prompt = ¿Renombrar también { $count } archivo(s) .opus existente(s) a .ogg?
settings-opus-as-ogg-rename = Renombrar ahora
settings-opus-as-ogg-keep = Mantener como .opus
settings-opus-as-ogg-renamed = Se han renombrado { $count } archivo(s) .opus a .ogg.

## Network

settings-network = Red
settings-backup-stream = Flujo alternativo cuando se detiene la música
settings-backup-stream-desc = Con la sesión iniciada, si YouTube detiene una canción para verificar que no eres un bot (puede ocurrir con una VPN), permite reproducirla mediante un flujo que incluye vídeo. Consume más datos.
settings-local-network = Buscar altavoces en tu red
settings-local-network-desc = Busca altavoces AirPlay y Chromecast en tu red para reproducir música en ellos. Es posible que tu cortafuegos pregunte una vez si permite la aplicación.
settings-local-network-hint = El cortafuegos puede pedir que dejes pasar la app
settings-airplay-searching = Buscando altavoces…
settings-speakers-searching-more = Buscando más…
settings-speakers-none = No se encontraron altavoces
settings-backup-stream-prompt-title = Reproducción detenida
settings-backup-stream-prompt-body = YouTube detuvo esta canción para verificar que no eres un bot. Puede ocurrir con una VPN. Un flujo alternativo permite seguir escuchándola. Incluye vídeo, por lo que consume más datos.
settings-backup-stream-prompt-enable = Activar y reintentar
settings-backup-stream-prompt-settings = Configuración
settings-backup-stream-prompt-dismiss = Ahora no
settings-proxy = Proxy
settings-proxy-use-system = Usar la configuración de Windows
settings-proxy-use-system-system = Usar la configuración del sistema
settings-proxy-off = Sin proxy
settings-proxy-desc = Envía todo lo que Aeri obtiene por un proxy: canciones, letras, inicio de sesión y Escuchar juntos.
settings-proxy-windows-uses = Windows está configurado para usar { $proxy }.
settings-proxy-windows-none = Windows no está configurado para usar un proxy, así que Aeri se conecta directamente.
settings-proxy-environment-sets = El entorno define { $proxy }.
settings-proxy-environment-none = No hay HTTPS_PROXY ni ALL_PROXY definidos, así que Aeri se conecta directamente.
settings-windows-proxy = Proxy de Windows
settings-system-proxy = Proxy del sistema
settings-proxy-address = Dirección del proxy
settings-address = Dirección
settings-saved = Guardado
settings-save = Guardar
settings-proxy-password-note = Una contraseña en la dirección se guarda en el Administrador de credenciales de Windows.
settings-proxy-password-note-system = Una contraseña en la dirección se guarda en el llavero del sistema o, si no se puede usar, en un archivo que solo tú puedes leer.
settings-checking = Comprobando…
settings-proxy-test-desc = Comprueba que YouTube Music responde con este ajuste.
settings-test-connection = Probar conexión
settings-test = Probar
settings-test-working = Funciona: YouTube Music respondió en { $ms } ms.
settings-test-failed = No conectó: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = eso no es una dirección de proxy, como http://127.0.0.1:8080
settings-proxy-scheme = usa una dirección http:// o socks5://
settings-proxy-no-host = la dirección necesita un host
settings-proxy-no-port = la dirección necesita un puerto, como :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nada responde en { $address }. ¿Está en ejecución el proxy?
settings-proxy-timed-out = el proxy no respondió a tiempo.
settings-proxy-sign-in-refused = el proxy no aceptó el nombre de usuario o la contraseña.
settings-proxy-not-found = no se pudo encontrar la dirección de ese proxy.
settings-proxy-restart-desc = El nuevo ajuste de proxy se usa en el próximo inicio.
settings-dns = DNS sobre HTTPS
settings-dns-desc = Resuelve direcciones de servidor mediante HTTPS en lugar del DNS del sistema. Se ignora cuando hay un proxy activo.
settings-dns-desc-macos = Resuelve direcciones de servidor mediante HTTPS en lugar del DNS del sistema. Se ignora cuando hay un proxy activo; las ventanas de inicio de sesión siguen usando el DNS del sistema en macOS.
settings-dns-system = Usar DNS del sistema
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL de DNS-over-HTTPS
settings-dns-custom-note = Cualquier dirección de servidor DNS-over-HTTPS RFC 8484 (https://).
settings-dns-not-an-address = eso no es una URL de DNS-over-HTTPS, como https://1.1.1.1/dns-query
settings-dns-scheme = usa una dirección https://
settings-dns-no-host = la dirección necesita un host
settings-dns-restart-desc = El nuevo ajuste de DNS se usará a partir del próximo inicio.

## Storage

settings-cache-cleared = Caché borrada: { $size } liberados
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Menos de 1 MB
settings-storage = Almacenamiento
settings-clearing = Borrando…
settings-measuring = Midiendo…
settings-cache = Caché
settings-clear-cache = Borrar caché
settings-audio-cache = Guardar en disco las canciones reproducidas
settings-audio-cache-desc = Las canciones que reproduces se guardan en la caché, para no volver a descargarlas al escucharlas de nuevo. Las descargas siguen teniendo prioridad. Desactivado, las canciones guardadas permanecen hasta que borres la caché.
settings-audio-cache-limit = Espacio para canciones reproducidas
settings-audio-cache-used = { $used } de { $limit } usados
settings-history = Guardar historial de escucha
settings-history-desc = Registra qué reproduces y cuánto escuchas para tus estadísticas. Se queda en este equipo salvo que lo compartas con un teléfono mediante Aeri Link. Si se desactiva, no se registra nada nuevo.
settings-history-data = Historial de escucha
settings-clear-history = Borrar historial
settings-export-history = Exportar historial
settings-history-cleared = Historial de escucha borrado
settings-history-exported = { $count ->
    [one] Se exportó { $count } reproducción
   *[other] Se exportaron { $count } reproducciones
}

## Keyboard shortcuts

settings-play-pause = Reproducir / pausar
settings-space = Espacio
settings-next-previous-song = Siguiente / canción anterior
settings-ctrl = Ctrl
settings-volume-up-down = Volumen + / −
settings-shortcut-seek = Retroceder / avanzar 5 segundos en la canción
settings-shortcut-seek-forward = Avanzar 5 segundos en la canción
settings-shortcut-seek-back = Retroceder 5 segundos en la canción
settings-shortcut-jump = Saltar al 0 %, 10 % … 90 % de la canción
settings-shortcut-now-playing = Abrir / cerrar Reproduciendo ahora
settings-shortcut-device = Cambiar entre los dos dispositivos de salida fijados
settings-shortcut-like = Dar o quitar Me gusta a la canción actual
settings-shortcut-open-settings = Abrir Ajustes
settings-shortcut-toggle-window = Mostrar u ocultar la ventana
settings-other-keyboard-shortcuts = Otros atajos de teclado en la app
settings-shortcut-command-palette = Paleta de comandos: páginas, ajustes, listas y acciones
settings-search = Buscar
settings-shortcut-find-in-list = Buscar en una lista de canciones
settings-shift = Shift
settings-lyrics-and-now-playing = Letras y reproduciendo ahora
settings-shortcut-queue = Mostrar / ocultar la cola
settings-shortcut-full-screen = Pantalla completa en reproduciendo ahora: las letras o un vídeo
settings-shortcut-video-fill = Un vídeo a pantalla completa: llenar la pantalla o ajustarlo
settings-mini-player-on-off = Mini reproductor activado / desactivado
settings-back-forward = Atrás / adelante
settings-alt = Alt
settings-shortcut-back-forward-mouse = Atrás / adelante con el ratón
settings-side-buttons = Botones laterales
settings-refresh-the-page = Actualizar la página
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Zoom + / −
settings-shortcut-zoom-reset = Zoom de vuelta al 100 %
settings-shortcut-leave = Salir de pantalla completa, reproduciendo ahora o selección
settings-esc = Esc
settings-shortcut-undo = Deshacer lo que ofrece el último mensaje
settings-shortcut-quit = Salir, incluso con Cerrar a la bandeja activado

## Updates

settings-updates = Actualizaciones
settings-updates-dev-build = Las actualizaciones solo funcionan en la app instalada o portátil (esta es una build de desarrollo).
settings-checking-for-updates = Buscando actualizaciones…
settings-up-to-date = Estás en la última versión ({ $version }).
settings-update-downloading = Descargando { $version }… { $percent }%
settings-update-ready = La versión { $version } está lista. Se instala al cerrar Aeri.
settings-update-available = La versión { $version } está disponible. { $step }
settings-update-failed = No se pudieron buscar actualizaciones: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub está limitando las búsquedas de actualizaciones desde tu red. Inténtalo de nuevo en { $minutes } minuto.
   *[other] GitHub está limitando las búsquedas de actualizaciones desde tu red. Inténtalo de nuevo en { $minutes } minutos.
}
settings-version = Versión { $version }.
settings-automatic-updates-desc-packaged = Buscar versiones nuevas y avisar cuando haya una.
settings-automatic-updates-desc = Descargar versiones nuevas en segundo plano e instalarlas al cerrar la app.
settings-automatic-updates = Actualizaciones automáticas
settings-update-channel = Canal de actualización
settings-nightly = Nightly
settings-stable = Estable
settings-status = Estado
settings-restart-to-update = Reiniciar para actualizar
settings-download = Descargar
settings-check-now = Comprobar ahora
settings-another-copy = Otra copia
settings-another-copy-desc = Aeri también está instalado desde { $kind }. Para quitar esa copia, ejecuta { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = el .deb
settings-another-copy-arch = el paquete de Arch
settings-another-copy-rpm = el .rpm
settings-whats-new = Novedades
settings-whats-new-in = Novedades en { $version }

## About

settings-about-tagline = Un cliente nativo y rápido de YouTube Music.
settings-copy = Copiar
settings-copy-version-tip = Haz doble clic para copiar la versión
settings-version-copied = Versión copiada
settings-log-files = Archivos de registro
settings-log-files-desc = El aeri.log de esta sesión y el aeri.prev.log de la anterior, para adjuntar a un informe de error.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou y Better Lyrics TTML
settings-about-themes-credit = Hechos por la comunidad, muchos adaptados de la tienda de temas de Better Lyrics; cada tarjeta acredita a sus creadores
settings-background = Fondo
settings-about-background-credit = Un port de Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Fuentes e iconos
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] { $shown } descarga y contando
   *[other] { $shown } descargas y contando
}
settings-counting-downloads = Contando descargas…
settings-sing-desc = Descarga de Cantar: { $size }
settings-sing-none = No descargado
settings-sing-remove = Quitar
settings-sing-removed = Descarga de Cantar quitada
settings-sing-remove-failed = No se pudo quitar toda la descarga de Cantar: { $error }
