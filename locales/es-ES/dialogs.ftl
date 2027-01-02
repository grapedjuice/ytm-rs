### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = ¿Borrar caché?
dialog-cache-freed-size = Esto libera { $size }.
dialog-clear-history-title = ¿Borrar el historial de escucha?
dialog-clear-history-body = Se eliminan todas las reproducciones anotadas en este equipo, de todas las cuentas. Esto no se puede deshacer.
dialog-clear-recognized-title = ¿Borrar las canciones reconocidas?
dialog-clear-recognized-body = Se borrará de este equipo la lista de canciones que has reconocido. No podrás deshacer esta acción.
dialog-clear-recognized = Borrar canciones reconocidas
dialog-cache-frees-space = Esto libera espacio.
dialog-delete-playlist-title = ¿Eliminar lista?
dialog-delete-playlist = Eliminar lista
dialog-delete-upload-title = ¿Eliminar archivo subido?
dialog-delete-upload = Eliminar archivo subido
# Before each of the listener's own audio sources is added.
dialog-add-source-title = ¿Añadir esta fuente?
dialog-add-source = Añadir fuente
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = ¿Instalar este tema?
dialog-theme-link-body = Aeri descargará el tema { $id } de la galería de temas y cambiará a él.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Sustituye el tema instalado { $name }, que tiene el mismo ID.
dialog-theme-link-install = Instalar tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = ¿Cambiar de tema?
dialog-theme-switch-body = ¿Cambiar al tema incluido { $name }?
dialog-theme-switch = Cambiar
dialog-theme-update-title = ¿Actualizar { $name }?
dialog-theme-update-body = Hay una nueva versión de este tema. Tus ajustes se mantendrán igual.
dialog-theme-update-changelog = Novedades: { $text }
dialog-theme-updates-title = Actualizaciones de temas
dialog-theme-update = Actualizar
dialog-theme-update-all = Actualizar todos
dialog-theme-updates-later = Ahora no
dialog-theme-updating = Actualizando…
dialog-theme-updated = Actualizado
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) recibirá el título y el artista de las canciones que reproduzcas y de las siguientes, y de las que descargues si activas Descargar de las fuentes, y puede ver tu IP, o la de tu proxy si usas uno. Aeri no ofrece ni comprueba fuentes. Añade solo las que confíes y tengas derecho a usar.
dialog-name = Nombre
dialog-my-playlist = Mi lista
dialog-search-playlists = Buscar en tus listas
dialog-private-desc = Privada · solo tú puedes verla
dialog-playlist-name = Nombre de la lista
dialog-description = Descripción
dialog-optional-description = Añade una descripción (opcional)
dialog-visibility = Visibilidad
dialog-private = Privada
dialog-unlisted = Oculta
dialog-public = Pública
dialog-visibility-prompt = Sin cambios. Elige quién puede verla.
dialog-turn-off = Desactivar
dialog-stop-collaboration = ¿Desactivar la colaboración?
dialog-stop-collaboration-desc = Se quitará a los colaboradores de la lista. Sus canciones se conservan.
dialog-collaboration-allow = Los colaboradores pueden añadir canciones.
dialog-collaboration-allow-private = Los colaboradores pueden añadir canciones. La lista privada quedará accesible mediante enlace.
dialog-new-collaborators = Permitir nuevos colaboradores
dialog-new-collaborators-desc = Desactívalo para que nadie más pueda unirse con el enlace.
dialog-copy-invite = Copiar enlace de invitación
dialog-invite-copied = Enlace copiado. Quien lo abra podrá añadir canciones.
dialog-invite-instructions = Envía el enlace a quien quieras añadir. Se unirá desde YouTube Music.
dialog-invites-off = No se pueden unir más colaboradores. Activa «Permitir nuevos colaboradores» para obtener un enlace.
dialog-collaborators = Colaboradores
dialog-no-collaborators = Aún no se ha unido nadie.
dialog-no-credits = YouTube Music no tiene créditos para esta. Solo las canciones los tienen, no los vídeos.
dialog-credits-failed = No se pudieron cargar los créditos.
dialog-delete-playlist-body = «{ $title }» se eliminará de tu biblioteca de YouTube Music. Esta acción no se puede deshacer.
dialog-delete-upload-body = Se elimina «{ $title }» de tus subidas de YouTube Music. Esta acción no se puede deshacer.
dialog-download-count = Descargar ({ $count })
dialog-edit-playlist = Editar lista
dialog-picture = Imagen
dialog-change-picture = Cambiar imagen
dialog-remove-picture = Quitar
dialog-download-body = Canciones pendientes: { $count }. Las descargas se ejecutan en segundo plano y empiezan por la canción en reproducción.
dialog-download-collection-body = Canciones pendientes de «{ $title }»: { $count }. Las descargas se ejecutan en segundo plano y empiezan por la canción en reproducción.
dialog-add-duplicates-title = Ya está en la lista
dialog-add-duplicates-some = Algunas de estas canciones ya están en «{ $title }». ¿Añadirlas de todos modos?
dialog-add-duplicates-body =
    { $count ->
        [one] «{ $songs }» ya está en «{ $title }». ¿Añadirla de todos modos?
       *[other] { $more ->
            [0] Estas { $count } canciones ya están en «{ $title }»: { $songs }. ¿Añadirlas de todos modos?
           *[other] Estas { $count } canciones ya están en «{ $title }»: { $songs } y { $more } más. ¿Añadirlas de todos modos?
        }
    }
