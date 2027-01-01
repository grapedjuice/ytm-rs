### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Mostrar tiempo restante
player-time-show-length = { $time }. Mostrar duración de la canción
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explícita
player-live = EN DIRECTO

# From the interface-wide catalog (#228).
player-full-screen = Pantalla completa
player-exit-full-screen = Salir de pantalla completa
player-pip = Imagen en imagen
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajustar a la pantalla
player-fill-video = Llenar la pantalla
player-comments = Comentarios
player-likes = Me gusta · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Más repetidos
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Más repetidos · { $time }
player-related = Relacionado
player-loading-related = Cargando contenido relacionado…
player-no-related = No hay contenido relacionado para esta canción
player-related-load-failed = No se pudo cargar la música relacionada
player-no-lyrics = No hay letra para esta canción
player-video-lyrics = La letra está sincronizada con el audio. Cambia a Canción.
player-loading-lyrics = Cargando la letra…
player-resume-autoscroll = Reanudar el desplazamiento automático
player-lyrics-unsynced = La letra no está sincronizada
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copiar verso
player-copy-lyrics = Copiar letra
player-lyric-line-copied = Verso copiado
player-lyrics-copied = Letra copiada
player-sync-syllable = Sincronizado por sílaba
player-sync-word = Sincronizado por palabra
player-sync-line = Sincronizado por verso
player-sync-none = Sin sincronizar
player-lyrics-source = Fuente de letras
player-only-lyrics-source = Fuente de letras · solo una disponible
player-lyrics-source-name = Fuente de letras: { $name }
player-lyrics-original-retimed = Sincronizada a partir de la original
player-lyrics-from-unison = Letras de Unison
player-lyrics-submitted-by = enviadas por { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Escrita por { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Escrita por { $names } y { $last }
player-timing = Sincronización
player-lyrics-later = Retrasar letra (+0,1 s)
player-lyrics-earlier = Adelantar letra (−0,1 s)
player-timing-reset = Desfase de la letra. Haz doble clic para restablecerlo.
player-translation-language = Traducción · { $language }
player-nothing-playing = No se está reproduciendo nada
player-full-window = Ventana completa
player-more = Más
player-less = Menos
player-volume-level = Volumen { $percent } %
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } semitono
   *[other] { $pitch } semitonos
}
player-reverb-amount = Reverberación { $percent }%
player-bass-amount = Graves +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Acelerado
player-sound-saved = Guardado para esta canción
player-remember-song = Recordar para esta canción
player-playing-playlist = Reproduciendo desde la lista
player-playing-album = Reproduciendo desde el álbum
player-playing-artist = Reproduciendo desde la página del artista
player-playing-podcast = Reproduciendo desde el pódcast
player-playing-library = Reproduciendo desde la biblioteca
player-playing-search = Reproduciendo desde la búsqueda
player-playing-radio = Reproduciendo desde radio
player-playing-from = Reproduciendo desde
player-reshuffle = Volver a mezclar
player-shuffle-on = Activar aleatorio
player-shuffle-off = Desactivar aleatorio
player-repeat-off = Desactivar repetición
player-repeat-all = Repetir todo
player-repeat-one = Repetir esta canción
player-hide-queue = Ocultar cola
player-show-queue = Mostrar cola
player-play-item = Reproducir { $title }
player-pause-item = Pausar { $title }
player-next-song = Siguiente canción
player-previous-song = Canción anterior
player-added-by = Añadido por { $name }
player-play-next = Reproducir a continuación
player-start-radio = Iniciar radio
player-go-to-album = Ir al álbum
player-go-to-artist = Ir al artista
player-sleep-timer = Temporizador de reposo
player-sleep-off = Desactivado
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Final de la canción
player-search-lyrics = Buscar letras…
player-reset-lyrics = Volver a las letras automáticas
np-look-theme = Portada
np-look-record = Disco
np-look-poster = Póster
np-look-words = Solo letra
np-look-previous = Aspecto anterior
np-look-next = Siguiente aspecto
# Sing: turns the singer down so you can sing along
sing = Cantar
sing-tip = Cantar: bajar al cantante
sing-unavailable = Cantar no está disponible para pódcasts, emisiones en directo o pistas sin duración conocida
sing-intro = Cantar baja al cantante para que puedas cantar, en cualquier canción.
sing-download = Necesita una descarga única de { $size }.
sing-local = Funciona en este equipo: no se envía nada a ningún sitio.
sing-off-idle = No hay nada en marcha mientras está apagado.
sing-install = Descargar
sing-downloading = Descargando { $done } de { $total }
sing-cancel = Cancelar
sing-install-failed = La descarga no terminó: { $error }
sing-damaged = Algunos archivos de Cantar se dañaron. Descárgalos de nuevo para repararlos.
sing-turn-on = Encender
sing-turn-off = Apagar
sing-reset = Restablecer
sing-vocals = Voces
sing-preparing = Preparando las voces…
sing-full = Voces completas: no hay nada en marcha.
sing-failed = Cantar se detuvo: { $error }
sing-out-of-step = Las voces no coincidieron con esta canción, así que suena tal cual.
sing-jam = Esto solo lo oyes tú, no el resto de la sesión.
sing-model = Qué voces
sing-model-all = Todas las voces
sing-model-lead = Solo la voz principal
sing-model-all-desc = Quita todas las voces, también los coros.
sing-model-lead-desc = Mantiene coros y armonías. Una voz principal doblada o en capas puede quedarse.
