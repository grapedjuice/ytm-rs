### App interface.

window-update-ready = Оновлення готове

ui-off = Вимк.
ui-none = Немає
ui-normal = Звичайний
ui-quiet = Тихий
ui-crossfeed-light = Слабкий
ui-crossfeed-medium = Середній
ui-crossfeed-strong = Сильний
ui-mode-light = Світлий
ui-mode-dark = Темний
ui-system = Із системи
ui-theme = Тема
ui-from-file = Із файлу
ui-automatic = Автоматично
window-system-titlebar = Системний
window-app-titlebar = Від ytm-rs
window-minimize = Згорнути
window-maximize = Розгорнути
window-restore = Відновити розмір
window-tray-hide = Приховати YT Music
window-tray-show = Показати YT Music
window-quit = Вийти
window-update-available = Доступне оновлення
window-release-available = Вийшла версія ytm-rs { $version }
window-update-to = Перезапустіть для оновлення до ytm-rs { $version }
window-release-notes-github = Повний список змін на GitHub
window-current-version = Поточна версія.
window-loading-notes = Завантаження списку змін…
window-later = Пізніше
window-updated = Оновлено до { $version }
window-what-changed = Що змінилося в цій версії.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [one] + ще { $count } зміна
    [few] + ще { $count } зміни
    [many] + ще { $count } змін
   *[other] + ще { $count } зміни
}
window-dismiss = Закрити
window-all-notes = Усі зміни
window-got-it = Зрозуміло
window-installed-when-closed = Версія { $version } готова. Вона встановиться після закриття застосунку.
window-notes-status = Установлено версію { $version }. { $step }
window-package-instructions = Завантажте новий пакунок і встановіть його командою sudo pacman -U.
window-package-download = Завантажте й відкрийте новий файл .deb для встановлення.
window-package-rpm = Завантажте новий .rpm і встановіть його поверх цієї копії за допомогою sudo dnf install у Fedora або sudo zypper install --oldpackage --allow-unsigned-rpm в openSUSE.
window-package-appimage = Завантажте новий AppImage і використовуйте його замість цього.
window-package-flatpak = Ця копія оновлюється через Flatpak: виконайте flatpak update або перевірте крамницю програм.
window-keyboard-volume-up = Збільшити гучність
window-keyboard-volume-down = Зменшити гучність
widget-pin-playlist = Закріпити список відтворення
widget-unpin-playlist = Відкріпити список відтворення
widget-show-in-folder = Показати в папці
widget-delete-download = Видалити з папки завантажень
palette-pages = Сторінки
palette-actions = Дії
palette-title = Палітра команд
palette-search = Пошук сторінок, налаштувань, списків і дій
palette-search-for = Шукати «{ $query }»
