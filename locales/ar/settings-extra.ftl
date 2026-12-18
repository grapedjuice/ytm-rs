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
extra-shortcuts-wayland = لا يسمح Wayland للتطبيقات بمراقبة المفاتيح في الخلفية. استخدم اختصارات الوسائط في سطح المكتب للتحكم في ytm-rs.
extra-shortcuts-blocked = لم يسمح النظام لـ ytm-rs بإعداد الاختصارات.
extra-unavailable-here = غير متاح هنا
extra-shortcut-app-conflict = قد يستخدم تطبيق آخر هذا الاختصار
extra-reset = إعادة ضبط
extra-shortcut-clear = مسح
extra-shortcuts-on = استخدام اختصارات على مستوى النظام
extra-shortcuts-focused = فقط عندما تكون هذه النافذة في المقدمة
extra-shortcuts-focused-desc = عندما يكون تطبيق آخر في المقدمة، تصل إليه هذه المفاتيح بدلاً من ذلك. يبقى إظهار النافذة أو إخفاؤها يعمل.
themes-installed = مثبّتة
themes-remove = إزالة
themes-import = استيراد ملف سمة
themes-top = أبرز سمات المجتمع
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
themes-link-install = تثبيت هذه السمة
themes-applied = طُبّقت السمة { $name }
themes-installed-toast = تم تثبيت { $name }
themes-removed = تمت إزالة { $name }
themes-remove-failed = تعذّرت إزالة { $name }
themes-already-included = { $name } مضمّنة مسبقاً
themes-failed-unreachable = تعذّر الوصول إلى موقع السمات. تحقق من اتصالك وحاول مرة أخرى.
themes-failed-no-site = تثبيت السمات من الموقع غير متاح بعد.
themes-failed-not-found = لم يُعثر على تلك السمة. ربما أُزيلت.
themes-failed-newer = تحتاج هذه السمة إلى إصدار أحدث من ytm-rs.
themes-failed-invalid = هذا ليس ملف سمة صالحاً.
themes-failed-save = تعذّر حفظ السمة.
