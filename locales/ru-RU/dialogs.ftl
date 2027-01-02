### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Очистить кэш?
dialog-cache-freed-size = Будет освобождено { $size }.
dialog-clear-history-title = Очистить историю прослушивания?
dialog-clear-history-body = Все прослушивания, записанные на этом компьютере, будут удалены для всех аккаунтов. Это нельзя отменить.
dialog-clear-recognized-title = Очистить распознанные песни?
dialog-clear-recognized-body = Список распознанных вами песен будет удалён с этого компьютера. Это действие нельзя отменить.
dialog-clear-recognized = Очистить распознанные песни
dialog-cache-frees-space = Это освободит место.
dialog-delete-playlist-title = Удалить плейлист?
dialog-delete-playlist = Удалить плейлист
dialog-delete-upload-title = Удалить загруженный трек?
dialog-delete-upload = Удалить загруженный трек
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Добавить этот источник?
dialog-add-source = Добавить источник
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Установить эту тему?
dialog-theme-link-body = Aeri скачает тему { $id } из галереи тем и переключится на неё.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Она заменит установленную тему { $name } с тем же ID.
dialog-theme-link-install = Установить тему
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Сменить тему?
dialog-theme-switch-body = Переключиться на встроенную тему { $name }?
dialog-theme-switch = Сменить
dialog-theme-update-title = Обновить { $name }?
dialog-theme-update-body = Вышла новая версия этой темы. Ваши настройки останутся прежними.
dialog-theme-update-changelog = Что нового: { $text }
dialog-theme-updates-title = Обновления тем
dialog-theme-update = Обновить
dialog-theme-update-all = Обновить все
dialog-theme-updates-later = Не сейчас
dialog-theme-updating = Обновление…
dialog-theme-updated = Обновлено
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) получит название и исполнителя треков, которые вы слушаете, и тех, что стоят далее, а также тех, что вы скачиваете, если включено «Скачивать из источников», и может видеть ваш IP-адрес или адрес прокси, если вы им пользуетесь. Aeri не предоставляет и не проверяет источники. Добавляйте только те, которым доверяете и которые имеете право использовать.
dialog-name = Название
dialog-my-playlist = Мой плейлист
dialog-search-playlists = Поиск по плейлистам
dialog-private-desc = Приватный · виден только вам
dialog-playlist-name = Название плейлиста
dialog-description = Описание
dialog-optional-description = Добавьте описание (необязательно)
dialog-visibility = Видимость
dialog-private = Приватный
dialog-unlisted = Доступ по ссылке
dialog-public = Публичный
dialog-visibility-prompt = Без изменений. Выберите, кто может видеть плейлист.
dialog-turn-off = Отключить
dialog-stop-collaboration = Отключить совместный доступ?
dialog-stop-collaboration-desc = Участники потеряют доступ к плейлисту. Добавленные ими треки сохранятся.
dialog-collaboration-allow = Участники могут добавлять треки.
dialog-collaboration-allow-private = Участники могут добавлять треки. Приватный плейлист станет доступен по ссылке.
dialog-new-collaborators = Разрешить новых участников
dialog-new-collaborators-desc = Отключите, чтобы новые участники не могли присоединиться по ссылке.
dialog-copy-invite = Скопировать ссылку-приглашение
dialog-invite-copied = Ссылка скопирована. Открывший её сможет добавлять треки.
dialog-invite-instructions = Отправьте ссылку тем, кого хотите пригласить. Они присоединятся через YouTube Music.
dialog-invites-off = Новые участники не могут присоединиться. Чтобы получить ссылку, разрешите новых участников.
dialog-collaborators = Участники
dialog-no-collaborators = Пока никто не присоединился.
dialog-no-credits = У YouTube Music нет сведений об авторах для этого. Они есть только у треков, не у видео.
dialog-credits-failed = Не удалось загрузить сведения об авторах.
dialog-delete-playlist-body = Плейлист «{ $title }» будет удалён из вашей медиатеки YouTube Music. Это действие нельзя отменить.
dialog-delete-upload-body = Трек «{ $title }» будет удалён из ваших загрузок на YouTube Music. Это действие нельзя отменить.
dialog-download-count = Скачать ({ $count })
dialog-edit-playlist = Изменить плейлист
dialog-picture = Изображение
dialog-change-picture = Изменить изображение
dialog-remove-picture = Удалить
dialog-download-body = Осталось скачать: { $count }. Загрузка идёт в фоне, начиная с текущего трека.
dialog-download-collection-body = Осталось скачать из «{ $title }»: { $count }. Загрузка идёт в фоне, начиная с текущего трека.
dialog-add-duplicates-title = Уже в плейлисте
dialog-add-duplicates-some = Часть этих треков уже есть в «{ $title }». Добавить всё равно?
dialog-add-duplicates-body =
    { $count ->
        [one] «{ $songs }» уже есть в «{ $title }». Добавить всё равно?
        [few] { $more ->
            [0] Эти { $count } трека уже есть в «{ $title }»: { $songs }. Добавить всё равно?
           *[other] Эти { $count } трека уже есть в «{ $title }»: { $songs } и ещё { $more }. Добавить всё равно?
        }
        [many] { $more ->
            [0] Эти { $count } треков уже есть в «{ $title }»: { $songs }. Добавить всё равно?
           *[other] Эти { $count } треков уже есть в «{ $title }»: { $songs } и ещё { $more }. Добавить всё равно?
        }
       *[other] { $more ->
            [0] Эти { $count } трека уже есть в «{ $title }»: { $songs }. Добавить всё равно?
           *[other] Эти { $count } трека уже есть в «{ $title }»: { $songs } и ещё { $more }. Добавить всё равно?
        }
    }
