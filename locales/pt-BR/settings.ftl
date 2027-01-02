### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Reprodução
settings-lyrics = Letras
settings-appearance = Aparência
settings-connections = Conexões
settings-account = Conta
settings-general = Geral
settings-keyboard-shortcuts = Atalhos de teclado
settings-about = Sobre
settings-content-and-ratings = Conteúdo e classificações
settings-advanced = Avançado
# The headings the categories are grouped under, down the side.
settings-group-listening = Reprodução
settings-group-look = Visual
settings-group-accounts = Contas
settings-group-app = Aplicativo
settings-group-more = Mais
settings-section-text = Texto e tamanho
settings-section-layout = Layout
settings-section-motion = Movimento
settings-section-between-songs = Entre músicas
settings-section-translation = Tradução e romanização
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Resultados da pesquisa
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Conteúdo
settings-colours = Cores
settings-no-match = Nenhuma configuração corresponde a “{ $query }”
settings-title = Configurações
settings-search-box = Buscar configurações
settings-clear = Limpar
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Reinicie para aplicar

## Account

settings-signed-in-desc = Conectado com o Google. Seu feed inicial, biblioteca e curtidas vêm desta conta. Salvos criptografados no Gerenciador de Credenciais do Windows.
settings-signed-in-desc-system = Conectado com o Google. Seu feed inicial, biblioteca e curtidas vêm desta conta. Salvos no chaveiro do sistema ou, se ele não puder ser usado, num arquivo que só você pode ler.
settings-sign-out = Sair
settings-channel = Canal
settings-channel-desc = Sua conta Google e cada canal do YouTube que ela gerencia têm sua própria biblioteca, curtidas, histórico e recomendações.
settings-not-signed-in = Não conectado
settings-not-signed-in-desc = Entre para obter seu feed inicial, biblioteca e curtidas.
settings-sign-in-with-google = Entrar com o Google
settings-sign-in-finish = Conclua o login na janela que abriu.
settings-sign-in-with-cookies = Entrar com cookies
settings-sign-in-with-cookies-desc = Cole o cabeçalho Cookie de youtube.com ou music.youtube.com a partir do seu navegador.
settings-paste-cookies = Colar cookies
settings-open-in-browser = Abrir no navegador
settings-cookie-instructions = Entre em youtube.com ou music.youtube.com numa janela anônima do navegador e abra as ferramentas de desenvolvedor (F12, ou ⌥⌘I no Mac). Em Rede, recarregue a página, clique em qualquer pedido e copie o cabeçalho Cookie. Depois feche a janela anônima sem sair da conta, para o navegador parar de usar esse login.
settings-cookie-hint = Cabeçalho Cookie (SAPISID=…; SID=…)
settings-sign-in = Entrar
settings-no-channel = { $name } (Sem canal)
settings-another-channel = Outro canal
settings-channel-not-during-transfer = Não durante uma transferência
settings-switching = Alternando…
settings-music-premium = Minha conta tem YouTube Music Premium
settings-music-premium-desc = Ative se as músicas demorarem para começar ao estar conectado com o Music Premium. Elas começam pelo reprodutor integrado mais rápido e, se o YouTube recusar alguma, ela toca normalmente.

## Playback

settings-autoplay = Reprodução automática
settings-autoplay-desc = Continua tocando músicas parecidas quando a fila acaba.
settings-autoplay-from = Reprodução automática de
settings-autoplay-from-desc = Rádio toca músicas no mesmo estilo. Relacionadas adiciona uma música por vez de "Você também pode gostar", variando mais o som.
settings-pick-up-queue = Retomar a fila de outros dispositivos
settings-pick-up-queue-desc = Quando nada estiver tocando aqui, traz a fila que você tocou por último no celular ou em outro lugar, pausada. Precisa de Premium.
settings-resume-on-open = Retomar a reprodução ao abrir o app
settings-resume-on-open-desc = Continua a última música de onde você parou, também quando o app inicia na bandeja ao entrar no computador.
settings-shuffle-mode = Modo aleatório
settings-shuffle-mode-desc = Equilibrado distribui artistas e álbuns de forma uniforme na fila. Aleatório puro embaralha normalmente, sem espaçar artistas.
settings-shuffle-mode-balanced = Equilibrado
settings-shuffle-mode-random = Aleatório puro
settings-shuffle-unplayed-albums = Embaralhar só faixas ainda não tocadas do álbum
settings-shuffle-unplayed-albums-desc = Quando você liga o aleatório durante um álbum, só as faixas que ainda não começaram a tocar nesta fila entram no embaralhamento a seguir.
settings-smart-shuffle = Aleatório inteligente
settings-smart-shuffle-desc = Permite alternar o aleatório para Aleatório inteligente, misturando músicas parecidas com a atual em um intervalo definido. Desativar remove as recomendações misturadas e mantém o botão em 2 estados.
settings-shuffle-off = Aleatório desativado
settings-shuffle-tip-off = Aleatório desativado (clique para ativar)
settings-shuffle-tip-off-menu = Clique para ativar o aleatório · Clique com o botão direito para opções
settings-shuffle-tip-on = Aleatório ativado (clique para desativar)
settings-shuffle-tip-on-smart = Aleatório ativado (clique para Aleatório inteligente)
settings-shuffle-tip-smart = Aleatório inteligente ativado (clique para desativar)
settings-smart-shuffle-interval = Intervalo do aleatório inteligente
settings-smart-shuffle-interval-desc = Número de músicas da fila tocadas antes de misturar uma faixa recomendada (padrão: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } música
       *[other] { $count } músicas
    }
