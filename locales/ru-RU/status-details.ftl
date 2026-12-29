### App interface.

status-upload-complete = Загружено: { $count }. Обработка в YouTube Music может занять минуту.
status-upload-failed = Не удалось загрузить: { $details }
status-upload-partial = Загружено: { $count }. Ошибки: { $details }
status-upload-duplicate = { $name } (уже есть в ваших загрузках)
status-waiting-transfer = Ожидание, пока перенос закончит добавление понравившихся…
status-liking-progress = Добавление лайков: { $done } из { $total }…
status-unliking-progress = Снятие лайков: { $done } из { $total }…
status-playlist-created = Плейлист создан
status-new-playlist-tracks = Добавлено в новый плейлист: { $count }
status-playlist-added = Добавлено в плейлист
status-added-playlists = { $count ->
    [one] Добавлено в плейлист
    [few] Добавлено в { $count } плейлиста
    [many] Добавлено в { $count } плейлистов
   *[other] Добавлено в { $count } плейлиста
    }
status-removed-playlists = { $count ->
    [one] Удалено из плейлиста
    [few] Удалено из { $count } плейлистов
    [many] Удалено из { $count } плейлистов
   *[other] Удалено из { $count } плейлиста
    }
status-saved-to = Сохранено в «{ $playlist }»
status-playlist-updated = Плейлист обновлён
status-playlists-updated = Плейлисты обновлены
status-picture-unreadable = Не удалось прочитать изображение. Попробуйте JPEG, PNG или WebP.
status-playlist-sorted = Плейлист отсортирован
status-playlist-sort-failed = Не удалось отсортировать плейлист
status-playlist-move-failed = YouTube Music не принял перемещение
status-library-saved = Сохранено в медиатеке
status-library-removed = Удалено из медиатеки
status-speed-dial-pinned = Закреплено в «Послушать снова»
status-speed-dial-unpinned = Откреплено из «Послушать снова»
status-not-interested = Удалено с главной
status-artist-hidden = Исполнитель { $name } скрыт. Вернуть его можно в Настройки › Контент и рейтинги.
status-hidden-from-sidebar = Скрыто с боковой панели. Показать снова можно из меню в Медиатека › Плейлисты.
status-unsubscribed = Подписка отменена
status-subscribe-failed = Не удалось подписаться
status-unsubscribe-failed = Не удалось отписаться
status-like-success = Поставлено лайков: { $count }
status-like-refused = YouTube Music не принял изменение. Повторите попытку позже.
status-refused-count = Отклонено YouTube Music: { $count }
status-removed-liked = Убрано из понравившихся
status-download-batch = Скачивание треков: { $count }
status-download-collection = Скачивание из «{ $title }»: { $count }
status-download-stopped = Скачивание{ $name } остановлено. Сохранено: { $songs }
status-download-already = Уже скачано
status-download-name-already = «{ $title }» уже скачано
status-download-done = Скачано{ $name }: { $songs }
status-download-already-count = Уже было: { $count }
status-download-fail-count = Не удалось скачать: { $count } ({ $details })
status-play-premium = Для «{ $title }» нужен YouTube Music Premium
status-play-sign-in = Войдите, чтобы воспроизвести «{ $title }»
status-age-restricted = действует ограничение по возрасту
status-upload-premium = для загруженных треков в этом приложении пока нужен YouTube Music Premium
status-songs = { $count ->
    [one] { $count } трек
    [few] { $count } трека
    [many] { $count } треков
   *[other] { $count } трека
}
status-episodes = { $count ->
    [one] { $count } выпуск
    [few] { $count } выпуска
    [many] { $count } выпусков
   *[other] { $count } выпуска
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } прослушивание
    [few] { $shown } прослушивания
    [many] { $shown } прослушиваний
   *[other] { $shown } прослушивания
}
status-subscribers = { $count ->
    [one] { $shown } подписчик
    [few] { $shown } подписчика
    [many] { $shown } подписчиков
   *[other] { $shown } подписчика
}
status-monthly-audience = { $count ->
    [one] { $shown } слушатель в месяц
    [few] { $shown } слушателя в месяц
    [many] { $shown } слушателей в месяц
   *[other] { $shown } слушателя в месяц
    }
status-download-quoted-title = «{ $title }»
discord-view-artist = К исполнителю
discord-view-album = К альбому
status-kept-downloaded = Оставлять скачанным: треки, добавленные в этот плейлист, тоже скачиваются
status-not-kept-downloaded = Больше не оставляется скачанным. Уже скачанные треки остаются
status-kept-cleaned-up = { $count ->
    [one] Удалён 1 трек, который ушёл из сохранённого плейлиста
    [few] Удалены { $count } трека, которые ушли из сохранённых плейлистов
    [many] Удалено { $count } треков, которые ушли из сохранённых плейлистов
   *[other] Удалено { $count } трека, которые ушли из сохранённых плейлистов
    }
status-resumed-at = Продолжаем с места, где вы остановились, с { $time }
status-settings-exported = Настройки экспортированы
status-settings-export-failed = Не удалось экспортировать настройки: { $error }
status-settings-imported = Настройки импортированы. Перезапуск…
status-settings-not-a-settings-file = Это не файл настроек этого приложения или он повреждён. Ничего не изменено.
status-settings-from-newer-app = Эти настройки из более новой версии приложения. Сначала обновите его. Ничего не изменено.
status-settings-file-empty = В этом файле настроек нет настроек. Ничего не изменено.
status-settings-file-unreadable = Не удалось прочитать этот файл. Ничего не изменено.
status-settings-bad-value = В этом файле настроек есть значение, которое приложение не может использовать для «{ $setting }». Ничего не изменено.

status-downloads-moved = Музыка теперь в папке Aeri
status-downloads-moved-but = { $count ->
    [one] Не удалось переместить { $count } файл: он остался в старой папке
    [few] Не удалось переместить { $count } файла: они остались в старой папке
    [many] Не удалось переместить { $count } файлов: они остались в старой папке
   *[other] Не удалось переместить { $count } файла: они остались в старой папке
}
status-downloads-not-moved = Не удалось переместить музыку. Она осталась в старой папке.
