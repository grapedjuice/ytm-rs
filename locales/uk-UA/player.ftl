### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Показати час, що лишився
player-time-show-length = { $time }. Показати тривалість треку
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Ненормативна лексика
player-live = НАЖИВО

# From the interface-wide catalog (#228).
player-full-screen = Повноекранний режим
player-exit-full-screen = Вийти з повноекранного режиму
player-pip = Картинка в картинці
player-with-shortcut = { $action } ({ $key })
player-fit-video = Вписати в екран
player-fill-video = Заповнити екран
player-comments = Коментарі
player-likes = Вподобання · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Найчастіше переслуховують
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Найчастіше переслуховують · { $time }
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
player-bass-amount = Бас +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Прискорено
player-sound-saved = Збережено для цього треку
player-remember-song = Запам’ятати для цього треку
player-playing-playlist = Зі списку відтворення
player-playing-album = З альбому
player-playing-artist = Зі сторінки виконавця
player-playing-podcast = З подкасту
player-playing-library = Відтворення з медіатеки
player-playing-search = Відтворення з пошуку
player-playing-radio = Грає з радіо
player-playing-from = Грає з
player-reshuffle = Перемішати знову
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
player-search-lyrics = Пошук тексту…
player-reset-lyrics = Повернути автоматичний текст
np-look-theme = Обкладинка
np-look-record = Платівка
np-look-poster = Постер
np-look-words = Лише текст
np-look-previous = Попередній вигляд
np-look-next = Наступний вигляд
# Sing: turns the singer down so you can sing along
sing = Співати
sing-tip = Підспівуйте: приглушіть вокал
sing-unavailable = «Співати» недоступне для подкастів, прямих трансляцій і треків без відомої тривалості
sing-intro = «Співати» приглушує вокал, щоб ви могли підспівувати будь-якому треку.
sing-download = Потрібне одноразове завантаження розміром { $size }.
sing-local = Працює на цьому комп’ютері: нічого нікуди не надсилається.
sing-off-idle = Поки вимкнено, нічого не запускається.
sing-install = Завантажити
sing-downloading = Завантаження { $done } з { $total }
sing-cancel = Скасувати
sing-install-failed = Завантаження не завершилося: { $error }
sing-damaged = Частину файлів «Співати» пошкоджено. Завантажте їх знову, щоб відновити.
sing-turn-on = Увімкнути
sing-turn-off = Вимкнути
sing-reset = Скинути
sing-vocals = Вокал
sing-preparing = Підготовка вокалу…
sing-full = Повний вокал: нічого не запущено.
sing-failed = «Співати» зупинилося: { $error }
sing-out-of-step = Вокал не збігся з цим треком, тож він грає як є.
sing-jam = Це чуєте лише ви, інші в сеансі — ні.
sing-model = Який вокал
sing-model-all = Увесь вокал
sing-model-lead = Лише основний вокал
sing-model-all-desc = Прибирає всі голоси, зокрема бек-вокал.
sing-model-lead-desc = Лишає бек-вокал і гармонії. Подвоєний або накладений основний голос може лишитися.