settings-gapless-playback = Reprodução sem intervalos
settings-gapless-playback-desc = Toca músicas seguidas sem pausa entre elas, para álbuns e gravações ao vivo que correm juntas.
settings-crossfade-songs = Crossfade entre músicas
settings-crossfade-songs-desc = Mistura o fim de cada música com o início da próxima.
settings-crossfade-length = Duração do crossfade
settings-crossfade-style = Estilo do crossfade
settings-crossfade-style-desc = Mistura num ritmo constante, entra e sai do fade com suavidade, ou troca os graves perto do meio.
settings-crossfade-linear = Linear
settings-crossfade-smooth = Suave
settings-crossfade-bass-swap = Troca de graves
settings-crossfade-when-skipping = Crossfade ao pular
settings-crossfade-when-skipping-desc = Também faz fade para a próxima música ao pular. Voltar ou escolher uma música ainda troca na hora.
settings-skip-silence = Pular o silêncio no final
settings-skip-silence-desc = Quando uma música fica em silêncio por alguns segundos na segunda metade, segue para a próxima. Pula finais longos em silêncio e as faixas escondidas depois deles.
settings-keep-screen-on = Manter a tela ligada enquanto a música toca
settings-keep-screen-on-desc = Enquanto uma música toca, o app pede ao sistema para manter a tela ligada, como faz em um videoclipe. De qualquer forma, a música pede ao computador para não suspender.
settings-double-click-play = Clique duplo para tocar músicas
settings-double-click-play-desc = Um clique destaca a linha da música sem entrar no modo de seleção; clique duas vezes (ou clique no ícone de reproduzir na capa) para tocar. Ctrl+clique, Shift+clique ou Selecionar continuam escolhendo linhas.
settings-queue-up-next = Adicionar à fila toca em seguida
settings-queue-up-next-desc = Coloca as faixas adicionadas à fila antes do restante da playlist e da reprodução automática, na ordem em que você as adiciona. Desligado, elas vão antes da primeira música da reprodução automática que vier, ou no final, se não houver nenhuma.
settings-keep-queued-on-play = Manter músicas da fila ao tocar outra coisa
settings-keep-queued-on-play-desc = Mantém faixas adicionadas com Tocar a seguir ou Adicionar à fila antes da nova playlist, álbum ou música, em vez de limpá-las.
settings-hide-disconnected-outputs = Ocultar saídas de áudio indisponíveis
settings-hide-disconnected-outputs-desc = Oculta saídas de áudio HDMI e DisplayPort desconectadas que não têm nenhum monitor ligado.
settings-hide-explicit-songs = Ocultar músicas explícitas
settings-hide-explicit-songs-desc = Tira das listas, da busca, da fila e da reprodução automática as músicas marcadas com E. As que já estão tocando terminam.
settings-hidden-artists = Artistas ocultos
settings-hidden-artists-none = Nenhum artista oculto. Para ocultar um, use Ocultar artista na página dele ou no menu de uma música.
settings-hidden-songs = Músicas ocultas
settings-hidden-songs-none = Nenhuma música oculta. Para ocultar uma, use Ocultar música no menu dela.
settings-personal-search = Resultados de busca personalizados
settings-personal-search-desc = O YouTube Music ordena músicas, vídeos e o melhor resultado para a sua conta. Desligado, eles vêm como se estivesse desconectado, o que costuma encontrar títulos exatos melhor.
settings-playlist-suggestions = Músicas sugeridas nas playlists
settings-playlist-suggestions-desc = Abaixo das suas playlists, músicas que o YouTube Music sugere para elas, cada uma com um botão para adicionar.
settings-show-podcasts = Mostrar podcasts
settings-show-podcasts-desc = Programas e episódios de podcast: um filtro Podcasts na página Início, nos resultados da busca e os que você salvou na biblioteca.
settings-show-comments = Mostrar comentários
settings-show-comments-desc = Uma aba Comentários em tocando agora, ao lado de A seguir e Letras: o que as pessoas dizem sobre a música, Principais ou Mais recentes, com respostas. Conectado, você também pode comentar, responder e curtir.
settings-use-youtubes-restricted-mode = Usar o Modo restrito do YouTube
settings-use-youtubes-restricted-mode-desc = Mais rigoroso: o YouTube também deixa de fora o que achar inadequado, não só músicas explícitas. Vale para páginas carregadas daqui em diante.

## Song ratings

settings-song-ratings = Avaliações de músicas
settings-ratings-player-button = Botão de não curtir no player
settings-ratings-player-button-desc = Mostra o botão de polegar para baixo ao lado do coração.
settings-ratings-list-icons = Ícones de avaliação nas listas
settings-ratings-list-icons-desc = Mostra as avaliações ao lado da duração. Passe o mouse sobre uma música sem avaliação para revelar o botão Curtir.
settings-ratings-dim-disliked = Atenuar músicas não curtidas
settings-ratings-dim-disliked-desc = Mostra as músicas não curtidas em cores suaves nas listas.
settings-ratings-skip-disliked = Não curtir pula para a próxima
settings-ratings-skip-disliked-desc = Avança depois que o YouTube Music confirma o não curtir. Convidados em Ouvir juntos seguem a reprodução do anfitrião.
settings-ratings-dislike-notices = Notificações de não curtir
settings-ratings-dislike-notices-desc = Mostra uma mensagem quando o não curtir é salvo ou removido.
settings-ratings-unlike-notices = Notificações ao remover curtida
settings-ratings-unlike-notices-desc = Mostra um botão Desfazer antes de enviar a remoção ao YouTube Music.
settings-ratings-safe-likes = Curtidas protegidas
settings-ratings-safe-likes-desc = Segure o botão de curtir para remover uma curtida.
settings-ratings-hold-to-remove = Segure para remover a curtida

## Sound

