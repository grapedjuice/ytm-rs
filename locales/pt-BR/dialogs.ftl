### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Limpar cache?
dialog-cache-freed-size = Isso libera { $size }.
dialog-clear-history-title = Limpar histórico de reprodução?
dialog-clear-history-body = Todas as reproduções anotadas neste computador serão excluídas, de todas as contas. Isso não pode ser desfeito.
dialog-clear-recognized-title = Limpar músicas reconhecidas?
dialog-clear-recognized-body = A lista de músicas que você reconheceu será excluída deste computador. Isso não pode ser desfeito.
dialog-clear-recognized = Limpar músicas reconhecidas
dialog-cache-frees-space = Isso libera espaço.
dialog-delete-playlist-title = Excluir playlist?
dialog-delete-playlist = Excluir playlist
dialog-delete-upload-title = Excluir upload?
dialog-delete-upload = Excluir upload
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Adicionar esta fonte?
dialog-add-source = Adicionar fonte
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Instalar este tema?
dialog-theme-link-body = O Aeri vai baixar o tema { $id } da galeria de temas e mudar para ele.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Ele substitui o tema instalado { $name }, que tem o mesmo ID.
dialog-theme-link-install = Instalar tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Mudar de tema?
dialog-theme-switch-body = Mudar para o tema incluído { $name }?
dialog-theme-switch = Mudar
dialog-theme-update-title = Atualizar { $name }?
dialog-theme-update-body = Há uma nova versão deste tema. Suas configurações continuam como estão.
dialog-theme-update-changelog = Novidades: { $text }
dialog-theme-updates-title = Atualizações de temas
dialog-theme-update = Atualizar
dialog-theme-update-all = Atualizar tudo
dialog-theme-updates-later = Agora não
dialog-theme-updating = Atualizando…
dialog-theme-updated = Atualizado
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) vai receber o título e o artista das músicas que você toca e das próximas, e das que você baixar se ligar Baixar das fontes, e pode ver seu IP, ou o do proxy se você usar um. O Aeri não oferece nem verifica fontes. Adicione só as que você confia e tem o direito de usar.
dialog-name = Nome
dialog-my-playlist = Minha playlist
dialog-search-playlists = Pesquisar nas suas playlists
dialog-private-desc = Privada · só você pode ver
dialog-playlist-name = Nome da playlist
dialog-description = Descrição
dialog-optional-description = Adicione uma descrição opcional
dialog-visibility = Visibilidade
dialog-private = Privada
dialog-unlisted = Não listada
dialog-public = Pública
dialog-visibility-prompt = Sem alterações. Escolha quem pode ver a playlist.
dialog-turn-off = Desativar
dialog-stop-collaboration = Desativar colaboração?
dialog-stop-collaboration-desc = Os colaboradores serão removidos da playlist. As faixas que adicionaram ficam.
dialog-collaboration-allow = Colaboradores podem adicionar faixas.
dialog-collaboration-allow-private = Colaboradores podem adicionar faixas. A playlist privada se torna não listada.
dialog-new-collaborators = Permitir novos colaboradores
dialog-new-collaborators-desc = Desative para impedir novas entradas pelo link.
dialog-copy-invite = Copiar link de convite
dialog-invite-copied = Link copiado. Quem abrir pode adicionar faixas.
dialog-invite-instructions = Envie o link a quem quer convidar. A pessoa entra pelo YouTube Music.
dialog-invites-off = Novos colaboradores não podem entrar. Permita novos colaboradores para obter um link.
dialog-collaborators = Colaboradores
dialog-no-collaborators = Ninguém entrou ainda.
dialog-no-credits = O YouTube Music não tem créditos para esta. Só músicas têm, não vídeos.
dialog-credits-failed = Não foi possível carregar os créditos.
dialog-delete-playlist-body = “{ $title }” será removida da sua biblioteca do YouTube Music. Não é possível desfazer esta ação.
dialog-delete-upload-body = “{ $title }” será excluída dos seus uploads do YouTube Music. Não é possível desfazer esta ação.
dialog-download-count = Baixar ({ $count })
dialog-edit-playlist = Editar playlist
dialog-picture = Imagem
dialog-change-picture = Alterar imagem
dialog-remove-picture = Remover
dialog-download-body = Faixas que faltam baixar: { $count }. O download roda em segundo plano e começa pela faixa atual.
dialog-download-collection-body = Faixas de “{ $title }” que faltam baixar: { $count }. O download roda em segundo plano e começa pela faixa atual.
dialog-add-duplicates-title = Já está na playlist
dialog-add-duplicates-some = Algumas destas músicas já estão em “{ $title }”. Adicionar mesmo assim?
dialog-add-duplicates-body =
    { $count ->
        [one] “{ $songs }” já está em “{ $title }”. Adicionar mesmo assim?
       *[other] { $more ->
            [0] Estas { $count } músicas já estão em “{ $title }”: { $songs }. Adicionar mesmo assim?
           *[other] Estas { $count } músicas já estão em “{ $title }”: { $songs } e mais { $more }. Adicionar mesmo assim?
        }
    }