dialog-add-anyway = Añadir de todos modos
dialog-skip-duplicates = Omitir duplicados
dialog-lyrics-title = Buscar letras
dialog-lyrics-field-title = Título
dialog-lyrics-hint-title = Título de la canción
dialog-lyrics-field-artist = Artista
dialog-lyrics-hint-artist = Nombre del artista
dialog-lyrics-field-album = Álbum
dialog-lyrics-hint-album = Opcional
dialog-lyrics-field-duration = Duración
dialog-lyrics-hint-duration = p. ej. 3:45
dialog-lyrics-search = Buscar
dialog-lyrics-import = Importar archivo…
dialog-lyrics-searching = Buscando…
dialog-lyrics-no-results = No se encontraron letras. Prueba a ajustar el título o el artista, o importa un archivo.
dialog-lyrics-import-empty = Ese archivo no contiene letras utilizables.
dialog-lyrics-import-failed = No se pudo leer el archivo: { $error }
dialog-lyrics-import-too-large = Ese archivo es demasiado grande para una letra (más de { $limit } MB).
dialog-lyrics-import-not-utf8 = Ese archivo no es texto UTF-8 ni UTF-16, así que no se puede leer como letra.
dialog-lyrics-search-failed = No se pudo conectar con los servicios de letras. Comprueba la conexión e inténtalo de nuevo.
dialog-lyrics-file-filter = Letras
lyrics-source-local-file = Archivo local
dialog-lyrics-lines = { $count ->
    [one] { $count } línea
   *[other] { $count } líneas
    }
dialog-export-playlist = Exportar lista
dialog-export-csv = Guardar como CSV…
dialog-export-json = Guardar como JSON…
dialog-export-extension = Usa la extensión .{ $extension } para este formato.

dialog-move-downloads-title = ytm-rs ahora es Aeri
dialog-move-downloads-body = Tu música descargada está en la carpeta antigua. ¿Quieres moverla a la nueva?
dialog-move-downloads-from = Carpeta antigua
dialog-move-downloads-to = Carpeta nueva
dialog-move-downloads = Mover a Aeri
dialog-move-downloads-keep = Mantener la carpeta antigua
dialog-move-downloads-moving = Moviendo tu música…
dialog-pair-phone-title = Vincular un teléfono
dialog-pair-phone-body = En tu teléfono, abre Ajustes › Ordenador e introduce este código. Es válido durante dos minutos.
dialog-pair-phone-left = Quedan { $time }
dialog-pair-phone-out = Ese código ha caducado.
dialog-pair-phone-new = Nuevo código
dialog-pair-phone-address =
    { $count ->
        [one] Si tu teléfono no muestra este ordenador, escribe esta dirección allí: { $address }
       *[other] Si tu teléfono no muestra este ordenador, escribe una de estas direcciones allí: { $address }
    }
dialog-pair-phone-firewall = Si el teléfono no se conecta, puede que el cortafuegos de este equipo bloquee la conexión. Permite las conexiones TCP desde tu red al puerto { $port }.
