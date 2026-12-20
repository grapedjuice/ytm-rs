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
status-playlist-updated = הפלייליסט עודכן
status-picture-unreadable = לא ניתן לקרוא את התמונה. אפשר לנסות JPEG, PNG או WebP.
status-playlist-sorted = הפלייליסט מוין
status-playlist-sort-failed = לא ניתן למיין את הפלייליסט
status-playlist-move-failed = YouTube Music לא קיבל את ההעברה הזו
status-library-saved = נשמר בספרייה
status-library-removed = הוסר מהספרייה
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
status-download-quoted-title = “{ $title }”
discord-view-artist = הצגת האומן
discord-view-album = הצגת האלבום
status-kept-downloaded = נשמר כהורדה: שירים שנוספים לפלייליסט הזה יורדו גם הם
status-not-kept-downloaded = כבר לא נשמר כהורדה. שירים שכבר הורדו יישארו
status-resumed-at = ממשיכים מהמקום שבו הפסקת, ב-{ $time }
status-downloads-moved = המוזיקה שלך נמצאת עכשיו בתיקייה Aeri
status-downloads-moved-but = { $count ->
    [one] לא היה אפשר להעביר קובץ אחד, והוא עדיין בתיקייה הישנה
    [two] לא היה אפשר להעביר שני קבצים, והם עדיין בתיקייה הישנה
   *[other] לא היה אפשר להעביר { $count } קבצים, והם עדיין בתיקייה הישנה
}
status-downloads-not-moved = לא היה אפשר להעביר את המוזיקה. היא עדיין בתיקייה הישנה.
