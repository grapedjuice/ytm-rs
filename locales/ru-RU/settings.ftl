### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Воспроизведение
settings-lyrics = Тексты песен
settings-appearance = Внешний вид
settings-connections = Подключения
settings-account = Аккаунт
settings-general = Общие
settings-keyboard-shortcuts = Сочетания клавиш
settings-about = О приложении
settings-content-and-ratings = Контент и рейтинги
settings-advanced = Дополнительно
# The headings the categories are grouped under, down the side.
settings-group-listening = Прослушивание
settings-group-look = Внешний вид
settings-group-accounts = Аккаунты
settings-group-app = Приложение
settings-group-more = Ещё
settings-section-text = Текст и размер
settings-section-layout = Расположение
settings-section-motion = Движение
settings-section-between-songs = Между песнями
settings-section-translation = Перевод и транслитерация
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Результаты поиска
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Контент
settings-colours = Цвета
settings-no-match = По запросу «{ $query }» ничего не найдено
settings-title = Настройки
settings-search-box = Поиск настроек
settings-clear = Очистить
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Нужен перезапуск

## Account

settings-signed-in-desc = Выполнен вход через Google. Лента, медиатека и лайки загружаются из этого аккаунта. Данные входа хранятся в зашифрованном виде в диспетчере учётных данных Windows.
settings-signed-in-desc-system = Выполнен вход через Google. Лента, медиатека и лайки загружаются из этого аккаунта. Данные входа хранятся в связке ключей системы или, если ей нельзя воспользоваться, в файле, который можете читать только вы.
settings-sign-out = Выйти
settings-channel = Канал
settings-channel-desc = У аккаунта Google и каждого связанного с ним канала YouTube свои медиатека, лайки, история и рекомендации.
settings-not-signed-in = Вход не выполнен
settings-not-signed-in-desc = Войдите, чтобы открыть свою ленту, медиатеку и понравившиеся треки.
settings-sign-in-with-google = Войти через Google
settings-sign-in-finish = Завершите вход в открывшемся окне.
settings-sign-in-with-cookies = Войти с помощью cookie
settings-sign-in-with-cookies-desc = Вставьте заголовок Cookie с youtube.com или music.youtube.com в браузере.
settings-paste-cookies = Вставить cookie
settings-open-in-browser = Открыть в браузере
settings-cookie-instructions = Войдите на youtube.com или music.youtube.com в приватном окне браузера и откройте инструменты разработчика (F12 или ⌥⌘I на Mac). Во вкладке «Сеть» перезагрузите страницу, щёлкните любой запрос и скопируйте его заголовок Cookie. Затем закройте приватное окно, не выходя из аккаунта, чтобы браузер перестал использовать этот вход.
settings-cookie-hint = Заголовок Cookie (SAPISID=…; SID=…)
settings-sign-in = Войти
settings-no-channel = { $name } (без канала)
settings-another-channel = Другой канал
settings-channel-not-during-transfer = Недоступно во время переноса
settings-switching = Переключение…
settings-music-premium = У моего аккаунта есть YouTube Music Premium
settings-music-premium-desc = Включите, если треки долго запускаются при входе с Music Premium. Они будут запускаться через более быстрый встроенный плеер, а если YouTube отклонит трек, он воспроизведётся как обычно.

## Playback

settings-autoplay = Автовоспроизведение
settings-autoplay-desc = Продолжает играть похожие треки, когда очередь заканчивается.
settings-autoplay-from = Автовоспроизведение из
settings-autoplay-from-desc = Радио подбирает песни в том же стиле. Похожие добавляет по одной песне из «Вам также может понравиться», поэтому музыка разнообразнее.
settings-pick-up-queue = Подхватывать очередь с других устройств
settings-pick-up-queue-desc = Когда здесь ничего не играет, подтянуть очередь, которую вы слушали в последний раз на телефоне или в другом месте, на паузе. Нужен Premium.
settings-resume-on-open = Возобновлять воспроизведение при открытии приложения
settings-resume-on-open-desc = Продолжает последний трек с места, где вы остановились, в том числе когда приложение запускается в трее при входе в систему.
settings-shuffle-mode = Режим перемешивания
settings-shuffle-mode-desc = «Сбалансированный» равномерно распределяет исполнителей и альбомы по очереди. «Чистая случайность» просто перемешивает треки без разделения исполнителей.
settings-shuffle-mode-balanced = Сбалансированный
settings-shuffle-mode-random = Чистая случайность
settings-shuffle-unplayed-albums = Перемешивать только непроигранные треки альбома
settings-shuffle-unplayed-albums-desc = Когда вы включаете перемешивание во время альбома, дальше перемешиваются только треки, которые ещё не начинали играть в этой очереди.
settings-smart-shuffle = Умное перемешивание
settings-smart-shuffle-desc = Позволяет переключать перемешивание на Умное перемешивание, добавляющее похожие треки через заданный интервал. При выключении рекомендации убираются, а кнопка остаётся двухпозиционной.
settings-shuffle-off = Перемешивание выключено
settings-shuffle-tip-off = Перемешивание выключено (нажмите, чтобы включить)
settings-shuffle-tip-off-menu = Нажмите, чтобы перемешать · Правый клик — параметры
settings-shuffle-tip-on = Перемешивание включено (нажмите, чтобы выключить)
settings-shuffle-tip-on-smart = Перемешивание включено (нажмите для Умного перемешивания)
settings-shuffle-tip-smart = Умное перемешивание включено (нажмите, чтобы выключить)
settings-smart-shuffle-interval = Интервал умного перемешивания
settings-smart-shuffle-interval-desc = Сколько треков из очереди сыграет перед добавлением рекомендованного трека (по умолчанию: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } трек
        [few] { $count } трека
        [many] { $count } треков
       *[other] { $count } треков
    }
settings-gapless-playback = Воспроизведение без пауз
settings-gapless-playback-desc = Воспроизводит треки подряд без паузы — для альбомов и концертных записей, которые идут слитно.
settings-crossfade-songs = Плавный переход между треками
settings-crossfade-songs-desc = Плавно смешивает конец трека с началом следующего.
settings-crossfade-length = Длительность перехода
settings-crossfade-style = Стиль плавного перехода
settings-crossfade-style-desc = Смешивать с постоянной скоростью, плавно входить в переход и выходить из него или переключать бас ближе к середине.
settings-crossfade-linear = Линейный
settings-crossfade-smooth = Плавный
settings-crossfade-bass-swap = Смена баса
settings-crossfade-when-skipping = Плавный переход при пропуске
settings-crossfade-when-skipping-desc = Включает плавный переход и при пропуске вперёд. При переходе назад или выборе другого трека переключение происходит сразу.
settings-skip-silence = Пропускать тишину в конце
settings-skip-silence-desc = Если во второй половине трек замолкает на несколько секунд, начинается следующий. Пропускает длинные тихие концовки и скрытые треки после них.
settings-keep-screen-on = Не выключать экран во время воспроизведения музыки
settings-keep-screen-on-desc = Пока играет трек, приложение просит систему не гасить экран, как при просмотре клипа. В любом случае музыка не даёт компьютеру уснуть.
settings-double-click-play = Двойной щелчок для воспроизведения
settings-double-click-play-desc = Одиночный щелчок подсвечивает строку трека без входа в режим выбора; двойной щелчок (или щелчок по значку воспроизведения на обложке) запускает воспроизведение. Ctrl+щелчок, Shift+щелчок или кнопка «Выбрать» по-прежнему выделяют строки.
settings-queue-up-next = Добавленные в очередь играют следующими
settings-queue-up-next-desc = Ставит добавленные в очередь треки перед оставшимися треками плейлиста и автовоспроизведения в порядке добавления. Если выключено, они попадают перед первым грядущим треком автовоспроизведения или в конец, если их нет.
settings-keep-queued-on-play = Сохранять очередь при запуске другого
settings-keep-queued-on-play-desc = Оставляет треки, добавленные через «Играть следующим» или «Добавить в очередь», перед новым плейлистом, альбомом или треком вместо их очистки.
settings-hide-disconnected-outputs = Скрывать недоступные аудиовыходы
settings-hide-disconnected-outputs-desc = Скрывает отключённые аудиовыходы HDMI и DisplayPort, к которым не подключён монитор.
settings-hide-explicit-songs = Скрывать треки с пометкой E
settings-hide-explicit-songs-desc = Убирает треки с пометкой E из списков, поиска, очереди и автовоспроизведения. Текущий трек доиграет до конца.
settings-hidden-artists = Скрытые исполнители
settings-hidden-artists-none = Скрытых исполнителей нет. Чтобы скрыть исполнителя, выберите «Скрыть исполнителя» на его странице или в меню трека.
settings-hidden-songs = Скрытые треки
settings-hidden-songs-none = Скрытых треков нет. Чтобы скрыть трек, выберите «Скрыть трек» в его меню.
settings-personal-search = Персонализированные результаты поиска
settings-personal-search-desc = YouTube Music упорядочивает песни, видео и лучший результат под ваш аккаунт. Если выключено, выдача такая же, как без входа — так часто лучше находятся точные названия.
settings-playlist-suggestions = Предлагаемые треки в плейлистах
settings-playlist-suggestions-desc = Под вашими плейлистами — треки, которые YouTube Music предлагает для них, у каждого кнопка добавления.
settings-show-podcasts = Показывать подкасты
settings-show-podcasts-desc = Добавляет фильтр подкастов на главную, показывает передачи и выпуски в поиске, а сохранённые подкасты — в медиатеке.
settings-show-comments = Показывать комментарии
settings-show-comments-desc = Добавляет вкладку «Комментарии» на экран воспроизведения рядом с очередью и текстом. Можно читать популярные и новые комментарии с ответами. Войдите, чтобы писать, отвечать и ставить лайки.
settings-use-youtubes-restricted-mode = Включить безопасный режим YouTube
settings-use-youtubes-restricted-mode-desc = YouTube дополнительно скрывает материалы, которые считает предназначенными для взрослых. Применяется к страницам, загруженным после включения.