settings-sound = Som
settings-volume-normalization = Normalização de volume
settings-logarithmic-volume = Volume logarítmico
settings-logarithmic-volume-desc = Espaça o controle de volume como o ouvido percebe o volume, para que os níveis baixos não fiquem comprimidos nos primeiros pixels.
settings-volume-step = Passo do volume
settings-volume-step-desc = Quanto um clique da roda do mouse, ou Aumentar / diminuir volume, move o volume.
settings-fade-when-pausing = Reduzir o som gradualmente ao pausar
settings-fade-when-pausing-desc = Reduz o volume gradualmente ao pausar e o restaura ao retomar, em 0,2 segundo. Desativado, a música para e volta a tocar imediatamente.
settings-high-quality-audio = Áudio de alta qualidade
settings-high-quality-audio-desc = 256 kbps em vez de 128 kbps, para contas com YouTube Premium. Vale a partir da próxima música.
settings-output-device = Tocar em
settings-output-device-desc = Onde a música toca: os alto-falantes ou os fones deste computador, ou um alto-falante na sua rede (com Procurar alto-falantes na sua rede ligado). Um escolhido que não está lá fica no padrão do Windows até voltar.
settings-output-device-desc-system = Onde a música toca: os alto-falantes ou os fones deste computador, ou um alto-falante na sua rede (com Procurar alto-falantes na sua rede ligado). Um escolhido que não está lá fica no padrão do sistema até voltar.
settings-pinned-devices = Dispositivos fixados
settings-pinned-devices-desc = Fixa duas placas de som; o atalho de teclado troca a reprodução entre elas. Defina o atalho em Configurações > Atalhos de teclado.
settings-pin-a = Fixar A
settings-pin-b = Fixar B
settings-pin-none = Nada fixado
settings-this-computer = Este computador
settings-on-your-network = Na sua rede
settings-playing-on = Tocando em { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Reproduzir em: { $name }
settings-connecting-to = Conectando a { $name }…
settings-couldnt-play-on = Não foi possível tocar em { $name }: tocando neste computador
settings-windows-default = Padrão do Windows
settings-system-default = Padrão do sistema
settings-not-connected = { $name } (não conectado)
settings-normalization-off-desc = As músicas tocam no volume original. Normal as deixa no mesmo nível, Alto no mesmo nível, mais alto, e Baixo no mesmo nível, mais baixo.
settings-normalization-loud-desc = As músicas tocam no mesmo nível, mais alto, 3 dB acima de Normal: as altas baixam menos, e as baixas sobem até 6 dB.
settings-normalization-normal-desc = As músicas tocam no mesmo nível: as altas baixam, como no YouTube Music, e as baixas sobem até 6 dB.
settings-normalization-quiet-desc = As músicas tocam no mesmo nível, mais baixo: as altas baixam mais, para que as baixas quase nunca precisem subir.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Esta música: sem informação de volume do YouTube, então toca como está.
settings-normalization-song-level = Esta música: já está no nível.
settings-normalization-song-up = Esta música: aumentada em { $db } dB.
settings-normalization-song-down = Esta música: reduzida em { $db } dB.
settings-headphone-crossfeed = Crossfeed de fones
settings-headphone-crossfeed-desc = Deixa cada ouvido ouvir um pouco do grave do outro lado, como em caixas à frente, para músicas panadas forte de um lado serem mais confortáveis nos fones.
settings-mono-audio = Áudio mono
settings-mono-audio-desc = Toca os dois canais em cada ouvido: para um fone só, ou audição em um ouvido.
settings-balance = Balanço
settings-balance-desc = Move o som para o ouvido esquerdo ou direito. O volume geral se mantém: o lado para onde vai fica mais alto enquanto o outro fica mais baixo.
settings-centre = Centro

## Equalizer

settings-equalizer = Equalizador
settings-equalizer-desc = Molda o som do grave profundo ao agudo. Só o que você ouve muda: não downloads, nem o que outros em um jam ouvem.
settings-preset = Predefinição
settings-custom = Personalizado
settings-equalizer-preset = Predefinição do equalizador
# The equalizer's presets.
settings-eq-flat = Plano
settings-eq-bass-boost = Reforço de graves
settings-eq-treble-boost = Reforço de agudos
settings-eq-vocal = Vocal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Eletrônica
settings-eq-acoustic = Acústico
settings-eq-classical = Clássica
settings-eq-late-night = Noite
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Equalizador bandas graves médios agudos frequência
settings-prevent-clipping = Evitar clipping
settings-prevent-clipping-desc = Baixa tudo na medida do boost das bandas, para músicas altas terem menos chance de estalar.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Velocidade e efeitos
settings-playback-speed-desc = Reproduz músicas mais rápido ou mais devagar, em outro tom, com reverb ou mais graves, também por um botão na barra do reprodutor. A letra continua sincronizada. Volta ao normal toda vez que o Aeri inicia, exceto nas músicas que você pediu para lembrar.
settings-speed = Velocidade
settings-podcast-speed = Velocidade de podcasts
settings-podcast-speed-desc = Episódios de podcast tocam nesta velocidade e ela continua salva quando o Aeri abre de novo. A velocidade na barra do reprodutor altera esse valor enquanto um episódio toca.
settings-keep-pitch = Manter o tom
settings-keep-pitch-desc = Mais rápido ou mais lento sem soar mais agudo ou mais grave. Desligado, o tom muda com a velocidade, como um disco.
settings-transpose = Transpor
settings-transpose-desc = Mais agudo ou mais grave por semitons, na mesma velocidade. 12 equivale a uma oitava.
settings-reverb = Reverb
settings-reverb-desc = As músicas soam como se fossem tocadas em um cômodo ou um salão. Só você ouve: os downloads não recebem isso.
settings-reverb-room-size = Tamanho do ambiente
settings-reverb-room = Cômodo
settings-reverb-hall = Salão
settings-reverb-big-hall = Salão grande
settings-bass-desc = Reforça os graves além do equalizador. Só você ouve: os downloads não recebem esse efeito.
settings-playback-speed-jam-note = Volta ao normal enquanto você está em um jam, para todos ouvirem a mesma música.
settings-playback-speed-phone-note = Seu celular está tocando, na própria velocidade e sem esses efeitos. Eles voltam quando a música tocar neste computador.
settings-remembered-songs = Músicas lembradas
settings-remembered-eq = Equalizador: { $preset }
settings-remembered-forget = Esquecer
settings-remembered-forget-all = Esquecer tudo
settings-remembered-count =
    { $count ->
        [one] { $count } música
       *[other] { $count } músicas
    }
settings-sources = Fontes
settings-sources-empty = Adicione uma fonte de áudio sua, e as músicas tocam dela quando ela as tiver. O Aeri não oferece nenhuma fonte.
settings-sources-note = Consultadas nesta ordem, antes do YouTube Music. As mudanças valem a partir da próxima música.
settings-sources-downloads = Baixar das fontes
settings-sources-downloads-desc = As músicas que você baixa vêm das suas fontes quando elas as têm. O arquivo original é mantido, a menos que os downloads estejam em MP3. Arquivos sem perda podem ter dez vezes o tamanho ou mais, inclusive músicas baixadas automaticamente.
settings-source-address = Endereço da fonte
settings-source-add = Adicionar
settings-source-kept-note = O endereço fica no Gerenciador de Credenciais do Windows ou, se ele não puder ser usado, num arquivo que só você pode ler.
settings-source-kept-note-system = O endereço fica no chaveiro do sistema ou, se ele não puder ser usado, num arquivo que só você pode ler.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) adicionada.
# Under the source address, when it can't be added.
settings-source-bad-address = Esse não é um endereço que uma fonte possa ter.
settings-source-insecure = Use um endereço https://. http:// simples só funciona neste computador ou na rede de casa.
settings-source-unreachable = Não foi possível conectar a esse endereço. Ele pode estar fora do ar, ou bloqueado pela sua rede ou provedor.
settings-source-not-a-source = Esse endereço não respondeu como uma fonte responde.
settings-source-no-search = Essa fonte não consegue buscar músicas, então não pode ser usada.
settings-source-declined = Esta fonte não aceita pedidos do Aeri.
settings-source-already-added = Essa fonte já está na sua lista.
settings-source-save-failed = Não foi possível salvar suas fontes: { $error }
settings-source-answered = Esta fonte respondeu.

## Music videos

settings-music-videos = Videoclipes
settings-songs-not-videos = Tocar músicas, não videoclipes
settings-songs-not-videos-desc = Um videoclipe oficial toca como a música, a gravação do álbum, quando o YouTube Music tem uma: sem intros, esquetes ou edições só do vídeo. As listas ainda mostram o que têm.
settings-show-music-videos = Mostrar videoclipes
settings-show-music-videos-desc = Os videoclipes tocam como vídeo em movimento, com o próprio som e sem letras. Desligado enquanto as músicas tocam no lugar, as músicas não têm chave Música e Vídeo em Tocando agora; os videoclipes mantêm a sua.
settings-video-quality = Qualidade do vídeo
settings-video-quality-desc = Os videoclipes tocam nesta nitidez, ou o mais perto abaixo que o vídeo tiver. 1080p exige cerca de três vezes o trabalho de 720p, o que um PC mais lento pode não acompanhar.
settings-ambient-light = Luz ambiente
settings-ambient-light-desc = Tocando agora brilha com as cores do vídeo ao redor.
settings-animated-covers = Capas animadas
settings-animated-covers-desc = Algumas capas de álbum se movem em Tocando agora, quando o Apple Music tem um clipe para elas. Encontrá-las envia o título e o artista de cada música ao Apple Music.
settings-hide-videos-in-search = Ocultar vídeos na busca
settings-hide-videos-in-search-desc = Só músicas, álbuns, artistas e playlists nos resultados da busca.
settings-home-music-videos = Mostrar videoclipes no Início
settings-home-music-videos-desc = Inclui prateleiras e vídeos de videoclipes no feed do Início, em vez de ocultá-los.
settings-widescreen-home-videos = Miniaturas em widescreen no Início
settings-widescreen-home-videos-desc = Mostra videoclipes no Início em 16:9, em vez de recortá-los em quadrados.
settings-skip-non-music-parts = Pular partes sem música
settings-skip-non-music-parts-desc = Pula falas, esquetes e intervalos de patrocínio em videoclipes, conforme marcados pela comunidade SponsorBlock. Músicas de álbum não têm.

## Lyrics

