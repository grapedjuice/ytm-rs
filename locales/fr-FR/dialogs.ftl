### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Vider le cache ?
dialog-cache-freed-size = Cela libérera { $size }.
dialog-cache-frees-space = Cela libérera de l’espace.
dialog-delete-playlist-title = Supprimer la playlist ?
dialog-delete-playlist = Supprimer la playlist
dialog-delete-upload-title = Supprimer le titre importé ?
dialog-delete-upload = Supprimer le titre importé
dialog-name = Nom
dialog-my-playlist = Ma playlist
dialog-search-playlists = Rechercher dans vos playlists
dialog-private-desc = Privée · visible par vous uniquement
dialog-playlist-name = Nom de la playlist
dialog-description = Description
dialog-optional-description = Ajouter une description facultative
dialog-visibility = Visibilité
dialog-private = Privée
dialog-unlisted = Non répertoriée
dialog-public = Publique
dialog-visibility-prompt = Inchangée. Choisissez qui peut accéder à la playlist.
dialog-turn-off = Désactiver
dialog-stop-collaboration = Désactiver la collaboration ?
dialog-stop-collaboration-desc = Les collaborateurs seront retirés de la playlist. Les titres ajoutés seront conservés.
dialog-collaboration-allow = Les collaborateurs peuvent ajouter des titres.
dialog-collaboration-allow-private = Les collaborateurs peuvent ajouter des titres. Cette playlist privée deviendra non répertoriée.
dialog-new-collaborators = Autoriser de nouveaux collaborateurs
dialog-new-collaborators-desc = Désactivez cette option pour bloquer les nouvelles inscriptions par lien.
dialog-copy-invite = Copier le lien d’invitation
dialog-invite-copied = Lien copié. Toute personne qui l’ouvre peut ajouter des titres.
dialog-invite-instructions = Envoyez le lien aux personnes à inviter. Elles rejoindront la playlist depuis YouTube Music.
dialog-invites-off = Les nouveaux collaborateurs ne peuvent pas rejoindre la playlist. Autorisez-les pour obtenir un lien d’invitation.
dialog-collaborators = Collaborateurs
dialog-no-collaborators = Personne n’a encore rejoint la playlist.
dialog-no-credits = YouTube Music n’a pas de crédits pour celui-ci. Seuls les titres en ont, pas les vidéos.
dialog-credits-failed = Impossible de charger les crédits.
dialog-delete-playlist-body = « { $title } » sera retirée de votre bibliothèque YouTube Music. Cette action est irréversible.
dialog-delete-upload-body = « { $title } » sera supprimé de vos titres importés dans YouTube Music. Cette action est irréversible.
dialog-download-count = Télécharger ({ $count })
dialog-edit-playlist = Modifier la playlist
dialog-picture = Image
dialog-change-picture = Changer d’image
dialog-remove-picture = Supprimer
dialog-download-body = Titres restant à télécharger : { $count }. Le téléchargement se fait en arrière-plan, en commençant par le titre en cours.
dialog-download-collection-body = Titres de « { $title } » restant à télécharger : { $count }. Le téléchargement se fait en arrière-plan, en commençant par le titre en cours.
dialog-add-duplicates-title = Déjà dans la playlist
dialog-add-duplicates-some = Certains de ces titres sont déjà dans « { $title } ». Les ajouter quand même ?
dialog-add-duplicates-body =
    { $count ->
        [one] « { $songs } » est déjà dans « { $title } ». L’ajouter quand même ?
       *[other] { $more ->
            [0] Ces { $count } titres sont déjà dans « { $title } » : { $songs }. Les ajouter quand même ?
           *[other] Ces { $count } titres sont déjà dans « { $title } » : { $songs } et { $more } de plus. Les ajouter quand même ?
        }
    }
dialog-add-anyway = Ajouter quand même
dialog-skip-duplicates = Ignorer les doublons
dialog-move-downloads-title = ytm-rs s’appelle désormais Aeri
dialog-move-downloads-body = Votre musique téléchargée se trouve dans l’ancien dossier. La déplacer dans le nouveau ?
dialog-move-downloads-from = Ancien dossier
dialog-move-downloads-to = Nouveau dossier
dialog-move-downloads = Déplacer vers Aeri
dialog-move-downloads-keep = Garder l’ancien dossier
dialog-move-downloads-moving = Déplacement de votre musique…