## Song ratings

settings-song-ratings = Оценки треков
settings-ratings-player-button = Кнопка «Не нравится» в плеере
settings-ratings-player-button-desc = Показывает кнопку с большим пальцем вниз рядом с сердцем.
settings-ratings-list-icons = Значки оценок в списках
settings-ratings-list-icons-desc = Показывает оценки рядом с длительностью. Наведите курсор на трек без оценки, чтобы увидеть кнопку «Нравится».
settings-ratings-dim-disliked = Приглушать треки с отметкой «Не нравится»
settings-ratings-dim-disliked-desc = Показывает треки с отметкой «Не нравится» в списках приглушённым цветом.
settings-ratings-skip-disliked = Пропускать трек при отметке «Не нравится»
settings-ratings-skip-disliked-desc = Переходит дальше после подтверждения от YouTube Music. При совместном прослушивании гости следуют воспроизведению ведущего.
settings-ratings-dislike-notices = Уведомления об отметках «Не нравится»
settings-ratings-dislike-notices-desc = Показывает уведомление при добавлении или снятии отметки «Не нравится».
settings-ratings-unlike-notices = Уведомления о снятии отметки «Нравится»
settings-ratings-unlike-notices-desc = Показывает кнопку «Отменить», прежде чем отправить изменение в YouTube Music.
settings-ratings-safe-likes = Защита от случайного снятия лайка
settings-ratings-safe-likes-desc = Чтобы снять лайк, удерживайте кнопку «Нравится».
settings-ratings-hold-to-remove = Удерживайте, чтобы снять лайк

## Sound

