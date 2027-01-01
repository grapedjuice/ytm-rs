### App interface.

status-upload-complete = Subida completada ({ $count }). YouTube Music puede tardar un minuto en procesarlas.
status-upload-failed = Error en la subida: { $details }
status-upload-partial = Subidas: { $count }. Errores: { $details }
status-upload-duplicate = { $name } (ya está en tus archivos subidos)
status-waiting-transfer = Esperando a que la transferencia añada las canciones favoritas…
status-liking-progress = Añadiendo «Me gusta»: { $done } de { $total }…
status-unliking-progress = Quitando «Me gusta»: { $done } de { $total }…
status-playlist-created = Lista creada
status-new-playlist-tracks = Añadidas a la nueva lista: { $count }
status-playlist-added = Añadido a la lista
status-added-playlists = { $count ->
    [one] Añadida a la lista
   *[other] Añadida a { $count } listas
    }
status-removed-playlists = { $count ->
    [one] Quitada de la lista
   *[other] Quitada de { $count } listas
    }
status-saved-to = Guardada en { $playlist }
status-playlist-updated = Lista actualizada
status-playlists-updated = Listas actualizadas
status-picture-unreadable = No se pudo leer esa imagen. Prueba con JPEG, PNG o WebP.
status-playlist-sorted = Lista ordenada
status-playlist-sort-failed = No se pudo ordenar la lista
status-playlist-move-failed = YouTube Music no guardó el cambio de orden
status-library-saved = Guardado en la biblioteca
status-library-removed = Quitado de la biblioteca
status-speed-dial-pinned = Fijada en Volver a escuchar
status-speed-dial-unpinned = Quitada de Volver a escuchar
status-not-interested = Quitado de Inicio
status-artist-hidden = { $name } está oculto. Puedes volver a mostrarlo en Ajustes › Contenido y clasificaciones.
status-hidden-from-sidebar = Oculta de la barra lateral. Vuelve a mostrarla desde su menú en Biblioteca › Listas.
status-unsubscribed = Suscripción cancelada
status-subscribe-failed = No se pudo suscribir
status-unsubscribe-failed = No se pudo cancelar la suscripción
status-like-success = «Me gusta» añadidos: { $count }
status-like-refused = YouTube Music no aceptó el cambio. Vuelve a intentarlo más tarde.
status-refused-count = Rechazadas por YouTube Music: { $count }
status-removed-liked = Quitado de las canciones favoritas
status-download-batch = Descargando canciones: { $count }
status-download-collection = Descargando de «{ $title }»: { $count }
status-download-stopped = Descarga detenida{ $name }. Guardadas: { $songs }
status-download-already = Ya está descargado
status-download-name-already = «{ $title }» ya está descargado
status-download-done = Descarga completa{ $name }: { $songs }
status-download-already-count = { $count } ya estaban
status-download-fail-count = No se pudieron descargar { $count } ({ $details })
status-play-premium = «{ $title }» requiere YouTube Music Premium
status-play-sign-in = Inicia sesión para reproducir «{ $title }»
status-age-restricted = tiene restricción de edad
status-upload-premium = las canciones subidas necesitan YouTube Music Premium en esta app por ahora
status-songs = { $count ->
    [one] { $count } canción
   *[other] { $count } canciones
}
status-episodes = { $count ->
    [one] { $count } episodio
   *[other] { $count } episodios
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } reproducción
   *[other] { $shown } reproducciones
}
status-subscribers = { $count ->
    [one] { $shown } suscriptor
   *[other] { $shown } suscriptores
}
status-monthly-audience = { $count ->
    [one] { $shown } oyente mensual
   *[other] { $shown } oyentes mensuales
    }
status-download-quoted-title = «{ $title }»
discord-view-artist = Ir al artista
discord-view-album = Ir al álbum
status-kept-downloaded = Se mantiene descargada: las canciones que se añadan a esta lista también se descargan
status-not-kept-downloaded = Ya no se mantiene descargada. Las canciones ya descargadas siguen
status-kept-cleaned-up = { $count ->
    [one] Se borró 1 canción que salió de una lista mantenida
   *[other] Se borraron { $count } canciones que salieron de listas mantenidas
    }
status-resumed-at = Retomando donde lo dejaste, en { $time }
status-settings-exported = Ajustes exportados
status-settings-export-failed = No se pudieron exportar los ajustes: { $error }
status-settings-imported = Ajustes importados. Reiniciando…
status-settings-not-a-settings-file = Ese no es un archivo de ajustes de esta app, o está dañado. No se cambió nada.
status-settings-from-newer-app = Esos ajustes son de una versión más nueva de la app. Actualízala primero. No se cambió nada.
status-settings-file-empty = Ese archivo de ajustes no tiene ningún ajuste. No se cambió nada.
status-settings-file-unreadable = No se pudo leer ese archivo. No se cambió nada.
status-settings-bad-value = Ese archivo de ajustes tiene un valor que la app no puede usar en «{ $setting }». No se cambió nada.

status-downloads-moved = Tu música ya está en la carpeta Aeri
status-downloads-moved-but = { $count ->
    [one] No se pudo mover 1 archivo, que sigue en la carpeta antigua
   *[other] No se pudieron mover { $count } archivos, que siguen en la carpeta antigua
}
status-downloads-not-moved = No se pudo mover tu música. Sigue en la carpeta antigua.