dialog-add-anyway = Добавить всё равно
dialog-skip-duplicates = Пропустить дубликаты
dialog-lyrics-title = Поиск текста
dialog-lyrics-field-title = Название
dialog-lyrics-hint-title = Название трека
dialog-lyrics-field-artist = Исполнитель
dialog-lyrics-hint-artist = Имя исполнителя
dialog-lyrics-field-album = Альбом
dialog-lyrics-hint-album = Необязательно
dialog-lyrics-field-duration = Длительность
dialog-lyrics-hint-duration = напр. 3:45
dialog-lyrics-search = Поиск
dialog-lyrics-import = Импортировать файл…
dialog-lyrics-searching = Поиск…
dialog-lyrics-no-results = Текст не найден. Попробуйте изменить название или исполнителя либо импортируйте файл.
dialog-lyrics-import-empty = В этом файле нет пригодного текста.
dialog-lyrics-import-failed = Не удалось прочитать файл: { $error }
dialog-lyrics-import-too-large = Этот файл слишком большой для текста (больше { $limit } МБ).
dialog-lyrics-import-not-utf8 = Этот файл не в кодировке UTF-8 или UTF-16, поэтому его нельзя прочитать как текст.
dialog-lyrics-search-failed = Не удалось связаться со службами текстов. Проверьте подключение и повторите попытку.
dialog-lyrics-file-filter = Текст
lyrics-source-local-file = Локальный файл
dialog-lyrics-lines = { $count ->
    [one] { $count } строка
    [few] { $count } строки
    [many] { $count } строк
   *[other] { $count } строки
    }
dialog-export-playlist = Экспорт плейлиста
dialog-export-csv = Сохранить как CSV…
dialog-export-json = Сохранить как JSON…
dialog-export-extension = Используйте расширение .{ $extension } для этого формата.

dialog-move-downloads-title = ytm-rs теперь называется Aeri
dialog-move-downloads-body = Скачанная музыка лежит в старой папке. Переместить её в новую?
dialog-move-downloads-from = Старая папка
dialog-move-downloads-to = Новая папка
dialog-move-downloads = Переместить в Aeri
dialog-move-downloads-keep = Оставить старую папку
dialog-move-downloads-moving = Музыка перемещается…
dialog-pair-phone-title = Подключить телефон
dialog-pair-phone-body = На телефоне откройте «Настройки › Компьютер» и введите этот код. Он действует две минуты.
dialog-pair-phone-left = Осталось { $time }
dialog-pair-phone-out = Срок действия кода истёк.
dialog-pair-phone-new = Новый код
dialog-pair-phone-address =
    { $count ->
        [one] Если телефон не находит этот компьютер, введите там этот адрес: { $address }
        [few] Если телефон не находит этот компьютер, введите там один из этих адресов: { $address }
        [many] Если телефон не находит этот компьютер, введите там один из этих адресов: { $address }
       *[other] Если телефон не находит этот компьютер, введите там один из этих адресов: { $address }
    }
dialog-pair-phone-firewall = Если телефон не подключается, возможно, подключение блокирует брандмауэр этого компьютера. Разрешите TCP-порт { $port } в вашей сети.
