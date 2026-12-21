### App interface.

status-upload-complete = Envio concluído ({ $count }). O YouTube Music pode levar um minuto para processar as faixas.
status-upload-failed = Falha no envio: { $details }
status-upload-partial = Enviadas: { $count }. Falhas: { $details }
status-upload-duplicate = { $name } (já está nos seus carregamentos)
status-waiting-transfer = A aguardar a transferência concluir os gostos…
status-liking-progress = A marcar gostos: { $done } de { $total }…
status-unliking-progress = A remover gostos: { $done } de { $total }…
status-playlist-created = Lista de reprodução criada
status-new-playlist-tracks = Faixas na nova lista de reprodução: { $count }
status-playlist-added = Adicionado à lista de reprodução
status-playlist-updated = Lista de reprodução atualizada
status-picture-unreadable = Não foi possível ler essa imagem. Experimente JPEG, PNG ou WebP.
status-playlist-sorted = Lista de reprodução ordenada
status-playlist-sort-failed = Não foi possível ordenar a lista de reprodução
status-playlist-move-failed = O YouTube Music não guardou a mudança de ordem
status-library-saved = Salvo na biblioteca
status-library-removed = Removido da biblioteca
status-unsubscribed = Subscrição cancelada
status-subscribe-failed = Não foi possível se inscrever
status-unsubscribe-failed = Não foi possível cancelar a subscrição
status-like-success = Gostos adicionados: { $count }
status-like-refused = O YouTube Music não aceitou a alteração. Tente novamente mais tarde.
status-refused-count = Recusadas pelo YouTube Music: { $count }
status-removed-liked = Removido das faixas de que gosta
status-download-batch = A transferir faixas: { $count }
status-download-collection = A transferir de «{ $title }»: { $count }
status-download-stopped = Transferência interrompida{ $name }. Guardadas: { $songs }
status-download-already = Já foi transferido
status-download-name-already = «{ $title }» já foi transferido
status-download-done = Transferido{ $name }: { $songs }
status-download-already-count = { $count } já estavam lá
status-download-fail-count = Não foi possível transferir { $count } ({ $details })
status-play-premium = «{ $title }» requer YouTube Music Premium
status-play-sign-in = Entre para tocar «{ $title }»
status-age-restricted = tem restrição de idade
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
    [one] { $shown } subscritor
   *[other] { $shown } subscritores
}
status-download-quoted-title = «{ $title }»
discord-view-artist = Ir para o artista
discord-view-album = Ir para o álbum
status-kept-downloaded = Mantida transferida: as músicas adicionadas a esta lista também são transferidas
status-not-kept-downloaded = Já não está mantida transferida. As músicas já transferidas ficam
status-resumed-at = A continuar de onde paraste, em { $time }
status-downloads-moved = As tuas músicas estão agora na pasta Aeri
status-downloads-moved-but = { $count ->
    [one] Não foi possível mover 1 ficheiro, que continua na pasta antiga
   *[other] Não foi possível mover { $count } ficheiros, que continuam na pasta antiga
}
status-downloads-not-moved = Não foi possível mover as tuas músicas. Continuam na pasta antiga.