settings-sound = Звук
settings-volume-normalization = Нормализация громкости
settings-logarithmic-volume = Логарифмическая шкала громкости
settings-logarithmic-volume-desc = Настраивает шкалу по восприятию слуха, выделяя больше места для регулировки тихого звука.
settings-volume-step = Шаг громкости
settings-volume-step-desc = Насколько сдвигает громкость щелчок колёсика мыши или «Громче / тише».
settings-fade-when-pausing = Плавное затухание при паузе
settings-fade-when-pausing-desc = За пятую долю секунды плавно уменьшает громкость при паузе и повышает её при возобновлении. Если выключить, воспроизведение останавливается и возобновляется сразу.
settings-high-quality-audio = Высокое качество звука
settings-high-quality-audio-desc = 256 кбит/с вместо 128 кбит/с для аккаунтов с YouTube Premium. Применяется со следующего трека.
settings-output-device = Играть на
settings-output-device-desc = Где играет музыка: динамики или наушники этого компьютера либо колонка в вашей сети (при включённом Искать колонки в вашей сети). Выбранное, которого нет, уступает устройству Windows по умолчанию, пока не вернётся.
settings-output-device-desc-system = Где играет музыка: динамики или наушники этого компьютера либо колонка в вашей сети (при включённом Искать колонки в вашей сети). Выбранное, которого нет, уступает системному по умолчанию, пока не вернётся.
settings-pinned-devices = Закреплённые устройства
settings-pinned-devices-desc = Закрепляет две звуковые карты; сочетание клавиш переключает воспроизведение между ними. Задайте сочетание в Настройки > Сочетания клавиш.
settings-pin-a = Закрепить A
settings-pin-b = Закрепить B
settings-pin-none = Ничего не закреплено
settings-this-computer = Этот компьютер
settings-on-your-network = В вашей сети
settings-playing-on = Играет на { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Воспроизводить на: { $name }
settings-connecting-to = Подключение к { $name }…
settings-couldnt-play-on = Не удалось играть на { $name }: играет на этом компьютере
settings-windows-default = По умолчанию в Windows
settings-system-default = По умолчанию в системе
settings-not-connected = { $name } (не подключено)
settings-normalization-off-desc = Треки играют с исходной громкостью. «Обычный» приводит все к одному уровню, «Громкий» — к тому же, но выше, а «Тихий» — к тому же, но ниже.
settings-normalization-loud-desc = Треки звучат на одном, более высоком уровне, на 3 дБ выше «Обычный»: громкие приглушаются меньше, а тихие усиливаются до 6 дБ.
settings-normalization-normal-desc = Треки звучат на одном уровне. Как в YouTube Music, громкие треки приглушаются, а тихие усиливаются до 6 дБ.
settings-normalization-quiet-desc = Треки звучат на одном пониженном уровне. Громкие приглушаются сильнее, поэтому тихие почти не нужно усиливать.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Этот трек: нет данных о громкости от YouTube, воспроизводится как есть.
settings-normalization-song-level = Этот трек: уже на нужном уровне.
settings-normalization-song-up = Этот трек: усилен на { $db } дБ.
settings-normalization-song-down = Этот трек: ослаблен на { $db } дБ.
settings-headphone-crossfeed = Кроссфид для наушников
settings-headphone-crossfeed-desc = Подмешивает в каждое ухо немного баса из другого канала, как при прослушивании через колонки перед вами. Треки с сильным смещением в одну сторону комфортнее слушать в наушниках.
settings-mono-audio = Монофонический звук
settings-mono-audio-desc = Воспроизводит оба канала в каждом ухе. Подходит для одного наушника или слуха на одно ухо.
settings-balance = Баланс
settings-balance-desc = Смещает звук влево или вправо без изменения общей громкости. Один канал становится громче, другой — тише.
settings-centre = По центру

## Equalizer

settings-equalizer = Эквалайзер
settings-equalizer-desc = Настраивает звучание от глубоких басов до высоких частот. Изменяется только ваш звук. На загрузки и звук других участников это не влияет.
settings-preset = Предустановка
settings-custom = Пользовательская
settings-equalizer-preset = Предустановка эквалайзера
# The equalizer's presets.
settings-eq-flat = Ровный
settings-eq-bass-boost = Усиление басов
settings-eq-treble-boost = Усиление высоких
settings-eq-vocal = Вокал
settings-eq-rock = Рок
settings-eq-pop = Поп
settings-eq-electronic = Электроника
settings-eq-acoustic = Акустика
settings-eq-classical = Классика
settings-eq-late-night = Ночной
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = эквалайзер полосы басы средние высокие частота
settings-prevent-clipping = Предотвращать клиппинг
settings-prevent-clipping-desc = Снижает общий уровень на величину усиления полос, чтобы уменьшить искажения на громких треках.
settings-0-db = 0 дБ

## Speed and effects

settings-playback-speed = Скорость и эффекты
settings-playback-speed-desc = Воспроизводите треки быстрее или медленнее, в другой тональности, с реверберацией или усиленными басами — также с кнопки на панели плеера. Текст остаётся синхронизированным. Сбрасывается при каждом запуске Aeri, кроме запомненных треков.
settings-speed = Скорость
settings-podcast-speed = Скорость подкастов
settings-podcast-speed-desc = Выпуски подкастов воспроизводятся с этой скоростью, и она сохраняется при повторном запуске Aeri. Скорость на панели плеера меняет её во время воспроизведения выпуска.
settings-keep-pitch = Сохранять высоту тона
settings-keep-pitch-desc = Быстрее или медленнее, без повышения и понижения тона. Выключено — высота меняется вместе со скоростью, как у пластинки.
settings-transpose = Транспонирование
settings-transpose-desc = Выше или ниже по полутонам с той же скоростью. 12 — это октава.
settings-reverb = Реверберация
settings-reverb-desc = Треки звучат так, будто их играют в комнате или зале. Слышите только вы: в загрузки эффект не попадает.
settings-reverb-room-size = Размер помещения
settings-reverb-room = Комната
settings-reverb-hall = Зал
settings-reverb-big-hall = Большой зал
settings-bass-desc = Усиливает низкие частоты поверх эквалайзера. Слышите только вы — на загруженные файлы это не влияет.
settings-playback-speed-jam-note = При совместном прослушивании скорость возвращается к обычной, чтобы все слышали одну и ту же песню.
settings-playback-speed-phone-note = Сейчас музыка играет на телефоне — с его скоростью и без этих эффектов. Они вернутся, когда воспроизведение переключится на этот компьютер.
settings-remembered-songs = Запомненные треки
settings-remembered-eq = Эквалайзер: { $preset }
settings-remembered-forget = Забыть
settings-remembered-forget-all = Забыть все
settings-remembered-count =
    { $count ->
        [one] { $count } трек
        [few] { $count } трека
        [many] { $count } треков
       *[other] { $count } треков
    }
settings-sources = Источники
settings-sources-empty = Добавьте свой аудиоисточник — треки будут играть из него, если он их содержит. Aeri не предоставляет источники.
settings-sources-note = Запрашиваются в этом порядке, до YouTube Music. Изменения действуют со следующего трека.
settings-sources-downloads = Скачивать из источников
settings-sources-downloads-desc = Треки, которые вы скачиваете, берутся из ваших источников, если они там есть. Исходный файл сохраняется, если загрузки не настроены на MP3. Файлы без потерь могут быть в десять раз больше и даже крупнее, включая треки, скачанные автоматически.
settings-source-address = Адрес источника
settings-source-add = Добавить
settings-source-kept-note = Адрес хранится в диспетчере учётных данных Windows или, если им нельзя воспользоваться, в файле, который можете читать только вы.
settings-source-kept-note-system = Адрес хранится в связке ключей системы или, если ей нельзя воспользоваться, в файле, который можете читать только вы.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = Добавлен { $name } ({ $host }).
# Under the source address, when it can't be added.
settings-source-bad-address = Это не адрес, который может быть у источника.
settings-source-insecure = Используйте адрес https://. Обычный http:// работает только на этом компьютере или в домашней сети.
settings-source-unreachable = Не удалось подключиться к этому адресу. Возможно, он недоступен или заблокирован вашей сетью или интернет-провайдером.
settings-source-not-a-source = Этот адрес не ответил так, как отвечает источник.
settings-source-no-search = Этот источник не умеет искать треки, поэтому его нельзя использовать.
settings-source-declined = Этот источник не принимает запросы от Aeri.
settings-source-already-added = Этот источник уже есть в вашем списке.
settings-source-save-failed = Не удалось сохранить источники: { $error }
settings-source-answered = Этот источник ответил.

## Music videos

settings-music-videos = Музыкальные клипы
settings-songs-not-videos = Предпочитать аудиоверсии клипам
settings-songs-not-videos-desc = Если в YouTube Music есть альбомная версия, она играет вместо официального клипа без его заставок, диалогов и специальных монтажных вставок. Содержимое списков сохраняется.
settings-show-music-videos = Показывать музыкальные клипы
settings-show-music-videos-desc = Клипы показываются в движении со своим звуком и без текста песни. Если выключить показ и выбрать приоритет аудиоверсий, переключатель «Трек / Видео» останется на экране воспроизведения только у клипов.
settings-video-quality = Качество видео
settings-video-quality-desc = Клипы воспроизводятся в этом или ближайшем доступном разрешении ниже него. 1080p требует примерно втрое больше ресурсов, чем 720p, и может перегружать медленные компьютеры.
settings-ambient-light = Фоновая подсветка
settings-ambient-light-desc = Подсвечивает экран воспроизведения цветами видео.
settings-animated-covers = Анимированные обложки
settings-animated-covers-desc = Анимирует некоторые обложки на экране воспроизведения, если для них есть ролик в Apple Music. Для поиска в Apple Music отправляются название и исполнитель каждого трека.
settings-hide-videos-in-search = Скрывать видео в поиске
settings-hide-videos-in-search-desc = Оставляет в результатах поиска только треки, альбомы, исполнителей и плейлисты.
settings-home-music-videos = Показывать музыкальные клипы на главной
settings-home-music-videos-desc = Включать полки с клипами и сами клипы в ленту главной, а не скрывать их.
settings-widescreen-home-videos = Широкие миниатюры на главной
settings-widescreen-home-videos-desc = Показывать клипы на главной в формате 16:9, а не обрезать их до квадрата.
settings-skip-non-music-parts = Пропускать фрагменты без музыки
settings-skip-non-music-parts-desc = Пропускает разговоры, сценки и рекламные вставки, отмеченные сообществом SponsorBlock. В альбомных версиях таких фрагментов нет.

## Lyrics

settings-romanization = Транслитерация латиницей
settings-romanization-desc = Отображает японский, корейский, китайский, кириллицу и другие письменности латинскими буквами. Синхронизируется с текстом при наличии таймингов у источника.
settings-skip-romanization = Не транслитерировать эти языки
settings-skip-romanization-desc = Сохранять оригинальную письменность для этих языков, даже если источник текста не указывает язык. Перевод продолжает работать.
settings-roman-only = Только транслитерация текста
settings-roman-only-desc = Показывать транслитерацию вместо каждой строки. Оставлять оригинал, если транслитерации нет.
settings-translation = Перевод
settings-translation-desc = Сначала используется перевод из источника. Если его нет, текст переводит Unison, а при недоступности — Google.
settings-translate-into = Язык перевода
settings-translate-fallback = Запасной язык перевода
settings-translate-fallback-desc = Используется, когда текст трека уже на основном языке перевода.
settings-translate-fallback-none = Нет
settings-skip-translation = Не переводить эти языки
settings-skip-translation-desc = Оставлять исходный текст на этих языках. Транслитерация по-прежнему работает.
settings-lyrics-look = Стиль текста
settings-lyrics-look-desc = Текст из другой установленной темы, тогда как остальное приложение сохраняет вашу.
settings-text-size = Размер текста
settings-text-size-desc = Увеличивает или уменьшает текст относительно размера, заданного темой.
settings-larger = Крупнее
settings-smaller = Мельче
settings-line-weight = Насыщенность
settings-line-weight-desc = Насколько жирный текст, вместо значения темы.
settings-theme-default = Как в теме
settings-lyrics-font = Шрифт текста
settings-lyrics-font-desc = Только для строк текста. Транслитерация и перевод остаются шрифтом приложения.
settings-lyrics-font-app = Шрифт приложения
settings-weight-light = Тонкий
settings-weight-regular = Обычный
settings-weight-medium = Средний
settings-weight-semibold = Полужирный
settings-weight-bold = Жирный
settings-weight-extra-bold = Сверхжирный
settings-translation-size = Размер перевода
settings-translation-size-desc = Делает перевод и латиницу крупнее или мельче рядом с текстом. 100 % — как в теме.
settings-quick-line-changes = Быстрая смена строк
settings-quick-line-changes-desc = Следующая строка быстро встаёт на место, как в Better Lyrics. Если выключить, скорость смены определяет тема.
settings-lyrics-full-frame-rate = Тексты с частотой обновления экрана
settings-lyrics-full-frame-rate-desc = Анимирует синхронный текст с частотой экрана, например 144 кадра/с на мониторе 144 Гц вместо 60. Анимация плавнее, но нагрузка на процессор и видеокарту выше.

## Lyrics timing

settings-lyrics-timing = Синхронизация текста
settings-timing-offset = Сдвиг по времени
settings-timing-offset-desc = Сдвигает весь текст на более позднее (+) или раннее (−) время.
settings-word-synced-trim = Поправка синхронизации по словам
settings-word-synced-trim-desc = Дополнительный сдвиг текста, синхронизированного по слогам или словам.
settings-line-synced-trim = Поправка синхронизации по строкам
settings-line-synced-trim-desc = Дополнительный сдвиг текста, синхронизированного по строкам.
settings-later = Позже
settings-earlier = Раньше

## Lyrics sources

settings-netease-source-desc = Ищет трек в NetEase Cloud Music по названию, исполнителю и длительности. Хорошо работает для китайских песен, часто есть перевод на китайский и романизация.
settings-lyrics-sources = Источники текстов
settings-lyrics-sources-note = Источники проверяются в этом порядке. Отключённые пропускаются. Для отдельной песни источник можно выбрать в меню ⋯ экрана «Сейчас играет».
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato) и KuGou (Legato) работают только в официальных сборках Aeri. Остальные источники работают и здесь.
settings-lower = Ниже
settings-higher = Выше

