### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = الملخّص

## The page.

recap-7-days = 7 أيام
recap-30-days = 30 يوماً
recap-this-year = هذا العام
recap-all-time = كل الأوقات
recap-this-account = هذا الحساب
recap-this-computer = الجميع على هذا الكمبيوتر
recap-play-story = تشغيل القصة
recap-share-card = مشاركة البطاقة
recap-error = تعذّرت قراءة سجل الاستماع
recap-history-updating = يجري تحديث سجل الاستماع. حاول مرة أخرى بعد لحظة.
recap-empty = لم يتم تشغيل شيء في هذه الفترة بعد
recap-empty-all = لم يتم تشغيل شيء بعد
recap-empty-desc = يمتلئ ملخّصك أثناء استماعك على هذا الكمبيوتر. تُحتسب الأغنية التي تبلغ مدتها 30 ثانية فأكثر كمرة تشغيل بعد سماع نصفها أو 4 دقائق منها.
recap-empty-go = ابحث عن شيء لتشغيله

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [zero] { $n } دقيقة
        [one] دقيقة واحدة
        [two] دقيقتان
        [few] { $n } دقائق
        [many] { $n } دقيقة
       *[other] { $n } دقيقة
    }
recap-led-by = من الموسيقى، يتصدرها { $artist }.
recap-of-music = من الموسيقى.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    عدت إلى { $song } { $plays ->
        [zero] { $shown } مرة
        [one] مرة واحدة
        [two] مرتين
        [few] { $shown } مرات
        [many] { $shown } مرة
       *[other] { $shown } مرة
    }.
recap-a-day = { $time } في اليوم
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    أكثر بنسبة { $share } من { $period ->
        [week] الأيام السبعة السابقة
        [month] الأيام الثلاثين السابقة
       *[year] هذا الوقت من العام الماضي
    }
recap-less-than =
    أقل بنسبة { $share } من { $period ->
        [week] الأيام السبعة السابقة
        [month] الأيام الثلاثين السابقة
       *[year] هذا الوقت من العام الماضي
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    نحو { $times ->
        [2] ضعفَي
       *[other] { $times } أضعاف
    } ما كان في { $period ->
        [week] الأيام السبعة السابقة
        [month] الأيام الثلاثين السابقة
       *[year] هذا الوقت من العام الماضي
    }
recap-same-as =
    قريب مما كان في { $period ->
        [week] الأيام السبعة السابقة
        [month] الأيام الثلاثين السابقة
       *[year] هذا الوقت من العام الماضي
    }
recap-active-days =
    موسيقى في { $active } من أصل { $days ->
        [zero] { $days } يوم
        [one] يوم واحد
        [two] يومين
        [few] { $days } أيام
        [many] { $days } يوماً
       *[other] { $days } يوم
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = يوماً بيوم
recap-by-week = أسبوعاً بأسبوع
recap-by-month = شهراً بشهر
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = غالباً { $name }
recap-nothing = لم يتم تشغيل شيء
recap-heard-through = دون تخطٍّ أبداً
recap-heard-through-note = شُغّلت { $plays } مرات أو أكثر، حتى النهاية في كل مرة
recap-when = متى تستمع
recap-peak-hours = ساعات الذروة
recap-biggest-day = أكبر يوم
recap-longest-streak = أطول سلسلة
recap-longest-streak-tip =
    أيام متتالية شغّلت فيها شيئاً. حالياً: { $n ->
        [zero] { $n } يوم
        [one] يوم واحد
        [two] يومان
        [few] { $n } أيام
        [many] { $n } يوماً
       *[other] { $n } يوم
    }
recap-finish-rate = شُغّلت حتى النهاية
recap-finish-rate-tip = مرات التشغيل التي وصلت إلى نهاية الأغنية
recap-skip-rate = تم تخطيها
recap-skip-rate-tip = مرات التشغيل التي انتقلت منها خلال 30 ثانية
recap-started-from = بدأت غالباً من
recap-monday = الإثنين
recap-tuesday = الثلاثاء
recap-wednesday = الأربعاء
recap-thursday = الخميس
recap-friday = الجمعة
recap-saturday = السبت
recap-sunday = الأحد
recap-mon = إثن
recap-tue = ثلا
recap-wed = أرب
recap-thu = خمي
recap-fri = جمع
recap-sat = سبت
recap-sun = أحد
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }، { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [zero] { $shown } أغنية
        [one] أغنية واحدة
        [two] أغنيتان
        [few] { $shown } أغانٍ
        [many] { $shown } أغنية
       *[other] { $shown } أغنية
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } د
recap-hours-minutes-short = { $h } س { $m } د
recap-percent = { $n }%
recap-plays =
    { $n ->
        [zero] { $shown } تشغيل
        [one] تشغيل واحد
        [two] تشغيلان
        [few] { $shown } مرات تشغيل
        [many] { $shown } مرة تشغيل
       *[other] { $shown } مرة تشغيل
    }
recap-days =
    { $n ->
        [zero] { $n } يوم
        [one] يوم واحد
        [two] يومان
        [few] { $n } أيام
        [many] { $n } يوماً
       *[other] { $n } يوم
    }
recap-month-1 = يناير
recap-month-2 = فبراير
recap-month-3 = مارس
recap-month-4 = أبريل
recap-month-5 = مايو
recap-month-6 = يونيو
recap-month-7 = يوليو
recap-month-8 = أغسطس
recap-month-9 = سبتمبر
recap-month-10 = أكتوبر
recap-month-11 = نوفمبر
recap-month-12 = ديسمبر
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } ص
recap-hour-pm = { $h } م
recap-period-week = آخر 7 أيام
recap-period-month = آخر 30 يوماً
recap-period-all = كل الأوقات
recap-source-album = الألبومات
recap-source-playlist = قوائم التشغيل
recap-source-artist = الفنانون
recap-source-queue = قائمة الانتظار
recap-source-history = السجل
recap-source-downloads = التنزيلات
recap-source-uploads = الملفات المرفوعة
recap-source-other = مكان آخر

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = المظهر
recap-format-discord = Discord
recap-format-cassette = كاسيت
recap-format-poster = مهرجان
recap-format-mosaic = خريطة الأغلفة
recap-format-fingerprint = أسطوانة
recap-look-cover = من الغلاف
recap-look-paper = ورق دافئ
recap-look-obsidian = أوبسيديان أحادي
recap-look-emerald = زمردي داكن
recap-card-hours =
    { $hours ->
        [zero] { $shown } ساعة
        [one] ساعة واحدة
        [two] ساعتان
        [few] { $shown } ساعات
        [many] { $shown } ساعة
       *[other] { $shown } ساعة
    }
