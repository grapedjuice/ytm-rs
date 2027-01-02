### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. عرض الوقت المتبقي
player-time-show-length = { $time }. عرض مدة الأغنية
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }، محتوى صريح
player-live = مباشر

# From the interface-wide catalog (#228).
player-full-screen = ملء الشاشة
player-exit-full-screen = الخروج من وضع ملء الشاشة
player-pip = صورة داخل صورة
player-with-shortcut = { $action } ({ $key })
player-fit-video = ملاءمة الشاشة
player-fill-video = ملء مساحة الشاشة
player-comments = التعليقات
player-likes = الإعجابات · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = الأكثر إعادة
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = الأكثر إعادة · { $time }
player-related = ذات صلة
player-loading-related = جارٍ تحميل المحتوى ذي الصلة…
player-no-related = لا يوجد محتوى ذو صلة لهذه الأغنية
player-related-load-failed = تعذّر تحميل الموسيقى ذات الصلة
player-no-lyrics = لا تتوفّر كلمات لهذه الأغنية
player-video-lyrics = الكلمات متزامنة مع الأغنية: بدّل إلى «أغنية»
player-loading-lyrics = جارٍ تحميل الكلمات…
player-resume-autoscroll = استئناف التمرير التلقائي
player-lyrics-unsynced = هذه الكلمات غير متزامنة
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = نسخ السطر
player-copy-lyrics = نسخ الكلمات
player-lyric-line-copied = تم نسخ السطر
player-lyrics-copied = تم نسخ الكلمات
player-sync-syllable = متزامنة بالمقاطع
player-sync-word = متزامنة بالكلمات
player-sync-line = متزامنة بالأسطر
player-sync-none = غير متزامنة
player-lyrics-source = مصدر الكلمات
player-only-lyrics-source = مصدر الكلمات · تم العثور على مصدر واحد فقط
player-lyrics-source-name = مصدر الكلمات: { $name }
player-lyrics-original-retimed = مضبوط التوقيت من النسخة الأصلية
player-lyrics-from-unison = كلمات من Unison
player-lyrics-submitted-by = أرسلها { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = كلمات { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = كلمات { $names } و{ $last }
player-timing = التوقيت
player-lyrics-later = تأخير الكلمات (+0.1 ث)
player-lyrics-earlier = تقديم الكلمات (−0.1 ث)
player-timing-reset = توقيت كلمات هذه الأغنية. انقر مرتين لإعادة الضبط.
player-translation-language = الترجمة · { $language }
player-nothing-playing = لا يوجد شيء قيد التشغيل
player-full-window = ملء النافذة
player-more = المزيد
player-less = أقل
player-volume-level = مستوى الصوت { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [zero] { $pitch } نصف درجة
    [one] { $pitch } نصف درجة
    [two] { $pitch } نصف درجة
    [few] { $pitch } أنصاف درجات
    [many] { $pitch } نصف درجة
   *[other] { $pitch } نصف درجة
}
player-reverb-amount = الصدى { $percent }%
player-bass-amount = الجهير +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = مُسرَّع
player-sound-saved = محفوظ لهذه الأغنية
player-remember-song = تذكّر لهذه الأغنية
player-playing-playlist = التشغيل من قائمة التشغيل
player-playing-album = التشغيل من الألبوم
player-playing-artist = التشغيل من الفنّان
player-playing-podcast = التشغيل من البودكاست
player-playing-library = التشغيل من المكتبة
player-playing-search = التشغيل من البحث
player-playing-radio = التشغيل من الراديو
player-playing-from = التشغيل من
player-reshuffle = إعادة الخلط
player-shuffle-on = التشغيل العشوائي مفعّل
player-shuffle-off = التشغيل العشوائي متوقف
player-repeat-off = التكرار متوقف
player-repeat-all = تكرار الكل
player-repeat-one = تكرار هذه الأغنية
player-hide-queue = إخفاء قائمة الانتظار
player-show-queue = إظهار قائمة الانتظار
player-play-item = تشغيل { $title }
player-pause-item = إيقاف { $title } مؤقتاً
player-next-song = الأغنية التالية
player-previous-song = الأغنية السابقة
player-added-by = أضافها { $name }
player-play-next = التشغيل تالياً
player-start-radio = بدء محطة راديو
player-go-to-album = الانتقال إلى الألبوم
player-go-to-artist = الانتقال إلى الفنّان
player-sleep-timer = مؤقت النوم
player-sleep-off = متوقف
player-sleep-minutes = { $minutes } د
player-sleep-song-end = نهاية الأغنية
player-search-lyrics = البحث عن الكلمات…
player-reset-lyrics = إعادة الكلمات التلقائية
np-look-theme = الغلاف
np-look-record = أسطوانة
np-look-poster = ملصق
np-look-words = الكلمات فقط
np-look-previous = المظهر السابق
np-look-next = المظهر التالي
# Sing: turns the singer down so you can sing along
sing = غنِّ
sing-tip = غنِّ مع الأغنية: اخفض صوت المغنّي
sing-unavailable = الغناء غير متاح للبودكاست أو البث المباشر أو المقاطع ذات المدة غير المعروفة
sing-intro = يخفض الغناء صوت المغنّي حتى تغنّي مع أي أغنية.
sing-download = يحتاج إلى تنزيل لمرة واحدة بحجم { $size }.
sing-local = يعمل على هذا الجهاز: لا يُرسل شيء إلى أي مكان.
sing-off-idle = لا يعمل شيء أثناء إيقافه.
sing-install = تنزيل
sing-downloading = جارٍ تنزيل { $done } من { $total }
sing-cancel = إلغاء
sing-install-failed = لم يكتمل التنزيل: { $error }
sing-damaged = تلف بعض ملفات الغناء. نزّلها مرة أخرى لإصلاحها.
sing-turn-on = تشغيل
sing-turn-off = إيقاف
sing-reset = إعادة ضبط
sing-vocals = الأصوات
sing-preparing = جارٍ تجهيز الأصوات…
sing-full = الأصوات كاملة: لا يعمل شيء.
sing-failed = توقّف الغناء: { $error }
sing-out-of-step = لم تتوافق الأصوات مع هذه الأغنية، لذا تُشغَّل كما هي.
sing-jam = تسمع هذا أنت فقط، وليس الآخرون في الجلسة.
sing-model = أي أصوات
sing-model-all = كل الأصوات
sing-model-lead = الصوت الرئيسي فقط
sing-model-all-desc = يزيل كل صوت، بما في ذلك الأصوات المساندة.
sing-model-lead-desc = يبقي الأصوات المساندة والتناغمات. قد يبقى صوت رئيسي مضاعف أو متعدد الطبقات.
