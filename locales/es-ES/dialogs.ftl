### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = ¿Borrar caché?
dialog-cache-freed-size = Esto libera { $size }.
dialog-cache-frees-space = Esto libera espacio.
dialog-delete-playlist-title = ¿Eliminar lista?
dialog-delete-playlist = Eliminar lista
dialog-delete-upload-title = ¿Eliminar archivo subido?
dialog-delete-upload = Eliminar archivo subido
dialog-name = Nombre
dialog-my-playlist = Mi lista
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
dialog-delete-playlist-body = «{ $title }» se eliminará de tu biblioteca de YouTube Music. Esta acción no se puede deshacer.
dialog-delete-upload-body = Se elimina «{ $title }» de tus subidas de YouTube Music. Esta acción no se puede deshacer.
dialog-download-count = Descargar ({ $count })
dialog-edit-playlist = Editar lista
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

android-update-available = Actualización disponible: { $version }
android-update-now = Actualizar
android-update-downloading = Descargando actualización… { $percent }%
android-update-ready = Actualización lista ({ $version })
android-update-install = Instalar
android-update-failed = Error al actualizar: { $error }
android-update-retry = Reintentar
android-install-perm-title = Permitir actualizaciones de la app
android-install-perm-body = Android pide el permiso «Instalar apps desconocidas» porque esta app se actualiza directamente desde GitHub en lugar de Google Play. Activarlo solo permite que ytm-rs abra el instalador de Android para sus propias actualizaciones: nada se instala sin tu confirmación y podés desactivarlo cuando quieras en Ajustes.
android-install-perm-open = Abrir ajustes
android-install-perm-later = Ahora no
