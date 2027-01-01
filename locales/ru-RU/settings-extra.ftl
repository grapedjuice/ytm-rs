### Options and descriptions used in Settings.

extra-renderer-desc = Использует { $api } (wgpu) вместо OpenGL. Требует примерно втрое больше памяти. Попробуйте, если OpenGL отрисовывает интерфейс с ошибками. При сбое { $api } приложение вернётся к OpenGL.
extra-channel-release-desc = Стабильные выпуски подходят для ежедневного использования. В экспериментальных ночных сборках возможны сбои.
extra-theme-accessible-name = Тема: { $name }
extra-built-in = Встроенная
extra-theme-author = Автор: { $name }
extra-theme-source = Источник: { $source }
extra-system-shortcuts = Глобальные сочетания клавиш
extra-system-shortcuts-desc = Работают, даже если активно другое приложение или окно свёрнуто либо скрыто в области уведомлений.
extra-shortcut-failed = Не удалось сохранить сочетание клавиш
extra-shortcut-missing = Нажатие не зарегистрировано. Возможно, сочетание занято другим приложением. Попробуйте другое.
extra-shortcut-hold = Удерживайте также { $keys }, чтобы не перехватывать ввод в других приложениях.
extra-shortcut-occupied = Уже назначено действию «{ $command }».
extra-shortcut-press = Нажмите новое сочетание клавиш.
extra-shortcut-wait = Ожидание нажатия
extra-shortcuts-wayland = Wayland не даёт считывать нажатия в фоне. Для управления Aeri используйте мультимедийные клавиши рабочего стола.
extra-shortcuts-blocked = Система не разрешила Aeri зарегистрировать сочетания клавиш.
extra-unavailable-here = Здесь недоступно
extra-shortcut-app-conflict = Возможно, занято другим приложением
extra-reset = Сбросить
extra-shortcut-clear = Очистить
extra-shortcuts-on = Использовать глобальные сочетания клавиш
extra-shortcuts-focused = Только пока это окно на переднем плане
extra-shortcuts-focused-desc = Когда на переднем плане другое приложение, эти клавиши получает оно. Показать или скрыть окно по-прежнему работает.
themes-installed = Установлено
themes-remove = Удалить
themes-update-available = Доступно обновление
themes-import = Импортировать файл темы
themes-community = Темы от сообщества
themes-popular = Популярные
themes-new = Новые
themes-show-more = Показать ещё
themes-all-installed = У вас уже установлены все эти темы.
themes-browse = Все темы
themes-downloads = { $count ->
    [one] 1 скачивание
    [few] { $count } скачивания
    [many] { $count } скачиваний
   *[other] { $count } скачивания
    }
themes-by-and-downloads = от { $name } · { $downloads }
themes-by-and-age = от { $name } · { $age }
themes-age-today = сегодня
themes-age-yesterday = вчера
themes-age-days =
    { $count ->
        [one] { $count } день назад
        [few] { $count } дня назад
        [many] { $count } дней назад
       *[other] { $count } дня назад
    }
themes-age-weeks =
    { $count ->
        [one] { $count } неделю назад
        [few] { $count } недели назад
        [many] { $count } недель назад
       *[other] { $count } недели назад
    }
themes-age-months =
    { $count ->
        [one] { $count } месяц назад
        [few] { $count } месяца назад
        [many] { $count } месяцев назад
       *[other] { $count } месяца назад
    }
themes-age-years =
    { $count ->
        [one] { $count } год назад
        [few] { $count } года назад
        [many] { $count } лет назад
       *[other] { $count } года назад
    }
themes-link-install = Установить эту тему
themes-applied = Тема { $name } применена
themes-installed-toast = Установлено: { $name }
themes-updated = Тема «{ $name }» обновлена
themes-updated-several =
    { $count ->
        [one] { $count } тема обновлена
        [few] { $count } темы обновлены
        [many] { $count } тем обновлено
       *[other] { $count } тем обновлено
    }
themes-update-failed = Не удалось обновить { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Не удалось обновить { $count } тему. { $reason }
        [few] Не удалось обновить { $count } темы. { $reason }
        [many] Не удалось обновить { $count } тем. { $reason }
       *[other] Не удалось обновить { $count } тем. { $reason }
    }
themes-removed = Удалено: { $name }
themes-remove-failed = Не удалось удалить { $name }
themes-already-included = { $name } уже входит в набор
themes-failed-unreachable = Не удалось связаться с сайтом тем. Проверьте подключение и повторите попытку.
themes-failed-no-site = Установка тем с сайта пока недоступна.
themes-failed-not-found = Эта тема не найдена. Возможно, её удалили.
themes-failed-newer = Для этой темы нужна более новая версия Aeri.
themes-failed-invalid = Это не файл темы.
themes-failed-save = Не удалось сохранить тему.
