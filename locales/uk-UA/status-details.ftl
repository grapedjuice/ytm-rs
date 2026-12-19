### App interface.

status-upload-complete = Завантажено: { $count }. Обробка в YouTube Music може тривати хвилину.
status-upload-failed = Не вдалося завантажити: { $details }
status-upload-partial = Завантажено: { $count }. Помилки: { $details }
status-upload-duplicate = { $name } (уже є у ваших завантаженнях)
status-waiting-transfer = Очікування завершення перенесення вподобаних треків…
status-liking-progress = Додавання вподобайок: { $done } з { $total }…
status-unliking-progress = Зняття вподобайок: { $done } з { $total }…
status-playlist-created = Список створено
status-new-playlist-tracks = Додано до нового списку: { $count }
status-playlist-added = Додано до списку
status-playlist-updated = Список оновлено
status-picture-unreadable = Не вдалося прочитати це зображення. Спробуйте JPEG, PNG або WebP.
status-playlist-sorted = Список відсортовано
status-playlist-sort-failed = Не вдалося відсортувати список
status-playlist-move-failed = YouTube Music не прийняв переміщення
status-library-saved = Збережено в бібліотеці
status-library-removed = Вилучено з бібліотеки
status-unsubscribed = Підписку скасовано
status-subscribe-failed = Не вдалося підписатися
status-unsubscribe-failed = Не вдалося скасувати підписку
status-like-success = Додано вподобайок: { $count }
status-like-refused = YouTube Music не прийняв зміну. Спробуйте пізніше.
status-refused-count = Відхилено YouTube Music: { $count }
status-removed-liked = Вилучено з уподобаних
status-download-batch = Завантаження треків: { $count }
status-download-collection = Завантаження з «{ $title }»: { $count }
status-download-stopped = Завантаження{ $name } зупинено. Збережено: { $songs }
status-download-already = Уже завантажено
status-download-name-already = «{ $title }» уже завантажено
status-download-done = Завантажено{ $name }: { $songs }
status-download-already-count = Уже було: { $count }
status-download-fail-count = Не вдалося завантажити: { $count } ({ $details })
status-play-premium = Для «{ $title }» потрібен YouTube Music Premium
status-play-sign-in = Увійдіть, щоб відтворити «{ $title }»
status-age-restricted = діє вікове обмеження
status-songs = { $count ->
    [one] { $count } трек
    [few] { $count } треки
    [many] { $count } треків
   *[other] { $count } треку
}
status-episodes = { $count ->
    [one] { $count } випуск
    [few] { $count } випуски
    [many] { $count } випусків
   *[other] { $count } випуску
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } відтворення
    [few] { $shown } відтворення
    [many] { $shown } відтворень
   *[other] { $shown } відтворення
}
status-subscribers = { $count ->
    [one] { $shown } підписник
    [few] { $shown } підписники
    [many] { $shown } підписників
   *[other] { $shown } підписника
}
status-download-quoted-title = «{ $title }»
discord-view-artist = До виконавця
discord-view-album = До альбому
status-kept-downloaded = Залишати завантаженим: треки, додані до цього списку, теж завантажуються
status-not-kept-downloaded = Більше не залишається завантаженим. Уже завантажені треки лишаються
status-resumed-at = Продовжуємо з місця, де ви зупинились, з { $time }
status-downloads-moved = Музика тепер у папці Aeri
status-downloads-moved-but = { $count ->
    [one] Не вдалося перемістити { $count } файл: він залишився в старій папці
    [few] Не вдалося перемістити { $count } файли: вони залишилися в старій папці
    [many] Не вдалося перемістити { $count } файлів: вони залишилися в старій папці
   *[other] Не вдалося перемістити { $count } файлу: вони залишилися в старій папці
}
status-downloads-not-moved = Не вдалося перемістити музику. Вона залишилася в старій папці.