dialog-add-anyway = Adicionar mesmo assim
dialog-skip-duplicates = Pular repetidas
dialog-lyrics-title = Buscar letras
dialog-lyrics-field-title = Título
dialog-lyrics-hint-title = Título da música
dialog-lyrics-field-artist = Artista
dialog-lyrics-hint-artist = Nome do artista
dialog-lyrics-field-album = Álbum
dialog-lyrics-hint-album = Opcional
dialog-lyrics-field-duration = Duração
dialog-lyrics-hint-duration = ex.: 3:45
dialog-lyrics-search = Buscar
dialog-lyrics-import = Importar arquivo…
dialog-lyrics-searching = Buscando…
dialog-lyrics-no-results = Nenhuma letra encontrada. Tente ajustar o título ou o artista, ou importe um arquivo.
dialog-lyrics-import-empty = Esse arquivo não tem letras utilizáveis.
dialog-lyrics-import-failed = Não foi possível ler o arquivo: { $error }
dialog-lyrics-import-too-large = Esse arquivo é grande demais para uma letra (mais de { $limit } MB).
dialog-lyrics-import-not-utf8 = Esse arquivo não é texto UTF-8 nem UTF-16, então não dá para lê-lo como letra.
dialog-lyrics-search-failed = Não foi possível acessar os serviços de letras. Verifique a conexão e tente de novo.
dialog-lyrics-file-filter = Letras
lyrics-source-local-file = Arquivo local
dialog-lyrics-lines = { $count ->
    [one] { $count } linha
   *[other] { $count } linhas
    }
dialog-export-playlist = Exportar playlist
dialog-export-csv = Salvar como CSV…
dialog-export-json = Salvar como JSON…
dialog-export-extension = Use a extensão .{ $extension } para este formato.

dialog-move-downloads-title = O ytm-rs agora é Aeri
dialog-move-downloads-body = Suas músicas baixadas estão na pasta antiga. Mover para a nova?
dialog-move-downloads-from = Pasta antiga
dialog-move-downloads-to = Pasta nova
dialog-move-downloads = Mover para Aeri
dialog-move-downloads-keep = Manter a pasta antiga
dialog-move-downloads-moving = Movendo suas músicas…
dialog-pair-phone-title = Parear um celular
dialog-pair-phone-body = No celular, abra Configurações › Computador e digite este código. Ele vale por dois minutos.
dialog-pair-phone-left = Restam { $time }
dialog-pair-phone-out = Este código expirou.
dialog-pair-phone-new = Novo código
dialog-pair-phone-address =
    { $count ->
        [one] Se o celular não listar este computador, digite este endereço lá: { $address }
       *[other] Se o celular não listar este computador, digite um destes endereços lá: { $address }
    }
dialog-pair-phone-firewall = Se o seu celular não conseguir conectar, o firewall deste computador pode estar bloqueando. Libere a porta TCP { $port } na sua rede.
