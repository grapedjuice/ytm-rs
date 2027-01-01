### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Очистити кеш?
dialog-cache-freed-size = Буде звільнено { $size }.
dialog-clear-history-title = Очистити історію прослуховування?
dialog-clear-history-body = Усі прослуховування, записані на цьому комп’ютері, буде видалено для всіх облікових записів. Цю дію не можна скасувати.
dialog-clear-recognized-title = Очистити розпізнані пісні?
dialog-clear-recognized-body = Список розпізнаних вами пісень буде видалено з цього комп’ютера. Цю дію неможливо скасувати.
dialog-clear-recognized = Очистити розпізнані пісні
dialog-cache-frees-space = Це звільнить місце.
dialog-delete-playlist-title = Видалити список відтворення?
dialog-delete-playlist = Видалити список відтворення
dialog-delete-upload-title = Видалити завантажений трек?
dialog-delete-upload = Видалити завантажений трек
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Додати це джерело?
dialog-add-source = Додати джерело
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Встановити цю тему?
dialog-theme-link-body = Aeri завантажить тему { $id } з галереї тем і перемкнеться на неї.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Вона замінить установлену тему { $name } з тим самим ID.
dialog-theme-link-install = Встановити тему
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Змінити тему?
dialog-theme-switch-body = Перемкнутися на вбудовану тему { $name }?
dialog-theme-switch = Змінити
dialog-theme-update-title = Оновити { $name }?
dialog-theme-update-body = Вийшла нова версія цієї теми. Ваші налаштування залишаться без змін.
dialog-theme-update-changelog = Що нового: { $text }
dialog-theme-updates-title = Оновлення тем
dialog-theme-update = Оновити
dialog-theme-update-all = Оновити всі
dialog-theme-updates-later = Не зараз
dialog-theme-updating = Оновлення…
dialog-theme-updated = Оновлено
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) отримає назву й виконавця треків, які ви слухаєте, і тих, що стоять далі, а також тих, які ви завантажуєте, якщо ввімкнено «Завантажувати з джерел», і може бачити вашу IP-адресу або адресу проксі, якщо ви ним користуєтеся. Aeri не надає й не перевіряє джерела. Додавайте лише ті, яким довіряєте і які маєте право використовувати.
dialog-name = Назва
dialog-my-playlist = Мій список відтворення
dialog-search-playlists = Пошук у ваших плейлистах
dialog-private-desc = Приватний · видимий лише вам
dialog-playlist-name = Назва списку відтворення
dialog-description = Опис
dialog-optional-description = Додайте опис (необов’язково)
dialog-visibility = Видимість
dialog-private = Приватний
dialog-unlisted = Доступ за посиланням
dialog-public = Публічний
dialog-visibility-prompt = Без змін. Виберіть, хто може бачити список.
dialog-turn-off = Вимкнути
dialog-stop-collaboration = Вимкнути спільний доступ?
dialog-stop-collaboration-desc = Учасники втратять доступ до списку. Додані ними треки збережуться.
dialog-collaboration-allow = Учасники можуть додавати треки.
dialog-collaboration-allow-private = Учасники можуть додавати треки. Приватний список стане доступним за посиланням.
dialog-new-collaborators = Дозволити нових учасників
dialog-new-collaborators-desc = Вимкніть, щоб нові учасники не могли приєднатися за посиланням.
dialog-copy-invite = Скопіювати посилання-запрошення
dialog-invite-copied = Посилання скопійовано. Кожен, хто його відкриє, зможе додавати треки.
dialog-invite-instructions = Надішліть посилання тим, кого хочете запросити. Вони приєднаються через YouTube Music.
dialog-invites-off = Нові учасники не можуть приєднатися. Щоб отримати посилання, дозвольте нових учасників.
dialog-collaborators = Учасники
dialog-no-collaborators = Поки ніхто не приєднався.
dialog-no-credits = У YouTube Music немає відомостей про авторів для цього. Вони є лише в треків, не у відео.
dialog-credits-failed = Не вдалося завантажити відомості про авторів.
dialog-delete-playlist-body = Список «{ $title }» буде видалено з вашої бібліотеки YouTube Music. Цю дію неможливо скасувати.
dialog-delete-upload-body = Трек «{ $title }» буде видалено з ваших завантажень на YouTube Music. Цю дію неможливо скасувати.
dialog-download-count = Завантажити ({ $count })
dialog-edit-playlist = Змінити список відтворення
dialog-picture = Зображення
dialog-change-picture = Змінити зображення
dialog-remove-picture = Видалити
dialog-download-body = Лишилося завантажити: { $count }. Завантаження відбувається у фоновому режимі, починаючи з поточного треку.
dialog-download-collection-body = Лишилося завантажити з «{ $title }»: { $count }. Завантаження відбувається у фоновому режимі, починаючи з поточного треку.
dialog-add-duplicates-title = Уже в списку відтворення
dialog-add-duplicates-some = Частина цих треків уже є в «{ $title }». Додати все одно?
dialog-add-duplicates-body =
    { $count ->
        [one] «{ $songs }» уже є в «{ $title }». Додати все одно?
        [few] { $more ->
            [0] Ці { $count } треки вже є в «{ $title }»: { $songs }. Додати все одно?
           *[other] Ці { $count } треки вже є в «{ $title }»: { $songs } і ще { $more }. Додати все одно?
        }
        [many] { $more ->
            [0] Цих { $count } треків вже є в «{ $title }»: { $songs }. Додати все одно?
           *[other] Цих { $count } треків вже є в «{ $title }»: { $songs } і ще { $more }. Додати все одно?
        }
       *[other] { $more ->
            [0] Цього { $count } треку вже є в «{ $title }»: { $songs }. Додати все одно?
           *[other] Цього { $count } треку вже є в «{ $title }»: { $songs } і ще { $more }. Додати все одно?
        }
    }
