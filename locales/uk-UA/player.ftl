### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Показати час, що лишився
player-time-show-length = { $time }. Показати тривалість треку
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Ненормативна лексика

# From the interface-wide catalog (#228).
player-full-screen = Повноекранний режим
player-exit-full-screen = Вийти з повноекранного режиму
player-pip = Картинка в картинці
player-with-shortcut = { $action } ({ $key })
player-fit-video = Вписати в екран
player-fill-video = Заповнити екран
player-comments = Коментарі
player-related = Схожі
player-loading-related = Завантаження схожих…
player-no-related = Немає схожих для цього треку
player-related-load-failed = Не вдалося завантажити схожу музику
player-no-lyrics = Для цього треку немає тексту
player-video-lyrics = Текст синхронізовано з аудіо. Перемкніться на «Трек».
player-loading-lyrics = Завантаження тексту…
player-resume-autoscroll = Відновити автопрокручування
player-lyrics-unsynced = Цей текст не синхронізовано
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Копіювати рядок
player-copy-lyrics = Копіювати текст
player-lyric-line-copied = Рядок скопійовано
player-lyrics-copied = Текст скопійовано
player-sync-syllable = Синхронізація за складами
player-sync-word = Синхронізація за словами
player-sync-line = Синхронізація за рядками
player-sync-none = Без синхронізації
player-lyrics-source = Джерело тексту
player-only-lyrics-source = Джерело тексту · знайдено лише одне
player-lyrics-source-name = Джерело тексту: { $name }
player-lyrics-original-retimed = Синхронізовано з оригіналом
player-lyrics-from-unison = Текст від Unison
player-lyrics-submitted-by = від { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Автор тексту: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Автори тексту: { $names } і { $last }
player-timing = Синхронізація
player-lyrics-later = Текст пізніше (+0,1 с)
player-lyrics-earlier = Текст раніше (−0,1 с)
player-timing-reset = Зсув тексту цього треку. Подвійне клацання скидає його.
player-translation-language = Переклад · { $language }
player-nothing-playing = Нічого не грає
player-full-window = Повне вікно
player-more = Більше
player-less = Менше
player-volume-level = Гучність { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } півтон
    [few] { $pitch } півтони
    [many] { $pitch } півтонів
   *[other] { $pitch } півтону
}
player-reverb-amount = Реверберація { $percent }%
player-playing-playlist = Зі списку відтворення
player-playing-album = З альбому
player-playing-artist = Зі сторінки виконавця
player-playing-podcast = З подкасту
player-shuffle-on = Увімкнути перемішування
player-shuffle-off = Вимкнути перемішування
player-repeat-off = Вимкнути повтор
player-repeat-all = Повторювати все
player-repeat-one = Повторювати цей трек
player-hide-queue = Приховати чергу
player-show-queue = Показати чергу
player-play-item = Відтворити «{ $title }»
player-pause-item = Призупинити «{ $title }»
player-next-song = Наступний трек
player-previous-song = Попередній трек
player-added-by = Додав(-ла) { $name }
player-play-next = Відтворити наступним
player-start-radio = Увімкнути радіо
player-go-to-album = До альбому
player-go-to-artist = До виконавця
player-sleep-timer = Таймер сну
player-sleep-off = Вимк.
player-sleep-minutes = { $minutes } хв
player-sleep-song-end = Кінець треку