settings-romanization = Romanização
settings-romanization-desc = Japonês, coreano, chinês, cirílico e outros alfabetos em letras latinas. Sincronizado com a letra quando a fonte tem.
settings-skip-romanization = Não romanizar estes idiomas
settings-skip-romanization-desc = Mantém a escrita original para estes idiomas, mesmo quando a fonte da letra não informa um idioma. A tradução continua funcionando.
settings-roman-only = Só letras romanizadas
settings-roman-only-desc = Mostra a romanização no lugar de cada linha. Mantém o original onde não houver romanização.
settings-translation = Tradução
settings-translation-desc = Traduzido pelo Unison, ou pelo Google quando não consegue. Letras que já trazem tradução usam a própria.
settings-translate-into = Traduzir para
settings-translate-fallback = Idioma de tradução alternativo
settings-translate-fallback-desc = Usado quando a letra da música já está no idioma principal de tradução.
settings-translate-fallback-none = Nenhum
settings-skip-translation = Não traduzir estes idiomas
settings-skip-translation-desc = Mantém a letra original nestes idiomas. A romanização continua funcionando.
settings-lyrics-look = Estilo das letras
settings-lyrics-look-desc = As letras de outro tema instalado, enquanto o resto do app continua com o seu.
settings-text-size = Tamanho do texto
settings-text-size-desc = Deixa as letras maiores ou menores. Soma ao tamanho do próprio tema.
settings-larger = Maior
settings-smaller = Menor
settings-line-weight = Espessura da letra
settings-line-weight-desc = O quão negrita fica a letra, no lugar da do tema.
settings-theme-default = Padrão do tema
settings-lyrics-font = Fonte das letras
settings-lyrics-font-desc = Só para as linhas da letra. A romanização e a tradução continuam com a fonte do app.
settings-lyrics-font-app = Fonte do app
settings-weight-light = Leve
settings-weight-regular = Normal
settings-weight-medium = Média
settings-weight-semibold = Seminegrito
settings-weight-bold = Negrito
settings-weight-extra-bold = Extra negrito
settings-translation-size = Tamanho da tradução
settings-translation-size-desc = Deixa as linhas traduzidas e romanizadas maiores ou menores ao lado da letra. 100% é o do tema.
settings-quick-line-changes = Trocas rápidas de linha
settings-quick-line-changes-desc = A próxima linha entra rápido, no estilo Better Lyrics. Desligado, cada tema move as linhas no próprio ritmo.
settings-lyrics-full-frame-rate = Letras na taxa de atualização da tela
settings-lyrics-full-frame-rate-desc = Letras sincronizadas animam na taxa da tela, como 144 fps em um monitor de 144 Hz, em vez de 60. Mais suave em telas rápidas, com mais uso de CPU e gráficos.

## Lyrics timing

settings-lyrics-timing = Tempo das letras
settings-timing-offset = Deslocamento de tempo
settings-timing-offset-desc = Atrasa todas as letras (+) ou adianta (−).
settings-word-synced-trim = Ajuste por palavra
settings-word-synced-trim-desc = Deslocamento extra para letras sincronizadas por sílaba e por palavra.
settings-line-synced-trim = Ajuste por linha
settings-line-synced-trim-desc = Deslocamento extra para letras sincronizadas por linha.
settings-later = Mais tarde
settings-earlier = Mais cedo

## Lyrics sources

settings-netease-source-desc = Encontra a música no NetEase Cloud Music por título, artista e duração. Forte em músicas chinesas e costuma ter tradução para chinês e romanização.
settings-lyrics-sources = Fontes de letras
settings-lyrics-sources-note = Tentadas nesta ordem. Desligue uma para pulá-la; o menu ⋯ de Tocando agora permite escolher outra para uma única música.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) e KuGou (Legato) só funcionam nas versões oficiais do Aeri. As outras fontes também funcionam aqui.
settings-lower = Mais baixo
settings-higher = Mais alto

## Appearance

settings-mode-desc-windows = Páginas claras ou escuras, em qualquer tema. Sistema segue o modo de apps do Windows. Tocando agora fica escuro, sobre a capa do álbum.
settings-mode-desc = Páginas claras ou escuras, em qualquer tema. Sistema segue a configuração do sistema. Tocando agora fica escuro, sobre a capa do álbum.
settings-mode = Modo
settings-accent-desc-file = Segue as cores em theme.conf: o destaque, o texto e, se quiser, o fundo. Salve o arquivo e o app acompanha em alguns segundos. wallust ou pywal também podem escrevê-lo.
settings-accent-desc-windows = A cor do tema, a cor de destaque do Windows, um arquivo de cores ou uma que você escolher.
settings-accent-desc = A cor do tema, um arquivo de cores ou uma que você escolher.
settings-accent-colour = Cor de destaque
settings-edit-file = Editar arquivo
settings-custom-accent-colour = Cor de destaque personalizada
settings-accent-coloured-controls = Controles na cor de destaque
settings-accent-coloured-controls-desc = O botão play e o controle de volume na cor de destaque, como a linha de progresso.
settings-always-show-seek-knob = Sempre mostrar o botão de seek
settings-always-show-seek-knob-desc = O botão na linha de progresso fica visível, não só ao apontar, em temas que o têm.
settings-waveform-seek-bar = Barra de progresso com forma de onda
settings-waveform-seek-bar-desc = Mostra o volume ao longo da música sobre a linha de progresso em Tocando agora e em outros lugares ao passar o mouse na linha. Aparece assim que a música é baixada.
settings-quality-badge = Qualidade ao lado do nome da música
settings-quality-badge-desc = Mostra o selo de qualidade de áudio ao lado do título da música em vez do cabeçalho de Tocando agora.
settings-centered-search-bar = Barra de pesquisa centralizada
settings-centered-search-bar-desc = Coloca a caixa de pesquisa no meio da barra superior, em vez de ao lado dos botões de navegação.
settings-artist-column = Coluna de artista nas listas de músicas
settings-artist-column-desc = Mostra os artistas numa coluna própria nas listas largas, em vez de abaixo do título.
settings-playlist-track-numbers = Números das faixas nas playlists
settings-playlist-track-numbers-desc = Mostra o número da posição de cada música à esquerda da capa nas playlists.
settings-hide-covers = Ocultar capas
settings-hide-covers-desc = Deixa cada capa como um bloco neutro sem buscar imagens, para que o fundo e as cores de destaque venham do tema em vez da música.
settings-animated-background = Fundo animado
settings-animated-background-desc = A capa do álbum se move lentamente atrás de tudo, em temas cujo fundo se move.
settings-background-speed = Velocidade do fundo
settings-background-speed-desc = A velocidade com que o fundo se move, nos temas em que ele se move. 100% é a do tema.
settings-faster = Mais rápido
settings-slower = Mais lento
settings-background-brightness = Brilho do fundo
settings-background-brightness-desc = Deixa a capa atrás de Tocando agora e das páginas mais clara ou mais escura. 100% é a do tema.
settings-brighter = Mais claro
settings-darker = Mais escuro
settings-animation-speed = Velocidade das animações
settings-animation-speed-desc = Quão rápido páginas, menus e painéis se movem e aparecem. A letra acompanha o tempo da música. 100% é o padrão do tema.
settings-high-refresh = Alta taxa de atualização
settings-high-refresh-desc = A reprodução e as animações rodam na velocidade de atualização da sua tela, como 120 fps. Consome mais energia enquanto a janela está visível.
settings-smooth-scrolling = Rolagem suave
settings-smooth-scrolling-desc = Os passos da roda do mouse deslizam suavemente. Desativada, cada passo rola de imediato. Touchpads rolam da mesma forma nos dois casos.
settings-always-show-scrollbars = Sempre mostrar barras de rolagem
settings-always-show-scrollbars-desc = Mostra as barras de rolagem mesmo em temas que as ocultam.
settings-compact-collection-actions = Ações compactas no cabeçalho da playlist
settings-compact-collection-actions-desc = Usa botões de ícone para Biblioteca e Baixar, move Selecionar e Rádio para o menu extra e coloca a busca e Ordenar em uma linha própria acima das músicas.
settings-rubber-band-scrolling = Rolagem elástica
settings-rubber-band-scrolling-desc = A página passa do topo ou do fim e volta. Desligado, ela para nas pontas.
settings-flat-background = Fundo chapado
settings-flat-background-desc = Uma cor só atrás das páginas e de Tocando agora, sem a capa e sem degradê.
settings-flat-background-colour = Cor de fundo
settings-frosted-glass = Vidro fosco
settings-frosted-glass-desc = Menus e barras flutuantes desfocam o que está atrás, em temas que usam isso. Desligado, ficam um pouco mais sólidos.
settings-np-playlist = Link da playlist em Tocando agora
settings-np-playlist-desc = Quando A seguir estiver oculto, mostra a playlist no cabeçalho. Clique no nome dela para encontrar a música atual.
settings-up-next-beside-lyrics = A seguir ao lado da letra
settings-up-next-beside-lyrics-desc = Em Tocando agora, os botões Letra e Fila (e L e Q) podem ficar ativos juntos, mostrando a fila em uma coluna ao lado da letra. Requer uma janela larga e um tema que exiba a capa ao lado da letra.
settings-np-look = Visual do Tocando agora
settings-np-look-desc = Como o Tocando agora exibe a música. Os pontinhos abaixo da capa também mudam isso.
settings-np-rest = Esmaecer os controles
settings-np-rest-desc = No Tocando agora, os botões, a barra do player e o ponteiro do mouse desaparecem enquanto a música toca e nada se move. Mexa o mouse para trazê-los de volta.
settings-lyrics-hide-bar = Ocultar a barra do reprodutor na letra
settings-lyrics-hide-bar-desc = Em Tocando agora, a barra desliza para fora enquanto a letra aparece. Aponte para a parte inferior da janela para trazê-la de volta.
settings-lyrics-hide-title = Ocultar o título e o artista na letra
settings-lyrics-hide-title-desc = Em Tocando agora, a capa fica sozinha enquanto a letra aparece.
settings-classic-title-bar = Barra de título clássica
settings-classic-title-bar-desc = Botões da janela quadrados no canto superior direito, em vez de um recorte. Os botões de Tocando agora e o botão da conta ficam ao lado deles.
settings-pulse-with-the-music = Pulsar com a música
settings-pulse-with-the-music-desc = O fundo incha com a batida, em temas cujo fundo se move.
settings-visualizer = Visualizador
settings-visualizer-desc = Barras na base de Tocando agora se movem com a música, na cor de destaque.
settings-dim-bright-covers = Atenuar capas claras
settings-dim-bright-covers-desc = Escurece o fundo quando a capa é clara, para as letras e títulos sobre ela continuarem legíveis. Capas escuras ficam como estão.
settings-font = Fonte
settings-font-desc = Para o app inteiro e as letras. Qualquer fonte instalada neste PC serve. Por exemplo: uma feita para o seu idioma.
settings-themes = Temas
settings-themes-included-note = Cada tema muda o visual do fundo, da letra, da capa, da barra do reprodutor e do resto do app, e todas as configurações acima funcionam em todos eles. O Aeri já vem com estes dois e você pode instalar mais abaixo.
settings-zoom = Zoom
settings-zoom-desc = Deixa tudo maior ou menor. Ctrl + mais e Ctrl + menos fazem o mesmo, e Ctrl + 0 volta a 100%.
settings-window-material-desc = O material do Windows 11 atrás das páginas, no lugar do fundo do tema.
settings-window-material-desc-needs-opengl = O material do Windows 11 atrás das páginas. Precisa de OpenGL, não Vulkan.
settings-window-material = Material da janela
settings-window-material-restart-desc = A janela recebe o novo material no próximo início.
settings-themes-font = Fonte do tema
settings-installed-on-this-pc = Instaladas neste PC
settings-looking-for-fonts = Procurando fontes…

