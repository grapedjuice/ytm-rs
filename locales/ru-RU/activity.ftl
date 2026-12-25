### Status messages and notifications.

status-link-copied = Ссылка скопирована
status-starting-playback = Запуск воспроизведения…
status-playing-next = Будет играть следующим
status-added-queue = Добавлено в очередь
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = Воспроизведение музыки
status-removed-queue = Удалено из очереди
status-cleared-queue = Очередь очищена
status-removed-playlist = Удалено из плейлиста
status-not-added-duplicates =
    { $count ->
        [one] Не добавлено: уже есть в «{ $title }»
        [few] Ничего не добавлено: часть этих треков уже есть в «{ $title }»
        [many] Ничего не добавлено: часть этих треков уже есть в «{ $title }»
       *[other] Ничего не добавлено: часть этих треков уже есть в «{ $title }»
    }
status-playlist-deleted = Плейлист удалён
status-added-liked = Добавлено в понравившиеся
status-sign-in-like = Войдите, чтобы ставить лайки
status-sign-in-rate = Войдите, чтобы оценивать треки
status-sign-in-edit = Войдите, чтобы редактировать плейлисты
status-sign-in-create = Войдите, чтобы создавать плейлисты
status-sign-in-save = Войдите, чтобы сохранять в медиатеку
status-sign-in-subscribe = Войдите, чтобы подписаться
status-sign-in-upload = Войдите, чтобы загрузить музыку
status-upload-formats = YouTube Music принимает только MP3, M4A, FLAC, OGG и WMA
status-uploading = Загрузка треков: { $count }…
status-liking = Добавление лайков: { $count }…
status-downloading = Скачивается «{ $title }»
status-downloaded = Скачано: «{ $title }»
status-playlist-exported = Экспортирован «{ $title }»
status-export-repeated-page = YouTube Music дважды прислал одну и ту же страницу этого плейлиста, поэтому он не экспортирован. Повторите попытку позже.
status-deleted = «{ $title }» удалено
status-playlist-loading = Плейлист ещё загружается. Попробуйте через несколько секунд.
status-playlist-reload = YouTube Music не передал позиции треков. Обновите плейлист и повторите попытку.
status-song-sound-forgotten =
    { $count ->
        [one] Настройки звука этого трека забыты
        [few] Настройки звука { $count } треков забыты
        [many] Настройки звука { $count } треков забыты
       *[other] Настройки звука { $count } треков забыты
    }
status-queue-changed = Очередь изменилась, поэтому отменить действие нельзя
status-video-unavailable = Не удалось показать видео
status-upload-deleted = Удалено из загруженного
status-disliked = Поставлена отметка «Не нравится»
status-dislike-failed = Не удалось поставить «Не нравится»
status-undisliked = Отметка «Не нравится» снята
status-undislike-failed = Не удалось снять «Не нравится»
status-unlike-failed = Не удалось снять лайк
status-explicit-skipped = Трек с пометкой E пропущен
status-no-clean-tracks = Все доступные треки помечены E
status-signed-in = Вход выполнен
status-signed-out = Выход выполнен
status-switched-channel = Выбран канал { $name }
status-skipped-track = Трек «{ $title }» пропущен: { $reason }
status-track-failed = Не удалось воспроизвести «{ $title }»: { $reason }
status-track-from-device = Трек «{ $title }» подхвачен с другого устройства. Нажмите воспроизведение, чтобы продолжить.
status-track-disconnected = Соединение прервалось во время «{ $title }». Нажмите воспроизведение, чтобы продолжить.
