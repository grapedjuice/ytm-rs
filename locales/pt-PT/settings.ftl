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
settings-connections = Ligações
settings-account = Conta
settings-general = Geral
settings-keyboard-shortcuts = Atalhos de teclado
settings-about = Sobre
settings-content-and-ratings = Conteúdo e classificações
settings-advanced = Avançadas
# The headings the categories are grouped under, down the side.
settings-group-listening = Reprodução
settings-group-look = Aspeto
settings-group-accounts = Contas
settings-group-app = Aplicação
settings-group-more = Mais
settings-section-text = Texto e tamanho
settings-section-layout = Disposição
settings-section-motion = Movimento
settings-section-between-songs = Entre músicas
settings-section-translation = Tradução e romanização
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Resultados da pesquisa
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Conteúdo
settings-colours = Cores
settings-no-match = Nenhuma definição corresponde a «{ $query }»
settings-title = Definições
settings-search-box = Pesquisar definições
settings-clear = Limpar
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Reinicie para aplicar

## Account

settings-signed-in-desc = Sessão iniciada com o Google. O teu feed inicial, biblioteca e gostos vêm desta conta. Guardados e encriptados no Gestor de Credenciais do Windows.
settings-signed-in-desc-system = Sessão iniciada com o Google. O teu feed inicial, biblioteca e gostos vêm desta conta. Guardados no porta-chaves do sistema ou, se não puder ser usado, num ficheiro que só tu podes ler.
settings-sign-out = Sair
settings-channel = Canal
settings-channel-desc = A tua conta Google e cada canal do YouTube que ela gere têm a sua própria biblioteca, gostos, histórico e recomendações.
settings-not-signed-in = Sem sessão
settings-not-signed-in-desc = Entre para obter o teu feed inicial, biblioteca e gostos.
settings-sign-in-with-google = Entrar com o Google
settings-sign-in-finish = Conclua o início de sessão na janela que abriu.
settings-sign-in-with-cookies = Iniciar sessão com cookies
settings-sign-in-with-cookies-desc = Cole o cabeçalho Cookie de youtube.com ou music.youtube.com a partir do seu navegador.
settings-paste-cookies = Colar cookies
settings-open-in-browser = Abrir no navegador
settings-cookie-instructions = Inicie sessão em youtube.com ou music.youtube.com numa janela privada do navegador e abra as ferramentas de programador (F12, ou ⌥⌘I num Mac). Em Rede, recarregue a página, clique em qualquer pedido e copie o cabeçalho Cookie. Depois feche a janela privada sem terminar a sessão, para o navegador deixar de usar esse início de sessão.
settings-cookie-hint = Cabeçalho Cookie (SAPISID=…; SID=…)
settings-sign-in = Iniciar sessão
settings-no-channel = { $name } (Sem canal)
settings-another-channel = Outro canal
settings-channel-not-during-transfer = Não durante uma transferência
settings-switching = A mudar…
settings-music-premium = A minha conta tem YouTube Music Premium
settings-music-premium-desc = Ative se as músicas demorarem a começar com sessão iniciada no Music Premium. Começam através do leitor integrado mais rápido e, se o YouTube recusar alguma, é reproduzida normalmente.

## Playback

settings-autoplay = Reprodução automática
settings-autoplay-desc = Continua a tocar músicas parecidas quando a fila acaba.
settings-autoplay-from = Reprodução automática a partir de
settings-autoplay-from-desc = Rádio reproduz músicas do mesmo estilo. Relacionadas adiciona uma música de cada vez de «Também poderá gostar», pelo que a música varia mais.
settings-pick-up-queue = Retomar a fila de outros dispositivos
settings-pick-up-queue-desc = Quando nada estiver a tocar aqui, traz a fila que reproduziu pela última vez no telemóvel ou noutro sítio, em pausa. Requer Premium.
settings-resume-on-open = Retomar a reprodução ao abrir a aplicação
settings-resume-on-open-desc = Continua a última música de onde a deixou, também quando a aplicação arranca na área de notificação ao iniciar sessão.
settings-shuffle-mode = Modo aleatório
settings-shuffle-mode-desc = Equilibrado distribui artistas e álbuns uniformemente pela fila. Aleatório puro baralha normalmente, sem espaçar artistas.
settings-shuffle-mode-balanced = Equilibrado
settings-shuffle-mode-random = Aleatório puro
settings-shuffle-unplayed-albums = Baralhar apenas faixas do álbum ainda não reproduzidas
settings-shuffle-unplayed-albums-desc = Quando liga o aleatório durante um álbum, apenas as faixas que ainda não começaram a tocar nesta fila entram no baralhamento a seguir.
settings-smart-shuffle = Aleatório inteligente
settings-smart-shuffle-desc = Permite alternar o aleatório para Aleatório inteligente, misturando músicas semelhantes à atual num intervalo definido. Desativar remove as recomendações misturadas e mantém o botão em 2 estados.
settings-shuffle-off = Aleatório desativado
settings-shuffle-tip-off = Aleatório desativado (clique para ativar)
settings-shuffle-tip-off-menu = Clique para ativar o aleatório · Clique com o botão direito para opções
settings-shuffle-tip-on = Aleatório ativado (clique para desativar)
settings-shuffle-tip-on-smart = Aleatório ativado (clique para Aleatório inteligente)
settings-shuffle-tip-smart = Aleatório inteligente ativado (clique para desativar)
settings-smart-shuffle-interval = Intervalo do aleatório inteligente
settings-smart-shuffle-interval-desc = Número de músicas da fila reproduzidas antes de misturar uma faixa recomendada (predefinição: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } música
       *[other] { $count } músicas
    }