## Mini player

settings-pill-mini-player-desc = Experimental. Uma pílula pequena que mostra os controles ao apontar. Clique duas vezes para a janela completa.
settings-pill-mini-player-desc-needs-opengl = Experimental. Uma pílula pequena que mostra os controles ao apontar. Precisa de OpenGL, não Vulkan.
settings-mini-player = Mini player
settings-auto-mini-player = Mudar para o mini player quando perder o foco
settings-auto-mini-player-desc = Quando você muda para outro app, a janela vira o mini player. Voltar ao Aeri traz a janela completa; clicar no mini player o mantém.
settings-pill-mini-player = Mini player em pílula
settings-mini-autohide = Ocultar os controles automaticamente
settings-mini-scroll-action = Ação de rolagem
settings-mini-scroll-action-desc = O que acontece ao rolar sobre o mini player.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Navegar na faixa
settings-mini-swipe = Deslizar para um canto
settings-mini-autohide-desc = No modo de letras, a barra de cima e os controles do player somem, e ficam só as letras. Eles voltam quando você aponta para o mini player.
settings-mini-next-line = Mostrar a próxima linha da letra
settings-mini-next-line-desc = Mostra a próxima linha abaixo da atual em uma cor mais suave quando as duas cabem.
settings-mini-translation = Mostrar tradução das letras
settings-mini-translation-desc = Quando a tradução estiver ligada em Letras, mostra a tradução abaixo de cada linha no cartão ou no lugar dela na pílula.
settings-mini-pill-extended = Manter a pílula aberta no modo de letras
settings-mini-pill-extended-desc = O mini player fica na largura de quando está em foco enquanto as letras aparecem, dando mais espaço à linha. Apontar para ele ainda mostra os controles.
settings-mini-pill-snap = Encaixar no lugar após arrastar
settings-mini-pill-snap-desc = Uma pílula solta perto de um canto da tela, ou perto do meio da borda superior ou inferior, desliza para esse ponto. Solta em qualquer outro lugar, fica onde você colocou.
settings-mini-cover-bg = Fundo com a capa
settings-mini-cover-bg-desc = A capa da música preenche o cartão do mini player, escurecida atrás das letras e dos controles.
settings-mini-cover-blur = Índice de desfoque da capa
settings-mini-cover-opacity = Opacidade da capa
settings-mini-pill-opacity = Opacidade da pílula
settings-mini-pill-opacity-desc = O quanto o fundo da pílula é sólido, e o do cartão sem capa. O texto, a capa e os botões continuam sólidos.
settings-mini-scale = Escala do mini player
settings-mini-scale-desc = Tamanho do texto, da capa e dos controles do mini player, independente do zoom da janela principal. Ctrl + mais / menos / 0 também ajusta enquanto o mini player estiver aberto.
settings-keep-on-top = Manter no topo
settings-keep-on-top-desc = O mini player fica acima das outras janelas.
settings-mini-all-spaces = Mostrar em todas as áreas de trabalho
settings-mini-all-spaces-desc = Desligue isto para manter o mini player fixado numa só área de trabalho.
settings-pill-mini-player-restart-desc = O mini player muda de estilo no próximo início.
settings-keep-on-top-wayland = Manter no topo no Wayland
settings-keep-on-top-wayland-desc = O Wayland não deixa os aplicativos manterem a janela acima das outras, então o app abre pelo XWayland. A rolagem do touchpad não continua sozinha ali, e o texto pode ficar mais suave com escala fracionária.
settings-keep-on-top-wayland-restart-desc = A janela muda no próximo início.

## App icon

settings-app-icon-note-linux = Altera o ícone no menu de apps, na janela e na bandeja
settings-app-icon-note = Altera o ícone na janela, na barra de tarefas, na bandeja e no menu Iniciar
settings-app-icon-note-desktop = O atalho da área de trabalho foi instalado para todos os usuários, então ele mantém o ícone com que foi instalado
settings-app-icon = Ícone do app
settings-preview = Prévia
settings-preview-desc = Como fica na barra de tarefas e na bandeja.
settings-app-icon-named = Ícone do app: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Clássico
settings-app-icon-smile-ring = Anel sorridente
settings-app-icon-rust-gear = Engrenagem Rust
settings-app-icon-waveform = Forma de onda
settings-app-icon-record = Disco
settings-app-icon-lit-line = Linha iluminada
settings-app-icon-duet = Dueto
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Deixa um plugin do Stream Deck ou outro app neste computador controlar a reprodução e mostrar a letra.
settings-stream-deck-playlists = Gerenciar playlists
settings-stream-deck-playlists-desc = Permite que um plugin do Stream Deck ou outro controlador liste suas playlists e adicione músicas a elas.
settings-link-phone = Aeri no seu celular
settings-link = Aeri Link
settings-link-desc = Toque neste computador ou em um celular pareado, controle um pelo outro e mantenha os dois sincronizados na sua rede doméstica.
settings-link-pair = Parear um celular
settings-link-pair-desc = Gere um código para digitar no celular. Os dois precisam estar na mesma rede.
settings-link-show-code = Mostrar código
settings-link-paired = Pareado com { $name }.
settings-link-here-now = Conectado agora
settings-link-here-moment = Visto há instantes
settings-link-here-minutes =
    { $count ->
        [one] Visto há { $count } minuto
       *[other] Visto há { $count } minutos
    }
