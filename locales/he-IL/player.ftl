### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. הצגת הזמן שנותר
player-time-show-length = { $time }. הצגת משך השיר
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, תוכן בוטה
player-live = שידור חי

# From the interface-wide catalog (#228).
player-full-screen = מסך מלא
player-exit-full-screen = יציאה ממסך מלא
player-pip = תמונה בתוך תמונה
player-with-shortcut = { $action } ({ $key })
player-fit-video = התאמה למסך
player-fill-video = מילוי המסך
player-comments = תגובות
player-likes = לייקים · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = הכי הרבה חזרות
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = הכי הרבה חזרות · { $time }
player-related = קשור
player-loading-related = טוען תוכן קשור…
player-no-related = אין תוכן קשור לשיר הזה
player-related-load-failed = לא ניתן לטעון מוזיקה קשורה
player-no-lyrics = אין מילים לשיר הזה
player-video-lyrics = המילים מסונכרנות לשיר: יש לעבור ל"שיר"
player-loading-lyrics = טוען מילים…
player-resume-autoscroll = המשך גלילה אוטומטית
player-lyrics-unsynced = המילים האלה אינן מסונכרנות
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = העתקת שורה
player-copy-lyrics = העתקת מילים
player-lyric-line-copied = השורה הועתקה
player-lyrics-copied = המילים הועתקו
player-sync-syllable = מסונכרן לפי הברה
player-sync-word = מסונכרן לפי מילה
player-sync-line = מסונכרן לפי שורה
player-sync-none = לא מסונכרן
player-lyrics-source = מקור המילים
player-only-lyrics-source = מקור המילים · נמצא רק אחד
player-lyrics-source-name = מקור המילים: { $name }
player-lyrics-original-retimed = סנכרון לפי המקור
player-lyrics-from-unison = מילים מ-Unison
player-lyrics-submitted-by = נשלח על ידי { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = נכתב על ידי { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = נכתב על ידי { $names } ו-{ $last }
player-timing = סנכרון
player-lyrics-later = מילים מאוחר יותר (+0.1 s)
player-lyrics-earlier = מילים מוקדם יותר (−0.1 s)
player-timing-reset = סנכרון המילים של השיר הזה. לחיצה כפולה לאיפוס.
player-translation-language = תרגום · { $language }
player-nothing-playing = שום דבר לא מתנגן
player-full-window = חלון מלא
player-more = יותר
player-less = פחות
player-volume-level = עוצמת שמע { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones =
    { $count ->
        [one] חצי טון אחד ({ $pitch })
        [two] שני חצאי טון ({ $pitch })
       *[other] { $pitch } חצאי טון
    }
player-reverb-amount = הדהוד { $percent }%
player-bass-amount = בס +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = מואץ
player-sound-saved = נשמר לשיר הזה
player-remember-song = זכור לשיר הזה
player-playing-playlist = מתנגן מפלייליסט
player-playing-album = מתנגן מאלבום
player-playing-artist = מתנגן מאומן
player-playing-podcast = מתנגן מפודקאסט
player-playing-library = מתנגן מהספרייה
player-playing-search = מתנגן מהחיפוש
player-playing-radio = מתנגן מרדיו
player-playing-from = מתנגן מתוך
player-reshuffle = ערבב מחדש
player-shuffle-on = ערבוב פועל
player-shuffle-off = ערבוב כבוי
player-repeat-off = חזרה כבויה
player-repeat-all = חזרה על הכול
player-repeat-one = חזרה על השיר הזה
player-hide-queue = הסתרת התור
player-show-queue = הצגת התור
player-play-item = הפעלת { $title }
player-pause-item = השהיית { $title }
player-next-song = השיר הבא
player-previous-song = השיר הקודם
player-added-by = נוסף על ידי { $name }
player-play-next = הפעלה אחרי השיר הנוכחי
player-start-radio = התחלת רדיו
player-go-to-album = מעבר לאלבום
player-go-to-artist = מעבר לאומן
player-sleep-timer = טיימר שינה
player-sleep-off = כבוי
player-sleep-minutes = { $minutes } דק׳
player-sleep-song-end = סוף השיר
player-search-lyrics = חיפוש מילים…
player-reset-lyrics = חזרה למילים האוטומטיות
np-look-theme = עטיפה
np-look-record = תקליט
np-look-poster = פוסטר
np-look-words = רק מילים
np-look-previous = מראה קודם
np-look-next = מראה הבא
# Sing: turns the singer down so you can sing along
sing = שירה
sing-tip = לשיר יחד: להנמיך את הזמר
sing-unavailable = שירה אינה זמינה לפודקאסטים, לשידורים חיים או לרצועות בלי משך ידוע
sing-intro = שירה מנמיכה את הזמר כדי שאפשר יהיה לשיר יחד, בכל שיר.
sing-download = נדרשת הורדה חד-פעמית של { $size }.
sing-local = זה רץ במחשב הזה: שום דבר לא נשלח לשום מקום.
sing-off-idle = שום דבר לא רץ כשהאפשרות כבויה.
sing-install = הורדה
sing-downloading = מורידים { $done } מתוך { $total }
sing-cancel = ביטול
sing-install-failed = ההורדה לא הסתיימה: { $error }
sing-damaged = חלק מקובצי השירה נפגעו. יש להוריד אותם שוב כדי לתקן.
sing-turn-on = הפעלה
sing-turn-off = כיבוי
sing-reset = איפוס
sing-vocals = קולות
sing-preparing = מכינים את הקולות…
sing-full = קולות מלאים: שום דבר לא רץ.
sing-failed = השירה נעצרה: { $error }
sing-out-of-step = הקולות לא התיישרו עם השיר הזה, ולכן הוא מתנגן כמו שהוא.
sing-jam = רק אתם שומעים את זה, לא האחרים בהאזנה המשותפת.
sing-model = אילו קולות
sing-model-all = כל הקולות
sing-model-lead = קול מוביל בלבד
sing-model-all-desc = מוציא כל קול, כולל קולות רקע.
sing-model-lead-desc = משאיר קולות רקע והרמוניות. קול מוביל כפול או בשכבות יכול להישאר.
