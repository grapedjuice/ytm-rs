### Shared labels, player controls and list actions.

ui-try-again = حاول مرة أخرى
ui-new-playlist = قائمة تشغيل جديدة
ui-play = تشغيل
ui-play-all = تشغيل الكل
ui-pause = إيقاف مؤقت
ui-resume = استئناف
ui-resume-from = المتابعة من { $title }
ui-previous = السابق
ui-next = التالي
ui-shuffle = عشوائي
ui-shuffle-play = تشغيل عشوائي
ui-repeat = تكرار
ui-radio = راديو
ui-seek = تقديم أو تأخير
ui-loop-start = بدء التكرار هنا
ui-loop-end = إنهاء التكرار هنا
ui-loop-stop = إيقاف التكرار
ui-volume = مستوى الصوت
ui-mute = كتم الصوت
ui-unmute = إلغاء كتم الصوت
ui-song = أغنية
ui-video = فيديو
ui-artist = فنان
ui-album = ألبوم
ui-title = العنوان
# Song info and Now playing: the playing song's audio. Codec names (Opus, AAC, MP3, FLAC) stay as they are.
ui-audio-quality = الصوت
ui-audio-kbps = { $kbps } kbps
ui-audio-bits = { $bits }-bit
ui-audio-khz = { $khz } kHz
ui-audio-origin-stream = بث YouTube Music
ui-audio-origin-premium = بث Premium
ui-audio-origin-downloaded = منزَّل (.{ $ext })
ui-audio-origin-podcast = بودكاست
ui-audio-origin-cached = بث YouTube Music، محفوظ على القرص
ui-audio-origin-cached-premium = بث Premium، محفوظ على القرص
# $name: what one of the listener's own audio sources calls itself.
ui-audio-origin-source = من { $name }
ui-audio-more = انقر لمعلومات الأغنية
ui-duration = المدة
ui-duration-seconds = { $seconds } ث
ui-duration-minutes = { $minutes } د
ui-duration-minutes-seconds = { $minutes } د، { $seconds } ث
ui-duration-hours = { $hours } س
ui-duration-hours-minutes = { $hours } س، { $minutes } د
ui-duration-days = { $days ->
    [zero] { $days } يوم
    [one] يوم واحد
    [two] يومان
    [few] { $days } أيام
    [many] { $days } يوماً
   *[other] { $days } يوم
    }
ui-duration-days-hours = { $days ->
    [zero] { $days } يوم
    [one] يوم واحد
    [two] يومان
    [few] { $days } أيام
    [many] { $days } يوماً
   *[other] { $days } يوم
    }، { $hours } س
ui-now-playing = قيد التشغيل الآن
ui-open-now-playing = فتح شاشة التشغيل الحالية
ui-close-now-playing = إغلاق شاشة التشغيل الحالية
ui-queue = قائمة الانتظار
ui-up-next = التالي في الانتظار
ui-close-queue = إغلاق قائمة الانتظار
ui-clear-queue = مسح قائمة الانتظار
ui-save-queue = حفظ قائمة الانتظار في قائمة تشغيل
ui-empty-queue = لا يوجد شيء في قائمة الانتظار بعد
ui-auto-similar = تشغيل أغنية مشابهة تلقائياً
ui-add-queue = إضافة إلى قائمة الانتظار
ui-remove-queue = إزالة من قائمة الانتظار
ui-add-playlist = إضافة إلى قائمة التشغيل
ui-suggested-songs = أغانٍ مقترحة
ui-suggested-refresh = تحديث
ui-suggested-add = إضافة إلى قائمة التشغيل هذه
ui-remove-playlist = إزالة من قائمة التشغيل
ui-save-library = حفظ في المكتبة
ui-remove-library = إزالة من المكتبة
ui-like = إعجاب
ui-like-song = الإعجاب بالأغنية
ui-dislike-song = عدم الإعجاب بالأغنية
ui-hide-song = إخفاء الأغنية
ui-unhide-song = إظهار الأغنية
ui-unlike = إزالة الإعجاب
ui-remove-dislike = إزالة عدم الإعجاب
ui-undo = تراجع
ui-undo-shortcut = تراجع (Ctrl+Z)
ui-done = تم
ui-select = تحديد
ui-select-songs = تحديد أغانٍ
ui-selected-songs = الأغاني المحددة
ui-selected-count = المحدد: { $count }
ui-select-none = إلغاء التحديد
ui-select-all = تحديد الكل
ui-done-selecting = إنهاء التحديد
ui-options = خيارات
ui-more-options = خيارات إضافية
ui-song-options = خيارات الأغنية
ui-share = مشاركة
ui-edit = تعديل
ui-delete = حذف
ui-remove = إزالة
ui-cancel = إلغاء
ui-close = إغلاق
ui-copy-link = نسخ الرابط
ui-create = إنشاء
ui-collaborate = تعاون
ui-song-info = معلومات الأغنية
ui-subscribe = اشتراك
ui-subscribed = مشترك
ui-loading = جارٍ التحميل…
ui-downloaded = تم التنزيل
ui-stopping = جارٍ الإيقاف…
ui-cancel-download = إلغاء التنزيل
ui-download-progress = جارٍ تنزيل { $done } من { $total }
ui-download-count-progress = { $done } من { $total } أغانٍ
ui-all-downloaded = جميع المقاطع الصوتية موجودة على هذا الكمبيوتر
ui-export-playlist = تصدير
ui-all-episodes-downloaded = جميع الحلقات موجودة على هذا الكمبيوتر
ui-keep-downloaded = إبقاء التنزيل
ui-mini-shortcut = المشغّل المصغّر (Ctrl+M)
ui-back-normal = العودة إلى الوضع العادي
ui-find-list = البحث في هذه القائمة
ui-find-count = { $found } من { $total }
ui-sort = فرز
ui-sort-by = الفرز حسب: { $name }
ui-sorting = جارٍ الفرز…
ui-recently-liked = التي أعجبتك مؤخراً
ui-recently-played = التي تم تشغيلها مؤخراً
ui-recently-added = المضافة مؤخراً
ui-custom-order = ترتيب مخصص
ui-newest-first = الأحدث أولاً
ui-oldest-first = الأقدم أولاً
ui-recent = حديثة
ui-preview-album-cover = معاينة غلاف الألبوم
