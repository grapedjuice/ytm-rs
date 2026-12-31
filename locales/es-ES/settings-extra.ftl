### Options and descriptions used in Settings.

extra-renderer-desc = Usa { $api } (wgpu) en lugar de OpenGL. Requiere cerca del triple de memoria. Pruébalo si OpenGL muestra errores. Si { $api } no se inicia, se vuelve a OpenGL.
extra-channel-release-desc = Las versiones estables están listas para uso diario. Las nocturnas son experimentales y pueden fallar.
extra-theme-accessible-name = Tema: { $name }
extra-built-in = Integrado
extra-theme-author = de { $name }
extra-theme-source = De { $source }
extra-system-shortcuts = Atajos globales
extra-system-shortcuts-desc = Funcionan con otra aplicación en primer plano o con la ventana minimizada o en la bandeja.
extra-shortcut-failed = No se pudo guardar el atajo
extra-shortcut-missing = No se detectó ninguna tecla. Otra aplicación podría usar ese atajo. Prueba con otro.
extra-shortcut-hold = Mantén pulsadas también { $keys } para no interceptar la escritura en otras aplicaciones.
extra-shortcut-occupied = Ya asignado a «{ $command }».
extra-shortcut-press = Pulsa el nuevo atajo.
extra-shortcut-wait = Esperando una tecla
extra-shortcuts-wayland = Wayland impide detectar teclas en segundo plano. Usa los atajos multimedia del escritorio para controlar Aeri.
extra-shortcuts-blocked = El sistema no permitió configurar los atajos de Aeri.
extra-unavailable-here = No disponible aquí
extra-shortcut-app-conflict = Puede que otra aplicación lo use
extra-reset = Restablecer
extra-shortcut-clear = Borrar
extra-shortcuts-on = Usar atajos globales
extra-shortcuts-focused = Solo cuando esta ventana está en primer plano
extra-shortcuts-focused-desc = Cuando otra aplicación está en primer plano, recibe estas teclas en su lugar. Mostrar u ocultar la ventana sigue funcionando.
themes-installed = Instalados
themes-remove = Quitar
themes-update-available = Actualización disponible
themes-import = Importar archivo de tema
themes-community = Temas de la comunidad
themes-popular = Populares
themes-new = Nuevos
themes-show-more = Mostrar más
themes-all-installed = Ya tienes todos estos temas.
themes-browse = Explorar todos los temas
themes-downloads =
    { $count ->
        [one] 1 descarga
       *[other] { $count } descargas
    }
themes-by-and-downloads = de { $name } · { $downloads }
themes-by-and-age = de { $name } · { $age }
themes-age-today = hoy
themes-age-yesterday = ayer
themes-age-days =
    { $count ->
        [one] hace { $count } día
       *[other] hace { $count } días
    }
themes-age-weeks =
    { $count ->
        [one] hace { $count } semana
       *[other] hace { $count } semanas
    }
themes-age-months =
    { $count ->
        [one] hace { $count } mes
       *[other] hace { $count } meses
    }
themes-age-years =
    { $count ->
        [one] hace { $count } año
       *[other] hace { $count } años
    }
themes-link-install = Instalar este tema
themes-applied = Tema { $name } aplicado
themes-installed-toast = Se instaló { $name }
themes-updated = { $name } está actualizado
themes-updated-several =
    { $count ->
        [one] { $count } tema está actualizado
       *[other] { $count } temas están actualizados
    }
themes-update-failed = No se pudo actualizar { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] No se pudo actualizar { $count } tema. { $reason }
       *[other] No se pudieron actualizar { $count } temas. { $reason }
    }
themes-removed = Se quitó { $name }
themes-remove-failed = No se pudo quitar { $name }
themes-already-included = { $name } ya está incluido
themes-failed-unreachable = No se pudo conectar con el sitio de temas. Comprueba tu conexión e inténtalo de nuevo.
themes-failed-no-site = Instalar temas desde el sitio aún no está disponible.
themes-failed-not-found = No se encontró ese tema. Puede que haya sido eliminado.
themes-failed-newer = Este tema necesita una versión más reciente de Aeri.
themes-failed-invalid = Ese no es un archivo de tema válido.
themes-failed-save = No se pudo guardar el tema.