settings-gapless-playback = Reprodução sem intervalos
settings-gapless-playback-desc = Toca músicas seguidas sem pausa entre elas, para álbuns e gravações ao vivo que correm juntas.
settings-crossfade-songs = Crossfade entre músicas
settings-crossfade-songs-desc = Mistura o fim de cada música com o início da seguinte.
settings-crossfade-length = Duração do crossfade
settings-crossfade-style = Estilo do crossfade
settings-crossfade-style-desc = Mistura a um ritmo constante, entra e sai do fade com suavidade, ou troca os graves perto do meio.
settings-crossfade-linear = Linear
settings-crossfade-smooth = Suave
settings-crossfade-bass-swap = Troca de graves
settings-crossfade-when-skipping = Crossfade ao pular
settings-crossfade-when-skipping-desc = Também faz fade para a seguinte música ao pular. Voltar ou escolher uma música ainda troca na hora.
settings-skip-silence = Pular o silêncio no final
settings-skip-silence-desc = Quando uma música fica em silêncio por alguns segundos na segunda metade, segue para a seguinte. Salta finais longos em silêncio e as faixas escondidas depois deles.
settings-keep-screen-on = Manter o ecrã ligado enquanto a música toca
settings-keep-screen-on-desc = Enquanto uma música toca, a aplicação pede ao sistema para manter o ecrã ligado, tal como faz num videoclipe. De qualquer modo, a música pede ao computador para não suspender.
settings-double-click-play = Duplo clique para reproduzir músicas
settings-double-click-play-desc = Um clique destaca a linha da música sem entrar no modo de seleção; faça duplo clique (ou clique no ícone de reproduzir na capa) para reproduzir. Ctrl+clique, Shift+clique ou Selecionar continuam a selecionar linhas.
settings-queue-up-next = Adicionar à fila reproduz a seguir
settings-queue-up-next-desc = Coloca as faixas adicionadas à fila antes do resto da lista de reprodução e da reprodução automática, pela ordem em que as adiciona. Quando está desativado, vão antes da primeira música de reprodução automática seguinte, ou para o fim se não houver nenhuma.
settings-keep-queued-on-play = Manter músicas em fila ao reproduzir outra coisa
settings-keep-queued-on-play-desc = Mantém faixas adicionadas com Reproduzir a seguir ou Adicionar à fila antes da nova playlist, álbum ou música, em vez de as limpar.
settings-hide-disconnected-outputs = Ocultar saídas de áudio indisponíveis
settings-hide-disconnected-outputs-desc = Oculta saídas de áudio HDMI e DisplayPort desligadas que não têm monitor ligado.
settings-hide-explicit-songs = Ocultar músicas explícitas
settings-hide-explicit-songs-desc = Tira das listas, da pesquisa, da fila e da reprodução automática as músicas marcadas com E. As que já estão a tocar terminam.
settings-hidden-artists = Artistas ocultos
settings-hidden-artists-none = Nenhum artista oculto. Para ocultar um, use Ocultar artista na página dele ou no menu de uma música.
settings-hidden-songs = Músicas ocultas
settings-hidden-songs-none = Nenhuma música oculta. Para ocultar uma, use Ocultar música no menu dela.
settings-personal-search = Resultados de pesquisa personalizados
settings-personal-search-desc = O YouTube Music ordena músicas, vídeos e o melhor resultado para a sua conta. Desativado, aparecem como sem sessão iniciada, o que costuma encontrar melhor títulos exatos.
settings-playlist-suggestions = Músicas sugeridas nas listas de reprodução
settings-playlist-suggestions-desc = Debaixo das suas listas de reprodução, músicas que o YouTube Music sugere para elas, cada uma com um botão para a adicionar.
settings-show-podcasts = Mostrar podcasts
settings-show-podcasts-desc = Programas e episódios de podcast: um filtro Podcasts no Início, nos resultados da pesquisa e os que guardou na biblioteca.
settings-show-comments = Mostrar comentários
settings-show-comments-desc = Uma aba Comentários em a reproduzir, ao lado de A seguir e Letras: o que as pessoas dizem sobre a música, Principais ou Mais recentes, com respostas. Conectado, também pode comentar, responder e gostar.
settings-use-youtubes-restricted-mode = Usar o Modo restrito do YouTube
settings-use-youtubes-restricted-mode-desc = Mais rigoroso: o YouTube também deixa de fora o que achar inadequado, não só músicas explícitas. Vale para páginas carregadas daqui em diante.

## Song ratings

settings-song-ratings = Avaliações de músicas
settings-ratings-player-button = Botão «Não gosto» no leitor
settings-ratings-player-button-desc = Mostra o botão de polegar para baixo ao lado do coração.
settings-ratings-list-icons = Ícones de avaliação nas listas
settings-ratings-list-icons-desc = Mostra as avaliações ao lado da duração. Passe o rato sobre uma música sem avaliação para revelar o botão Gosto.
settings-ratings-dim-disliked = Atenuar músicas com «Não gosto»
settings-ratings-dim-disliked-desc = Mostra as músicas com «Não gosto» em cores suaves nas listas.
settings-ratings-skip-disliked = «Não gosto» salta para a seguinte
settings-ratings-skip-disliked-desc = Avança depois que o YouTube Music confirma o «Não gosto». Convidados em Ouvir juntos seguem a reprodução do anfitrião.
settings-ratings-dislike-notices = Notificações de «Não gosto»
settings-ratings-dislike-notices-desc = Mostra uma mensagem quando um «Não gosto» é guardado ou removido.
settings-ratings-unlike-notices = Notificações ao remover «Gosto»
settings-ratings-unlike-notices-desc = Mostra um botão Desfazer antes de enviar a remoção ao YouTube Music.
settings-ratings-safe-likes = «Gosto» protegido
settings-ratings-safe-likes-desc = Segure o botão Gosto para remover um «Gosto».
settings-ratings-hold-to-remove = Segure para remover o «Gosto»

## Sound

