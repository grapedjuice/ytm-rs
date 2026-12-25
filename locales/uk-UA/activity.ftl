### Status messages and notifications.

status-link-copied = Посилання скопійовано
status-starting-playback = Запуск відтворення…
status-playing-next = Гратиме наступним
status-added-queue = Додано до черги
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = Відтворення музики
status-removed-queue = Вилучено з черги
status-cleared-queue = Чергу очищено
status-removed-playlist = Вилучено зі списку відтворення
status-not-added-duplicates =
    { $count ->
        [one] Не додано: уже є в «{ $title }»
        [few] Нічого не додано: частина цих треків уже є в «{ $title }»
        [many] Нічого не додано: частина цих треків уже є в «{ $title }»
       *[other] Нічого не додано: частина цих треків уже є в «{ $title }»
    }
status-playlist-deleted = Список відтворення видалено
status-added-liked = Додано до вподобаних
status-sign-in-like = Увійдіть, щоб уподобати треки
status-sign-in-rate = Увійдіть, щоб оцінювати треки
status-sign-in-edit = Увійдіть, щоб редагувати списки відтворення
status-sign-in-create = Увійдіть, щоб створювати списки відтворення
status-sign-in-save = Увійдіть, щоб зберігати в бібліотеці
status-sign-in-subscribe = Увійдіть, щоб підписатися
status-sign-in-upload = Увійдіть, щоб завантажувати музику
status-upload-formats = YouTube Music приймає лише MP3, M4A, FLAC, OGG і WMA
status-uploading = Завантаження треків: { $count }…
status-liking = Додавання вподобайок: { $count }…
status-downloading = Завантажується «{ $title }»
status-downloaded = Завантажено «{ $title }»
status-playlist-exported = Експортовано «{ $title }»
status-export-repeated-page = YouTube Music двічі надіслав ту саму сторінку цього списку відтворення, тож його не експортовано. Спробуйте пізніше.
status-deleted = «{ $title }» видалено
status-playlist-loading = Список ще завантажується. Спробуйте за мить.
status-playlist-reload = YouTube Music не передав позиції треків. Оновіть список і спробуйте ще раз.
status-song-sound-forgotten =
    { $count ->
        [one] Власні налаштування звуку цього треку забуто
        [few] Власні налаштування звуку { $count } треків забуто
        [many] Власні налаштування звуку { $count } треків забуто
       *[other] Власні налаштування звуку { $count } треків забуто
    }
status-queue-changed = Черга змінилася, тому скасувати дію неможливо
status-video-unavailable = Не вдалося показати відео
status-upload-deleted = Видалено із завантаженого
status-disliked = Додано позначку «Не подобається»
status-dislike-failed = Не вдалося поставити «Не подобається»
status-undisliked = Позначку «Не подобається» знято
status-undislike-failed = Не вдалося зняти «Не подобається»
status-unlike-failed = Не вдалося зняти вподобайку
status-explicit-skipped = Трек із позначкою E пропущено
status-no-clean-tracks = Усі доступні треки позначено E
status-signed-in = Вхід виконано
status-signed-out = Вихід виконано
status-switched-channel = Вибрано канал { $name }
status-skipped-track = Трек «{ $title }» пропущено: { $reason }
status-track-failed = Не вдалося відтворити «{ $title }»: { $reason }
status-track-from-device = Трек «{ $title }» підхоплено з іншого пристрою. Натисніть відтворення, щоб продовжити.
status-track-disconnected = З’єднання перервалося під час «{ $title }». Натисніть відтворення, щоб продовжити.
