### Options and descriptions used in Settings.

extra-renderer-desc = استخدام { $api } (wgpu) بدلاً من OpenGL. يستهلك حوالي ثلاثة أضعاف الذاكرة ويكون مفيداً إذا كان OpenGL يرسم بشكل غير صحيح. يعود تلقائياً إلى OpenGL إذا تعذّر تشغيل { $api }.
extra-channel-release-desc = الإصدارات المستقرة جاهزة للاستماع اليومي. أما النسخ الليلية (Nightly) فهي تجريبية وقد تتعطّل.
extra-theme-accessible-name = السمة: { $name }
extra-built-in = مدمجة
extra-theme-author = بواسطة { $name }
extra-theme-source = من { $source }
extra-system-shortcuts = اختصارات على مستوى النظام
extra-system-shortcuts-desc = تعمل هذه الاختصارات عندما يكون تطبيق آخر في المقدمة، أو عندما تكون النافذة مصغّرة أو في شريط المهام/النظام.
extra-shortcut-failed = تعذّر حفظ هذا الاختصار
extra-shortcut-missing = لم يصل أي مفتاح. قد يستخدم تطبيق آخر هذا الاختصار، لذا جرّب اختصاراً آخر.
extra-shortcut-hold = استمر في الضغط على { $keys } أيضاً حتى لا تُؤخذ الكتابة من التطبيقات الأخرى.
extra-shortcut-occupied = مُعيّن مسبقاً إلى «{ $command }».
extra-shortcut-press = اضغط على الاختصار الجديد.
extra-shortcut-wait = بانتظار مفتاح
extra-shortcuts-wayland = لا يسمح Wayland للتطبيقات بمراقبة المفاتيح في الخلفية. استخدم اختصارات الوسائط في سطح المكتب للتحكم في Aeri.
extra-shortcuts-blocked = لم يسمح النظام لـ Aeri بإعداد الاختصارات.
extra-unavailable-here = غير متاح هنا
extra-shortcut-app-conflict = قد يستخدم تطبيق آخر هذا الاختصار
extra-reset = إعادة ضبط
extra-shortcut-clear = مسح
extra-shortcuts-on = استخدام اختصارات على مستوى النظام
extra-shortcuts-focused = فقط عندما تكون هذه النافذة في المقدمة
extra-shortcuts-focused-desc = عندما يكون تطبيق آخر في المقدمة، تصل إليه هذه المفاتيح بدلاً من ذلك. يبقى إظهار النافذة أو إخفاؤها يعمل.
themes-installed = مثبّتة
themes-remove = إزالة
themes-update-available = يتوفر تحديث
themes-import = استيراد ملف سمة
themes-community = سمات من المجتمع
themes-popular = الشائعة
themes-new = الجديدة
themes-show-more = عرض المزيد
themes-all-installed = لديك كل هذه السمات بالفعل.
themes-browse = تصفّح كل السمات
themes-downloads = { $count ->
    [zero] { $count } تنزيل
    [one] تنزيل واحد
    [two] تنزيلان
    [few] { $count } تنزيلات
    [many] { $count } تنزيلًا
   *[other] { $count } تنزيل
    }
themes-by-and-downloads = بواسطة { $name } · { $downloads }
themes-by-and-age = بواسطة { $name } · { $age }
themes-age-today = اليوم
themes-age-yesterday = أمس
themes-age-days =
    { $count ->
        [zero] منذ { $count } يوم
        [one] منذ يوم واحد
        [two] منذ يومين
        [few] منذ { $count } أيام
        [many] منذ { $count } يوماً
       *[other] منذ { $count } يوم
    }
themes-age-weeks =
    { $count ->
        [zero] منذ { $count } أسبوع
        [one] منذ أسبوع واحد
        [two] منذ أسبوعين
        [few] منذ { $count } أسابيع
        [many] منذ { $count } أسبوعاً
       *[other] منذ { $count } أسبوع
    }
themes-age-months =
    { $count ->
        [zero] منذ { $count } شهر
        [one] منذ شهر واحد
        [two] منذ شهرين
        [few] منذ { $count } أشهر
        [many] منذ { $count } شهراً
       *[other] منذ { $count } شهر
    }
themes-age-years =
    { $count ->
        [zero] منذ { $count } سنة
        [one] منذ سنة واحدة
        [two] منذ سنتين
        [few] منذ { $count } سنوات
        [many] منذ { $count } سنة
       *[other] منذ { $count } سنة
    }
themes-link-install = تثبيت هذه السمة
themes-applied = طُبّقت السمة { $name }
themes-installed-toast = تم تثبيت { $name }
themes-updated = { $name } محدّث
themes-updated-several =
    { $count ->
        [zero] { $count } سمة محدّثة
        [one] سمة واحدة محدّثة
        [two] سمتان محدّثتان
        [few] { $count } سمات محدّثة
        [many] { $count } سمة محدّثة
       *[other] { $count } سمة محدّثة
    }
themes-update-failed = تعذّر تحديث { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [zero] تعذّر تحديث { $count } سمة. { $reason }
        [one] تعذّر تحديث سمة واحدة. { $reason }
        [two] تعذّر تحديث سمتين. { $reason }
        [few] تعذّر تحديث { $count } سمات. { $reason }
        [many] تعذّر تحديث { $count } سمة. { $reason }
       *[other] تعذّر تحديث { $count } سمة. { $reason }
    }
themes-removed = تمت إزالة { $name }
themes-remove-failed = تعذّرت إزالة { $name }
themes-already-included = { $name } مضمّنة مسبقاً
themes-failed-unreachable = تعذّر الوصول إلى موقع السمات. تحقق من اتصالك وحاول مرة أخرى.
themes-failed-no-site = تثبيت السمات من الموقع غير متاح بعد.
themes-failed-not-found = لم يُعثر على تلك السمة. ربما أُزيلت.
themes-failed-newer = تحتاج هذه السمة إلى إصدار أحدث من Aeri.
themes-failed-invalid = هذا ليس ملف سمة صالحاً.
themes-failed-save = تعذّر حفظ السمة.