dialog-add-anyway = Додати все одно
dialog-skip-duplicates = Пропустити дублікати
dialog-lyrics-title = Пошук тексту
dialog-lyrics-field-title = Назва
dialog-lyrics-hint-title = Назва треку
dialog-lyrics-field-artist = Виконавець
dialog-lyrics-hint-artist = Ім’я виконавця
dialog-lyrics-field-album = Альбом
dialog-lyrics-hint-album = Необов’язково
dialog-lyrics-field-duration = Тривалість
dialog-lyrics-hint-duration = напр. 3:45
dialog-lyrics-search = Пошук
dialog-lyrics-import = Імпортувати файл…
dialog-lyrics-searching = Пошук…
dialog-lyrics-no-results = Текст не знайдено. Спробуйте змінити назву чи виконавця або імпортуйте файл.
dialog-lyrics-import-empty = У цьому файлі немає придатного тексту.
dialog-lyrics-import-failed = Не вдалося прочитати файл: { $error }
dialog-lyrics-import-too-large = Цей файл завеликий для тексту (понад { $limit } МБ).
dialog-lyrics-import-not-utf8 = Цей файл не в кодуванні UTF-8 або UTF-16, тож його не можна прочитати як текст.
dialog-lyrics-search-failed = Не вдалося зв’язатися зі службами текстів. Перевірте з’єднання і спробуйте ще раз.
dialog-lyrics-file-filter = Текст
lyrics-source-local-file = Локальний файл
dialog-lyrics-lines = { $count ->
    [one] { $count } рядок
    [few] { $count } рядки
    [many] { $count } рядків
   *[other] { $count } рядка
    }
dialog-export-playlist = Експорт списку відтворення
dialog-export-csv = Зберегти як CSV…
dialog-export-json = Зберегти як JSON…
dialog-export-extension = Використовуйте розширення .{ $extension } для цього формату.

dialog-move-downloads-title = ytm-rs тепер називається Aeri
dialog-move-downloads-body = Завантажена музика лежить у старій папці. Перемістити її до нової?
dialog-move-downloads-from = Стара папка
dialog-move-downloads-to = Нова папка
dialog-move-downloads = Перемістити до Aeri
dialog-move-downloads-keep = Залишити стару папку
dialog-move-downloads-moving = Музика переміщується…
dialog-pair-phone-title = Під’єднати телефон
dialog-pair-phone-body = На телефоні відкрийте «Налаштування › Комп’ютер» і введіть цей код. Він діє протягом двох хвилин.
dialog-pair-phone-left = Залишилося { $time }
dialog-pair-phone-out = Термін дії коду закінчився.
dialog-pair-phone-new = Новий код
dialog-pair-phone-address =
    { $count ->
        [one] Якщо телефон не показує цей комп’ютер у списку, введіть там цю адресу: { $address }
        [few] Якщо телефон не показує цей комп’ютер у списку, введіть там одну з цих адрес: { $address }
        [many] Якщо телефон не показує цей комп’ютер у списку, введіть там одну з цих адрес: { $address }
       *[other] Якщо телефон не показує цей комп’ютер у списку, введіть там одну з цих адрес: { $address }
    }
dialog-pair-phone-firewall = Якщо телефон не підключається, можливо, підключення блокує брандмауер цього комп’ютера. Дозвольте TCP-порт { $port } у вашій мережі.
