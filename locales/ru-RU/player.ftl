### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Показать оставшееся время
player-time-show-length = { $time }. Показать длительность трека
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Ненормативная лексика

# From the interface-wide catalog (#228).
player-full-screen = Полноэкранный режим
player-exit-full-screen = Выйти из полноэкранного режима
player-pip = Картинка в картинке
player-with-shortcut = { $action } ({ $key })
player-fit-video = Вписать в экран
player-fill-video = Заполнить экран
player-comments = Комментарии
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
player-playing-playlist = Из плейлиста
player-playing-album = Из альбома
player-playing-artist = Со страницы исполнителя
player-playing-podcast = Из подкаста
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
