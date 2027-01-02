### Options and descriptions used in Settings.

extra-renderer-desc = Usa { $api } (wgpu) al posto di OpenGL. Richiede circa il triplo della memoria. Provalo se OpenGL visualizza male l’interfaccia. Se { $api } non si avvia, l’app torna a OpenGL.
extra-channel-release-desc = Le versioni stabili sono adatte all’ascolto quotidiano. Le build notturne sono sperimentali e possono avere problemi.
extra-theme-accessible-name = Tema: { $name }
extra-built-in = Integrato
extra-theme-author = di { $name }
extra-theme-source = Da { $source }
extra-system-shortcuts = Scorciatoie globali
extra-system-shortcuts-desc = Funzionano anche con un’altra app in primo piano, con la finestra ridotta o nell’area di notifica.
extra-shortcut-failed = Impossibile salvare la scorciatoia
extra-shortcut-missing = Nessun tasto rilevato. Un’altra app potrebbe usare questa scorciatoia. Provane un’altra.
extra-shortcut-hold = Tieni premuto anche { $keys } per non intercettare la digitazione nelle altre app.
extra-shortcut-occupied = Già assegnato a «{ $command }».
extra-shortcut-press = Premi la nuova scorciatoia.
extra-shortcut-wait = In attesa di un tasto
extra-shortcuts-wayland = Wayland impedisce di rilevare tasti in background. Usa i tasti multimediali del desktop per controllare Aeri.
extra-shortcuts-blocked = Il sistema ha impedito ad Aeri di configurare le scorciatoie.
extra-unavailable-here = Non disponibile qui
extra-shortcut-app-conflict = Forse usata da un’altra app
extra-reset = Ripristina
extra-shortcut-clear = Cancella
extra-shortcuts-on = Usa le scorciatoie globali
extra-shortcuts-focused = Solo mentre questa finestra è in primo piano
extra-shortcuts-focused-desc = Quando un’altra app è in primo piano, riceve lei questi tasti. Mostra o nascondi la finestra funziona comunque.
themes-installed = Installati
themes-remove = Rimuovi
themes-update-available = Aggiornamento disponibile
themes-import = Importa file del tema
themes-community = Temi dalla community
themes-popular = Popolari
themes-new = Nuovi
themes-show-more = Mostra altri
themes-all-installed = Hai già tutti questi temi.
themes-browse = Sfoglia tutti i temi
themes-downloads =
    { $count ->
        [one] 1 download
       *[other] { $count } download
    }
themes-by-and-downloads = di { $name } · { $downloads }
themes-by-and-age = di { $name } · { $age }
themes-age-today = oggi
themes-age-yesterday = ieri
themes-age-days =
    { $count ->
        [one] { $count } giorno fa
       *[other] { $count } giorni fa
    }
themes-age-weeks =
    { $count ->
        [one] { $count } settimana fa
       *[other] { $count } settimane fa
    }
themes-age-months =
    { $count ->
        [one] { $count } mese fa
       *[other] { $count } mesi fa
    }
themes-age-years =
    { $count ->
        [one] { $count } anno fa
       *[other] { $count } anni fa
    }
themes-link-install = Installa questo tema
themes-applied = Tema { $name } applicato
themes-installed-toast = Installato { $name }
themes-updated = { $name } è aggiornato
themes-updated-several =
    { $count ->
        [one] { $count } tema è aggiornato
       *[other] { $count } temi sono aggiornati
    }
themes-update-failed = Impossibile aggiornare { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Impossibile aggiornare { $count } tema. { $reason }
       *[other] Impossibile aggiornare { $count } temi. { $reason }
    }
themes-removed = Rimosso { $name }
themes-remove-failed = Impossibile rimuovere { $name }
themes-already-included = { $name } è già incluso
themes-failed-unreachable = Impossibile raggiungere il sito dei temi. Controlla la connessione e riprova.
themes-failed-no-site = L’installazione dei temi dal sito non è ancora disponibile.
themes-failed-not-found = Quel tema non è stato trovato. Potrebbe essere stato rimosso.
themes-failed-newer = Questo tema richiede una versione più recente di Aeri.
themes-failed-invalid = Non è un file di tema valido.
themes-failed-save = Impossibile salvare il tema.
