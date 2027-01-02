### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Resumo

## The page.

recap-7-days = 7 dias
recap-30-days = 30 dias
recap-this-year = Este ano
recap-all-time = Todo o período
recap-this-account = Esta conta
recap-this-computer = Todos neste PC
recap-play-story = Reproduzir a história
recap-share-card = Cartão de partilha
recap-error = Não foi possível ler o histórico de reprodução
recap-history-updating = O histórico de audição está a ser atualizado. Tente novamente dentro de momentos.
recap-empty = Ainda não reproduziu nada neste período
recap-empty-all = Ainda não reproduziu nada
recap-empty-desc = O seu Resumo preenche-se à medida que ouve neste computador. Uma música de 30 segundos ou mais conta como reprodução depois de ouvir metade ou 4 minutos.
recap-empty-go = Encontre algo para ouvir

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 minuto
       *[other] { $n } minutos
    }
recap-led-by = de música, liderados por { $artist }.
recap-of-music = de música.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Voltou a ouvir { $song } { $plays ->
        [one] uma vez
       *[other] { $shown } vezes
    }.
recap-a-day = { $time } por dia
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } mais do que { $period ->
        [week] nos 7 dias anteriores
        [month] nos 30 dias anteriores
       *[year] nesta altura do ano passado
    }
recap-less-than =
    { $share } menos do que { $period ->
        [week] nos 7 dias anteriores
        [month] nos 30 dias anteriores
       *[year] nesta altura do ano passado
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    cerca de { $times ->
        [2] duas vezes
       *[other] { $times } vezes
    } mais do que { $period ->
        [week] nos 7 dias anteriores
        [month] nos 30 dias anteriores
       *[year] nesta altura do ano passado
    }
recap-same-as =
    aproximadamente o mesmo que { $period ->
        [week] nos 7 dias anteriores
        [month] nos 30 dias anteriores
       *[year] nesta altura do ano passado
    }
recap-active-days =
    música em { $active } de { $days ->
        [one] 1 dia
       *[other] { $days } dias
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Dia a dia
recap-by-week = Semana a semana
recap-by-month = Mês a mês
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Sobretudo { $name }
recap-nothing = Nada reproduzido
recap-heard-through = Nunca saltadas
recap-heard-through-note = Reproduzida { $plays } vezes ou mais, sempre até ao fim
recap-when = Quando ouve
recap-peak-hours = Horas de pico
recap-biggest-day = Maior dia
recap-longest-streak = Maior sequência
recap-longest-streak-tip =
    Dias seguidos com algo reproduzido. Agora: { $n ->
        [one] 1 dia
       *[other] { $n } dias
    }
recap-finish-rate = Ouvidas até ao fim
recap-finish-rate-tip = Reproduções que chegaram ao fim da música
recap-skip-rate = Saltadas
recap-skip-rate-tip = Reproduções que passou à frente nos primeiros 30 segundos
recap-started-from = Mais iniciadas em
recap-monday = Segunda-feira
recap-tuesday = Terça-feira
recap-wednesday = Quarta-feira
recap-thursday = Quinta-feira
recap-friday = Sexta-feira
recap-saturday = Sábado
recap-sunday = Domingo
recap-mon = Seg
recap-tue = Ter
recap-wed = Qua
recap-thu = Qui
recap-fri = Sex
recap-sat = Sáb
recap-sun = Dom
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 música
       *[other] { $shown } músicas
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } min
recap-hours-minutes-short = { $h } h { $m } min
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1 reprodução
       *[other] { $shown } reproduções
    }
recap-days =
    { $n ->
        [one] 1 dia
       *[other] { $n } dias
    }
recap-month-1 = Jan
recap-month-2 = Fev
recap-month-3 = Mar
recap-month-4 = Abr
recap-month-5 = Mai
recap-month-6 = Jun
recap-month-7 = Jul
recap-month-8 = Ago
recap-month-9 = Set
recap-month-10 = Out
recap-month-11 = Nov
recap-month-12 = Dez
recap-date = { $day } de { $month }
recap-date-year = { $day } de { $month } de { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
        [12] 00:00
        [10] 10:00
        [11] 11:00
       *[other] 0{ $h }:00
    }
