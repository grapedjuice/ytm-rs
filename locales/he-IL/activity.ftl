### Status messages and notifications.

status-link-copied = הקישור הועתק
status-starting-playback = ההפעלה מתחילה…
status-playing-next = מתנגן הבא
status-added-queue = נוסף לתור
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = מתנגנת מוזיקה
status-removed-queue = הוסר מהתור
status-cleared-queue = התור נוקה
status-removed-playlist = הוסר מהפלייליסט
status-not-added-duplicates =
    { $count ->
        [one] לא נוסף: השיר כבר נמצא ב־“{ $title }”
        [two] לא נוספו: שני השירים כבר נמצאים ב־“{ $title }”
       *[other] לא נוסף דבר: חלק מהשירים כבר נמצאים ב־“{ $title }”
    }
status-playlist-deleted = הפלייליסט נמחק
status-added-liked = נוסף אל שירים שאהבתי
status-sign-in-like = יש להתחבר כדי לתת לייק לשירים
status-sign-in-rate = יש להתחבר כדי לדרג שירים
status-sign-in-edit = יש להתחבר כדי לערוך פלייליסטים
status-sign-in-create = יש להתחבר כדי ליצור פלייליסטים
status-sign-in-save = יש להתחבר כדי לשמור בספרייה
status-sign-in-subscribe = יש להתחבר כדי להירשם
status-sign-in-upload = יש להתחבר כדי להעלות מוזיקה
status-upload-formats = YouTube Music מקבל רק קובצי MP3, M4A, FLAC, OGG ו־WMA
status-uploading = מעלה רצועות: { $count }…
status-liking = נותן לייק לרצועות: { $count }…
status-downloading = מוריד את “{ $title }”
status-downloaded = “{ $title }” הורד
status-playlist-exported = “{ $title }” יוצא
status-export-repeated-page = YouTube Music שלח את אותו עמוד של הפלייליסט הזה פעמיים, ולכן הוא לא יוצא. אפשר לנסות שוב מאוחר יותר.
status-deleted = “{ $title }” נמחק
status-playlist-loading = הפלייליסט עדיין נטען. אפשר לנסות שוב בעוד רגע.
status-playlist-reload = YouTube Music לא סיפק את מיקום השירים בפלייליסט. יש לטעון אותו מחדש ולנסות שוב.
status-song-sound-forgotten =
    { $count ->
        [one] השמע המותאם של השיר הזה נשכח
        [two] השמע המותאם של שני שירים נשכח
       *[other] השמע המותאם של { $count } שירים נשכח
    }
status-queue-changed = התור השתנה מאז, ולכן אי אפשר לבטל את הפעולה
status-video-unavailable = אי אפשר להציג את הסרטון הזה
status-upload-deleted = נמחק מההעלאות שלך
status-disliked = השיר סומן בדיסלייק
status-dislike-failed = לא ניתן היה לתת דיסלייק לשיר
status-undisliked = הדיסלייק הוסר
status-undislike-failed = לא ניתן היה להסיר את הדיסלייק
status-unlike-failed = לא ניתן היה להסיר את הלייק
status-explicit-skipped = דילוג על שיר עם תוכן בוטה
status-no-clean-tracks = אין מה להפעיל שאינו עם תוכן בוטה
status-signed-in = התחברת
status-signed-out = התנתקת
status-switched-channel = עברת אל { $name }
status-skipped-track = דילוג על “{ $title }”: { $reason }
status-track-failed = אי אפשר להפעיל את “{ $title }”: { $reason }
status-track-from-device = “{ $title }” נקלט מהמכשיר השני שלך. אפשר ללחוץ על הפעלה כדי להמשיך.
status-track-disconnected = החיבור אבד בזמן ההשמעה של “{ $title }”. אפשר ללחוץ על הפעלה כדי להמשיך.