## Appearance

settings-mode-desc-windows = Светлые или тёмные страницы в любой теме. Системный режим следует настройкам приложений в Windows. Экран воспроизведения остаётся тёмным поверх обложки.
settings-mode-desc = Светлые или тёмные страницы в любой теме. Системный режим следует настройкам системы. Экран воспроизведения остаётся тёмным поверх обложки.
settings-mode = Режим
settings-accent-desc-file = Берёт из theme.conf цвет акцента, текста и, по желанию, фона. Изменения применяются через несколько секунд после сохранения. Файл также могут записывать wallust и pywal.
settings-accent-desc-windows = Цвет темы, цвет акцента Windows, цвет из файла или выбранный вами цвет.
settings-accent-desc = Цвет темы, цвет из файла или выбранный вами цвет.
settings-accent-colour = Цвет акцента
settings-edit-file = Изменить файл
settings-custom-accent-colour = Свой цвет акцента
settings-accent-coloured-controls = Акцентный цвет элементов управления
settings-accent-coloured-controls-desc = Окрашивает кнопку воспроизведения и регулятор громкости в цвет акцента, как полосу прогресса.
settings-always-show-seek-knob = Всегда показывать бегунок воспроизведения
settings-always-show-seek-knob-desc = В темах с бегунком он остаётся виден, даже если курсор находится вне полосы прогресса.
settings-waveform-seek-bar = Волновая полоса прокрутки
settings-waveform-seek-bar-desc = Показывает громкость по ходу трека поверх линии прогресса в «Сейчас играет» и в других местах при наведении на линию. Появляется после загрузки трека.
settings-quality-badge = Качество рядом с названием трека
settings-quality-badge-desc = Показывать значок качества звука рядом с названием трека, а не в заголовке «Сейчас играет».
settings-centered-search-bar = Строка поиска по центру
settings-centered-search-bar-desc = Размещает поле поиска посередине верхней панели, а не рядом с кнопками навигации.
settings-artist-column = Столбец исполнителя в списках треков
settings-artist-column-desc = Показывать исполнителей в отдельном столбце на широких списках треков, а не под названием.
settings-playlist-track-numbers = Номера треков в плейлистах
settings-playlist-track-numbers-desc = Показывает порядковый номер каждого трека слева от его обложки в плейлистах.
settings-hide-covers = Скрыть обложки
settings-hide-covers-desc = Оставляет каждую обложку нейтральной плиткой и не загружает изображения, чтобы фон и акцентные цвета брались из темы, а не из трека.
settings-animated-background = Анимированный фон
settings-animated-background-desc = В темах с анимированным фоном обложка альбома медленно движется на заднем плане.
settings-background-speed = Скорость фона
settings-background-speed-desc = Как быстро плывёт фон в темах, где он движется. 100 % — как в теме.
settings-faster = Быстрее
settings-slower = Медленнее
settings-background-brightness = Яркость фона
settings-background-brightness-desc = Делает обложку за «Сейчас играет» и страницами светлее или темнее. 100 % — как в теме.
settings-brighter = Светлее
settings-darker = Темнее
settings-animation-speed = Скорость анимации
settings-animation-speed-desc = Насколько быстро перемещаются и появляются страницы, меню и панели. Текст песни остаётся в такт музыке. 100% — значение темы по умолчанию.
settings-high-refresh = Высокая частота обновления
settings-high-refresh-desc = Воспроизведение и анимации работают с частотой обновления экрана, например 120 кадров/с. Потребляет больше энергии, пока окно видно.
settings-smooth-scrolling = Плавная прокрутка
settings-smooth-scrolling-desc = Щелчки колёсика мыши прокручиваются плавно. Если выключить, каждый щелчок прокручивает сразу. Тачпады работают одинаково в обоих случаях.
settings-always-show-scrollbars = Всегда показывать полосы прокрутки
settings-always-show-scrollbars-desc = Показывать полосы прокрутки даже в темах, которые их скрывают.
settings-compact-collection-actions = Компактные кнопки в заголовке плейлиста
settings-compact-collection-actions-desc = Использует кнопки-значки для Библиотеки и Загрузки, переносит «Выбрать» и «Радио» в дополнительное меню и выносит поиск и «Сортировать» в отдельную строку над треками.
settings-rubber-band-scrolling = Прокрутка с отскоком
settings-rubber-band-scrolling-desc = Страница уходит за верх или низ и возвращается. Если выключить, она останавливается на краях.
settings-flat-background = Плоский фон
settings-flat-background-desc = Один цвет за страницами и экраном «Сейчас играет», без обложки и без градиента.
settings-flat-background-colour = Цвет фона
settings-frosted-glass = Матовое стекло
settings-frosted-glass-desc = В подходящих темах меню и плавающие панели размывают фон под собой. Без эффекта они чуть менее прозрачны.
settings-np-playlist = Ссылка на плейлист в «Сейчас играет»
settings-np-playlist-desc = Когда раздел «Далее» скрыт, показывать плейлист в заголовке. Нажмите на его название, чтобы найти текущую песню.
settings-up-next-beside-lyrics = Очередь рядом с текстом
settings-up-next-beside-lyrics-desc = В «Сейчас играет» кнопки «Текст» и «Очередь» (и клавиши L и Q) могут быть включены одновременно, показывая очередь в столбце рядом с текстом. Требуется широкое окно и тема, показывающая обложку рядом с текстом.
settings-np-look = Вид экрана «Сейчас играет»
settings-np-look-desc = Как экран «Сейчас играет» отображает песню. Точки под обложкой тоже переключают вид.
settings-np-rest = Скрывать элементы управления
settings-np-rest-desc = В «Сейчас играет» кнопки, панель плеера и указатель мыши плавно исчезают, пока играет музыка и нет движения. Пошевелите мышью, чтобы вернуть их.
settings-lyrics-hide-bar = Скрывать панель плеера при показе текста
settings-lyrics-hide-bar-desc = В «Сейчас играет» панель уходит, пока отображается текст. Наведите курсор на нижний край окна, чтобы вернуть её.
settings-lyrics-hide-title = Скрывать название и исполнителя при показе текста
settings-lyrics-hide-title-desc = В «Сейчас играет» обложка отображается отдельно, пока показан текст песни.
settings-classic-title-bar = Классическая строка заголовка
settings-classic-title-bar-desc = Квадратные кнопки окна в правом верхнем углу, а не в вырезе. Кнопки «Сейчас играет» и кнопка аккаунта рядом с ними.
settings-pulse-with-the-music = Пульсация в такт музыке
settings-pulse-with-the-music-desc = В темах с анимированным фоном он увеличивается в такт музыке.
settings-visualizer = Визуализатор
settings-visualizer-desc = Полоски внизу экрана «Сейчас играет» двигаются в такт, цветом акцента.
settings-dim-bright-covers = Затемнять светлые обложки
settings-dim-bright-covers-desc = Затемняет фон светлых обложек, чтобы тексты и названия хорошо читались. Яркость тёмных обложек сохраняется.
settings-font = Шрифт
settings-font-desc = Шрифт всего приложения и текстов песен. Можно выбрать любой установленный шрифт, например подходящий для вашего языка.
settings-themes = Темы
settings-themes-included-note = Каждая тема меняет стиль фона, текста, обложки, панели плеера и всего приложения, и все настройки выше работают в любой из них. В Aeri уже включены эти две темы, а ниже можно установить другие.
settings-zoom = Масштаб
settings-zoom-desc = Меняет масштаб интерфейса. Ctrl + плюс и Ctrl + минус делают то же. Ctrl + 0 возвращает 100%.
settings-window-material-desc = Использует материал Windows 11 вместо фона темы за страницами.
settings-window-material-desc-needs-opengl = Использует материал Windows 11 за страницами. Требуется OpenGL.
settings-window-material = Материал окна
settings-window-material-restart-desc = Материал окна изменится при следующем запуске.
settings-themes-font = Шрифт темы
settings-installed-on-this-pc = Установленные на компьютере
settings-looking-for-fonts = Поиск шрифтов…