recap-hour-pm = { $h ->
        [1] 13:00
        [2] 14:00
        [3] 15:00
        [4] 16:00
        [5] 17:00
        [6] 18:00
        [7] 19:00
        [8] 20:00
        [9] 21:00
        [10] 22:00
        [11] 23:00
       *[other] { $h }:00
    }
recap-period-week = Últimos 7 dias
recap-period-month = Últimos 30 dias
recap-period-all = Todo o período
recap-source-album = Álbuns
recap-source-playlist = Listas de reprodução
recap-source-artist = Artistas
recap-source-queue = Fila
recap-source-history = Histórico
recap-source-downloads = Transferências
recap-source-uploads = Uploads
recap-source-other = Outros locais

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Aspeto
recap-format-discord = Discord
recap-format-cassette = Cassete
recap-format-poster = Festival
recap-format-mosaic = Mapa de capas
recap-format-fingerprint = Disco
recap-look-cover = Da capa
recap-look-paper = Papel quente
recap-look-obsidian = Obsidiana mono
recap-look-emerald = Esmeralda profunda
recap-card-hours =
    { $hours ->
        [one] 1 hora
       *[other] { $shown } horas
    }
recap-card-hours-short = { $hours }h
recap-card-side-a = Lado A
recap-card-side-b = Lado B
recap-card-heard-in = { $time } ouvidos · { $period }
recap-card-blank-tape = Ainda não há nada nesta cassete
recap-top-artists = Artistas mais ouvidos
recap-top-songs = Músicas mais ouvidas
recap-card-led-by = liderado por { $artist }
recap-card-record = Um sulco para cada dia da semana, mais grosso onde ouviu mais
recap-card-loudest = Mais alto às { $hour }
recap-hours-unit =
    { $n ->
        [one] hora
       *[other] horas
    }
recap-minutes-unit =
    { $n ->
        [one] minuto
       *[other] minutos
    }
recap-card-heard-to-end = das reproduções ouvidas até ao fim

## The story.

recap-slide-time = O seu tempo
recap-slide-artist = O seu artista n.º 1
recap-slide-rhythm = O seu ritmo
recap-slide-top = O seu top cinco
recap-story-time-kicker =
    { $period ->
        [week] Nos últimos 7 dias ouviu
        [month] Nos últimos 30 dias ouviu
        [year] Em { $year } ouviu durante
       *[all] Até agora ouviu durante
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] hora
       *[other] horas
    } e { $m ->
        [one] 1 minuto
       *[other] { $m } minutos
    }
recap-story-time-line =
    São { $daily } por dia, com música em { $active } de { $days ->
        [one] 1 dia
       *[other] { $days } dias
    }.
recap-story-no-artist = Ainda nenhum artista se destacou. Continue a ouvir.
recap-story-artist-share =
    Isto representa { $share } de tudo o que ouviu { $period ->
        [week] nos últimos 7 dias
        [month] nos últimos 30 dias
        [year] em { $year }
       *[all] até agora
    }.
recap-story-top-song =
    Sobretudo { $title }: { $plays ->
        [one] 1 reprodução
       *[other] { $plays } reproduções
    }
recap-story-stride = Ouve mais alto às
recap-story-no-rhythm = O seu ritmo aparece assim que ouvir um pouco mais.
recap-story-late = tarde na noite, das 22:00 às 4:00
recap-story-daytime = durante o dia, das 8:00 às 18:00
recap-story-in-full =
    { $period ->
        [week] Os seus últimos 7 dias completos
        [month] Os seus últimos 30 dias completos
        [year] O seu ano de { $year } completo
       *[all] Todo o seu histórico
    }
recap-story-with-2 = Liderado por { $a } e { $b }.
recap-story-with-3 = Liderado por { $a }, { $b } e { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Diapositivo anterior
recap-story-next = Diapositivo seguinte
recap-story-close = Fechar
recap-save-slide = Guardar diapositivo como PNG

## Saving pictures.

recap-copy-png = Copiar PNG
recap-save-png = Guardar PNG
recap-save-as = Guardar como…
recap-save-note = Guardar PNG coloca a imagem na pasta Imagens.
recap-saving = A guardar…
recap-making = A criar a imagem…
recap-copied = Imagem copiada
recap-saved = Guardado como { $name }
recap-save-failed = Não foi possível guardar a imagem: { $error }
recap-no-pictures-folder = não existe a pasta Imagens
