### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Показать оставшееся время
player-time-show-length = { $time }. Показать длительность трека
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Ненормативная лексика
player-live = ЭФИР

# From the interface-wide catalog (#228).
player-full-screen = Полноэкранный режим
player-exit-full-screen = Выйти из полноэкранного режима
player-pip = Картинка в картинке
player-with-shortcut = { $action } ({ $key })
player-fit-video = Вписать в экран
player-fill-video = Заполнить экран
player-comments = Комментарии
player-likes = Отметки «Нравится» · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Чаще всего переслушивают
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Чаще всего переслушивают · { $time }
player-related = Похожие
player-loading-related = Загрузка похожих…
player-no-related = Нет похожих треков для этой песни
player-related-load-failed = Не удалось загрузить похожую музыку
player-no-lyrics = Для этого трека нет текста
player-video-lyrics = Текст синхронизирован с аудио. Переключитесь на «Трек».
player-loading-lyrics = Загрузка текста…
player-resume-autoscroll = Возобновить автопрокрутку
player-lyrics-unsynced = Этот текст не синхронизирован
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Копировать строку
player-copy-lyrics = Копировать текст
player-lyric-line-copied = Строка скопирована
player-lyrics-copied = Текст скопирован
player-sync-syllable = Синхронизация по слогам
player-sync-word = Синхронизация по словам
player-sync-line = Синхронизация по строкам
player-sync-none = Без синхронизации
player-lyrics-source = Источник текста
player-only-lyrics-source = Источник текста · найден только один
player-lyrics-source-name = Источник текста: { $name }
player-lyrics-original-retimed = Синхронизировано с оригиналом
player-lyrics-from-unison = Текст от Unison
player-lyrics-submitted-by = от { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Автор текста: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Авторы текста: { $names } и { $last }
player-timing = Синхронизация
player-lyrics-later = Текст позже (+0,1 с)
player-lyrics-earlier = Текст раньше (−0,1 с)
player-timing-reset = Сдвиг текста этого трека. Двойной щелчок сбрасывает его.
player-translation-language = Перевод · { $language }
player-nothing-playing = Ничего не играет
player-full-window = Полное окно
player-more = Больше
player-less = Меньше
player-volume-level = Громкость { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } полутон
    [few] { $pitch } полутона
    [many] { $pitch } полутонов
   *[other] { $pitch } полутона
}
player-reverb-amount = Реверберация { $percent }%
player-bass-amount = Басы +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Сохранено для этого трека
player-remember-song = Запомнить для этого трека
player-playing-playlist = Из плейлиста
player-playing-album = Из альбома
player-playing-artist = Со страницы исполнителя
player-playing-podcast = Из подкаста
player-playing-library = Из медиатеки
player-playing-search = Из поиска
player-playing-radio = Играет из радио
player-playing-from = Играет из
player-reshuffle = Перемешать снова
player-shuffle-on = Включить перемешивание
player-shuffle-off = Выключить перемешивание
player-repeat-off = Выключить повтор
player-repeat-all = Повторять всё
player-repeat-one = Повторять этот трек
player-hide-queue = Скрыть очередь
player-show-queue = Показать очередь
player-play-item = Воспроизвести «{ $title }»
player-pause-item = Поставить «{ $title }» на паузу
player-next-song = Следующий трек
player-previous-song = Предыдущий трек
player-added-by = Добавил(а) { $name }
player-play-next = Играть следующим
player-start-radio = Включить радио
player-go-to-album = К альбому
player-go-to-artist = К исполнителю
player-sleep-timer = Таймер сна
player-sleep-off = Выкл.
player-sleep-minutes = { $minutes } мин
player-sleep-song-end = Конец трека
player-search-lyrics = Поиск текста…
player-reset-lyrics = Вернуть автоматический текст
np-look-theme = Обложка
np-look-record = Пластинка
np-look-poster = Постер
np-look-words = Только текст
np-look-previous = Предыдущий вид
np-look-next = Следующий вид
# Sing: turns the singer down so you can sing along
sing = Петь
sing-tip = Подпевайте: приглушите вокал
sing-unavailable = «Петь» недоступно для подкастов, прямых трансляций и треков без известной длительности
sing-intro = «Петь» приглушает вокал, чтобы вы могли подпевать любому треку.
sing-download = Нужна однократная загрузка размером { $size }.
sing-local = Работает на этом компьютере: ничего никуда не отправляется.
sing-off-idle = Пока выключено, ничего не запускается.
sing-install = Скачать
sing-downloading = Скачивание { $done } из { $total }
sing-cancel = Отмена
sing-install-failed = Загрузка не завершилась: { $error }
sing-damaged = Часть файлов «Петь» повреждена. Скачайте их снова, чтобы восстановить.
sing-turn-on = Включить
sing-turn-off = Выключить
sing-reset = Сбросить
sing-vocals = Вокал
sing-preparing = Подготовка вокала…
sing-full = Полный вокал: ничего не запущено.
sing-failed = «Петь» остановилось: { $error }
sing-out-of-step = Вокал не совпал с этим треком, поэтому он играет как есть.
sing-jam = Это слышите только вы, остальные в сеансе — нет.
sing-model = Какой вокал
sing-model-all = Весь вокал
sing-model-lead = Только основной вокал
sing-model-all-desc = Убирает все голоса, включая бэк-вокал.
sing-model-lead-desc = Оставляет бэк-вокал и гармонии. Удвоенный или наложенный основной голос может остаться.
