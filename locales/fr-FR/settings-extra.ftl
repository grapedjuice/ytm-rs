### Options and descriptions used in Settings.

extra-renderer-desc = Utilise { $api } (wgpu) au lieu d’OpenGL. Demande environ trois fois plus de mémoire. Essayez-le en cas de défaut d’affichage avec OpenGL. Si { $api } ne démarre pas, retour à OpenGL.
extra-channel-release-desc = Les versions stables sont destinées à un usage quotidien. Les versions nocturnes sont expérimentales et peuvent présenter des problèmes.
extra-theme-accessible-name = Thème : { $name }
extra-built-in = Intégré
extra-theme-author = par { $name }
extra-theme-source = Source : { $source }
extra-system-shortcuts = Raccourcis système
extra-system-shortcuts-desc = Fonctionnent lorsqu’une autre application est au premier plan ou que la fenêtre est réduite ou dans la zone de notification.
extra-shortcut-failed = Impossible d’enregistrer le raccourci
extra-shortcut-missing = Aucune touche détectée. Une autre application utilise peut-être ce raccourci. Essayez-en un autre.
extra-shortcut-hold = Maintenez aussi { $keys } pour ne pas perturber la saisie dans les autres applications.
extra-shortcut-occupied = Déjà attribué à « { $command } ».
extra-shortcut-press = Appuyez sur le nouveau raccourci.
extra-shortcut-wait = En attente d’une touche
extra-shortcuts-wayland = Wayland bloque la capture des touches en arrière-plan. Utilisez les raccourcis multimédias de votre bureau pour contrôler Aeri.
extra-shortcuts-blocked = Le système n’a pas autorisé Aeri à configurer les raccourcis.
extra-unavailable-here = Indisponible ici
extra-shortcut-app-conflict = Peut-être utilisé par une autre application
extra-reset = Réinitialiser
extra-shortcut-clear = Effacer
extra-shortcuts-on = Utiliser les raccourcis système
extra-shortcuts-focused = Seulement lorsque cette fenêtre est au premier plan
extra-shortcuts-focused-desc = Lorsqu’une autre application est au premier plan, elle reçoit ces touches. Afficher ou masquer la fenêtre fonctionne toujours.
themes-installed = Installés
themes-remove = Retirer
themes-update-available = Mise à jour disponible
themes-import = Importer un fichier de thème
themes-community = Thèmes de la communauté
themes-popular = Populaires
themes-new = Nouveaux
themes-show-more = Afficher plus
themes-all-installed = Vous les avez déjà tous.
themes-browse = Parcourir tous les thèmes
themes-downloads =
    { $count ->
        [one] 1 téléchargement
       *[other] { $count } téléchargements
    }
themes-by-and-downloads = par { $name } · { $downloads }
themes-by-and-age = par { $name } · { $age }
themes-age-today = aujourd’hui
themes-age-yesterday = hier
themes-age-days =
    { $count ->
        [one] il y a { $count } jour
       *[other] il y a { $count } jours
    }
themes-age-weeks =
    { $count ->
        [one] il y a { $count } semaine
       *[other] il y a { $count } semaines
    }
themes-age-months =
    { $count ->
        [one] il y a { $count } mois
       *[other] il y a { $count } mois
    }
themes-age-years =
    { $count ->
        [one] il y a { $count } an
       *[other] il y a { $count } ans
    }
themes-link-install = Installer ce thème
themes-applied = Thème { $name } appliqué
themes-installed-toast = { $name } installé
themes-updated = { $name } est à jour
themes-updated-several =
    { $count ->
        [one] { $count } thème est à jour
       *[other] { $count } thèmes sont à jour
    }
themes-update-failed = Impossible de mettre à jour { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Impossible de mettre à jour { $count } thème. { $reason }
       *[other] Impossible de mettre à jour { $count } thèmes. { $reason }
    }
themes-removed = { $name } retiré
themes-remove-failed = Impossible de retirer { $name }
themes-already-included = { $name } est déjà inclus
themes-failed-unreachable = Impossible de joindre le site des thèmes. Vérifiez votre connexion et réessayez.
themes-failed-no-site = L’installation de thèmes depuis le site n’est pas encore disponible.
themes-failed-not-found = Ce thème est introuvable. Il a peut-être été retiré.
themes-failed-newer = Ce thème nécessite une version plus récente d’Aeri.
themes-failed-invalid = Ce n’est pas un fichier de thème valide.
themes-failed-save = Impossible d’enregistrer le thème.
