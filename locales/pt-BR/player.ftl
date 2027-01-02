### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Mostrar tempo restante
player-time-show-length = { $time }. Mostrar duração da música
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Explícito
player-live = AO VIVO

# From the interface-wide catalog (#228).
player-full-screen = Tela cheia
player-exit-full-screen = Sair da tela cheia
player-pip = Picture-in-picture
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ajustar à tela
player-fill-video = Preencher a tela
player-comments = Comentários
player-likes = Curtidas · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Mais repetidos
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Mais repetidos · { $time }
player-related = Relacionadas
player-loading-related = Carregando relacionadas…
player-no-related = Nada relacionado para esta música
player-related-load-failed = Não foi possível carregar músicas relacionadas
player-no-lyrics = Sem letra para esta faixa
player-video-lyrics = A letra está sincronizada com o áudio. Alterne para Faixa.
player-loading-lyrics = Carregando letra…
player-resume-autoscroll = Retomar rolagem automática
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
player-nothing-playing = Nada tocando
player-full-window = Janela completa
player-more = Mais
player-less = Menos
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } semitom
   *[other] { $pitch } semitons
}
player-reverb-amount = Reverb { $percent }%
player-bass-amount = Graves +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Salvo para esta música
player-remember-song = Lembrar para esta música
player-playing-playlist = Tocando da playlist
player-playing-album = Tocando do álbum
player-playing-artist = Tocando da página do artista
player-playing-podcast = Tocando do podcast
player-playing-library = Tocando da biblioteca
player-playing-search = Tocando da busca
player-playing-radio = Tocando do rádio
player-playing-from = Tocando de
player-reshuffle = Embaralhar novamente
player-shuffle-on = Ativar aleatório
player-shuffle-off = Desativar aleatório
player-repeat-off = Desativar repetição
player-repeat-all = Repetir tudo
player-repeat-one = Repetir esta faixa
player-hide-queue = Ocultar fila
player-show-queue = Mostrar fila
player-play-item = Reproduzir { $title }
player-pause-item = Pausar { $title }
player-next-song = Próxima faixa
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
player-search-lyrics = Buscar letras…
player-reset-lyrics = Voltar às letras automáticas
np-look-theme = Capa
np-look-record = Vinil
np-look-poster = Pôster
np-look-words = Só a letra
np-look-previous = Visual anterior
np-look-next = Próximo visual
# Sing: turns the singer down so you can sing along
sing = Cantar
sing-tip = Cantar junto: abaixar o cantor
sing-unavailable = O Cantar não está disponível para podcasts, transmissões ao vivo ou faixas sem duração conhecida
sing-intro = O Cantar abaixa o cantor para você cantar junto, em qualquer música.
sing-download = Precisa de um download único de { $size }.
sing-local = Roda neste computador: nada é enviado a lugar nenhum.
sing-off-idle = Nada roda enquanto estiver desligado.
sing-install = Baixar
sing-downloading = Baixando { $done } de { $total }
sing-cancel = Cancelar
sing-install-failed = O download não terminou: { $error }
sing-damaged = Alguns arquivos do Cantar foram danificados. Baixe de novo para repará-los.
sing-turn-on = Ligar
sing-turn-off = Desligar
sing-reset = Redefinir
sing-vocals = Vocais
sing-preparing = Preparando os vocais…
sing-full = Vocais completos: nada está em execução.
sing-failed = O Cantar parou: { $error }
sing-out-of-step = Os vocais não coincidiram com esta música, então ela toca como está.
sing-jam = Só você ouve isto, não as outras pessoas na sessão.
sing-model = Quais vocais
sing-model-all = Todos os vocais
sing-model-lead = Só o vocal principal
sing-model-all-desc = Tira todas as vozes, inclusive os vocais de apoio.
sing-model-lead-desc = Mantém vocais de apoio e harmonias. Um vocal principal dobrado ou em camadas pode continuar.
