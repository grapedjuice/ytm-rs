### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Mostrar tiempo restante
player-time-show-length = { $time }. Mostrar duración de la canción
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explícita

# From the interface-wide catalog (#228).
player-full-screen = Pantalla completa
player-exit-full-screen = Salir de pantalla completa
player-pip = Imagen en imagen
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajustar a la pantalla
player-fill-video = Llenar la pantalla
player-comments = Comentarios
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
player-playing-playlist = Reproduciendo desde la lista
player-playing-album = Reproduciendo desde el álbum
player-playing-artist = Reproduciendo desde la página del artista
player-playing-podcast = Reproduciendo desde el pódcast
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
