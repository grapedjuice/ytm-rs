### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = סיכום

## The page.

recap-7-days = 7 ימים
recap-30-days = 30 ימים
recap-this-year = השנה
recap-all-time = כל הזמנים
recap-this-account = חשבון זה
recap-this-computer = כולם במחשב זה
recap-play-story = נגן את הסיפור
recap-share-card = שתף כרטיס
recap-error = לא ניתן היה לקרוא את היסטוריית ההאזנה
recap-history-updating = היסטוריית ההאזנה מתעדכנת. נסה שוב בעוד רגע.
recap-empty = עדיין לא הושמע דבר בתקופה זו
recap-empty-all = עדיין לא הושמע דבר
recap-empty-desc = הסיכום שלך מתמלא ככל שאתה מאזין במחשב זה. שיר באורך 30 שניות או יותר נספר כהשמעה לאחר ששמעת חצי ממנו, או 4 דקות.
recap-empty-go = מצא משהו להשמיע

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] דקה אחת
        [two] שתי דקות
       *[other] { $n } דקות
    }
recap-led-by = של מוזיקה, בהובלת { $artist }.
recap-of-music = של מוזיקה.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    חזרת אל { $song } { $plays ->
        [one] פעם אחת
        [two] פעמיים
       *[other] { $shown } פעמים
    }.
recap-a-day = { $time } ביום
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $share } יותר מ{ $period ->
        [week] 7 הימים הקודמים
        [month] 30 הימים הקודמים
       *[year] תקופה זו בשנה שעברה
    }
recap-less-than =
    { $share } פחות מ{ $period ->
        [week] 7 הימים הקודמים
        [month] 30 הימים הקודמים
       *[year] תקופה זו בשנה שעברה
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    בערך פי { $times ->
        [2] 2
       *[other] { $times }
    } מ{ $period ->
        [week] 7 הימים הקודמים
        [month] 30 הימים הקודמים
       *[year] תקופה זו בשנה שעברה
    }
recap-same-as =
    בערך כמו ב{ $period ->
        [week] 7 הימים הקודמים
        [month] 30 הימים הקודמים
       *[year] תקופה זו בשנה שעברה
    }
recap-active-days =
    מוזיקה ב-{ $active } מתוך { $days ->
        [one] יום אחד
        [two] יומיים
       *[other] { $days } ימים
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = יום אחר יום
recap-by-week = שבוע אחר שבוע
recap-by-month = חודש אחר חודש
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = בעיקר { $name }
recap-nothing = לא הושמע דבר
recap-heard-through = מעולם לא דולגו
recap-heard-through-note = הושמעו { $plays } פעמים או יותר, עד הסוף בכל פעם
recap-when = מתי אתה מאזין
recap-peak-hours = שעות שיא
recap-biggest-day = היום הפעיל ביותר
recap-longest-streak = הרצף הארוך ביותר
recap-longest-streak-tip =
    ימים רצופים שבהם הושמע משהו. כרגע: { $n ->
        [one] יום אחד
        [two] יומיים
       *[other] { $n } ימים
    }
recap-finish-rate = הושמעו עד הסוף
recap-finish-rate-tip = השמעות שהגיעו לסוף השיר
recap-skip-rate = דולגו
recap-skip-rate-tip = השמעות שעברת מהן תוך 30 שניות
recap-started-from = התחילו בעיקר מתוך
recap-monday = שני
recap-tuesday = שלישי
recap-wednesday = רביעי
recap-thursday = חמישי
recap-friday = שישי
recap-saturday = שבת
recap-sunday = ראשון
recap-mon = ב׳
recap-tue = ג׳
recap-wed = ד׳
recap-thu = ה׳
recap-fri = ו׳
recap-sat = ש׳
recap-sun = א׳
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] שיר אחד
        [two] שני שירים
       *[other] { $shown } שירים
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } דק׳
recap-hours-minutes-short = { $h } שע׳ { $m } דק׳
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] השמעה אחת
        [two] שתי השמעות
       *[other] { $shown } השמעות
    }
recap-days =
    { $n ->
        [one] יום אחד
        [two] יומיים
       *[other] { $n } ימים
    }
recap-month-1 = ינו׳
recap-month-2 = פבר׳
recap-month-3 = מרץ
recap-month-4 = אפר׳
recap-month-5 = מאי
recap-month-6 = יוני
recap-month-7 = יולי
recap-month-8 = אוג׳
recap-month-9 = ספט׳
recap-month-10 = אוק׳
recap-month-11 = נוב׳
recap-month-12 = דצמ׳
recap-date = { $day } ב{ $month }
recap-date-year = { $day } ב{ $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
        [12] 00:00
        [10] 10:00
        [11] 11:00
       *[other] 0{ $h }:00
    }
