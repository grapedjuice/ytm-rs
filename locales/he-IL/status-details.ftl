### App interface.

status-upload-complete = ההעלאה הושלמה ({ $count }). ייתכן ש-YouTube Music ייקח דקה לעבד את הרצועות.
status-upload-failed = ההעלאה נכשלה: { $details }
status-upload-partial = הועלו: { $count }. נכשלו: { $details }
status-upload-duplicate = { $name } (כבר בהעלאות שלך)
status-waiting-transfer = ממתין לסיום ההוספה של ההעברה אל Liked Music…
status-liking-progress = מוסיף לייקים: { $done } מתוך { $total }…
status-unliking-progress = מסיר לייקים: { $done } מתוך { $total }…
status-playlist-created = הפלייליסט נוצר
status-new-playlist-tracks = רצועות שנוספו לפלייליסט החדש: { $count }
status-playlist-added = נוסף לפלייליסט
status-added-playlists = { $count ->
    [one] נוסף לפלייליסט
    [two] נוסף לשני פלייליסטים
   *[other] נוסף ל-{ $count } פלייליסטים
    }
status-removed-playlists = { $count ->
    [one] הוסר מפלייליסט
    [two] הוסר משני פלייליסטים
   *[other] הוסר מ-{ $count } פלייליסטים
    }
status-saved-to = נשמר אל { $playlist }
status-playlist-updated = הפלייליסט עודכן
status-playlists-updated = הפלייליסטים עודכנו
status-picture-unreadable = לא ניתן לקרוא את התמונה. אפשר לנסות JPEG, PNG או WebP.
status-playlist-sorted = הפלייליסט מוין
status-playlist-sort-failed = לא ניתן למיין את הפלייליסט
status-playlist-move-failed = YouTube Music לא קיבל את ההעברה הזו
status-library-saved = נשמר בספרייה
status-library-removed = הוסר מהספרייה
status-speed-dial-pinned = הוצמד אל להאזנה חוזרת
status-speed-dial-unpinned = ההצמדה אל להאזנה חוזרת בוטלה
status-not-interested = הוסר מדף הבית
status-artist-hidden = { $name } מוסתר. אפשר להחזיר אותו בהגדרות › תוכן ודירוגים.
status-hidden-from-sidebar = הוסתר מסרגל הצד. אפשר להציג אותו שוב מהתפריט שלו בספרייה › פלייליסטים.
status-unsubscribed = ההרשמה בוטלה
status-subscribe-failed = לא ניתן להירשם
status-unsubscribe-failed = לא ניתן לבטל את ההרשמה
status-like-success = לייקים שנוספו: { $count }
status-like-refused = YouTube Music לא אישר את השינוי. אפשר לנסות שוב בעוד זמן מה.
status-refused-count = YouTube Music סירב: { $count }
status-removed-liked = הוסר מהשירים שאהבתי
status-download-batch = רצועות בהורדה: { $count }
status-download-collection = מוריד מתוך “{ $title }”: { $count }
status-download-stopped = ההורדה{ $name } נעצרה: { $songs } נשמרו
status-download-already = כבר הורד
status-download-name-already = “{ $title }” כבר הורד
status-download-done = ההורדה{ $name } הסתיימה: { $songs }
status-download-already-count = { $count } כבר קיימים
status-download-fail-count = לא ניתן להוריד { $count } ({ $details })
status-play-premium = “{ $title }” דורש YouTube Music Premium
status-play-sign-in = יש להתחבר כדי להפעיל את “{ $title }”
status-age-restricted = מוגבל לפי גיל
status-upload-premium = שירים שהועלו דורשים YouTube Music Premium באפליקציה הזו בינתיים
status-songs = { $count ->
    [one] שיר אחד
    [two] שני שירים
   *[other] { $count } שירים
}
status-episodes = { $count ->
    [one] פרק אחד
    [two] שני פרקים
   *[other] { $count } פרקים
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] הפעלה אחת
    [two] שתי הפעלות
   *[other] { $shown } הפעלות
}
status-subscribers = { $count ->
    [one] מנוי אחד
    [two] שני מנויים
   *[other] { $shown } מנויים
}
status-monthly-audience = { $count ->
    [one] מאזין חודשי אחד
    [two] שני מאזינים חודשיים
   *[other] { $shown } מאזינים חודשיים
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = הצגת האומן
discord-view-album = הצגת האלבום
status-kept-downloaded = נשמר כהורדה: שירים שנוספים לפלייליסט הזה יורדו גם הם
status-not-kept-downloaded = כבר לא נשמר כהורדה. שירים שכבר הורדו יישארו
status-kept-cleaned-up = { $count ->
    [one] נמחק שיר אחד שיצא מפלייליסט שנשמר
    [two] נמחקו שני שירים שיצאו מפלייליסטים שנשמרו
   *[other] נמחקו { $count } שירים שיצאו מפלייליסטים שנשמרו
    }
status-resumed-at = ממשיכים מהמקום שבו הפסקת, ב-{ $time }
status-settings-exported = ההגדרות יוצאו
status-settings-export-failed = לא ניתן לייצא את ההגדרות: { $error }
status-settings-imported = ההגדרות יובאו. מפעילים מחדש…
status-settings-not-a-settings-file = זה לא קובץ הגדרות מהאפליקציה הזו, או שהוא פגום. שום דבר לא השתנה.
status-settings-from-newer-app = ההגדרות האלה מגרסה חדשה יותר של האפליקציה. יש לעדכן אותה קודם. שום דבר לא השתנה.
status-settings-file-empty = בקובץ ההגדרות הזה אין הגדרות. שום דבר לא השתנה.
status-settings-file-unreadable = לא ניתן לקרוא את הקובץ הזה. שום דבר לא השתנה.
status-settings-bad-value = בקובץ ההגדרות הזה יש ערך שהאפליקציה לא יכולה להשתמש בו עבור “{ $setting }”. שום דבר לא השתנה.

status-downloads-moved = המוזיקה שלך נמצאת עכשיו בתיקייה Aeri
status-downloads-moved-but = { $count ->
    [one] לא היה אפשר להעביר קובץ אחד, והוא עדיין בתיקייה הישנה
    [two] לא היה אפשר להעביר שני קבצים, והם עדיין בתיקייה הישנה
   *[other] לא היה אפשר להעביר { $count } קבצים, והם עדיין בתיקייה הישנה
}
status-downloads-not-moved = לא היה אפשר להעביר את המוזיקה. היא עדיין בתיקייה הישנה.
