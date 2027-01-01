### App interface.

window-update-ready = التحديث جاهز

ui-off = متوقف
ui-none = لا شيء
ui-loud = عالٍ
ui-normal = عادي
ui-quiet = هادئ
ui-crossfeed-light = خفيف
ui-crossfeed-medium = متوسط
ui-crossfeed-strong = قوي
ui-mode-light = فاتح
ui-mode-dark = داكن
ui-system = النظام
ui-theme = السمة
ui-from-file = من ملف
ui-automatic = تلقائي
window-system-titlebar = شريط النظام
window-app-titlebar = شريط Aeri
window-minimize = تصغير
window-maximize = تكبير
# macOS menu bar: the app menu's item that opens Settings, the Window menu and its Close.
window-mac-settings = الإعدادات…
window-mac-window = نافذة
window-mac-close = إغلاق
window-restore = استعادة
window-tray-hide = إخفاء Aeri
window-tray-show = إظهار Aeri
window-quit = إنهاء
window-startup-error-title = تعذّر فتح Aeri
window-startup-error-log = كُتبت التفاصيل في { $path }.
window-update-available = يتوفّر تحديث
window-release-available = يتوفّر الإصدار { $version } من Aeri
window-update-to = أعد التشغيل للتحديث إلى Aeri { $version }
window-release-notes-github = ملاحظات الإصدار الكاملة على GitHub
window-current-version = الإصدار الذي تستخدمه حالياً.
window-loading-notes = جارٍ تحميل ملاحظات الإصدار…
window-later = لاحقاً
window-updated = تم التحديث إلى { $version }
window-what-changed = إليك ما تغيّر.
# Last in the card shown after updating, for the changes it leaves out.
window-more-changes = { $count ->
    [zero] + { $count } تغيير إضافي
    [one] + تغيير واحد إضافي
    [two] + تغييران إضافيان
    [few] + { $count } تغييرات إضافية
    [many] + { $count } تغييراً إضافياً
   *[other] + { $count } تغيير إضافي
}
window-dismiss = تجاهل
window-all-notes = عرض كل الملاحظات
window-got-it = حسناً
window-installed-when-closed = الإصدار { $version } جاهز، وسيُثبّت عند إغلاق التطبيق.
window-notes-status = أنت تستخدم الإصدار { $version }. { $step }
window-package-instructions = نزّل الحزمة الجديدة وثبّتها باستخدام sudo pacman -U.
window-package-download = نزّل ملف ‎.deb الجديد وافتحه لتثبيته فوق الإصدار الحالي.
window-package-rpm = نزّل ملف .rpm الجديد وثبّته فوق هذه النسخة، باستخدام sudo dnf install على Fedora أو sudo zypper install --oldpackage --allow-unsigned-rpm على openSUSE.
window-package-appimage = نزّل ملف AppImage الجديد واستخدمه بدل هذا.
window-package-flatpak = تُحدَّث هذه النسخة عبر Flatpak: شغّل flatpak update، أو راجع متجر البرامج.
window-keyboard-volume-up = رفع مستوى الصوت
window-keyboard-volume-down = خفض مستوى الصوت
widget-pin-playlist = تثبيت قائمة التشغيل
widget-unpin-playlist = إلغاء تثبيت قائمة التشغيل
widget-hide-from-sidebar = إخفاء من الشريط الجانبي
widget-show-in-sidebar = إظهار في الشريط الجانبي
widget-pin-speed-dial = تثبيت في استمع مجدداً
widget-unpin-speed-dial = إلغاء التثبيت من استمع مجدداً
widget-not-interested = غير مهتم
widget-show-in-folder = إظهار في المجلد
widget-delete-download = حذف من مجلد التنزيلات
palette-pages = الصفحات
palette-actions = الإجراءات
palette-title = لوحة الأوامر
palette-search = البحث في الصفحات والإعدادات وقوائم التشغيل والإجراءات
palette-search-for = البحث عن «{ $query }»