settings-sound = Som
settings-volume-normalization = Normalização de volume
settings-logarithmic-volume = Volume logarítmico
settings-logarithmic-volume-desc = Espaça o controlo de volume como o ouvido percebe o volume, para que os níveis baixos não fiquem comprimidos nos primeiros pixels.
settings-volume-step = Passo do volume
settings-volume-step-desc = Quanto um clique da roda do rato, ou Aumentar / diminuir volume, move o volume.
settings-fade-when-pausing = Reduzir o som gradualmente ao pausar
settings-fade-when-pausing-desc = Reduz o volume gradualmente ao pausar e o restaura ao retomar, em 0,2 segundo. Desativado, a música para e volta a tocar imediatamente.
settings-high-quality-audio = Áudio de alta qualidade
settings-high-quality-audio-desc = 256 kbps em vez de 128 kbps, para contas com YouTube Premium. Vale a partir da seguinte música.
settings-output-device = Tocar em
settings-output-device-desc = Onde a música toca: os altifalantes ou os auscultadores deste computador, ou um altifalante na tua rede (com Procurar altifalantes na tua rede ligado). Um escolhido que não está lá fica no padrão do Windows até voltar.
settings-output-device-desc-system = Onde a música toca: os altifalantes ou os auscultadores deste computador, ou um altifalante na tua rede (com Procurar altifalantes na tua rede ligado). Um escolhido que não está lá fica no padrão do sistema até voltar.
settings-pinned-devices = Dispositivos afixados
settings-pinned-devices-desc = Afixa duas placas de som; o atalho de teclado troca a reprodução entre elas. Defina o atalho em Definições > Atalhos de teclado.
settings-pin-a = Afixar A
settings-pin-b = Afixar B
settings-pin-none = Nada afixado
settings-this-computer = Este computador
settings-on-your-network = Na tua rede
settings-playing-on = A tocar em { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Reproduzir em: { $name }
settings-connecting-to = A ligar a { $name }…
settings-couldnt-play-on = Não foi possível tocar em { $name }: a tocar neste computador
settings-windows-default = Padrão do Windows
settings-system-default = Padrão do sistema
settings-not-connected = { $name } (não ligado)
settings-normalization-off-desc = As músicas tocam no volume original. Normal as deixa no mesmo nível, Alto no mesmo nível, mais alto, e Baixo no mesmo nível, mais baixo.
settings-normalization-loud-desc = As músicas tocam no mesmo nível, mais alto, 3 dB acima de Normal: as altas baixam menos, e as baixas sobem até 6 dB.
settings-normalization-normal-desc = As músicas tocam no mesmo nível: as altas baixam, como no YouTube Music, e as baixas sobem até 6 dB.
settings-normalization-quiet-desc = As músicas tocam no mesmo nível, mais baixo: as altas baixam mais, para que as baixas quase nunca precisem subir.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Esta música: sem valor de volume do YouTube, pelo que é reproduzida tal como está.
settings-normalization-song-level = Esta música: já está no nível.
settings-normalization-song-up = Esta música: aumentada em { $db } dB.
settings-normalization-song-down = Esta música: reduzida em { $db } dB.
settings-headphone-crossfeed = Crossfeed de auscultadores
settings-headphone-crossfeed-desc = Deixa cada ouvido ouvir um pouco do grave do outro lado, como em caixas à frente, para músicas panadas forte de um lado serem mais confortáveis nos auscultadores.
settings-mono-audio = Áudio mono
settings-mono-audio-desc = Toca os dois canais em cada ouvido: para um fone só, ou audição num ouvido.
settings-balance = Balanço
settings-balance-desc = Move o som para o ouvido esquerdo ou direito. O volume geral se mantém: o lado para onde vai fica mais alto enquanto o outro fica mais baixo.
settings-centre = Centro

## Equalizer

settings-equalizer = Equalizador
settings-equalizer-desc = Molda o som do grave profundo ao agudo. Só o que ouve muda: não transferências, nem o que outros num jam ouvem.
settings-preset = Predefinição
settings-custom = Personalizado
settings-equalizer-preset = Predefinição do equalizador
# The equalizer's presets.
settings-eq-flat = Plano
settings-eq-bass-boost = Reforço de graves
settings-eq-treble-boost = Reforço de agudos
settings-eq-vocal = Voz
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Eletrónica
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
settings-playback-speed-desc = Reproduza músicas mais depressa ou mais devagar, noutro tom, com reverb ou mais graves, também a partir de um botão na barra do leitor. A letra mantém-se sincronizada. Volta ao normal sempre que o Aeri inicia, exceto nas músicas que mandou memorizar.
settings-speed = Velocidade
settings-podcast-speed = Velocidade de podcasts
settings-podcast-speed-desc = Os episódios de podcast são reproduzidos a esta velocidade, que se mantém guardada quando o Aeri volta a iniciar. A velocidade na barra do leitor altera-a enquanto um episódio toca.
settings-keep-pitch = Manter o tom
settings-keep-pitch-desc = Mais rápido ou mais lento sem soar mais agudo ou mais grave. Desligado, o tom muda com a velocidade, como um disco.
settings-transpose = Transpor
settings-transpose-desc = Mais agudo ou mais grave por meios-tons, à mesma velocidade. 12 corresponde a uma oitava.
settings-reverb = Reverb
settings-reverb-desc = As músicas soam como se fossem tocadas numa divisão ou numa sala. Só você as ouve: as transferências não as incluem.
settings-reverb-room-size = Tamanho do ambiente
settings-reverb-room = Divisão
settings-reverb-hall = Sala
settings-reverb-big-hall = Sala grande
settings-bass-desc = Reforça os graves além do equalizador. Só o ouve na reprodução: as transferências não levam este efeito.
settings-playback-speed-jam-note = Volta ao normal enquanto está num jam, para todos ouvirem a mesma música.
settings-playback-speed-phone-note = O seu telemóvel está a reproduzir, à sua própria velocidade e sem estes efeitos. Voltam quando a música tocar neste computador.
settings-remembered-songs = Músicas memorizadas
settings-remembered-eq = Equalizador: { $preset }
settings-remembered-forget = Esquecer
settings-remembered-forget-all = Esquecer tudo
settings-remembered-count =
    { $count ->
        [one] { $count } música
       *[other] { $count } músicas
    }
settings-sources = Fontes
settings-sources-empty = Adicione uma fonte de áudio sua, e as músicas tocam a partir dela quando as tiver. O Aeri não fornece nenhuma fonte.
settings-sources-note = Consultadas nesta ordem, antes do YouTube Music. As alterações aplicam-se a partir da música seguinte.
settings-sources-downloads = Transferir das fontes
settings-sources-downloads-desc = As músicas que transfere vêm das suas fontes quando as têm. O ficheiro original é mantido, a menos que as transferências estejam em MP3. Ficheiros sem perdas podem ter dez vezes o tamanho ou mais, incluindo músicas transferidas automaticamente.
settings-source-address = Endereço da fonte
settings-source-add = Adicionar
settings-source-kept-note = O endereço fica no Gestor de Credenciais do Windows ou, se não puder ser usado, num ficheiro que só você pode ler.
settings-source-kept-note-system = O endereço fica no porta-chaves do sistema ou, se não puder ser usado, num ficheiro que só você pode ler.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) adicionada.
# Under the source address, when it can't be added.
settings-source-bad-address = Esse não é um endereço que uma fonte possa ter.
settings-source-insecure = Use um endereço https://. O http:// simples só funciona neste computador ou na rede de casa.
settings-source-unreachable = Não foi possível ligar a esse endereço. Pode estar em baixo, ou bloqueado pela sua rede ou fornecedor.
settings-source-not-a-source = Esse endereço não respondeu como uma fonte responde.
settings-source-no-search = Essa fonte não consegue procurar músicas, pelo que não pode ser usada.
settings-source-declined = Esta fonte não aceita pedidos do Aeri.
settings-source-already-added = Essa fonte já está na sua lista.
settings-source-save-failed = Não foi possível guardar as suas fontes: { $error }
settings-source-answered = Esta fonte respondeu.

## Music videos

settings-music-videos = Videoclipes
settings-songs-not-videos = Tocar músicas, não videoclipes
settings-songs-not-videos-desc = Um videoclipe oficial toca como a música, a gravação do álbum, quando o YouTube Music tem uma: sem intros, esquetes ou edições só do vídeo. As listas ainda mostram o que têm.
settings-show-music-videos = Mostrar videoclipes
settings-show-music-videos-desc = Os videoclipes tocam como vídeo em movimento, com o próprio som e sem letras. Desligado enquanto as músicas tocam no lugar, as músicas não têm chave Música e Vídeo em A reproduzir; os videoclipes mantêm a tua.
settings-video-quality = Qualidade do vídeo
settings-video-quality-desc = Os videoclipes tocam nesta nitidez, ou o mais perto abaixo que o vídeo tiver. 1080p exige cerca de três vezes o trabalho de 720p, o que um PC mais lento pode não acompanhar.
settings-ambient-light = Luz ambiente
settings-ambient-light-desc = A reproduzir brilha com as cores do vídeo ao redor.
settings-animated-covers = Capas animadas
settings-animated-covers-desc = Algumas capas de álbum se movem em A reproduzir, quando o Apple Music tem um clipe para elas. Encontrá-las envia o título e o artista de cada música ao Apple Music.
settings-hide-videos-in-search = Ocultar vídeos na pesquisa
settings-hide-videos-in-search-desc = Só músicas, álbuns, artistas e listas de reprodução nos resultados da pesquisa.
settings-home-music-videos = Mostrar videoclipes no Início
settings-home-music-videos-desc = Inclui prateleiras e vídeos de videoclipes no feed do Início, em vez de os ocultar.
settings-widescreen-home-videos = Miniaturas em ecrã panorâmico no Início
settings-widescreen-home-videos-desc = Mostra videoclipes no Início em 16:9, em vez de os recortar em quadrados.
settings-skip-non-music-parts = Pular partes sem música
settings-skip-non-music-parts-desc = Salta falas, esquetes e intervalos de patrocínio em videoclipes, conforme marcados pela comunidade SponsorBlock. Músicas de álbum não têm.

## Lyrics