recap-card-hours-short = { $hours } س
recap-card-side-a = الوجه أ
recap-card-side-b = الوجه ب
recap-card-heard-in = استمعت { $time } · { $period }
recap-card-blank-tape = لا شيء على هذا الشريط بعد
recap-top-artists = أكثر الفنانين استماعاً
recap-top-songs = أكثر الأغاني استماعاً
recap-card-led-by = يتصدرها { $artist }
recap-card-record = أخدود لكل يوم في الأسبوع، أكثر سمكاً حيث استمعت
recap-card-loudest = الأكثر نشاطاً الساعة { $hour }
recap-hours-unit =
    { $n ->
        [zero] ساعة
        [one] ساعة
        [two] ساعتان
        [few] ساعات
        [many] ساعة
       *[other] ساعة
    }
recap-minutes-unit =
    { $n ->
        [zero] دقيقة
        [one] دقيقة
        [two] دقيقتان
        [few] دقائق
        [many] دقيقة
       *[other] دقيقة
    }
recap-card-heard-to-end = من مرات التشغيل سُمعت حتى النهاية

## The story.

recap-slide-time = وقتك
recap-slide-artist = فنانك رقم 1
recap-slide-rhythm = إيقاعك
recap-slide-top = أفضل خمسة لديك
recap-story-time-kicker =
    { $period ->
        [week] في آخر 7 أيام استمعت إلى
        [month] في آخر 30 يوماً استمعت إلى
        [year] في { $year } استمعت لمدة
       *[all] حتى الآن استمعت لمدة
    }
recap-story-hours-and-minutes =
    { $h ->
        [zero] ساعة
        [one] ساعة
        [two] ساعتين
        [few] ساعات
        [many] ساعة
       *[other] ساعة
    } و{ $m ->
        [zero] { $m } دقيقة
        [one] دقيقة واحدة
        [two] دقيقتين
        [few] { $m } دقائق
        [many] { $m } دقيقة
       *[other] { $m } دقيقة
    }
recap-story-time-line =
    أي { $daily } في اليوم، مع موسيقى في { $active } من أصل { $days ->
        [zero] { $days } يوم
        [one] يوم واحد
        [two] يومين
        [few] { $days } أيام
        [many] { $days } يوماً
       *[other] { $days } يوم
    }.
recap-story-no-artist = لم يبرز أي فنان بعد. واصل الاستماع.
recap-story-artist-share =
    يمثّل هذا { $share } من كل ما استمعت إليه { $period ->
        [week] في آخر 7 أيام
        [month] في آخر 30 يوماً
        [year] في { $year }
       *[all] حتى الآن
    }.
recap-story-top-song =
    غالباً { $title }: { $plays ->
        [zero] { $plays } تشغيل
        [one] تشغيل واحد
        [two] تشغيلان
        [few] { $plays } مرات تشغيل
        [many] { $plays } مرة تشغيل
       *[other] { $plays } مرة تشغيل
    }
recap-story-stride = ذروة استماعك تكون في
recap-story-no-rhythm = سيظهر إيقاعك بعد أن تستمع قليلاً أكثر.
recap-story-late = في وقت متأخر من الليل، من 10 م إلى 4 ص
recap-story-daytime = في النهار، من 8 ص إلى 6 م
recap-story-in-full =
    { $period ->
        [week] آخر 7 أيام بالتفصيل
        [month] آخر 30 يوماً بالتفصيل
        [year] عام { $year } بالتفصيل
       *[all] استماعك بالتفصيل
    }
recap-story-with-2 = يتصدرها { $a } و{ $b }.
recap-story-with-3 = يتصدرها { $a } و{ $b } و{ $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = الشريحة السابقة
recap-story-next = الشريحة التالية
recap-story-close = إغلاق
recap-save-slide = حفظ الشريحة بصيغة PNG

## Saving pictures.

recap-copy-png = نسخ PNG
recap-save-png = حفظ PNG
recap-save-as = حفظ باسم…
recap-save-note = يحفظ «حفظ PNG» الصورة في مجلد الصور لديك.
recap-saving = جارٍ الحفظ…
recap-making = جارٍ إنشاء الصورة…
recap-copied = تم نسخ الصورة
recap-saved = تم حفظ { $name }
recap-save-failed = تعذّر حفظ الصورة: { $error }
recap-no-pictures-folder = لا يوجد مجلد للصور