## Mini player

settings-pill-mini-player-desc = Экспериментальная функция. При наведении на капсулу появляются кнопки управления. Двойной щелчок возвращает полное окно.
settings-pill-mini-player-desc-needs-opengl = Экспериментальная функция. При наведении на капсулу появляются кнопки управления. Требуется OpenGL.
settings-mini-player = Мини-плеер
settings-auto-mini-player = Переключаться на мини-плеер при потере фокуса
settings-auto-mini-player-desc = Когда вы переходите в другое приложение, окно становится мини-плеером. Возврат в Aeri возвращает полное окно; щелчок по мини-плееру оставляет его.
settings-pill-mini-player = Мини-плеер в форме капсулы
settings-mini-autohide = Скрывать управление само
settings-mini-scroll-action = Действие при прокрутке
settings-mini-scroll-action-desc = Что делает прокрутка колёсиком над мини-плеером.
settings-mini-scroll-volume = Громкость
settings-mini-scroll-seek = Перемотка трека
settings-mini-swipe = Смахнуть в угол
settings-mini-autohide-desc = В режиме текста верхняя панель и управление плеером уходят, остаются только слова. Они возвращаются, когда вы наводите на мини-плеер.
settings-mini-next-line = Показывать следующую строку текста
settings-mini-next-line-desc = Показывает следующую строку под текущей более тусклым цветом, когда обе помещаются.
settings-mini-translation = Показывать перевод текста
settings-mini-translation-desc = Когда перевод включён в разделе «Тексты песен», показывать перевод под каждой строкой на карточке или вместо неё на капсуле.
settings-mini-pill-extended = Оставлять капсулу раскрытой в режиме текста
settings-mini-pill-extended-desc = Мини-плеер остаётся ширины при наведении, пока виден текст, и строке больше места. Наведение всё равно показывает управление.
settings-mini-pill-snap = Прилипание к краям после перетаскивания
settings-mini-pill-snap-desc = Если отпустить капсулу рядом с углом экрана или центром верхнего либо нижнего края, она плавно встанет туда. В любом другом месте она останется там, где вы её оставили.
settings-mini-cover-bg = Фон с обложкой
settings-mini-cover-bg-desc = Обложка трека заполняет карточку мини-плеера, приглушённая за текстом и управлением.
settings-mini-cover-blur = Степень размытия обложки
settings-mini-cover-opacity = Непрозрачность обложки
settings-mini-pill-opacity = Непрозрачность капсулы
settings-mini-pill-opacity-desc = Насколько плотный фон капсулы и карточки без обложки. Текст, обложка и кнопки остаются непрозрачными.
settings-mini-scale = Масштаб мини-плеера
settings-mini-scale-desc = Размер текста, обложки и элементов управления мини-плеера независимо от масштаба главного окна. Ctrl + плюс / минус / 0 также меняют его, пока мини-плеер открыт.
settings-keep-on-top = Поверх других окон
settings-keep-on-top-desc = Мини-плеер остаётся поверх остальных окон.
settings-mini-all-spaces = Показывать на всех рабочих столах
settings-mini-all-spaces-desc = Выключите, чтобы закреплённый мини-плеер оставался на одном рабочем столе.
settings-pill-mini-player-restart-desc = Вид мини-плеера изменится при следующем запуске.
settings-keep-on-top-wayland = Поверх других окон в Wayland
settings-keep-on-top-wayland-desc = Wayland не даёт приложениям держать окно поверх остальных, поэтому приложение открывается через XWayland. Прокрутка тачпада там не продолжается по инерции, а текст может выглядеть мягче при дробном масштабе.
settings-keep-on-top-wayland-restart-desc = Окно изменится при следующем запуске.

## App icon

settings-app-icon-note-linux = Меняет значок в меню приложений, окне и области уведомлений.
settings-app-icon-note = Меняет значок в окне, на панели задач, в области уведомлений и меню «Пуск».
settings-app-icon-note-desktop = Ярлык на рабочем столе установлен для всех пользователей, поэтому он сохраняет значок, с которым был установлен
settings-app-icon = Значок приложения
settings-preview = Предпросмотр
settings-preview-desc = Как значок выглядит на панели задач и в области уведомлений.
settings-app-icon-named = Значок приложения: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Классическая
settings-app-icon-smile-ring = Кольцо-улыбка
settings-app-icon-rust-gear = Шестерёнка Rust
settings-app-icon-waveform = Звуковая волна
settings-app-icon-record = Пластинка
settings-app-icon-lit-line = Светящаяся линия
settings-app-icon-duet = Дуэт
settings-app-icon-warp = Искажение

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Разрешает плагину Stream Deck или другому приложению на этом компьютере управлять воспроизведением и показывать текст песни.
settings-stream-deck-playlists = Управление плейлистами
settings-stream-deck-playlists-desc = Разрешить плагину Stream Deck или другому контроллеру получать список ваших плейлистов и добавлять в них треки.
settings-link-phone = Aeri на телефоне
settings-link = Aeri Link
settings-link-desc = Слушайте музыку на этом компьютере или подключённом телефоне, управляйте одним устройством с другого и держите их синхронизированными в домашней сети.
settings-link-pair = Подключить телефон
settings-link-pair-desc = Получите код для ввода на телефоне. Оба устройства должны быть в одной сети.
settings-link-show-code = Показать код
settings-link-paired = Подключено к { $name }.
settings-link-here-now = Подключено сейчас
settings-link-here-moment = Был в сети только что
settings-link-here-minutes =
    { $count ->
        [one] Был в сети { $count } минуту назад
        [few] Был в сети { $count } минуты назад
        [many] Был в сети { $count } минут назад
       *[other] Был в сети { $count } минуты назад
    }
settings-link-here-hours =
    { $count ->
        [one] Был в сети { $count } час назад
        [few] Был в сети { $count } часа назад
        [many] Был в сети { $count } часов назад
       *[other] Был в сети { $count } часа назад
    }