settings-link-here-hours =
    { $count ->
        [one] Visto há { $count } hora
       *[other] Visto há { $count } horas
    }
settings-link-here-days =
    { $count ->
        [one] Visto há { $count } dia
       *[other] Visto há { $count } dias
    }
settings-link-forget = Esquecer
settings-link-not-forgotten = Não foi possível esquecer { $name } definitivamente, então ele voltará na próxima vez que o Aeri iniciar.
settings-link-your-phone = Seu celular
settings-link-open-there = Abra o Aeri nele para conectar
settings-link-reconnecting = Reconectando…
settings-link-reconnecting-to = Reconectando a { $name }…
settings-link-not-moved = Não foi possível passar a música para { $name }
settings-link-not-back = Não foi possível trazer a música de volta de { $name }
settings-link-cant-play = { $name } não consegue tocar arquivos deste computador
settings-link-their-song = Uma música em { $name }
settings-link-share-sources = Compartilhar minhas fontes com { $name }
settings-link-share-sources-desc = Envia os endereços das suas fontes, com qualquer chave contida neles, para { $name } pela conexão criptografada.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } fonte neste próprio computador foi deixada de fora.
       *[other] { $count } fontes neste próprio computador foram deixadas de fora.
    }
settings-link-sources-added =
    { $count ->
        [one] { $count } fonte adicionada de { $name }. Ela está ativa, mas não é usada para downloads.
       *[other] { $count } fontes adicionadas de { $name }. Elas estão ativas, mas não são usadas para downloads.
    }