recap-hour-pm = { $h ->
        [1] 13:00
        [2] 14:00
        [3] 15:00
        [4] 16:00
        [5] 17:00
        [6] 18:00
        [7] 19:00
        [8] 20:00
        [9] 21:00
        [10] 22:00
        [11] 23:00
       *[other] { $h }:00
    }
recap-period-week = 7 הימים האחרונים
recap-period-month = 30 הימים האחרונים
recap-period-all = כל הזמנים
recap-source-album = אלבומים
recap-source-playlist = פלייליסטים
recap-source-artist = אמנים
recap-source-queue = תור
recap-source-history = היסטוריה
recap-source-downloads = הורדות
recap-source-uploads = העלאות
recap-source-other = מקום אחר

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = מראה
recap-format-discord = Discord
recap-format-cassette = קלטת
recap-format-poster = פסטיבל
recap-format-mosaic = מפת עטיפות
recap-format-fingerprint = תקליט
recap-look-cover = מהעטיפה
recap-look-paper = נייר חמים
recap-look-obsidian = אובסידיאן מונו
recap-look-emerald = אזמרגד עמוק
recap-card-hours =
    { $hours ->
        [one] שעה אחת
        [two] שעתיים
       *[other] { $shown } שעות
    }
recap-card-hours-short = { $hours } שע׳
recap-card-side-a = צד א׳
recap-card-side-b = צד ב׳
recap-card-heard-in = האזנת { $time } · { $period }
recap-card-blank-tape = עדיין אין דבר על קלטת זו
recap-top-artists = האמנים המובילים
recap-top-songs = השירים המובילים
recap-card-led-by = בהובלת { $artist }
recap-card-record = חריץ לכל יום בשבוע, עבה יותר היכן שהאזנת
recap-card-loudest = השיא בשעה { $hour }
recap-hours-unit =
    { $n ->
        [one] שעה
        [two] שעתיים
       *[other] שעות
    }
recap-minutes-unit =
    { $n ->
        [one] דקה
        [two] דקות
       *[other] דקות
    }
recap-card-heard-to-end = מההשמעות נשמעו עד הסוף

## The story.

recap-slide-time = הזמן שלך
recap-slide-artist = האמן מספר 1 שלך
recap-slide-rhythm = הקצב שלך
recap-slide-top = החמישייה שלך
recap-story-time-kicker =
    { $period ->
        [week] ב-7 הימים האחרונים שמעת
        [month] ב-30 הימים האחרונים שמעת
        [year] בשנת { $year } האזנת למשך
       *[all] עד כה האזנת למשך
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] שעה
        [two] שעתיים
       *[other] שעות
    } ו-{ $m ->
        [one] דקה אחת
        [two] שתי דקות
       *[other] { $m } דקות
    }
recap-story-time-line =
    זה { $daily } ביום, עם מוזיקה ב-{ $active } מתוך { $days ->
        [one] יום אחד
        [two] יומיים
       *[other] { $days } ימים
    }.
recap-story-no-artist = אף אמן לא בלט עדיין. המשך להאזין.
recap-story-artist-share =
    זה { $share } מכל מה ששמעת { $period ->
        [week] ב-7 הימים האחרונים
        [month] ב-30 הימים האחרונים
        [year] בשנת { $year }
       *[all] עד כה
    }.
recap-story-top-song =
    בעיקר { $title }: { $plays ->
        [one] השמעה אחת
        [two] שתי השמעות
       *[other] { $plays } השמעות
    }
recap-story-stride = השיא שלך הוא
recap-story-no-rhythm = הקצב שלך יופיע אחרי שתאזין עוד קצת.
recap-story-late = מאוחר בלילה, 22:00 עד 4:00
recap-story-daytime = במהלך היום, 8:00 עד 18:00
recap-story-in-full =
    { $period ->
        [week] 7 הימים האחרונים שלך במלואם
        [month] 30 הימים האחרונים שלך במלואם
        [year] שנת { $year } שלך במלואה
       *[all] ההאזנה שלך במלואה
    }
recap-story-with-2 = בהובלת { $a } ו-{ $b }.
recap-story-with-3 = בהובלת { $a }, { $b } ו-{ $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = שקופית קודמת
recap-story-next = שקופית הבאה
recap-story-close = סגירה
recap-save-slide = שמור שקופית כ-PNG

## Saving pictures.

recap-copy-png = העתק PNG
recap-save-png = שמור PNG
recap-save-as = שמור בשם…
recap-save-note = שמור PNG שומר את התמונה בתיקיית התמונות שלך.
recap-saving = שומר…
recap-making = יוצר את התמונה…
recap-copied = התמונה הועתקה
recap-saved = נשמר { $name }
recap-save-failed = לא ניתן היה לשמור את התמונה: { $error }
recap-no-pictures-folder = אין תיקיית תמונות