settings-link-here-days =
    { $count ->
        [one] Был в сети { $count } день назад
        [few] Был в сети { $count } дня назад
        [many] Был в сети { $count } дней назад
       *[other] Был в сети { $count } дня назад
    }
settings-link-forget = Забыть
settings-link-not-forgotten = Не удалось окончательно забыть { $name }, поэтому устройство появится снова при следующем запуске Aeri.
settings-link-your-phone = Ваш телефон
settings-link-open-there = Откройте на нём Aeri для подключения
settings-link-reconnecting = Переподключение…
settings-link-reconnecting-to = Переподключение к { $name }…
settings-link-not-moved = Не удалось перенести воспроизведение на { $name }
settings-link-not-back = Не удалось вернуть воспроизведение с { $name }
settings-link-cant-play = { $name } не может воспроизводить файлы с этого компьютера
settings-link-their-song = Трек на { $name }
settings-link-share-sources = Поделиться моими источниками с { $name }
settings-link-share-sources-desc = Отправляет адреса ваших источников вместе со всеми ключами в них на { $name } по зашифрованному соединению.
settings-link-share-sources-left-out =
    { $count ->
        [one] { $count } источник на самом этом компьютере не включён.
        [few] { $count } источника на самом этом компьютере не включены.
        [many] { $count } источников на самом этом компьютере не включены.
       *[other] { $count } источника на самом этом компьютере не включены.
    }
settings-link-sources-added =
    { $count ->
        [one] Добавлен { $count } источник с { $name }. Он включён, но не используется для загрузок.
        [few] Добавлены { $count } источника с { $name }. Они включены, но не используются для загрузок.
        [many] Добавлено { $count } источников с { $name }. Они включены, но не используются для загрузок.
       *[other] Добавлено { $count } источников с { $name }. Они включены, но не используются для загрузок.
    }
