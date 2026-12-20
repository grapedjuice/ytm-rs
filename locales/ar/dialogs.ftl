### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = مسح ذاكرة التخزين المؤقت؟
dialog-cache-freed-size = سيؤدي هذا إلى تحرير { $size }.
dialog-cache-frees-space = سيؤدي هذا إلى تحرير مساحة.
dialog-delete-playlist-title = حذف قائمة التشغيل؟
dialog-delete-playlist = حذف قائمة التشغيل
dialog-delete-upload-title = حذف الملف المرفوع؟
dialog-delete-upload = حذف الملف المرفوع
dialog-name = الاسم
dialog-my-playlist = قائمتي
dialog-search-playlists = ابحث في قوائم التشغيل
dialog-private-desc = خاصة · يمكن لك وحدك رؤيتها
dialog-playlist-name = اسم قائمة التشغيل
dialog-description = الوصف
dialog-optional-description = إضافة وصف اختياري
dialog-visibility = الرؤية
dialog-private = خاصة
dialog-unlisted = غير مدرجة
dialog-public = عامة
dialog-visibility-prompt = لم تتغير. اختر خياراً لتغيير من يمكنه رؤيتها.
dialog-turn-off = إيقاف
dialog-stop-collaboration = إيقاف التعاون؟
dialog-stop-collaboration-desc = ستتم إزالة المساهمين من قائمة التشغيل، بينما تبقى الأغاني التي أضافوها.
dialog-collaboration-allow = يمكن للمساهمين إضافة أغانٍ.
dialog-collaboration-allow-private = يمكن للمساهمين إضافة أغانٍ، مما يجعل قائمة التشغيل الخاصة هذه غير مدرجة.
dialog-new-collaborators = السماح بمساهمين جدد
dialog-new-collaborators-desc = أوقف هذا الخيار لمنع انضمام أشخاص جدد عبر الرابط.
dialog-copy-invite = نسخ رابط الدعوة
dialog-invite-copied = تم نسخ رابط الدعوة. يمكن لأي شخص يفتحه إضافة أغانٍ.
dialog-invite-instructions = أرسل الرابط إلى الأشخاص الذين تريد إضافتهم. سينضمون عبر YouTube Music.
dialog-invites-off = لا يمكن للمساهمين الجدد الانضمام. فعّل «السماح بمساهمين جدد» للحصول على رابط دعوة.
dialog-collaborators = المساهمون
dialog-no-collaborators = لم ينضم أحد بعد.
dialog-no-credits = لا توجد اعتمادات لهذه الأغنية في YouTube Music. تتوفر الاعتمادات للأغاني فقط، وليس لمقاطع الفيديو.
dialog-credits-failed = تعذّر تحميل الاعتمادات.
dialog-delete-playlist-body = ستتم إزالة «{ $title }» من مكتبتك على YouTube Music. لا يمكن التراجع عن هذا الإجراء.
dialog-delete-upload-body = سيتم حذف «{ $title }» من ملفاتك المرفوعة على YouTube Music. لا يمكن التراجع عن هذا الإجراء.
dialog-download-count = تنزيل ({ $count })
dialog-edit-playlist = تعديل قائمة التشغيل
dialog-picture = الصورة
dialog-change-picture = تغيير الصورة
dialog-remove-picture = إزالة
dialog-download-body = الأغاني المتبقية للتنزيل: { $count }. تعمل التنزيلات في الخلفية وتبدأ بالأغنية الحالية.
dialog-download-collection-body = الأغاني المتبقية للتنزيل من «{ $title }»: { $count }. تعمل التنزيلات في الخلفية وتبدأ بالأغنية الحالية.
dialog-add-duplicates-title = موجودة بالفعل في قائمة التشغيل
dialog-add-duplicates-some = بعض هذه الأغاني موجود بالفعل في «{ $title }». أتضيفها على أي حال؟
dialog-add-duplicates-body =
    { $count ->
        [zero] { $more ->
            [0] لا أغاني جديدة: الأغاني المحددة موجودة بالفعل في «{ $title }»: { $songs }. أتضيفها على أي حال؟
           *[other] لا أغاني جديدة: الأغاني المحددة موجودة بالفعل في «{ $title }»: { $songs } و{ $more } أخرى. أتضيفها على أي حال؟
        }
        [one] «{ $songs }» موجودة بالفعل في «{ $title }». أتضيفها على أي حال؟
        [two] «{ $songs }» موجودتان بالفعل في «{ $title }». أتضيفهما على أي حال؟
        [few] { $more ->
            [0] هذه { $count } أغانٍ موجودة بالفعل في «{ $title }»: { $songs }. أتضيفها على أي حال؟
           *[other] هذه { $count } أغانٍ موجودة بالفعل في «{ $title }»: { $songs } و{ $more } أخرى. أتضيفها على أي حال؟
        }
        [many] { $more ->
            [0] هذه { $count } أغنية موجودة بالفعل في «{ $title }»: { $songs }. أتضيفها على أي حال؟
           *[other] هذه { $count } أغنية موجودة بالفعل في «{ $title }»: { $songs } و{ $more } أخرى. أتضيفها على أي حال؟
        }
       *[other] { $more ->
            [0] هذه { $count } أغنية موجودة بالفعل في «{ $title }»: { $songs }. أتضيفها على أي حال؟
           *[other] هذه { $count } أغنية موجودة بالفعل في «{ $title }»: { $songs } و{ $more } أخرى. أتضيفها على أي حال؟
        }
    }
dialog-add-anyway = أضف على أي حال
dialog-skip-duplicates = تخطّ التكرارات
dialog-move-downloads-title = أصبح ytm-rs الآن Aeri
dialog-move-downloads-body = الموسيقى التي نزّلتها موجودة في المجلد القديم. هل تريد نقلها إلى المجلد الجديد؟
dialog-move-downloads-from = المجلد القديم
dialog-move-downloads-to = المجلد الجديد
dialog-move-downloads = نقل إلى Aeri
dialog-move-downloads-keep = إبقاء المجلد القديم
dialog-move-downloads-moving = جارٍ نقل الموسيقى…