settings-link-share-plays = Compartilhar meu histórico de reprodução com { $name }
settings-link-share-plays-desc = Envia as reproduções do seu histórico para { $name } e recebe as dele pela conexão criptografada. Fica desativado até você ativar aqui e em { $name }, pois é difícil separar novamente um histórico combinado.
settings-link-sync = Sincronizar agora
settings-link-sync-desc = Envia aos celulares o que mudou aqui e pede o que mudou lá agora mesmo, em vez de esperar acontecer.
settings-link-sync-done = Tudo o que sincroniza foi verificado e enviado aos celulares.
settings-lastfm-connected = Scrobblando o que você toca no perfil de { $name }.
settings-lastfm-allow = Autorize o Aeri na página do Last.fm que abriu no navegador.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = O Last.fm não foi autorizado a tempo
settings-lastfm-desc = Scrobble o que você toca no seu perfil do Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = O Last.fm não está disponível nesta compilação do Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = O Last.fm encerrou sua sessão. Conecte-o novamente em Configurações para continuar o scrobbling.
settings-disconnect = Desconectar
settings-connect = Conectar
settings-listenbrainz-connected = Enviando o que você toca ao perfil de { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Enviando o que você toca para o perfil de { $name } em { $server }.
settings-listenbrainz-desc = Envia o que você toca ao seu perfil do ListenBrainz.
settings-user-token = Token de usuário
settings-listenbrainz-token-hint = Cole seu token de usuário do ListenBrainz
settings-listenbrainz-token-link = Obtenha seu token em listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = cole seu token de usuário primeiro
settings-listenbrainz-token-refused = O ListenBrainz não aceitou esse token
settings-listenbrainz-server = Servidor
settings-listenbrainz-server-hint = Deixe em branco para o ListenBrainz, ou cole o endereço da API de outro servidor
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = o servidor deve ser um endereço web, como https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = esse endereço de servidor não responde como a API do ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Sistema ({ $language })
settings-language = Idioma
settings-language-desc = As palavras do próprio app. Títulos de músicas, nomes e seções do YouTube Music vêm como o YouTube Music envia.
settings-language-restart-desc = O app muda de idioma no próximo início.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informações das músicas
settings-song-info-language = Idioma das informações das músicas
settings-song-info-language-desc = Idioma dos títulos de músicas, nomes de artistas e álbuns e seções do YouTube Music, quando houver tradução disponível.
settings-song-info-country = País das paradas e recomendações
settings-song-info-country-desc = País usado nas paradas e recomendações.
settings-sharing = Compartilhamento
settings-youtube-links = Copiar como links do YouTube
settings-youtube-links-desc = Links copiados e compartilhados apontam para youtube.com em vez de music.youtube.com.
settings-hidden-home = Oculto no Início
settings-hidden-home-none = Nada está oculto. Para ocultar uma seção no Início, use o ⋮ ao lado do título.
settings-hidden-home-show = Mostrar

## Window

settings-window = Janela
settings-window-on-top = Manter a janela no topo
settings-window-on-top-desc = A janela completa fica acima das outras janelas. O minirreprodutor tem a própria configuração.
settings-open-on = Abrir em
settings-open-on-desc = A página em que o app inicia. As abas da Biblioteca exigem login, exceto Downloads; desconectado, o app abre na página Início.
settings-home = Início
settings-close-to-tray-desc-linux = Mantém um ícone na bandeja. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder a janela, ou use o menu para mostrar, esconder ou sair. Em alguns ambientes, como o GNOME, um clique abre o menu. A roda do mouse sobre o ícone altera o volume, quando o ambiente de trabalho repassa esse comando. Clicar na música nos controles de mídia do sistema também traz a janela de volta, e Ctrl+Q sai.
settings-close-to-tray-desc-macos = Mantém um ícone na barra de menus. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder, ou clique com o botão direito para esconder, mostrar ou sair. Rolar sobre o ícone muda o volume.
settings-close-to-tray-desc = Mantém um ícone na bandeja. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder a janela, ou clique com o botão direito para esconder, mostrar ou sair.
settings-close-to-tray = Fechar para a bandeja
settings-autostart = Abrir ao entrar no sistema
settings-autostart-desc = Inicia o app quando você entra no computador. “Na bandeja” também ativa “Fechar para a bandeja”.
settings-autostart-off = Desativado
settings-autostart-window = Em uma janela
settings-autostart-minimized = Minimizado
settings-autostart-tray = Na bandeja
settings-autostart-failed = Não foi possível alterar o que inicia com o computador: { $error }
settings-tray-click-plays = Clicar no ícone da bandeja para reproduzir ou pausar
settings-tray-click-plays-desc = Um clique no ícone reproduz ou pausa, um instante depois, em vez de mostrar ou esconder a janela. Um clique duplo mostra ou esconde a janela, assim como um clique quando não há nada para reproduzir.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Esta área de trabalho não tem bandeja para o ícone. No GNOME, a extensão AppIndicator adiciona uma.
settings-song-notifications-desc = Quando uma nova música começa com a janela minimizada, na bandeja ou atrás de outras, mostra título, artista e capa em uma notificação.
settings-song-notifications-unavailable = Precisa do app instalado: o Windows só mostra notificações de apps no menu Iniciar.
settings-song-notifications = Notificações de música
settings-media-controls = Controles de mídia
settings-media-controls-desc = Mostra a música nos controles de mídia do sistema, como a sobreposição que o Windows mostra para as teclas de mídia e volume. Desligado, as teclas de mídia do teclado deixam de chegar ao app.
settings-close-to-tray-restart-desc = No Wayland a janela só pode esconder na bandeja e voltar após reiniciar. Até lá × a minimiza.
settings-title-bar = Barra de título
settings-title-bar-desc = Quem desenha a barra de título e os botões da janela. Automático usa a do Aeri onde o desktop não desenha nenhuma (GNOME no Wayland).
settings-title-bar-restart-desc = A barra de título muda no próximo início.
settings-collapse-sidebar = Recolher barra lateral
settings-collapse-sidebar-desc = Mostra só ícones na barra lateral, para janelas estreitas. O botão de menu no topo faz o mesmo.
settings-draw-with = Desenhar com { $api }
settings-renderer-restart-desc = O app desenha com o novo renderizador no próximo início.
settings-disable-rtss = Desativar sobreposição do RTSS
settings-disable-rtss-desc = Pede ao RivaTuner Statistics Server para não exibir a sobreposição de FPS e hardware sobre esta janela.
settings-settings-file = Arquivo de configurações
settings-settings-file-desc = Salve suas preferências num arquivo, ou traga-as de um, por exemplo noutro computador. Seu login e a conta não entram, nem a janela, o dispositivo de áudio e a pasta de downloads deste computador. Importar reinicia o app.
settings-export-settings = Exportar…
settings-import-settings = Importar…
settings-export-settings-title = Exportar configurações
settings-import-settings-title = Importar configurações
settings-rtss-restart-desc = A configuração da sobreposição do RTSS entra em vigor na próxima inicialização.

## Downloads

settings-downloads = Downloads
settings-downloads-note = Baixe músicas pelo menu delas, ou álbuns e playlists inteiros pela página. São salvos na melhor qualidade da sua conta, com a capa nas tags, e tocam do arquivo, mesmo offline.
settings-download-folder = Pasta de downloads
settings-change = Alterar
settings-open = Abrir
settings-download-liked = Baixar músicas curtidas
settings-download-liked-desc = As músicas que você curte são baixadas na hora. Ao ligar isto, e sempre que o app abre, as curtidas que ainda não foram baixadas também. Só conectado; cerca de 4 MB por música.
settings-keep-downloaded-playlists = Manter playlists baixadas sincronizadas
settings-keep-downloaded-playlists-desc = Baixar uma playlist também liga Manter baixada, então músicas adicionadas depois também são baixadas. Só conectado.
settings-kept-cleanup = Excluir músicas que saem de playlists mantidas
settings-kept-cleanup-desc = Exclui o arquivo de uma música quando ela sai de uma playlist mantida baixada, ou quando deixa de ser curtida com Baixar músicas curtidas ligado. Músicas que você baixou por conta própria ou que outra playlist mantida ainda tem ficam, assim como as baixadas antes disto estar ligado.
settings-folder-per-list = Salvar cada álbum e playlist em sua própria pasta
settings-folder-per-list-desc = Ao baixar um álbum ou playlist pela página ou pelo menu, as músicas são salvas em uma pasta com o nome dele. As músicas já baixadas continuam no mesmo lugar.
settings-folder-per-artist = Colocar álbuns numa pasta do artista
settings-folder-per-artist-desc = Com a opção acima ligada, a pasta de um álbum fica dentro de uma com o nome do artista. Álbuns sem um único artista em todas as músicas, e playlists, ficam na pasta de downloads. Álbuns já baixados ficam onde estão.
settings-file-lyrics = Letra no arquivo
settings-file-lyrics-desc = As músicas baixadas levam a letra que você vê nelas, para outros players. A letra sincronizada é salva como LRC.
settings-file-lyrics-synced = Sincronizada
settings-file-lyrics-plain = Só o texto
settings-file-lyrics-off = Nenhuma
settings-file-format = Formato do arquivo
settings-file-format-desc = Para as músicas baixadas daqui em diante. AAC toca em quase tudo. Opus soa um pouco melhor no mesmo tamanho, mas alguns players e aparelhos não tocam.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (convertido)
settings-file-format-mp3-desc = Para músicas baixadas daqui em diante. O MP3 toca em qualquer player e aparelho, mas é convertido do stream do YouTube, então soa um pouco pior que AAC ou Opus e os arquivos são maiores.
settings-no-opus = Quando uma música não tem Opus
settings-no-opus-desc = Algumas músicas só existem em AAC.
settings-no-opus-aac = Salvar em AAC
settings-no-opus-skip = Pular
settings-opus-as-ogg = Salvar downloads Opus como .ogg
settings-opus-as-ogg-desc = Usa a extensão de arquivo .ogg em vez de .opus para melhor compatibilidade com outros reprodutores. Não há conversão; áudio, capa, metadados e letra permanecem idênticos.
settings-opus-as-ogg-prompt =
    { $count ->
        [one] Renomear { $count } arquivo .opus existente para .ogg também?
       *[other] Renomear { $count } arquivos .opus existentes para .ogg também?
    }
settings-opus-as-ogg-rename = Renomear agora
settings-opus-as-ogg-keep = Manter como .opus
settings-opus-as-ogg-renamed =
    { $count ->
        [one] { $count } arquivo .opus renomeado para .ogg.
       *[other] { $count } arquivos .opus renomeados para .ogg.
    }

## Network

settings-network = Rede
settings-backup-stream = Fluxo alternativo quando a música para
settings-backup-stream-desc = Se você estiver conectado e o YouTube interromper uma música para verificar se você é um robô (pode acontecer com VPN), usa um fluxo que inclui o vídeo. Consome mais dados.
settings-local-network = Procurar alto-falantes na sua rede
settings-local-network-desc = Procura alto-falantes AirPlay, Chromecast e DLNA (muitas TVs e monitores smart são compatíveis) na sua rede para tocar música neles. O firewall pode pedir uma vez para liberar o app.
settings-local-network-hint = O firewall pode pedir para deixar o app passar
settings-airplay-searching = Procurando alto-falantes…
settings-speakers-searching-more = Procurando mais…
settings-speakers-none = Nenhum alto-falante encontrado
settings-backup-stream-prompt-title = Reprodução interrompida
settings-backup-stream-prompt-body = O YouTube interrompeu esta música para verificar se você é um robô. Isso pode acontecer com VPN. Um fluxo alternativo permite continuar ouvindo. Ele inclui o vídeo e consome mais dados.
settings-backup-stream-prompt-enable = Ativar e tentar novamente
settings-backup-stream-prompt-settings = Configurações
settings-backup-stream-prompt-dismiss = Agora não
settings-proxy = Proxy
settings-proxy-use-system = Usar as configurações do Windows
settings-proxy-use-system-system = Usar as configurações do sistema
settings-proxy-off = Sem proxy
settings-proxy-desc = Envia tudo que o Aeri busca por um proxy: músicas, letras, login e Ouvir juntos.
settings-proxy-windows-uses = O Windows está configurado para usar { $proxy }.
settings-proxy-windows-none = O Windows não está configurado para usar proxy, então o Aeri conecta direto.
settings-proxy-environment-sets = O ambiente define { $proxy }.
settings-proxy-environment-none = Nenhum HTTPS_PROXY ou ALL_PROXY está definido, então o Aeri conecta direto.
settings-windows-proxy = Proxy do Windows
settings-system-proxy = Proxy do sistema
settings-proxy-address = Endereço do proxy
settings-address = Endereço
settings-saved = Salvo
settings-save = Salvar
settings-proxy-password-note = Uma senha no endereço fica no Gerenciador de Credenciais do Windows.
settings-proxy-password-note-system = Uma senha no endereço fica no chaveiro do sistema ou, se ele não puder ser usado, num arquivo que só você pode ler.
settings-checking = Verificando…
settings-proxy-test-desc = Verifica se o YouTube Music responde com esta configuração.
settings-test-connection = Testar conexão
settings-test = Testar
settings-test-working = Funcionando: o YouTube Music respondeu em { $ms } ms.
settings-test-failed = Não conectou: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = isso não é um endereço de proxy, como http://127.0.0.1:8080
settings-proxy-scheme = use um endereço http:// ou socks5://
settings-proxy-no-host = o endereço precisa de um host
settings-proxy-no-port = o endereço precisa de uma porta, como :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nada está respondendo em { $address }. O proxy está em execução?
settings-proxy-timed-out = o proxy não respondeu a tempo.
settings-proxy-sign-in-refused = o proxy não aceitou o nome de usuário ou a senha.
settings-proxy-not-found = não foi possível encontrar o endereço desse proxy.
settings-proxy-restart-desc = A nova configuração de proxy vale no próximo início.
settings-dns = DNS sobre HTTPS
settings-dns-desc = Resolve endereços de servidores por HTTPS em vez do DNS do sistema. Ignorado quando há um proxy ativo.
settings-dns-desc-macos = Resolve endereços de servidores por HTTPS em vez do DNS do sistema. Ignorado quando há um proxy ativo; janelas de login ainda usam o DNS do sistema no macOS.
settings-dns-system = Usar DNS do sistema
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL de DNS-over-HTTPS
settings-dns-custom-note = Qualquer endereço de servidor DNS-over-HTTPS RFC 8484 (https://).
settings-dns-not-an-address = isso não é uma URL de DNS-over-HTTPS, como https://1.1.1.1/dns-query
settings-dns-scheme = use um endereço https://
settings-dns-no-host = o endereço precisa de um host
settings-dns-restart-desc = A nova configuração de DNS será usada a partir da próxima inicialização.

## Storage

settings-cache-cleared = Cache limpo: { $size } liberados
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Menos de 1 MB
settings-storage = Armazenamento
settings-clearing = Limpando…
settings-measuring = Medindo…
settings-cache = Cache
settings-clear-cache = Limpar cache
settings-audio-cache = Manter no disco as músicas tocadas
settings-audio-cache-desc = As músicas que você toca ficam no cache, então tocar de novo não baixa outra vez. Os downloads continuam na frente. Desligado, as músicas guardadas ficam até você limpar o cache.
settings-audio-cache-limit = Espaço para músicas tocadas
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } de { $limit } usados
settings-history = Manter histórico de reprodução
settings-history-desc = Registra o que você toca e quanto ouviu para suas estatísticas de escuta. Fica neste computador, a menos que você compartilhe com um celular pelo Aeri Link. Desativado, nada novo é registrado.
settings-history-data = Histórico de reprodução
settings-clear-history = Limpar histórico
settings-export-history = Exportar histórico
settings-history-cleared = Histórico de reprodução limpo
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] Exportada { $count } reprodução
   *[other] Exportadas { $count } reproduções
    }