settings-link-share-plays = Делиться историей прослушивания с { $name }
settings-link-share-plays-desc = Отправляет прослушивания из вашей истории на { $name } и принимает его историю по зашифрованному соединению. Выключено, пока вы не включите настройку здесь и на { $name }, так как объединённую историю сложно разделить обратно.
settings-link-sync = Синхронизировать сейчас
settings-link-sync-desc = Отправить на телефоны здешние изменения и запросить тамошние прямо сейчас, не дожидаясь автоматической синхронизации.
settings-link-sync-done = Всё синхронизируемое проверено, телефоны уведомлены.
settings-lastfm-connected = Прослушивания записываются в профиль { $name }.
settings-lastfm-allow = Разрешите доступ для Aeri на странице Last.fm, открывшейся в браузере.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm не получил разрешение вовремя
settings-lastfm-desc = Записывает прослушивания в ваш профиль Last.fm.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm недоступен в этой сборке Aeri.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm завершил ваш сеанс. Подключите его снова в настройках, чтобы продолжить скробблинг.
settings-disconnect = Отключить
settings-connect = Подключить
settings-listenbrainz-connected = Прослушивания отправляются в профиль { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Воспроизводимое отправляется в профиль { $name } на { $server }.
settings-listenbrainz-desc = Отправляет прослушивания в ваш профиль ListenBrainz.
settings-user-token = Токен пользователя
settings-listenbrainz-token-hint = Вставьте токен пользователя ListenBrainz
settings-listenbrainz-token-link = Получить токен на listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = сначала вставьте токен пользователя
settings-listenbrainz-token-refused = ListenBrainz не принял этот токен
settings-listenbrainz-server = Сервер
settings-listenbrainz-server-hint = Оставьте пустым для ListenBrainz или вставьте адрес API другого сервера
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = сервер должен быть веб-адресом, например https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = этот адрес сервера не отвечает как API ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Как в системе ({ $language })
settings-language = Язык
settings-language-desc = Язык интерфейса приложения. Названия песен, имена и разделы YouTube Music отображаются на языке, выбранном ниже в настройках данных о песнях.
settings-language-restart-desc = Язык изменится при следующем запуске приложения.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Данные о песнях
settings-song-info-language = Язык данных о песнях
settings-song-info-language-desc = Язык названий песен, исполнителей, альбомов и разделов YouTube Music, если для них доступен перевод.
settings-song-info-country = Страна для чартов и рекомендаций
settings-song-info-country-desc = Страна, для которой YouTube Music подбирает чарты и рекомендации.
settings-sharing = Общий доступ
settings-youtube-links = Копировать как ссылки YouTube
settings-youtube-links-desc = Скопированные и отправленные ссылки ведут на youtube.com, а не на music.youtube.com.
settings-hidden-home = Скрыто на главной
settings-hidden-home-none = Ничего не скрыто. Чтобы скрыть раздел на главной, нажмите ⋮ рядом с его названием.
settings-hidden-home-show = Показать

## Window

settings-window = Окно
settings-window-on-top = Поверх всех окон
settings-window-on-top-desc = Полное окно остаётся поверх других окон. У мини-плеера есть своя настройка.
settings-open-on = Страница при запуске
settings-open-on-desc = Выбирает страницу при запуске. Для вкладок медиатеки, кроме загрузок, нужен вход. Без входа откроется главная.
settings-home = Главная
settings-close-to-tray-desc-linux = Оставляет значок в области уведомлений. Кнопка × скрывает окно, музыка продолжает играть. Щёлкните по значку, чтобы показать или скрыть окно, или откройте меню, чтобы показать, скрыть окно или выйти. На некоторых рабочих столах, например в GNOME, щелчок открывает меню. Колесо мыши над значком меняет громкость, если окружение рабочего стола передаёт это событие. Щелчок по треку в системных элементах управления воспроизведением тоже возвращает окно. Ctrl+Q закрывает приложение.
settings-close-to-tray-desc-macos = Оставляет значок в строке меню. Кнопка × скрывает окно туда, музыка продолжает играть. Щёлкните по значку, чтобы показать или скрыть окно, или щёлкните правой кнопкой, чтобы скрыть, показать окно или выйти. Прокрутка над значком меняет громкость.
settings-close-to-tray-desc = Оставляет значок в области уведомлений. Кнопка × скрывает окно, музыка продолжает играть. Щёлкните по значку, чтобы показать или скрыть окно, или щёлкните правой кнопкой, чтобы скрыть, показать окно или выйти.
settings-close-to-tray = Сворачивать в область уведомлений
settings-autostart = Открывать при входе в систему
settings-autostart-desc = Запускает приложение при входе в систему. «В трее» также включает «Сворачивать в трей».
settings-autostart-off = Выкл.
settings-autostart-window = В окне
settings-autostart-minimized = Свёрнутым
settings-autostart-tray = В трее
settings-autostart-failed = Не удалось изменить автозапуск: { $error }
settings-tray-click-plays = Нажатие на значок в трее для воспроизведения или паузы
settings-tray-click-plays-desc = Нажатие на значок через мгновение запускает или ставит на паузу вместо показа или скрытия окна. Двойное нажатие показывает или скрывает окно, как и нажатие, когда нечего воспроизводить.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = На этом рабочем столе нет области уведомлений для значка. В GNOME её добавляет расширение AppIndicator.
settings-song-notifications-desc = Показывает название, исполнителя и обложку нового трека, если окно свёрнуто, скрыто в области уведомлений или перекрыто другими окнами.
settings-song-notifications-unavailable = Нужна установленная версия. Windows показывает уведомления только от приложений из меню «Пуск».
settings-song-notifications = Уведомления о треках
settings-media-controls = Элементы управления мультимедиа
settings-media-controls-desc = Показывает трек в системных элементах управления мультимедиа, например в панели, которую Windows показывает для клавиш мультимедиа и громкости. Если выключить, мультимедийные клавиши клавиатуры больше не доходят до приложения.
settings-close-to-tray-restart-desc = В Wayland скрытие и возврат окна через область уведомлений заработают после перезапуска. До этого кнопка × сворачивает окно.
settings-title-bar = Строка заголовка
settings-title-bar-desc = Выбирает, кто рисует строку заголовка и кнопки окна. В автоматическом режиме Aeri рисует свою строку, если среда её не предоставляет, как GNOME в Wayland.
settings-title-bar-restart-desc = Строка заголовка изменится при следующем запуске.
settings-collapse-sidebar = Свернуть боковую панель
settings-collapse-sidebar-desc = Оставляет на боковой панели только значки, чтобы освободить место в узких окнах. Кнопка меню вверху делает то же самое.
settings-draw-with = Отрисовка через { $api }
settings-renderer-restart-desc = Приложение переключится на новый движок отрисовки при следующем запуске.
settings-disable-rtss = Отключить оверлей RTSS
settings-disable-rtss-desc = Попросить RivaTuner Statistics Server не показывать оверлей FPS и датчиков поверх этого окна.
settings-settings-file = Файл настроек
settings-settings-file-desc = Сохраните настройки в файл или загрузите их из файла, например на другом компьютере. Вход и аккаунт в него не входят, как и окно, устройство звука и папка загрузок этого компьютера. Импорт перезапускает приложение.
settings-export-settings = Экспорт…
settings-import-settings = Импорт…
settings-export-settings-title = Экспорт настроек
settings-import-settings-title = Импорт настроек
settings-rtss-restart-desc = Настройка оверлея RTSS вступит в силу при следующем запуске.

## Downloads

settings-downloads = Загрузки
settings-downloads-note = Загружайте треки через их меню, а целые альбомы и плейлисты — с их страниц. Файлы сохраняются с обложкой в лучшем качестве для вашего аккаунта и воспроизводятся даже без подключения к сети.
settings-download-folder = Папка загрузок
settings-change = Изменить
settings-open = Открыть
settings-download-liked = Скачивать понравившиеся треки
settings-download-liked-desc = Понравившиеся треки скачиваются сразу. При включении и при каждом запуске приложения — и те, что ещё не скачаны. Только после входа; около 4 МБ на трек.
settings-keep-downloaded-playlists = Синхронизировать скачанные плейлисты
settings-keep-downloaded-playlists-desc = Скачивание плейлиста также включает «Оставлять скачанным», поэтому треки, добавленные позже, тоже скачиваются. Только после входа.
settings-kept-cleanup = Удалять треки, которые уходят из сохранённых плейлистов
settings-kept-cleanup-desc = Удаляет файл трека, когда он уходит из плейлиста, который оставляют скачанным, или снимают лайк при включённом «Скачивать понравившиеся треки». Треки, которые вы скачали сами или которые есть в другом сохранённом плейлисте, остаются, как и треки, скачанные до включения этой настройки.
settings-folder-per-list = Отдельная папка для каждого альбома и плейлиста
settings-folder-per-list-desc = При скачивании альбома или плейлиста с его страницы или из меню песни сохраняются в папку с его названием. Ранее скачанные песни остаются на своих местах.
settings-folder-per-artist = Класть альбомы в папку исполнителя
settings-folder-per-artist-desc = Если включена настройка выше, папка альбома оказывается внутри папки с именем исполнителя. Альбомы без одного исполнителя на каждом треке и плейлисты остаются в папке загрузок. Уже скачанные альбомы остаются на своих местах.
settings-file-lyrics = Текст в файле
settings-file-lyrics-desc = Скачанные треки содержат текст, который вы видите, для других плееров. Текст с таймингом сохраняется как LRC.
settings-file-lyrics-synced = С таймингом
settings-file-lyrics-plain = Только текст
settings-file-lyrics-off = Нет
settings-file-format = Формат файла
settings-file-format-desc = Для треков, которые вы скачаете с этого момента. AAC воспроизводится почти везде. Opus звучит немного лучше при том же размере, но некоторые плееры и устройства его не воспроизводят.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (с конвертацией)
settings-file-format-mp3-desc = Для треков, которые вы скачаете с этого момента. MP3 играет на любом плеере и устройстве, но его конвертируют из потока YouTube, поэтому он звучит чуть хуже AAC или Opus, а файлы больше.
settings-no-opus = Если у трека нет Opus
settings-no-opus-desc = Некоторые треки есть только в AAC.
settings-no-opus-aac = Сохранить в AAC
settings-no-opus-skip = Пропустить
settings-opus-as-ogg = Сохранять загрузки Opus как .ogg
settings-opus-as-ogg-desc = Использовать расширение .ogg вместо .opus для лучшей совместимости с другими плеерами. Конвертация не выполняется; звук, обложка, метаданные и текст остаются прежними.
settings-opus-as-ogg-prompt =
    { $count ->
        [one] Переименовать и { $count } существующий файл .opus в .ogg?
        [few] Переименовать и { $count } существующих файла .opus в .ogg?
        [many] Переименовать и { $count } существующих файлов .opus в .ogg?
       *[other] Переименовать и { $count } существующих файлов .opus в .ogg?
    }
settings-opus-as-ogg-rename = Переименовать сейчас
settings-opus-as-ogg-keep = Оставить как .opus
settings-opus-as-ogg-renamed =
    { $count ->
        [one] Переименован { $count } файл .opus в .ogg.
        [few] Переименовано { $count } файла .opus в .ogg.
        [many] Переименовано { $count } файлов .opus в .ogg.
       *[other] Переименовано { $count } файлов .opus в .ogg.
    }

## Network

settings-network = Сеть
settings-backup-stream = Резервный поток при остановке песни
settings-backup-stream-desc = Если вы вошли в аккаунт, а YouTube остановил песню для проверки на бота (такое бывает при использовании VPN), воспроизвести её из потока с видео. Расходует больше трафика.
settings-local-network = Искать колонки в вашей сети
settings-local-network-desc = Ищет колонки AirPlay, Chromecast и DLNA (многие телевизоры и умные мониторы поддерживают его) в вашей сети, чтобы воспроизводить на них музыку. Брандмауэр может один раз запросить разрешение для приложения.
settings-local-network-hint = Брандмауэр может спросить, пускать ли приложение
settings-airplay-searching = Поиск колонок…
settings-speakers-searching-more = Ищем ещё…
settings-speakers-none = Колонки не найдены
settings-backup-stream-prompt-title = Воспроизведение остановлено
settings-backup-stream-prompt-body = YouTube остановил эту песню для проверки на бота. Такое бывает при использовании VPN. Резервный поток позволит продолжить воспроизведение. Он содержит видео, поэтому расходует больше трафика.
settings-backup-stream-prompt-enable = Включить и повторить
settings-backup-stream-prompt-settings = Настройки
settings-backup-stream-prompt-dismiss = Не сейчас
settings-proxy = Прокси
settings-proxy-use-system = Использовать параметры Windows
settings-proxy-use-system-system = Использовать параметры системы
settings-proxy-off = Без прокси
settings-proxy-desc = Направляет весь трафик Aeri через прокси, включая треки, тексты, вход и совместное прослушивание.
settings-proxy-windows-uses = В Windows настроен прокси { $proxy }.
settings-proxy-windows-none = В Windows прокси не настроен, поэтому Aeri подключается напрямую.
settings-proxy-environment-sets = В переменных окружения указан прокси { $proxy }.
settings-proxy-environment-none = Переменные HTTPS_PROXY и ALL_PROXY не заданы, поэтому Aeri подключается напрямую.
settings-windows-proxy = Прокси Windows
settings-system-proxy = Системный прокси
settings-proxy-address = Адрес прокси
settings-address = Адрес
settings-saved = Сохранено
settings-save = Сохранить
settings-proxy-password-note = Пароль из адреса сохраняется в диспетчере учётных данных Windows.
settings-proxy-password-note-system = Пароль из адреса хранится в связке ключей системы или, если ей нельзя воспользоваться, в файле, который можете читать только вы.
settings-checking = Проверка…
settings-proxy-test-desc = Проверяет, отвечает ли YouTube Music с этой настройкой.
settings-test-connection = Проверить соединение
settings-test = Проверить
settings-test-working = Соединение работает. YouTube Music ответил за { $ms } мс.
settings-test-failed = Не удалось подключиться: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = это не адрес прокси, например http://127.0.0.1:8080
settings-proxy-scheme = используйте адрес http:// или socks5://
settings-proxy-no-host = в адресе нужен хост
settings-proxy-no-port = в адресе нужен порт, например :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = по адресу { $address } нет ответа. Прокси запущен?
settings-proxy-timed-out = прокси не ответил вовремя.
settings-proxy-sign-in-refused = прокси не принял имя пользователя или пароль.
settings-proxy-not-found = не удалось найти адрес этого прокси.
settings-proxy-restart-desc = Новая настройка прокси применяется при следующем запуске.
settings-dns = DNS over HTTPS
settings-dns-desc = Определять адреса серверов по HTTPS вместо системного DNS. Игнорируется при активном прокси.
settings-dns-desc-macos = Определять адреса серверов по HTTPS вместо системного DNS. Игнорируется при активном прокси; окна входа в macOS по-прежнему используют системный DNS.
settings-dns-system = Использовать системный DNS
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL DNS-over-HTTPS
settings-dns-custom-note = Любой адрес сервера DNS-over-HTTPS по стандарту RFC 8484 (https://).
settings-dns-not-an-address = это не URL DNS-over-HTTPS, например https://1.1.1.1/dns-query
settings-dns-scheme = используйте адрес https://
settings-dns-no-host = в адресе должно быть имя хоста
settings-dns-restart-desc = Новая настройка DNS начнёт действовать при следующем запуске.

## Storage

settings-cache-cleared = Кэш очищен. Освобождено { $size }.
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } МБ
settings-size-gb = { $size } ГБ
settings-size-under-mb = Менее 1 МБ
settings-storage = Хранилище
settings-clearing = Очистка…
settings-measuring = Подсчёт…
settings-cache = Кэш
settings-clear-cache = Очистить кэш
settings-audio-cache = Хранить прослушанные треки на диске
settings-audio-cache-desc = Треки, которые вы слушаете, остаются в кэше, поэтому повторное воспроизведение не скачивает их снова. Скачанное по-прежнему имеет приоритет. Если выключить, сохранённые треки остаются, пока вы не очистите кэш.
settings-audio-cache-limit = Место для прослушанных треков
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = Использовано { $used } из { $limit }
settings-history = Сохранять историю прослушивания
settings-history-desc = Записывает, что и сколько вы слушаете, для вашей статистики. Остаётся на этом компьютере, если вы не делитесь ею с телефоном через Aeri Link. При выключении новые записи не ведутся.
settings-history-data = История прослушивания
settings-clear-history = Очистить историю
settings-export-history = Экспортировать историю
settings-history-cleared = История прослушивания очищена
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] Экспортировано { $count } прослушивание
    [few] Экспортировано { $count } прослушивания
    [many] Экспортировано { $count } прослушиваний
   *[other] Экспортировано { $count } прослушивания
    }

