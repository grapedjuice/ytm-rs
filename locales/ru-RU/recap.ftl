### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Итоги

## The page.

recap-7-days = 7 дней
recap-30-days = 30 дней
recap-this-year = Этот год
recap-all-time = За всё время
recap-this-account = Этот аккаунт
recap-this-computer = Все на этом ПК
recap-play-story = Смотреть историю
recap-share-card = Карточка для публикации
recap-error = Не удалось прочитать историю прослушивания
recap-history-updating = История прослушиваний обновляется. Попробуйте снова через мгновение.
recap-empty = За этот период ещё ничего не слушали
recap-empty-all = Ещё ничего не слушали
recap-empty-desc = Ваши Итоги заполняются по мере прослушивания на этом компьютере. Трек длительностью от 30 секунд засчитывается, когда вы прослушали половину или 4 минуты.
recap-empty-go = Найти что послушать

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] { $n } минута
        [few] { $n } минуты
        [many] { $n } минут
       *[other] { $n } минуты
    }
recap-led-by = музыки, во главе с { $artist }.
recap-of-music = музыки.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Вы возвращались к треку { $song } { $plays ->
        [1] один раз
        [one] { $shown } раз
        [few] { $shown } раза
        [many] { $shown } раз
       *[other] { $shown } раза
    }.
recap-a-day = { $time } в день
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    на { $share } больше, чем { $period ->
        [week] за предыдущие 7 дней
        [month] за предыдущие 30 дней
       *[year] в это же время в прошлом году
    }
recap-less-than =
    на { $share } меньше, чем { $period ->
        [week] за предыдущие 7 дней
        [month] за предыдущие 30 дней
       *[year] в это же время в прошлом году
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    примерно в { $times ->
        [2] два раза
       *[other] { $times } раза
    } больше, чем { $period ->
        [week] за предыдущие 7 дней
        [month] за предыдущие 30 дней
       *[year] в это же время в прошлом году
    }
recap-same-as =
    примерно столько же, сколько { $period ->
        [week] за предыдущие 7 дней
        [month] за предыдущие 30 дней
       *[year] в это же время в прошлом году
    }
recap-active-days =
    музыка в { $active } из { $days ->
        [one] { $days } дня
        [few] { $days } дней
        [many] { $days } дней
       *[other] { $days } дней
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = По дням
recap-by-week = По неделям
recap-by-month = По месяцам
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = В основном { $name }
recap-nothing = Ничего не слушали
recap-heard-through = Ни разу не пропущены
recap-heard-through-note = Прослушано { $plays } раз или больше, каждый раз до конца
recap-when = Когда вы слушаете
recap-peak-hours = Пиковые часы
recap-biggest-day = Самый активный день
recap-longest-streak = Самая длинная серия
recap-longest-streak-tip =
    Дни подряд хотя бы с одним прослушиванием. Сейчас: { $n ->
        [one] { $n } день
        [few] { $n } дня
        [many] { $n } дней
       *[other] { $n } дня
    }
recap-finish-rate = Дослушано до конца
recap-finish-rate-tip = Прослушивания, дошедшие до конца трека
recap-skip-rate = Пропущено
recap-skip-rate-tip = Прослушивания, переключённые в первые 30 секунд
recap-started-from = Чаще всего запускали из
recap-monday = Понедельник
recap-tuesday = Вторник
recap-wednesday = Среда
recap-thursday = Четверг
recap-friday = Пятница
recap-saturday = Суббота
recap-sunday = Воскресенье
recap-mon = Пн
recap-tue = Вт
recap-wed = Ср
recap-thu = Чт
recap-fri = Пт
recap-sat = Сб
recap-sun = Вс
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] { $shown } трек
        [few] { $shown } трека
        [many] { $shown } треков
       *[other] { $shown } трека
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } мин
recap-hours-minutes-short = { $h } ч { $m } мин
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] { $shown } прослушивание
        [few] { $shown } прослушивания
        [many] { $shown } прослушиваний
       *[other] { $shown } прослушивания
    }
recap-days =
    { $n ->
        [one] { $n } день
        [few] { $n } дня
        [many] { $n } дней
       *[other] { $n } дня
    }
