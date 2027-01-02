### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Mostrar tempo restante
player-time-show-length = { $time }. Mostrar duração da música
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explícito
player-live = EM DIRETO

# From the interface-wide catalog (#228).
player-full-screen = Ecrã inteiro
player-exit-full-screen = Sair do ecrã inteiro
player-pip = Picture-in-picture
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajustar ao ecrã
player-fill-video = Preencher o ecrã
player-comments = Comentários
player-likes = Gostos · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Mais repetidos
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Mais repetidos · { $time }
player-related = Relacionadas
player-loading-related = A carregar relacionadas…
player-no-related = Nada relacionado para esta música
player-related-load-failed = Não foi possível carregar música relacionada
player-no-lyrics = Sem letra para esta faixa
player-video-lyrics = A letra está sincronizada com o áudio. Alterne para Faixa.
player-loading-lyrics = A carregar letra…
player-resume-autoscroll = Retomar deslocamento automático
player-lyrics-unsynced = Esta letra não está sincronizada
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Copiar linha
player-copy-lyrics = Copiar letra
player-lyric-line-copied = Linha copiada
player-lyrics-copied = Letra copiada
player-sync-syllable = Sincronizada por sílaba
player-sync-word = Sincronizada por palavra
player-sync-line = Sincronizada por linha
player-sync-none = Sem sincronização
player-lyrics-source = Fonte da letra
player-only-lyrics-source = Fonte da letra · só uma encontrada
player-lyrics-source-name = Fonte da letra: { $name }
player-lyrics-original-retimed = Sincronizada a partir da original
player-lyrics-from-unison = Letras do Unison
player-lyrics-submitted-by = enviadas por { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Escrita por { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Escrita por { $names } e { $last }
player-timing = Sincronização
player-lyrics-later = Atrasar letra (+0,1 s)
player-lyrics-earlier = Adiantar letra (−0,1 s)
player-timing-reset = Deslocamento da letra. Clique duas vezes para redefinir.
player-translation-language = Tradução · { $language }
player-nothing-playing = Nada em reprodução
player-full-window = Janela completa
player-more = Mais
player-less = Menos
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } meio-tom
   *[other] { $pitch } meios-tons
}
player-reverb-amount = Reverb { $percent }%
player-bass-amount = Graves +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Guardado para esta música
player-remember-song = Memorizar para esta música
player-playing-playlist = A tocar da lista de reprodução
player-playing-album = A tocar do álbum
player-playing-artist = A tocar da página do artista
player-playing-podcast = A tocar do podcast
player-playing-library = A tocar da biblioteca
player-playing-search = A tocar da pesquisa
player-playing-radio = A reproduzir da rádio
player-playing-from = A reproduzir de
player-reshuffle = Baralhar novamente
player-shuffle-on = Ativar aleatório
player-shuffle-off = Desativar aleatório
player-repeat-off = Desativar repetição
player-repeat-all = Repetir tudo
player-repeat-one = Repetir esta faixa
player-hide-queue = Ocultar fila
player-show-queue = Mostrar fila
player-play-item = Reproduzir { $title }
player-pause-item = Pausar { $title }
player-next-song = Faixa seguinte
player-previous-song = Faixa anterior
player-added-by = Adicionado por { $name }
player-play-next = Tocar a seguir
player-start-radio = Iniciar rádio
player-go-to-album = Ir para o álbum
player-go-to-artist = Ir para o artista
player-sleep-timer = Timer de sono
player-sleep-off = Desativado
player-sleep-minutes = { $minutes } min
player-sleep-song-end = Fim da faixa
player-search-lyrics = Pesquisar letras…
player-reset-lyrics = Repor as letras automáticas
np-look-theme = Capa
np-look-record = Vinil
np-look-poster = Cartaz
np-look-words = Só letra
np-look-previous = Aspeto anterior
np-look-next = Aspeto seguinte
# Sing: turns the singer down so you can sing along
sing = Cantar
sing-tip = Cantar: baixar o cantor
sing-unavailable = O Cantar não está disponível para podcasts, transmissões em direto ou faixas sem duração conhecida
sing-intro = O Cantar baixa o cantor para poder cantar consigo, em qualquer música.
sing-download = Precisa de uma transferência única de { $size }.
sing-local = Corre neste computador: nada é enviado para lado nenhum.
sing-off-idle = Nada corre enquanto estiver desligado.
sing-install = Transferir
sing-downloading = A transferir { $done } de { $total }
sing-cancel = Cancelar
sing-install-failed = A transferência não terminou: { $error }
sing-damaged = Alguns ficheiros do Cantar ficaram danificados. Transfira-os novamente para os reparar.
sing-turn-on = Ligar
sing-turn-off = Desligar
sing-reset = Repor
sing-vocals = Vozes
sing-preparing = A preparar as vozes…
sing-full = Vozes completas: nada está em execução.
sing-failed = O Cantar parou: { $error }
sing-out-of-step = As vozes não coincidiram com esta música, pelo que toca tal como está.
sing-jam = Só você ouve isto, não as outras pessoas na sessão.
sing-model = Que vozes
sing-model-all = Todas as vozes
sing-model-lead = Apenas a voz principal
sing-model-all-desc = Retira todas as vozes, incluindo os coros.
sing-model-lead-desc = Mantém coros e harmonias. Uma voz principal duplicada ou em camadas pode ficar.