settings-romanization = Romanização
settings-romanization-desc = Japonês, coreano, chinês, cirílico e outros alfabetos em letras latinas. Sincronizado com a letra quando a fonte tem.
settings-skip-romanization = Não romanizar estes idiomas
settings-skip-romanization-desc = Mantém a escrita original para estes idiomas, mesmo quando a fonte da letra não indica um idioma. A tradução continua a funcionar.
settings-roman-only = Apenas letras romanizadas
settings-roman-only-desc = Mostra a romanização no lugar de cada linha. Mantém o original onde não houver romanização.
settings-translation = Tradução
settings-translation-desc = Traduzido pelo Unison, ou pelo Google quando não consegue. Letras que já trazem tradução usam a própria.
settings-translate-into = Traduzir para
settings-translate-fallback = Idioma de tradução alternativo
settings-translate-fallback-desc = Usado quando a letra da música já está no idioma principal de tradução.
settings-translate-fallback-none = Nenhum
settings-skip-translation = Não traduzir estes idiomas
settings-skip-translation-desc = Mantém a letra original nestes idiomas. A romanização continua a funcionar.
settings-lyrics-look = Estilo das letras
settings-lyrics-look-desc = A letra de outro tema instalado, enquanto o resto da aplicação mantém o seu.
settings-text-size = Tamanho do texto
settings-text-size-desc = Deixa as letras maiores ou menores. Soma ao tamanho do próprio tema.
settings-larger = Maior
settings-smaller = Menor
settings-line-weight = Espessura da letra
settings-line-weight-desc = O quão negrita fica a letra, no lugar da do tema.
settings-theme-default = Padrão do tema
settings-lyrics-font = Tipo de letra das letras
settings-lyrics-font-desc = Apenas para as linhas da letra. A romanização e a tradução mantêm o tipo de letra da aplicação.
settings-lyrics-font-app = Tipo de letra da aplicação
settings-weight-light = Leve
settings-weight-regular = Normal
settings-weight-medium = Média
settings-weight-semibold = Seminegrito
settings-weight-bold = Negrito
settings-weight-extra-bold = Extra negrito
settings-translation-size = Tamanho da tradução
settings-translation-size-desc = Deixa as linhas traduzidas e romanizadas maiores ou menores ao lado da letra. 100% é o do tema.
settings-quick-line-changes = Trocas rápidas de linha
settings-quick-line-changes-desc = A seguinte linha entra rápido, no estilo Better Lyrics. Desligado, cada tema move as linhas no próprio ritmo.
settings-lyrics-full-frame-rate = Letras na taxa de atualização do ecrã
settings-lyrics-full-frame-rate-desc = Letras sincronizadas animam na taxa do ecrã, como 144 fps num monitor de 144 Hz, em vez de 60. Mais suave em ecrãs rápidos, com mais uso de CPU e gráficos.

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
settings-lyrics-sources-note = Tentadas nesta ordem. Desative uma para a ignorar; o menu ⋯ de A reproduzir permite escolher outra para uma única música.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) e KuGou (Legato) só funcionam nas versões oficiais do Aeri. As outras fontes também funcionam aqui.
settings-lower = Mais baixo
settings-higher = Mais alto

## Appearance

settings-mode-desc-windows = Páginas claras ou escuras, em qualquer tema. Sistema segue o modo de apps do Windows. A reproduzir fica escuro, sobre a capa do álbum.
settings-mode-desc = Páginas claras ou escuras, em qualquer tema. Sistema segue a definição do sistema. A reproduzir fica escuro, sobre a capa do álbum.
settings-mode = Modo
settings-accent-desc-file = Segue as cores em theme.conf: o destaque, o texto e, se quiser, o fundo. Guarde o ficheiro e a aplicação acompanha em alguns segundos. wallust ou pywal também podem escrevê-lo.
settings-accent-desc-windows = A cor do tema, a cor de destaque do Windows, um ficheiro de cores ou uma que escolher.
settings-accent-desc = A cor do tema, um ficheiro de cores ou uma que escolher.
settings-accent-colour = Cor de destaque
settings-edit-file = Editar ficheiro
settings-custom-accent-colour = Cor de destaque personalizada
settings-accent-coloured-controls = Controles na cor de destaque
settings-accent-coloured-controls-desc = O botão play e o controlo de volume na cor de destaque, como a linha de progresso.
settings-always-show-seek-knob = Sempre mostrar o botão de seek
settings-always-show-seek-knob-desc = O botão na linha de progresso fica visível, não só ao apontar, em temas que o têm.
settings-waveform-seek-bar = Barra de progresso com forma de onda
settings-waveform-seek-bar-desc = Mostra o volume ao longo da música sobre a linha de progresso em A reproduzir e noutros locais ao apontar para a linha. Aparece assim que a música é transferida.
settings-quality-badge = Qualidade junto ao nome da música
settings-quality-badge-desc = Mostra a etiqueta de qualidade de áudio junto ao título da música em vez do cabeçalho de A reproduzir.
settings-centered-search-bar = Barra de pesquisa centrada
settings-centered-search-bar-desc = Coloca a caixa de pesquisa no meio da barra superior, em vez de ao lado dos botões de navegação.
settings-artist-column = Coluna de artista nas listas de músicas
settings-artist-column-desc = Mostra os artistas numa coluna própria nas listas largas, em vez de debaixo do título.
settings-playlist-track-numbers = Números das faixas nas playlists
settings-playlist-track-numbers-desc = Mostra o número da posição de cada música à esquerda da capa nas playlists.
settings-hide-covers = Ocultar capas
settings-hide-covers-desc = Deixa cada capa como um mosaico neutro sem transferir imagens, para que o fundo e as cores de destaque venham do tema em vez da música.
settings-animated-background = Fundo animado
settings-animated-background-desc = A capa do álbum se move lentamente atrás de tudo, em temas cujo fundo se move.
settings-background-speed = Velocidade do fundo
settings-background-speed-desc = A velocidade com que o fundo se move, nos temas em que ele se move. 100% é a do tema.
settings-faster = Mais rápido
settings-slower = Mais lento
settings-background-brightness = Brilho do fundo
settings-background-brightness-desc = Deixa a capa atrás de A reproduzir e das páginas mais clara ou mais escura. 100% é a do tema.
settings-brighter = Mais claro
settings-darker = Mais escuro
settings-animation-speed = Velocidade das animações
settings-animation-speed-desc = A rapidez com que páginas, menus e painéis se movem e aparecem. A letra acompanha o ritmo da música. 100% é a velocidade do tema.
settings-high-refresh = Taxa de atualização elevada
settings-high-refresh-desc = A reprodução e as animações correm à velocidade de atualização do ecrã, como 120 fps. Consome mais energia enquanto a janela estiver visível.
settings-smooth-scrolling = Deslocação suave
settings-smooth-scrolling-desc = Os passos da roda do rato deslizam suavemente. Desativada, cada passo desloca de imediato. Os painéis táteis deslocam da mesma forma em ambos os casos.
settings-always-show-scrollbars = Mostrar sempre barras de deslocação
settings-always-show-scrollbars-desc = Mostra as barras de deslocação mesmo em temas que as ocultam.
settings-compact-collection-actions = Ações compactas no cabeçalho da lista
settings-compact-collection-actions-desc = Usa botões de ícone para Biblioteca e Transferir, move Selecionar e Rádio para o menu extra e coloca a caixa de pesquisa e Ordenar numa linha própria acima das músicas.
settings-rubber-band-scrolling = Deslocamento elástico
settings-rubber-band-scrolling-desc = A página passa do topo ou do fim e volta. Desligado, para nas extremidades.
settings-flat-background = Fundo liso
settings-flat-background-desc = Uma cor só atrás das páginas e de A reproduzir, sem a capa e sem gradiente.
settings-flat-background-colour = Cor de fundo
settings-frosted-glass = Vidro fosco
settings-frosted-glass-desc = Menus e barras flutuantes desfocam o que está atrás, em temas que usam isso. Desligado, ficam um pouco mais sólidos.
settings-np-playlist = Ligação da lista de reprodução em A reproduzir
settings-np-playlist-desc = Quando Seguintes está oculto, mostra a lista de reprodução no cabeçalho. Clique no nome para encontrar a música atual.
settings-up-next-beside-lyrics = A seguir ao lado da letra
settings-up-next-beside-lyrics-desc = Em A reproduzir, os botões Letra e Fila (e L e Q) podem ficar ativos em simultâneo, mostrando a fila numa coluna ao lado da letra. Requer uma janela larga e um tema que mostre a capa ao lado da letra.
settings-np-look = Aspeto de A reproduzir
settings-np-look-desc = Como A reproduzir mostra a música. Os pontos por baixo da capa também alteram isto.
settings-np-rest = Esbater os controlos
settings-np-rest-desc = Em A reproduzir, os botões, a barra do leitor e o ponteiro do rato desaparecem enquanto a música toca e nada se move. Mova o rato para os trazer de volta.
settings-lyrics-hide-bar = Ocultar a barra do leitor na letra
settings-lyrics-hide-bar-desc = Em A reproduzir, a barra desliza para fora enquanto a letra é mostrada. Aponte para a parte inferior da janela para a trazer de volta.
settings-lyrics-hide-title = Ocultar título e artista na letra
settings-lyrics-hide-title-desc = Em A reproduzir, a capa fica sozinha enquanto a letra é mostrada.
settings-classic-title-bar = Barra de título clássica
settings-classic-title-bar-desc = Botões da janela quadrados no canto superior direito, em vez de um recorte. Os botões de A reproduzir e o botão da conta ficam ao lado deles.
settings-pulse-with-the-music = Pulsar com a música
settings-pulse-with-the-music-desc = O fundo incha com a batida, em temas cujo fundo se move.
settings-visualizer = Visualizador
settings-visualizer-desc = Barras na base de A reproduzir se movem com a música, na cor de destaque.
settings-dim-bright-covers = Atenuar capas claras
settings-dim-bright-covers-desc = Escurece o fundo quando a capa é clara, para as letras e títulos sobre ela continuarem legíveis. Capas escuras ficam como estão.
settings-font = Fonte
settings-font-desc = Para a aplicação inteiro e as letras. Qualquer fonte instalada neste PC serve. Por exemplo: uma feita para o teu idioma.
settings-themes = Temas
settings-themes-included-note = Cada tema muda o aspeto do fundo, da letra, da capa, da barra do leitor e do resto da aplicação, e todas as definições acima funcionam em todos eles. O Aeri inclui estes dois e pode instalar mais abaixo.
settings-zoom = Zoom
settings-zoom-desc = Deixa tudo maior ou menor. Ctrl + mais e Ctrl + menos fazem o mesmo, e Ctrl + 0 volta a 100%.
settings-window-material-desc = O material do Windows 11 atrás das páginas, no lugar do fundo do tema.
settings-window-material-desc-needs-opengl = O material do Windows 11 atrás das páginas. Precisa de OpenGL, não Vulkan.
settings-window-material = Material da janela
settings-window-material-restart-desc = A janela recebe o novo material no seguinte início.
settings-themes-font = Fonte do tema
settings-installed-on-this-pc = Instaladas neste PC
settings-looking-for-fonts = A procurar fontes…

