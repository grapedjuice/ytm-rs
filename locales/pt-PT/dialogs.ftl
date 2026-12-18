### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Limpar cache?
dialog-cache-freed-size = Isso libera { $size }.
dialog-cache-frees-space = Isso libera espaço.
dialog-delete-playlist-title = Eliminar lista de reprodução?
dialog-delete-playlist = Eliminar lista de reprodução
dialog-delete-upload-title = Eliminar upload?
dialog-delete-upload = Eliminar upload
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Adicionar esta fonte?
dialog-add-source = Adicionar fonte
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) vai receber o título e o artista das músicas que reproduz e das seguintes, e das que transferir se ativar Transferir das fontes, e pode ver o seu IP, ou o do proxy se usar um. O ytm-rs não fornece nem verifica fontes. Adicione apenas as que confia e tem o direito de usar.
dialog-name = Nome
dialog-my-playlist = Minha lista de reprodução
dialog-search-playlists = Pesquisar nas suas listas de reprodução
dialog-private-desc = Privada · só pode ver
dialog-playlist-name = Nome da lista de reprodução
dialog-description = Descrição
dialog-optional-description = Adicione uma descrição opcional
dialog-visibility = Visibilidade
dialog-private = Privada
dialog-unlisted = Não listada
dialog-public = Pública
dialog-visibility-prompt = Sem alterações. Escolha quem pode ver a lista de reprodução.
dialog-turn-off = Desativar
dialog-stop-collaboration = Desativar colaboração?
dialog-stop-collaboration-desc = Os colaboradores serão removidos da lista de reprodução. As faixas que adicionaram ficam.
dialog-collaboration-allow = Colaboradores podem adicionar faixas.
dialog-collaboration-allow-private = Colaboradores podem adicionar faixas. A lista de reprodução privada se torna não listada.
dialog-new-collaborators = Permitir novos colaboradores
dialog-new-collaborators-desc = Desative para impedir novas entradas pela ligação.
dialog-copy-invite = Copiar ligação de convite
dialog-invite-copied = Ligação copiado. Quem abrir pode adicionar faixas.
dialog-invite-instructions = Envie a ligação a quem quer convidar. A pessoa entra pelo YouTube Music.
dialog-invites-off = Novos colaboradores não podem entrar. Permita novos colaboradores para obter uma ligação.
dialog-collaborators = Colaboradores
dialog-no-collaborators = Ninguém entrou ainda.
dialog-no-credits = O YouTube Music não tem créditos para esta. Só as músicas os têm, não os vídeos.
dialog-credits-failed = Não foi possível carregar os créditos.
dialog-delete-playlist-body = «{ $title }» será removida da tua biblioteca do YouTube Music. Não é possível desfazer esta ação.
dialog-delete-upload-body = «{ $title }» será eliminada dos seus uploads do YouTube Music. Não é possível desfazer esta ação.
dialog-download-count = Transferir ({ $count })
dialog-edit-playlist = Editar lista de reprodução
dialog-picture = Imagem
dialog-change-picture = Alterar imagem
dialog-remove-picture = Remover
dialog-download-body = Faixas que faltam transferir: { $count }. A transferência roda em segundo plano e começa pela faixa atual.
dialog-download-collection-body = Faixas de «{ $title }» que faltam transferir: { $count }. A transferência roda em segundo plano e começa pela faixa atual.
dialog-add-duplicates-title = Já está na lista de reprodução
dialog-add-duplicates-some = Algumas destas músicas já estão em «{ $title }». Adicionar mesmo assim?
dialog-add-duplicates-body =
    { $count ->
        [one] «{ $songs }» já está em «{ $title }». Adicionar mesmo assim?
       *[other] { $more ->
            [0] Estas { $count } músicas já estão em «{ $title }»: { $songs }. Adicionar mesmo assim?
           *[other] Estas { $count } músicas já estão em «{ $title }»: { $songs } e mais { $more }. Adicionar mesmo assim?
        }
    }
dialog-add-anyway = Adicionar mesmo assim
dialog-skip-duplicates = Ignorar repetidas
dialog-lyrics-title = Pesquisar letras
dialog-lyrics-field-title = Título
dialog-lyrics-hint-title = Título da música
dialog-lyrics-field-artist = Artista
dialog-lyrics-hint-artist = Nome do artista
dialog-lyrics-field-album = Álbum
dialog-lyrics-hint-album = Opcional
dialog-lyrics-field-duration = Duração
dialog-lyrics-hint-duration = p. ex. 3:45
dialog-lyrics-search = Pesquisar
dialog-lyrics-import = Importar ficheiro…
dialog-lyrics-searching = A pesquisar…
dialog-lyrics-no-results = Nenhuma letra encontrada. Tente ajustar o título ou o artista, ou importe um ficheiro.
dialog-lyrics-import-empty = Esse ficheiro não contém letras utilizáveis.
dialog-lyrics-import-failed = Não foi possível ler o ficheiro: { $error }
dialog-lyrics-import-too-large = Esse ficheiro é demasiado grande para uma letra (mais de { $limit } MB).
dialog-lyrics-import-not-utf8 = Esse ficheiro não é texto UTF-8 nem UTF-16, pelo que não pode ser lido como letra.
dialog-lyrics-search-failed = Não foi possível contactar os serviços de letras. Verifique a ligação e tente novamente.
dialog-lyrics-file-filter = Letras
lyrics-source-local-file = Ficheiro local
dialog-lyrics-lines = { $count ->
    [one] { $count } linha
   *[other] { $count } linhas
    }
dialog-export-playlist = Exportar lista de reprodução
dialog-export-csv = Guardar como CSV…
dialog-export-json = Guardar como JSON…
dialog-export-extension = Use a extensão .{ $extension } para este formato.
