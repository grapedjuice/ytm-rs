### App interface.

window-update-ready = Обновление готово

ui-off = Выкл.
ui-none = Нет
ui-loud = Громкий
ui-normal = Обычный
ui-quiet = Тихий
ui-crossfeed-light = Слабый
ui-crossfeed-medium = Средний
ui-crossfeed-strong = Сильный
ui-mode-light = Светлый
ui-mode-dark = Тёмный
ui-system = Из системы
ui-theme = Тема
ui-from-file = Из файла
ui-automatic = Автоматически
window-system-titlebar = Системная
window-app-titlebar = От Aeri
window-minimize = Свернуть
window-maximize = Развернуть
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = Настройки…
window-mac-window = Окно
window-mac-close = Закрыть
window-restore = Восстановить размер
window-tray-hide = Скрыть Aeri
window-tray-show = Показать Aeri
window-quit = Выход
window-startup-error-title = Не удалось открыть Aeri
window-startup-error-log = Подробности записаны в { $path }.
window-update-available = Доступно обновление
window-release-available = Вышла версия Aeri { $version }
window-update-to = Перезапустите для обновления до Aeri { $version }
window-release-notes-github = Полный список изменений на GitHub
window-current-version = Текущая версия.
window-loading-notes = Загрузка списка изменений…
window-later = Позже
window-updated = Обновлено до { $version }
window-what-changed = Что изменилось в этой версии.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + ещё { $count } изменение
    [few] + ещё { $count } изменения
    [many] + ещё { $count } изменений
   *[other] + ещё { $count } изменения
}
window-dismiss = Закрыть
window-all-notes = Все изменения
window-got-it = Понятно
window-installed-when-closed = Версия { $version } готова. Она установится при закрытии приложения.
window-notes-status = Установлена версия { $version }. { $step }
window-package-instructions = Скачайте новый пакет и установите его с помощью sudo pacman -U.
window-package-download = Скачайте и откройте новый файл .deb для установки.
window-package-rpm = Скачайте новый .rpm и установите его поверх этой копии с помощью sudo dnf install в Fedora или sudo zypper install --oldpackage --allow-unsigned-rpm в openSUSE.
window-package-appimage = Скачайте новый AppImage и используйте его вместо этого.
window-package-flatpak = Эта копия обновляется через Flatpak: выполните flatpak update или проверьте магазин приложений.
window-keyboard-volume-up = Увеличить громкость
window-keyboard-volume-down = Уменьшить громкость
widget-pin-playlist = Закрепить плейлист
widget-unpin-playlist = Открепить плейлист
widget-hide-from-sidebar = Скрыть с боковой панели
widget-show-in-sidebar = Показать на боковой панели
widget-pin-speed-dial = Закрепить в «Послушать снова»
widget-unpin-speed-dial = Открепить из «Послушать снова»
widget-not-interested = Не интересно
widget-show-in-folder = Показать в папке
widget-delete-download = Удалить из папки загрузок
palette-pages = Страницы
palette-actions = Действия
palette-title = Палитра команд
palette-search = Поиск страниц, настроек, плейлистов и действий
palette-search-for = Искать «{ $query }»