## Mini player

settings-pill-mini-player-desc = Experimental. Uma pílula pequena que mostra os controlos ao apontar. Clique duas vezes para a janela completa.
settings-pill-mini-player-desc-needs-opengl = Experimental. Uma pílula pequena que mostra os controlos ao apontar. Precisa de OpenGL, não Vulkan.
settings-mini-player = Mini leitor
settings-auto-mini-player = Mudar para o mini leitor quando perder o foco
settings-auto-mini-player-desc = Quando muda para outra aplicação, a janela passa a ser o mini leitor. Voltar ao Aeri traz a janela completa; clicar no mini leitor mantém-no.
settings-pill-mini-player = Mini leitor em pílula
settings-mini-autohide = Ocultar os controlos automaticamente
settings-mini-scroll-action = Ação de deslocação
settings-mini-scroll-action-desc = O que faz deslocar o rato sobre o mini leitor.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Avançar ou recuar na faixa
settings-mini-swipe = Deslizar para um canto
settings-mini-autohide-desc = No modo de letras, a barra de cima e os controlos do leitor desaparecem, e ficam só as letras. Voltam quando apontas para o mini leitor.
settings-mini-next-line = Mostrar a linha seguinte da letra
settings-mini-next-line-desc = Mostra a linha seguinte abaixo da atual numa cor mais suave quando cabem ambas.
settings-mini-translation = Mostrar tradução das letras
settings-mini-translation-desc = Quando a tradução estiver ligada em Letras, mostra a tradução debaixo de cada linha no cartão ou no lugar dela na pílula.
settings-mini-pill-extended = Manter a pílula aberta no modo de letras
settings-mini-pill-extended-desc = O mini leitor fica na largura de quando está em foco enquanto as letras aparecem, dando mais espaço à linha. Apontar para ele ainda mostra os controlos.
settings-mini-pill-snap = Encaixar no lugar após arrastar
settings-mini-pill-snap-desc = Uma cápsula largada perto de um canto do ecrã, ou perto do meio da margem superior ou inferior, desliza para esse ponto. Largada noutro sítio, fica onde a colocou.
settings-mini-cover-bg = Fundo com a capa
settings-mini-cover-bg-desc = A capa da música preenche o cartão do mini leitor, escurecida atrás das letras e dos controlos.
settings-mini-cover-blur = Índice de desfoque da capa
settings-mini-cover-opacity = Opacidade da capa
settings-mini-pill-opacity = Opacidade da pílula
settings-mini-pill-opacity-desc = Quão sólido é o fundo da pílula, e o do cartão sem capa. O texto, a capa e os botões continuam sólidos.
settings-mini-scale = Escala do mini leitor
settings-mini-scale-desc = Tamanho do texto, da capa e dos controlos do mini leitor, independente do zoom da janela principal. Ctrl + mais / menos / 0 também o ajusta enquanto o mini leitor estiver aberto.
settings-keep-on-top = Manter no topo
settings-keep-on-top-desc = O mini leitor fica acima das outras janelas.
settings-mini-all-spaces = Mostrar em todos os ambientes de trabalho
settings-mini-all-spaces-desc = Desligue isto para manter o mini leitor fixado num só ambiente de trabalho.
settings-pill-mini-player-restart-desc = O mini leitor muda de estilo no seguinte início.
settings-keep-on-top-wayland = Manter no topo no Wayland
settings-keep-on-top-wayland-desc = O Wayland não deixa as aplicações manter a janela por cima das outras, por isso a aplicação abre pelo XWayland. O deslocamento do touchpad não continua sozinho aí, e o texto pode ficar mais suave com escala fracionária.
settings-keep-on-top-wayland-restart-desc = A janela muda no seguinte início.

## App icon

