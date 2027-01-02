### Options and descriptions used in Settings.

extra-renderer-desc = Використовує { $api } (wgpu) замість OpenGL. Потребує приблизно втричі більше пам’яті. Спробуйте, якщо OpenGL відображає інтерфейс із помилками. Якщо { $api } не запуститься, застосунок повернеться до OpenGL.
extra-channel-release-desc = Стабільні випуски придатні для щоденного використання. В експериментальних нічних збірках можливі збої.
extra-theme-accessible-name = Тема: { $name }
extra-built-in = Вбудована
extra-theme-author = Автор: { $name }
extra-theme-source = Джерело: { $source }
extra-system-shortcuts = Глобальні комбінації клавіш
extra-system-shortcuts-desc = Працюють, навіть якщо активний інший застосунок або вікно згорнуто чи приховано в області сповіщень.
extra-shortcut-failed = Не вдалося зберегти комбінацію клавіш
extra-shortcut-missing = Натискання не зареєстровано. Можливо, комбінацію використовує інший застосунок. Спробуйте іншу.
extra-shortcut-hold = Утримуйте також { $keys }, щоб не перехоплювати введення в інших застосунках.
extra-shortcut-occupied = Уже призначено дії «{ $command }».
extra-shortcut-press = Натисніть нову комбінацію клавіш.
extra-shortcut-wait = Очікування натискання
extra-shortcuts-wayland = Wayland не дозволяє зчитувати натискання у фоновому режимі. Для керування Aeri використовуйте мультимедійні клавіші стільниці.
extra-shortcuts-blocked = Система не дозволила Aeri зареєструвати комбінації клавіш.
extra-unavailable-here = Тут недоступно
extra-shortcut-app-conflict = Можливо, використовується іншим застосунком
extra-reset = Скинути
extra-shortcut-clear = Очистити
extra-shortcuts-on = Використовувати глобальні комбінації клавіш
extra-shortcuts-focused = Лише поки це вікно на передньому плані
extra-shortcuts-focused-desc = Коли на передньому плані інший застосунок, ці клавіші отримує він. Показати чи приховати вікно все одно працює.
themes-installed = Установлено
themes-remove = Видалити
themes-update-available = Доступне оновлення
themes-import = Імпортувати файл теми
themes-community = Теми від спільноти
themes-popular = Популярні
themes-new = Нові
themes-show-more = Показати більше
themes-all-installed = У вас уже є всі ці теми.
themes-browse = Усі теми
themes-downloads = { $count ->
    [one] 1 завантаження
    [few] { $count } завантаження
    [many] { $count } завантажень
   *[other] { $count } завантаження
    }
themes-by-and-downloads = від { $name } · { $downloads }
themes-by-and-age = від { $name } · { $age }
themes-age-today = сьогодні
themes-age-yesterday = вчора
themes-age-days =
    { $count ->
        [one] { $count } день тому
        [few] { $count } дні тому
        [many] { $count } днів тому
       *[other] { $count } дня тому
    }
themes-age-weeks =
    { $count ->
        [one] { $count } тиждень тому
        [few] { $count } тижні тому
        [many] { $count } тижнів тому
       *[other] { $count } тижня тому
    }
themes-age-months =
    { $count ->
        [one] { $count } місяць тому
        [few] { $count } місяці тому
        [many] { $count } місяців тому
       *[other] { $count } місяця тому
    }
themes-age-years =
    { $count ->
        [one] { $count } рік тому
        [few] { $count } роки тому
        [many] { $count } років тому
       *[other] { $count } року тому
    }
themes-link-install = Установити цю тему
themes-applied = Тему { $name } застосовано
themes-installed-toast = Установлено: { $name }
themes-updated = Тему «{ $name }» оновлено
themes-updated-several =
    { $count ->
        [one] { $count } тему оновлено
        [few] { $count } теми оновлено
        [many] { $count } тем оновлено
       *[other] { $count } тем оновлено
    }
themes-update-failed = Не вдалося оновити { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] Не вдалося оновити { $count } тему. { $reason }
        [few] Не вдалося оновити { $count } теми. { $reason }
        [many] Не вдалося оновити { $count } тем. { $reason }
       *[other] Не вдалося оновити { $count } тем. { $reason }
    }
themes-removed = Видалено: { $name }
themes-remove-failed = Не вдалося видалити { $name }
themes-already-included = { $name } уже входить до набору
themes-failed-unreachable = Не вдалося зв’язатися із сайтом тем. Перевірте з’єднання і спробуйте ще раз.
themes-failed-no-site = Установлення тем із сайту поки недоступне.
themes-failed-not-found = Цю тему не знайдено. Можливо, її видалили.
themes-failed-newer = Для цієї теми потрібна новіша версія Aeri.
themes-failed-invalid = Це не файл теми.
themes-failed-save = Не вдалося зберегти тему.