## Keyboard shortcuts

settings-play-pause = Tocar / pausar
settings-space = Espaço
settings-next-previous-song = Próxima / música anterior
settings-ctrl = Ctrl
settings-volume-up-down = Volume + / −
settings-shortcut-seek = Voltar / avançar 5 segundos na música
settings-shortcut-jump = Ir para 0%, 10% … 90% da música
settings-shortcut-now-playing = Abrir / fechar o Tocando agora
settings-shortcut-device = Alternar entre os dois dispositivos de saída fixados
settings-shortcut-like = Curtir a música que está tocando, ou tirar a curtida
settings-shortcut-command-palette = Paleta de comandos: páginas, configurações, playlists e ações
settings-shortcut-open-settings = Abrir Configurações
settings-shortcut-toggle-window = Mostrar ou ocultar a janela
settings-other-keyboard-shortcuts = Outros atalhos de teclado no app
settings-search = Buscar
settings-shortcut-find-in-list = Buscar em uma lista de músicas
settings-shift = Shift
settings-lyrics-and-now-playing = Letras e tocando agora
settings-shortcut-queue = Mostrar / ocultar a fila
settings-shortcut-full-screen = Tela cheia em tocando agora: as letras ou um vídeo
settings-shortcut-video-fill = Um vídeo em tela cheia: preencher a tela ou caber nela
settings-mini-player-on-off = Mini player ligado / desligado
settings-back-forward = Voltar / avançar
settings-alt = Alt
settings-shortcut-back-forward-mouse = Voltar / avançar com o mouse
settings-side-buttons = Botões laterais
settings-refresh-the-page = Atualizar a página
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Zoom + / −
settings-shortcut-zoom-reset = Zoom de volta a 100%
settings-shortcut-leave = Sair da tela cheia, de tocando agora ou da seleção
settings-shortcut-undo = Desfazer o que a última mensagem oferece desfazer
settings-shortcut-quit = Sair, mesmo com Fechar para a bandeja ligado
settings-esc = Esc

## Updates

settings-updates = Atualizações
settings-updates-dev-build = Atualizações só funcionam no app instalado ou portátil (esta é uma build de desenvolvimento).
settings-checking-for-updates = Verificando atualizações…
settings-up-to-date = Você está na versão mais recente ({ $version }).
settings-update-downloading = Baixando { $version }… { $percent }%
settings-update-ready = A versão { $version } está pronta. Instala quando você fechar o Aeri.
settings-update-available = A versão { $version } saiu. { $step }
settings-update-failed = Não foi possível verificar atualizações: { $error }
settings-update-rate-limited = { $minutes ->
    [one] O GitHub está limitando as verificações de atualização da sua rede. Tente de novo em { $minutes } minuto.
   *[other] O GitHub está limitando as verificações de atualização da sua rede. Tente de novo em { $minutes } minutos.
}
settings-version = Versão { $version }.
settings-automatic-updates-desc-packaged = Verificar novas versões e avisar quando uma sair.
settings-automatic-updates-desc = Baixar novas versões em segundo plano e instalá-las ao fechar o app.
settings-automatic-updates = Atualizações automáticas
settings-update-channel = Canal de atualização
settings-nightly = Nightly
settings-stable = Estável
settings-status = Status
settings-restart-to-update = Reiniciar para atualizar
settings-download = Baixar
settings-check-now = Verificar agora
settings-another-copy = Outra cópia
settings-another-copy-desc = O Aeri também está instalado de { $kind }. Para remover essa cópia, execute { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = o .deb
settings-another-copy-arch = o pacote do Arch
settings-another-copy-rpm = o .rpm
settings-whats-new = Novidades
settings-whats-new-in = Novidades em { $version }

## About

settings-about-tagline = Um cliente nativo e rápido do YouTube Music.
settings-copy = Copiar
settings-copy-version-tip = Clique duas vezes para copiar a versão
settings-version-copied = Versão copiada
settings-log-files = Arquivos de log
settings-log-files-desc = O aeri.log desta execução e o aeri.prev.log da execução anterior, para anexar a um relato de bug.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou e Better Lyrics TTML
settings-about-themes-credit = Feitos pela comunidade, muitos adaptados da loja de temas Better Lyrics; cada cartão credita seus criadores
settings-background = Fundo
settings-about-background-credit = Um port de Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Fontes e ícones
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] { $shown } download e contando
   *[other] { $shown } downloads e contando
}
settings-counting-downloads = Contando downloads…
settings-sing-desc = Download do Cantar: { $size }
settings-sing-none = Não baixado
settings-sing-remove = Remover
settings-sing-removed = Download do Cantar removido
settings-sing-remove-failed = Não foi possível remover todo o download do Cantar: { $error }
