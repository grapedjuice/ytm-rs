### Status messages and notifications.

status-link-copied = Enlace copiado
status-starting-playback = Iniciando reproducción…
status-playing-next = Se reproducirá a continuación
status-added-queue = Añadido a la cola
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = Reproduciendo música
status-removed-queue = Quitado de la cola
status-cleared-queue = Cola vaciada
status-removed-playlist = Quitado de la lista
status-not-added-duplicates =
    { $count ->
        [one] No se añadió: ya está en «{ $title }»
       *[other] No se añadió nada: algunas de estas canciones ya están en «{ $title }»
    }
status-playlist-deleted = Lista eliminada
status-added-liked = Añadido a tus canciones favoritas
status-sign-in-like = Inicia sesión para dar «Me gusta»
status-sign-in-rate = Inicia sesión para valorar canciones
status-sign-in-edit = Inicia sesión para editar listas
status-sign-in-create = Inicia sesión para crear listas
status-sign-in-save = Inicia sesión para guardar en la biblioteca
status-sign-in-subscribe = Inicia sesión para suscribirte
status-sign-in-upload = Inicia sesión para subir música
status-upload-formats = YouTube Music solo admite MP3, M4A, FLAC, OGG y WMA
status-uploading = Subiendo canciones: { $count }…
status-liking = Guardando «Me gusta»: { $count }…
status-downloading = Descargando «{ $title }»
status-downloaded = «{ $title }» descargado
status-playlist-exported = «{ $title }» exportada
status-export-repeated-page = YouTube Music envió dos veces la misma página de esta lista, así que no se exportó. Inténtalo más tarde.
status-deleted = Se eliminó «{ $title }»
status-playlist-loading = Esta lista se está cargando. Vuelve a intentarlo en un momento.
status-playlist-reload = YouTube Music no indicó dónde están las canciones en la lista. Recárgala y vuelve a intentarlo.
status-song-sound-forgotten =
    { $count ->
        [one] Se olvidó el sonido propio de esta canción
       *[other] Se olvidó el sonido propio de { $count } canciones
    }
status-queue-changed = La cola ha cambiado. No se puede deshacer.
status-video-unavailable = No se puede mostrar este vídeo
status-upload-deleted = Eliminado de tus subidas
status-disliked = Se indicó «No me gusta»
status-dislike-failed = No se pudo indicar «No me gusta»
status-undisliked = Se quitó «No me gusta»
status-undislike-failed = No se pudo quitar «No me gusta»
status-unlike-failed = No se pudo quitar «Me gusta»
status-explicit-skipped = Se omitió una canción explícita
status-no-clean-tracks = No hay canciones sin contenido explícito
status-signed-in = Sesión iniciada
status-signed-out = Sesión cerrada
status-switched-channel = Cambiaste a { $name }
status-skipped-track = Se omitió «{ $title }»: { $reason }
status-track-failed = No se puede reproducir «{ $title }»: { $reason }
status-track-from-device = Se retomó «{ $title }» de otro dispositivo. Pulsa reproducir para continuar.
status-track-disconnected = Se perdió la conexión al reproducir «{ $title }». Pulsa reproducir para continuar.