settings-app-icon-note-linux = Altera o ícone no menu de aplicações, na janela e no tabuleiro
settings-app-icon-note = Altera o ícone na janela, na barra de tarefas, no tabuleiro e no menu Iniciar
settings-app-icon-note-desktop = O atalho do ambiente de trabalho foi instalado para todos os utilizadores, pelo que mantém o ícone com que foi instalado
settings-app-icon = Ícone da aplicação
settings-preview = Prévia
settings-preview-desc = Como fica na barra de tarefas e no tabuleiro.
settings-app-icon-named = Ícone da aplicação: { $name }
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
settings-stream-deck-desc = Deixa um plugin do Stream Deck ou outra aplicação neste computador controlar a reprodução e mostrar a letra.
settings-stream-deck-playlists = Gerir playlists
settings-stream-deck-playlists-desc = Permite que um plugin do Stream Deck ou outro controlador liste as suas playlists e adicione músicas.
settings-link-phone = Aeri no seu telemóvel
settings-link = Aeri Link
settings-link-desc = Reproduza neste computador ou num telemóvel emparelhado, controle um a partir do outro e mantenha ambos sincronizados na sua rede doméstica.
settings-link-pair = Emparelhar um telemóvel
settings-link-pair-desc = Obtenha um código para introduzir no telemóvel. Ambos têm de estar na mesma rede.
settings-link-show-code = Mostrar código
settings-link-paired = Emparelhado com { $name }.
settings-link-here-now = Ligado agora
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
settings-link-not-forgotten = Não foi possível esquecer { $name } de vez, pelo que voltará na próxima vez que o Aeri iniciar.
settings-link-your-phone = O seu telemóvel
settings-link-open-there = Abra o Aeri nele para ligar
settings-link-reconnecting = A voltar a ligar…
settings-link-reconnecting-to = A voltar a ligar a { $name }…
settings-link-not-moved = Não foi possível passar a música para { $name }
settings-link-not-back = Não foi possível trazer a música de volta de { $name }
settings-link-cant-play = { $name } não consegue reproduzir ficheiros deste computador
settings-link-their-song = Uma música em { $name }
settings-link-share-sources = Partilhar as minhas fontes com { $name }
settings-link-share-sources-desc = Envia os endereços das suas fontes, com qualquer chave neles contida, para { $name } através da ligação encriptada.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } fonte neste próprio computador foi deixada de fora.
       *[other] { $count } fontes neste próprio computador foram deixadas de fora.
    }
settings-link-sources-added =
    { $count ->
        [one] { $count } fonte adicionada de { $name }. Está ativa, mas não é usada para transferências.
       *[other] { $count } fontes adicionadas de { $name }. Estão ativas, mas não são usadas para transferências.
    }
