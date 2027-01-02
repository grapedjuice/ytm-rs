### Options and descriptions used in Settings.

extra-renderer-desc = שימוש ב-{ $api } (wgpu) במקום ב-OpenGL. הוא צורך בערך פי שלושה זיכרון ומתאים למקרים ש-OpenGL מצייר לא נכון. אם { $api } לא מצליח לעלות, המערכת תחזור ל-OpenGL.
extra-channel-release-desc = גרסאות יציבות מתאימות להאזנה יומיומית. גרסאות Nightly הן ניסיוניות ועלולות להיתקע.
extra-theme-accessible-name = ערכת נושא: { $name }
extra-built-in = מובנית
extra-theme-author = מאת { $name }
extra-theme-source = מתוך { $source }
extra-system-shortcuts = קיצורי מקשים גלובליים
extra-system-shortcuts-desc = הם פועלים גם כשאפליקציה אחרת בחזית, או כשהחלון ממוזער או נמצא במגש המערכת.
extra-shortcut-failed = לא ניתן לשמור את קיצור המקשים הזה
extra-shortcut-missing = לא התקבל אף מקש. ייתכן שאפליקציה אחרת משתמשת בקיצור הזה, אז כדאי לנסות קיצור אחר.
extra-shortcut-hold = יש להחזיק גם את { $keys }, כדי שההקלדה לא תילקח מאפליקציות אחרות.
extra-shortcut-occupied = כבר משויך ל-“{ $command }”.
extra-shortcut-press = יש ללחוץ על קיצור המקשים החדש.
extra-shortcut-wait = ממתין למקש
extra-shortcuts-wayland = Wayland לא מאפשר לאפליקציות להאזין למקשים ברקע. אפשר להשתמש בקיצורי המדיה של שולחן העבודה כדי לשלוט ב-Aeri.
extra-shortcuts-blocked = המערכת לא אפשרה ל-Aeri להגדיר קיצורי מקשים.
extra-unavailable-here = לא זמין כאן
extra-shortcut-app-conflict = ייתכן שאפליקציה אחרת משתמשת בזה
extra-reset = איפוס
extra-shortcut-clear = ניקוי
extra-shortcuts-on = שימוש בקיצורי מקשים גלובליים
extra-shortcuts-focused = רק כשהחלון הזה בחזית
extra-shortcuts-focused-desc = כשאפליקציה אחרת בחזית, היא מקבלת את המקשים האלה במקום. הצגה או הסתרה של החלון עדיין עובדת.
themes-installed = מותקנות
themes-remove = הסרה
themes-update-available = עדכון זמין
themes-import = ייבוא קובץ ערכת נושא
themes-community = ערכות נושא מהקהילה
themes-popular = פופולריות
themes-new = חדשות
themes-show-more = הצגת עוד
themes-all-installed = כבר יש לך את כולן.
themes-browse = עיון בכל ערכות הנושא
themes-downloads = { $count ->
    [one] הורדה אחת
    [two] שתי הורדות
   *[other] { $count } הורדות
    }
themes-by-and-downloads = מאת { $name } · { $downloads }
themes-by-and-age = מאת { $name } · { $age }
themes-age-today = היום
themes-age-yesterday = אתמול
themes-age-days =
    { $count ->
        [one] לפני יום אחד
        [two] לפני יומיים
       *[other] לפני { $count } ימים
    }
themes-age-weeks =
    { $count ->
        [one] לפני שבוע
        [two] לפני שבועיים
       *[other] לפני { $count } שבועות
    }
themes-age-months =
    { $count ->
        [one] לפני חודש
        [two] לפני חודשיים
       *[other] לפני { $count } חודשים
    }
themes-age-years =
    { $count ->
        [one] לפני שנה
        [two] לפני שנתיים
       *[other] לפני { $count } שנים
    }
themes-link-install = התקנת ערכת הנושא הזו
themes-applied = ערכת הנושא { $name } הוחלה
themes-installed-toast = { $name } הותקנה
themes-updated = { $name } מעודכן
themes-updated-several =
    { $count ->
        [one] ערכת עיצוב אחת מעודכנת
        [two] שתי ערכות עיצוב מעודכנות
       *[other] { $count } ערכות עיצוב מעודכנות
    }
themes-update-failed = לא ניתן לעדכן את { $name }. { $reason }
themes-update-failed-several =
    { $count ->
        [one] לא ניתן לעדכן ערכת עיצוב אחת. { $reason }
        [two] לא ניתן לעדכן שתי ערכות עיצוב. { $reason }
       *[other] לא ניתן לעדכן { $count } ערכות עיצוב. { $reason }
    }
themes-removed = { $name } הוסרה
themes-remove-failed = לא ניתן להסיר את { $name }
themes-already-included = { $name } כבר כלולה
themes-failed-unreachable = לא ניתן להגיע לאתר ערכות הנושא. יש לבדוק את החיבור ולנסות שוב.
themes-failed-no-site = התקנת ערכות נושא מהאתר עדיין לא זמינה.
themes-failed-not-found = ערכת הנושא הזו לא נמצאה. ייתכן שהוסרה.
themes-failed-newer = ערכת הנושא הזו דורשת גרסה חדשה יותר של Aeri.
themes-failed-invalid = זה לא קובץ ערכת נושא תקין.
themes-failed-save = לא ניתן לשמור את ערכת הנושא.