recap-month-1 = Янв
recap-month-2 = Фев
recap-month-3 = Мар
recap-month-4 = Апр
recap-month-5 = Май
recap-month-6 = Июн
recap-month-7 = Июл
recap-month-8 = Авг
recap-month-9 = Сен
recap-month-10 = Окт
recap-month-11 = Ноя
recap-month-12 = Дек
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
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
recap-period-week = Последние 7 дней
recap-period-month = Последние 30 дней
recap-period-all = За всё время
recap-source-album = Альбомы
recap-source-playlist = Плейлисты
recap-source-artist = Исполнители
recap-source-queue = Очередь
recap-source-history = История
recap-source-downloads = Загрузки
recap-source-uploads = Загруженное
recap-source-other = Другое

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Оформление
recap-format-discord = Discord
recap-format-cassette = Кассета
recap-format-poster = Фестиваль
recap-format-mosaic = Карта обложек
recap-format-fingerprint = Пластинка
recap-look-cover = С обложки
recap-look-paper = Тёплая бумага
recap-look-obsidian = Обсидиан моно
recap-look-emerald = Глубокий изумруд
recap-card-hours =
    { $hours ->
        [one] { $shown } час
        [few] { $shown } часа
        [many] { $shown } часов
       *[other] { $shown } часа
    }
recap-card-hours-short = { $hours } ч
recap-card-side-a = Сторона A
recap-card-side-b = Сторона B
recap-card-heard-in = Прослушано { $time } · { $period }
recap-card-blank-tape = На этой кассете пока ничего нет
recap-top-artists = Топ исполнителей
recap-top-songs = Топ треков
recap-card-led-by = во главе с { $artist }
recap-card-record = Дорожка на каждый день недели — тем толще, чем больше вы слушали
recap-card-loudest = Громче всего в { $hour }
recap-hours-unit =
    { $n ->
        [one] час
        [few] часа
        [many] часов
       *[other] часа
    }
recap-minutes-unit =
    { $n ->
        [one] минута
        [few] минуты
        [many] минут
       *[other] минуты
    }
recap-card-heard-to-end = прослушиваний до конца

## The story.

recap-slide-time = Ваше время
recap-slide-artist = Ваш исполнитель № 1
recap-slide-rhythm = Ваш ритм
recap-slide-top = Ваша пятёрка лидеров
recap-story-time-kicker =
    { $period ->
        [week] За последние 7 дней вы прослушали
        [month] За последние 30 дней вы прослушали
        [year] В { $year } году вы слушали музыку
       *[all] На данный момент вы слушали музыку
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] час
        [few] часа
        [many] часов
       *[other] часа
    } и { $m ->
        [one] { $m } минуту
        [few] { $m } минуты
        [many] { $m } минут
       *[other] { $m } минуты
    }
recap-story-time-line =
    Это { $daily } в день, с музыкой в { $active } из { $days ->
        [one] { $days } дня
        [few] { $days } дней
        [many] { $days } дней
       *[other] { $days } дней
    }.
recap-story-no-artist = Ни один исполнитель пока не выделился. Продолжайте слушать.
recap-story-artist-share =
    Это { $share } от всего, что вы слушали { $period ->
        [week] за последние 7 дней
        [month] за последние 30 дней
        [year] в { $year } году
       *[all] на данный момент
    }.
recap-story-top-song =
    Чаще всего { $title }: { $plays ->
        [one] { $plays } прослушивание
        [few] { $plays } прослушивания
        [many] { $plays } прослушиваний
       *[other] { $plays } прослушивания
    }
recap-story-stride = Пик вашего прослушивания — в
recap-story-no-rhythm = Ваш ритм проявится, когда вы послушаете чуть больше.
recap-story-late = поздно ночью, с 22:00 до 4:00
recap-story-daytime = днём, с 8:00 до 18:00
recap-story-in-full =
    { $period ->
        [week] Ваши последние 7 дней полностью
        [month] Ваши последние 30 дней полностью
        [year] Ваш { $year } год полностью
       *[all] Ваша история прослушивания полностью
    }
recap-story-with-2 = Во главе — { $a } и { $b }.
recap-story-with-3 = Во главе — { $a }, { $b } и { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Предыдущий слайд
recap-story-next = Следующий слайд
recap-story-close = Закрыть
recap-save-slide = Сохранить слайд как PNG

## Saving pictures.

recap-copy-png = Копировать PNG
recap-save-png = Сохранить PNG
recap-save-as = Сохранить как…
recap-save-note = «Сохранить PNG» помещает картинку в папку «Изображения».
recap-saving = Сохранение…
recap-making = Создание картинки…
recap-copied = Картинка скопирована
recap-saved = Сохранено: { $name }
recap-save-failed = Не удалось сохранить картинку: { $error }
recap-no-pictures-folder = папка «Изображения» не найдена