settings-link-share-plays = Partilhar o meu histórico de audição com { $name }
settings-link-share-plays-desc = Envia as reproduções do seu histórico para { $name } e recebe as dele através da ligação encriptada. Fica desativado até o ativar aqui e em { $name }, pois é difícil voltar a separar um histórico combinado.
settings-link-sync = Sincronizar agora
settings-link-sync-desc = Envia aos telemóveis o que mudou aqui e pede o que mudou lá agora mesmo, em vez de aguardar.
settings-link-sync-done = Tudo o que sincroniza foi verificado e comunicado aos telemóveis.
settings-lastfm-connected = A enviar o scrobble d o que toca no perfil de { $name }.
settings-lastfm-allow = Autorize o Aeri na página do Last.fm que abriu no navegador.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = O Last.fm não foi autorizado a tempo
settings-lastfm-desc = Scrobble o que toca no seu perfil do Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = O Last.fm não está disponível nesta compilação do Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = O Last.fm terminou a sua sessão. Ligue-o novamente em Definições para continuar o scrobbling.
settings-disconnect = Desligar
settings-connect = Conectar
settings-listenbrainz-connected = A enviar o que toca ao perfil de { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = A enviar o que reproduz para o perfil de { $name } em { $server }.
settings-listenbrainz-desc = Envia o que toca ao seu perfil do ListenBrainz.
settings-user-token = Token de utilizador
settings-listenbrainz-token-hint = Cole seu token de utilizador do ListenBrainz
settings-listenbrainz-token-link = Obtenha seu token em listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = cole primeiro o seu token de utilizador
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
settings-language-desc = As palavras do próprio app. Títulos de músicas, nomes e secções do YouTube Music vêm como o YouTube Music envia.
settings-language-restart-desc = A aplicação muda de idioma no seguinte início.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Informações das músicas
settings-song-info-language = Idioma das informações das músicas
settings-song-info-language-desc = Idioma dos títulos de músicas, nomes de artistas e álbuns e secções do YouTube Music, quando houver tradução disponível.
settings-song-info-country = País das paradas e recomendações
settings-song-info-country-desc = País usado nas paradas e recomendações.
settings-sharing = Partilha
settings-youtube-links = Copiar como ligações do YouTube
settings-youtube-links-desc = As ligações copiadas e partilhadas apontam para youtube.com em vez de music.youtube.com.
settings-hidden-home = Oculto no Início
settings-hidden-home-none = Nada está oculto. Para ocultar uma secção no Início, use o ⋮ junto ao título.
settings-hidden-home-show = Mostrar

## Window

settings-window = Janela
settings-window-on-top = Manter a janela por cima
settings-window-on-top-desc = A janela completa fica acima das outras janelas. O minileitor tem a sua própria definição.
settings-open-on = Abrir em
settings-open-on-desc = A página em que a aplicação inicia. As abas da Biblioteca exigem início de sessão, exceto Transferências; sem sessão, a aplicação abre no Início.
settings-home = Início
settings-close-to-tray-desc-linux = Mantém um ícone no tabuleiro. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder a janela, ou use o menu para mostrar, esconder ou sair. Em alguns ambientes, como o GNOME, um clique abre o menu. A roda do rato sobre o ícone altera o volume, quando o ambiente de trabalho o encaminha. Clicar na música nos controlos de multimédia do sistema também traz a janela de volta, e Ctrl+Q sai.
settings-close-to-tray-desc-macos = Mantém um ícone na barra de menus. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder, ou clique com o botão direito para esconder, mostrar ou sair. Deslocar sobre o ícone altera o volume.
settings-close-to-tray-desc = Mantém um ícone no tabuleiro. Clicar em × esconde a janela lá e a música continua. Clique no ícone para mostrar ou esconder a janela, ou clique com o botão direito para esconder, mostrar ou sair.
settings-close-to-tray = Fechar para o tabuleiro
settings-autostart = Abrir ao iniciar sessão
settings-autostart-desc = Inicia a aplicação quando inicia sessão no computador. «Na área de notificação» ativa também «Fechar para a área de notificação».
settings-autostart-off = Desativado
settings-autostart-window = Numa janela
settings-autostart-minimized = Minimizada
settings-autostart-tray = Na área de notificação
settings-autostart-failed = Não foi possível alterar o que inicia com o computador: { $error }
settings-tray-click-plays = Clicar no ícone da área de notificação para reproduzir ou pausar
settings-tray-click-plays-desc = Um clique no ícone reproduz ou pausa, um instante depois, em vez de mostrar ou esconder a janela. Um duplo clique mostra ou esconde a janela, tal como um clique quando não há nada para reproduzir.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Este ambiente de trabalho não tem tabuleiro para o ícone. No GNOME, a extensão AppIndicator adiciona um.
settings-song-notifications-desc = Quando uma nova música começa com a janela minimizada, no tabuleiro ou atrás de outras, mostra título, artista e capa numa notificação.
settings-song-notifications-unavailable = Precisa da aplicação instalado: o Windows só mostra notificações de apps no menu Iniciar.
settings-song-notifications = Notificações de música
settings-media-controls = Controlos de multimédia
settings-media-controls-desc = Mostra a música nos controlos de multimédia do sistema, como a sobreposição que o Windows mostra para as teclas de multimédia e volume. Desligado, as teclas de multimédia do teclado deixam de chegar à aplicação.
settings-close-to-tray-restart-desc = No Wayland a janela só pode esconder no tabuleiro e voltar após reiniciar. Até lá × a minimiza.
settings-title-bar = Barra de título
settings-title-bar-desc = Quem desenha a barra de título e os botões da janela. Automático usa a do Aeri onde o desktop não desenha nenhuma (GNOME no Wayland).
settings-title-bar-restart-desc = A barra de título muda no seguinte início.
settings-collapse-sidebar = Recolher barra lateral
settings-collapse-sidebar-desc = Mostra só ícones na barra lateral, para janelas estreitas. O botão de menu no topo faz o mesmo.
settings-draw-with = Desenhar com { $api }
settings-renderer-restart-desc = A aplicação desenha com o novo renderizador no seguinte início.
settings-disable-rtss = Desativar sobreposição do RTSS
settings-disable-rtss-desc = Pede ao RivaTuner Statistics Server para não mostrar a sobreposição de FPS e hardware sobre esta janela.
settings-settings-file = Ficheiro de definições
settings-settings-file-desc = Guarde as suas preferências num ficheiro, ou traga-as de um, por exemplo noutro computador. O início de sessão e a conta não entram, nem a janela, o dispositivo de áudio e a pasta de transferências deste computador. Importar reinicia a aplicação.
settings-export-settings = Exportar…
settings-import-settings = Importar…
settings-export-settings-title = Exportar definições
settings-import-settings-title = Importar definições
settings-rtss-restart-desc = A definição da sobreposição do RTSS entra em vigor no próximo arranque.

## Downloads

settings-downloads = Transferências
settings-downloads-note = Transfira músicas pelo menu delas, ou álbuns e listas de reprodução inteiros pela página. São guardados na melhor qualidade da tua conta, com a capa nas tags, e tocam do ficheiro, mesmo offline.
settings-download-folder = Pasta de transferências
settings-change = Alterar
settings-open = Abrir
settings-download-liked = Transferir músicas de que gosta
settings-download-liked-desc = As músicas que gosta são transferidas na hora. Ao ligar isto, e sempre que a aplicação abre, os gostos que ainda não foram transferidos também. Só com sessão iniciada; cerca de 4 MB por música.
settings-keep-downloaded-playlists = Manter listas de reprodução transferidas sincronizadas
settings-keep-downloaded-playlists-desc = Transferir uma lista de reprodução também ativa Manter transferida, pelo que as músicas adicionadas depois também são transferidas. Apenas com sessão iniciada.
settings-kept-cleanup = Eliminar músicas que saem de listas mantidas
settings-kept-cleanup-desc = Elimina o ficheiro de uma música quando sai de uma lista mantida transferida, ou deixa de ter gosto com Transferir músicas de que gosta ligado. Músicas que transferiu por conta própria ou que outra lista mantida ainda tem ficam, tal como as transferidas antes disto estar ligado.
settings-folder-per-list = Guardar cada álbum e lista de reprodução na sua própria pasta
settings-folder-per-list-desc = Ao transferir um álbum ou lista de reprodução pela página ou pelo menu, as músicas são guardadas numa pasta com o nome dele. As músicas já transferidas continuam no mesmo lugar.
settings-folder-per-artist = Colocar álbuns numa pasta do artista
settings-folder-per-artist-desc = Com a definição acima ligada, a pasta de um álbum fica dentro de uma com o nome do artista. Álbuns sem um único artista em todas as músicas, e listas de reprodução, ficam na pasta de transferências. Álbuns já transferidos ficam onde estão.
settings-file-lyrics = Letra no ficheiro
settings-file-lyrics-desc = As músicas transferidas levam a letra que vê nelas, para outros leitores. A letra sincronizada é guardada como LRC.
settings-file-lyrics-synced = Sincronizada
settings-file-lyrics-plain = Só o texto
settings-file-lyrics-off = Nenhuma
settings-file-format = Formato do ficheiro
settings-file-format-desc = Para as músicas transferidas a partir de agora. O AAC reproduz-se em quase todo o lado. O Opus soa um pouco melhor com o mesmo tamanho, mas alguns leitores e dispositivos não o reproduzem.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (convertido)
settings-file-format-mp3-desc = Para músicas transferidas a partir de agora. O MP3 toca em qualquer leitor e dispositivo, mas é convertido do fluxo do YouTube, pelo que soa um pouco pior do que AAC ou Opus e os ficheiros são maiores.
settings-no-opus = Quando uma música não tem Opus
settings-no-opus-desc = Algumas músicas só existem em AAC.
settings-no-opus-aac = Guardar em AAC
settings-no-opus-skip = Ignorar
settings-opus-as-ogg = Guardar transferências Opus como .ogg
settings-opus-as-ogg-desc = Usa a extensão de ficheiro .ogg em vez de .opus para melhor compatibilidade com outros leitores. Não há conversão; áudio, capa, metadados e letra permanecem idênticos.
settings-opus-as-ogg-prompt =
    { $count ->
        [one] Mudar também o nome de { $count } ficheiro .opus existente para .ogg?
       *[other] Mudar também o nome de { $count } ficheiros .opus existentes para .ogg?
    }
settings-opus-as-ogg-rename = Mudar nome agora
settings-opus-as-ogg-keep = Manter como .opus
settings-opus-as-ogg-renamed =
    { $count ->
        [one] { $count } ficheiro .opus renomeado para .ogg.
       *[other] { $count } ficheiros .opus renomeados para .ogg.
    }

## Network

settings-network = Rede
settings-backup-stream = Fluxo alternativo quando a música para
settings-backup-stream-desc = Com sessão iniciada e o YouTube interromper uma música para verificar se é um robô (pode acontecer com VPN), usa um fluxo que inclui o vídeo. Consome mais dados.
settings-local-network = Procurar altifalantes na tua rede
settings-local-network-desc = Procura altifalantes AirPlay, Chromecast e DLNA (muitas TVs e monitores inteligentes são compatíveis) na sua rede para reproduzir música neles. A firewall pode pedir uma vez para permitir a aplicação.
settings-local-network-hint = A firewall pode pedir para deixar a aplicação passar
settings-airplay-searching = A procurar altifalantes…
settings-speakers-searching-more = A procurar mais…
settings-speakers-none = Nenhum altifalante encontrado
settings-backup-stream-prompt-title = Reprodução interrompida
settings-backup-stream-prompt-body = O YouTube interrompeu esta música para verificar se é um robô. Isso pode acontecer com VPN. Um fluxo alternativo permite continuar a ouvir. Ele inclui o vídeo e consome mais dados.
settings-backup-stream-prompt-enable = Ativar e tentar novamente
settings-backup-stream-prompt-settings = Definições
settings-backup-stream-prompt-dismiss = Agora não
settings-proxy = Proxy
settings-proxy-use-system = Usar as definições do Windows
settings-proxy-use-system-system = Usar as definições do sistema
settings-proxy-off = Sem proxy
settings-proxy-desc = Envia tudo que o Aeri pesquisa por um proxy: músicas, letras, início de sessão e Ouvir juntos.
settings-proxy-windows-uses = O Windows está configurado para usar { $proxy }.
settings-proxy-windows-none = O Windows não está configurado para usar proxy, então o Aeri liga diretamente.
settings-proxy-environment-sets = O ambiente define { $proxy }.
settings-proxy-environment-none = Nenhum HTTPS_PROXY ou ALL_PROXY está definido, então o Aeri liga diretamente.
settings-windows-proxy = Proxy do Windows
settings-system-proxy = Proxy do sistema
settings-proxy-address = Endereço do proxy
settings-address = Endereço
settings-saved = Salvo
settings-save = Guardar
settings-proxy-password-note = Uma palavra-passe no endereço fica no Gestor de Credenciais do Windows.
settings-proxy-password-note-system = Uma palavra-passe no endereço fica no porta-chaves do sistema ou, se não puder ser usado, num ficheiro que só tu podes ler.
settings-checking = A verificar…
settings-proxy-test-desc = Verifica se o YouTube Music responde com esta definição.
settings-test-connection = Testar ligação
settings-test = Testar
settings-test-working = A funcionar: o YouTube Music respondeu em { $ms } ms.
settings-test-failed = Não conectou: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = isso não é um endereço de proxy, como http://127.0.0.1:8080
settings-proxy-scheme = utilize um endereço http:// ou socks5://
settings-proxy-no-host = o endereço precisa de um anfitrião
settings-proxy-no-port = o endereço precisa de uma porta, como :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = nada está a responder em { $address }. O proxy está em execução?
settings-proxy-timed-out = o proxy não respondeu a tempo.
settings-proxy-sign-in-refused = o proxy não aceitou o nome de utilizador ou a palavra-passe.
settings-proxy-not-found = não foi possível encontrar o endereço desse proxy.
settings-proxy-restart-desc = A nova definição de proxy vale no seguinte início.
settings-dns = DNS sobre HTTPS
settings-dns-desc = Resolve endereços de servidores por HTTPS em vez do DNS do sistema. Ignorado quando há um proxy ativo.
settings-dns-desc-macos = Resolve endereços de servidores por HTTPS em vez do DNS do sistema. Ignorado quando há um proxy ativo; as janelas de início de sessão continuam a usar o DNS do sistema no macOS.
settings-dns-system = Usar DNS do sistema
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL de DNS-over-HTTPS
settings-dns-custom-note = Qualquer endereço de servidor DNS-over-HTTPS RFC 8484 (https://).
settings-dns-not-an-address = isso não é um URL de DNS-over-HTTPS, como https://1.1.1.1/dns-query
settings-dns-scheme = use um endereço https://
settings-dns-no-host = o endereço precisa de um anfitrião
settings-dns-restart-desc = A nova definição de DNS é usada a partir do próximo arranque.

## Storage

settings-cache-cleared = Cache limpo: { $size } liberados
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Menos de 1 MB
settings-storage = Armazenamento
settings-clearing = A limpar…
settings-measuring = A medir…
settings-cache = Cache
settings-clear-cache = Limpar cache
settings-audio-cache = Manter no disco as músicas reproduzidas
settings-audio-cache-desc = As músicas que reproduz ficam na cache, pelo que reproduzir de novo não as transfere outra vez. As transferências continuam primeiro. Desligado, as músicas guardadas ficam até limpar a cache.
settings-audio-cache-limit = Espaço para músicas reproduzidas
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } de { $limit } usados
settings-history = Manter histórico de reprodução
settings-history-desc = Regista o que reproduz e quanto ouve para as suas estatísticas de audição. Fica neste computador, salvo se o partilhar com um telemóvel através do Aeri Link. Desativado, nada novo é registado.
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
settings-next-previous-song = Seguinte / música anterior
settings-ctrl = Ctrl
settings-volume-up-down = Volume + / −
settings-shortcut-seek = Recuar / avançar 5 segundos na música
settings-shortcut-jump = Ir para 0%, 10% … 90% da música
settings-shortcut-now-playing = Abrir / fechar A tocar agora
settings-shortcut-device = Alternar entre os dois dispositivos de saída afixados
settings-shortcut-like = Gostar da música que está a tocar, ou retirar o gosto
settings-shortcut-command-palette = Paleta de comandos: páginas, definições, listas de reprodução e ações
settings-shortcut-open-settings = Abrir Definições
settings-shortcut-toggle-window = Mostrar ou ocultar a janela
settings-other-keyboard-shortcuts = Outros atalhos de teclado na aplicação
settings-search = Pesquisar
settings-shortcut-find-in-list = Pesquisar numa lista de músicas
settings-shift = Shift
settings-lyrics-and-now-playing = Letras e a reproduzir
settings-shortcut-queue = Mostrar / ocultar a fila
settings-shortcut-full-screen = Ecrã inteiro em a reproduzir: as letras ou um vídeo
settings-shortcut-video-fill = Um vídeo em ecrã inteiro: preencher o ecrã ou caber nela
settings-mini-player-on-off = Mini leitor ligado / desligado
settings-back-forward = Voltar / avançar
settings-alt = Alt
settings-shortcut-back-forward-mouse = Voltar / avançar com o rato
settings-side-buttons = Botões laterais
settings-refresh-the-page = Atualizar a página
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Zoom + / −
settings-shortcut-zoom-reset = Zoom de volta a 100%
settings-shortcut-leave = Sair do ecrã inteiro, de a reproduzir ou da seleção
settings-shortcut-undo = Anular o que a última mensagem oferece anular
settings-shortcut-quit = Sair, mesmo com Fechar para o tabuleiro ligado
settings-esc = Esc

## Updates

settings-updates = Atualizações
settings-updates-dev-build = Atualizações só funcionam na aplicação instalado ou portátil (esta é uma build de desenvolvimento).
settings-checking-for-updates = A verificar atualizações…
settings-up-to-date = Tu está na versão mais recente ({ $version }).
settings-update-downloading = A transferir { $version }… { $percent }%
settings-update-ready = A versão { $version } está pronta. Instala quando fechar o Aeri.
settings-update-available = A versão { $version } saiu. { $step }
settings-update-failed = Não foi possível verificar atualizações: { $error }
settings-update-rate-limited = { $minutes ->
    [one] O GitHub está a limitar as verificações de atualização da sua rede. Tente outra vez em { $minutes } minuto.
   *[other] O GitHub está a limitar as verificações de atualização da sua rede. Tente outra vez em { $minutes } minutos.
}
settings-version = Versão { $version }.
settings-automatic-updates-desc-packaged = Verificar novas versões e avisar quando uma sair.
settings-automatic-updates-desc = Transferir novas versões em segundo plano e instalá-las ao fechar a aplicação.
settings-automatic-updates = Atualizações automáticas
settings-update-channel = Canal de atualização
settings-nightly = Nightly
settings-stable = Estável
settings-status = Status
settings-restart-to-update = Reiniciar para atualizar
settings-download = Transferir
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
settings-copy-version-tip = Faça duplo clique para copiar a versão
settings-version-copied = Versão copiada
settings-log-files = Ficheiros de registo
settings-log-files-desc = O aeri.log desta execução e o aeri.prev.log da execução anterior, para anexar a um relatório de erro.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou e Better Lyrics TTML
settings-about-themes-credit = Feitos pela comunidade, muitos adaptados da loja de temas Better Lyrics; cada cartão credita os seus criadores
settings-background = Fundo
settings-about-background-credit = Um port de Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Fontes e ícones
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] { $shown } transferência e a contar
   *[other] { $shown } transferências e a contar
}
settings-counting-downloads = A contar transferências…
settings-sing-desc = Transferência do Cantar: { $size }
settings-sing-none = Não transferido
settings-sing-remove = Remover
settings-sing-removed = Transferência do Cantar removida
settings-sing-remove-failed = Não foi possível remover toda a transferência do Cantar: { $error }
