### App interface.

status-upload-complete = Envio concluído ({ $count }). O YouTube Music pode levar um minuto para processar as faixas.
status-upload-failed = Falha no envio: { $details }
status-upload-partial = Enviadas: { $count }. Falhas: { $details }
status-upload-duplicate = { $name } (já está nos seus envios)
status-waiting-transfer = Aguardando a transferência concluir as curtidas…
status-liking-progress = Curtindo: { $done } de { $total }…
status-unliking-progress = Removendo curtidas: { $done } de { $total }…
status-playlist-created = Playlist criada
status-new-playlist-tracks = Faixas na nova playlist: { $count }
status-playlist-added = Adicionado à playlist
status-added-playlists = { $count ->
    [one] Adicionada à playlist
   *[other] Adicionada a { $count } playlists
    }
status-removed-playlists = { $count ->
    [one] Removida da playlist
   *[other] Removida de { $count } playlists
    }
status-saved-to = Salvo em { $playlist }
status-playlist-updated = Playlist atualizada
status-playlists-updated = Playlists atualizadas
status-picture-unreadable = Não foi possível ler essa imagem. Tente JPEG, PNG ou WebP.
status-playlist-sorted = Playlist ordenada
status-playlist-sort-failed = Não foi possível ordenar a playlist
status-playlist-move-failed = O YouTube Music não salvou a mudança de ordem
status-library-saved = Salvo na biblioteca
status-library-removed = Removido da biblioteca
status-speed-dial-pinned = Fixada em Ouvir novamente
status-speed-dial-unpinned = Desafixada de Ouvir novamente
status-not-interested = Removido do Início
status-artist-hidden = { $name } está oculto. Traga de volta em Configurações › Conteúdo e classificações.
status-hidden-from-sidebar = Oculta da barra lateral. Mostre de novo pelo menu dela em Biblioteca › Playlists.
status-unsubscribed = Inscrição cancelada
status-subscribe-failed = Não foi possível se inscrever
status-unsubscribe-failed = Não foi possível cancelar a inscrição
status-like-success = Curtidas adicionadas: { $count }
status-like-refused = O YouTube Music não aceitou a alteração. Tente novamente mais tarde.
status-refused-count = Recusadas pelo YouTube Music: { $count }
status-removed-liked = Removido das faixas curtidas
status-download-batch = Baixando faixas: { $count }
status-download-collection = Baixando de “{ $title }”: { $count }
status-download-stopped = Download interrompido{ $name }. Salvas: { $songs }
status-download-already = Já foi baixado
status-download-name-already = “{ $title }” já foi baixado
status-download-done = Baixado{ $name }: { $songs }
status-download-already-count = { $count } já estavam lá
status-download-fail-count = Não foi possível baixar { $count } ({ $details })
status-play-premium = “{ $title }” requer YouTube Music Premium
status-play-sign-in = Entre para tocar “{ $title }”
status-age-restricted = tem restrição de idade
status-upload-premium = músicas enviadas precisam de YouTube Music Premium neste app por enquanto
status-songs = { $count ->
    [one] { $count } faixa
   *[other] { $count } faixas
}
status-episodes = { $count ->
    [one] { $count } episódio
   *[other] { $count } episódios
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } reprodução
   *[other] { $shown } reproduções
}
status-subscribers = { $count ->
    [one] { $shown } inscrito
   *[other] { $shown } inscritos
}
status-monthly-audience = { $count ->
    [one] { $shown } ouvinte mensal
   *[other] { $shown } ouvintes mensais
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = Ir para o artista
discord-view-album = Ir para o álbum
status-kept-downloaded = Mantida baixada: as músicas adicionadas a esta playlist também são baixadas
status-not-kept-downloaded = Não está mais mantida baixada. As músicas já baixadas continuam
status-kept-cleaned-up = { $count ->
    [one] Excluída 1 música que saiu de uma playlist mantida
   *[other] Excluídas { $count } músicas que saíram de playlists mantidas
    }
status-resumed-at = Continuando de onde você parou, em { $time }
status-settings-exported = Configurações exportadas
status-settings-export-failed = Não foi possível exportar as configurações: { $error }
status-settings-imported = Configurações importadas. Reiniciando…
status-settings-not-a-settings-file = Esse não é um arquivo de configurações deste app, ou está danificado. Nada foi alterado.
status-settings-from-newer-app = Essas configurações são de uma versão mais nova do app. Atualize primeiro. Nada foi alterado.
status-settings-file-empty = Esse arquivo de configurações não tem nenhuma configuração. Nada foi alterado.
status-settings-file-unreadable = Não foi possível ler esse arquivo. Nada foi alterado.
status-settings-bad-value = Esse arquivo de configurações tem um valor que o app não pode usar em “{ $setting }”. Nada foi alterado.

status-downloads-moved = Suas músicas agora estão na pasta Aeri
status-downloads-moved-but = { $count ->
    [one] Não foi possível mover { $count } arquivo, que continua na pasta antiga
   *[other] Não foi possível mover { $count } arquivos, que continuam na pasta antiga
}
status-downloads-not-moved = Não foi possível mover suas músicas. Elas continuam na pasta antiga.