## Keyboard shortcuts

settings-play-pause = Воспроизведение / пауза
settings-space = Пробел
settings-next-previous-song = Следующий / предыдущий трек
settings-ctrl = Ctrl
settings-volume-up-down = Громче / тише
settings-shortcut-seek = На 5 секунд назад / вперёд в треке
settings-shortcut-jump = Перейти к 0%, 10% … 90% трека
settings-shortcut-now-playing = Открыть / закрыть экран воспроизведения
settings-shortcut-device = Переключаться между двумя закреплёнными устройствами вывода
settings-shortcut-like = Поставить «Нравится» играющему треку или снять лайк
settings-shortcut-command-palette = Палитра команд (страницы, настройки, плейлисты и действия)
settings-shortcut-open-settings = Открыть настройки
settings-shortcut-toggle-window = Показать или скрыть окно
settings-other-keyboard-shortcuts = Другие сочетания клавиш в приложении
settings-search = Поиск
settings-shortcut-find-in-list = Найти в списке треков
settings-shift = Shift
settings-lyrics-and-now-playing = Текст и экран воспроизведения
settings-shortcut-queue = Показать / скрыть очередь
settings-shortcut-full-screen = Текст или видео на весь экран
settings-shortcut-video-fill = Заполнить экран видео / вписать видео
settings-mini-player-on-off = Включить / выключить мини-плеер
settings-back-forward = Назад / вперёд
settings-alt = Alt
settings-shortcut-back-forward-mouse = Назад / вперёд с помощью мыши
settings-side-buttons = Боковые кнопки
settings-refresh-the-page = Обновить страницу
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Увеличить / уменьшить масштаб
settings-shortcut-zoom-reset = Вернуть масштаб 100%
settings-shortcut-leave = Выйти из полноэкранного режима, экрана воспроизведения или выбора
settings-shortcut-undo = Отменить то, что предлагает отменить последнее сообщение
settings-shortcut-quit = Выйти, даже если включено сворачивание в область уведомлений
settings-esc = Esc

## Updates

settings-updates = Обновления
settings-updates-dev-build = Обновления доступны в установленной или портативной версии. Сейчас запущена сборка для разработчиков.
settings-checking-for-updates = Проверка обновлений…
settings-up-to-date = Установлена последняя версия ({ $version }).
settings-update-downloading = Загрузка { $version }… { $percent }%
settings-update-ready = Версия { $version } готова. Она установится при закрытии Aeri.
settings-update-available = Доступна версия { $version }. { $step }
settings-update-failed = Не удалось проверить обновления: { $error }
settings-update-rate-limited = { $minutes ->
    [one] GitHub ограничивает проверку обновлений из вашей сети. Попробуйте снова через { $minutes } минуту.
    [few] GitHub ограничивает проверку обновлений из вашей сети. Попробуйте снова через { $minutes } минуты.
    [many] GitHub ограничивает проверку обновлений из вашей сети. Попробуйте снова через { $minutes } минут.
   *[other] GitHub ограничивает проверку обновлений из вашей сети. Попробуйте снова через { $minutes } минуты.
}
settings-version = Версия { $version }.
settings-automatic-updates-desc-packaged = Проверяет наличие новых версий и сообщает об их выходе.
settings-automatic-updates-desc = Загружает новые версии в фоновом режиме и устанавливает их при закрытии приложения.
settings-automatic-updates = Автоматические обновления
settings-update-channel = Канал обновлений
settings-nightly = Ночные сборки
settings-stable = Стабильный
settings-status = Состояние
settings-restart-to-update = Перезапустить для обновления
settings-download = Скачать
settings-check-now = Проверить сейчас
settings-another-copy = Другая копия
settings-another-copy-desc = Aeri также установлен через { $kind }. Команда удаления этой копии: { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = пакет .deb
settings-another-copy-arch = пакет Arch
settings-another-copy-rpm = пакет .rpm
settings-whats-new = Что нового
settings-whats-new-in = Что нового в { $version }

## About

settings-about-tagline = Быстрый нативный клиент для YouTube Music.
settings-copy = Копировать
settings-copy-version-tip = Дважды нажмите, чтобы скопировать версию
settings-version-copied = Версия скопирована
settings-log-files = Файлы журнала
settings-log-files-desc = aeri.log этого запуска и aeri.prev.log предыдущего — чтобы приложить к сообщению об ошибке.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou и Better Lyrics TTML
settings-about-themes-credit = Создано сообществом, многие адаптированы из каталога тем Better Lyrics; на каждой карточке указаны авторы
settings-background = Фон
settings-about-background-credit = Порт Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Шрифты и значки
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
    [one] Уже { $shown } скачивание
    [few] Уже { $shown } скачивания
    [many] Уже { $shown } скачиваний
   *[other] Уже { $shown } скачивания
}
settings-counting-downloads = Подсчёт загрузок…
settings-sing-desc = Загрузка «Петь»: { $size }
settings-sing-none = Не скачано
settings-sing-remove = Удалить
settings-sing-removed = Загрузка «Петь» удалена
settings-sing-remove-failed = Не удалось удалить всю загрузку «Петь»: { $error }
