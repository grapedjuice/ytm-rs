### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Recap

## The page.

recap-7-days = 7 days
recap-30-days = 30 days
recap-this-year = This year
recap-all-time = All time
recap-this-account = This account
recap-this-computer = All on this PC
recap-this-computer-tip = Every account's plays on this computer, and the ones signed out
recap-overview = Overview
recap-listening-stats = Listening stats
recap-play-story = Play the story
recap-share-card = Share card
recap-error = Couldn't read the listening history
recap-empty = Nothing played in this stretch yet
recap-empty-all = Nothing played yet
recap-empty-desc = Your Recap fills in as you listen: every song you play on this computer counts once it's played for 30 seconds or to its end.
recap-empty-go = Find something to play

# $period: "Last 30 days", "2026" or "All time".
recap-number-one-album = Your #1 album · { $period }
# $plays: how many times its songs were played.
recap-album-by = { $artist } · { $plays ->
        [one] 1 play
       *[other] { $plays } plays
    }
recap-counted-plays = Counted plays
recap-counted-plays-tip = Plays that went on for 30 seconds or to the song's end
recap-hours-heard = Hours heard
recap-hours-heard-tip = Time spent listening, not the songs' full lengths
recap-songs-through = Songs heard through
recap-songs-through-tip = Different songs you listened to the end at least once
recap-on-repeat = On repeat
recap-on-repeat-note = Your most-played songs
recap-heard-through = Heard through, every time
recap-heard-through-note = Songs you never cut short, played { $plays } times or more
recap-heard-through-none = No song yet that you've played to the end three times or more without ever skipping it.
recap-times-through = { $n ->
        [one] 1 time
       *[other] { $n } times
    }
recap-where-plays-started = Where plays started
recap-where-plays-started-note = What you were listening from when a song began

## Listening stats.

recap-a-day = { $time } a day
recap-of-started = of { $n } started
recap-finish-rate = Finish rate
recap-finish-rate-sub = { $n ->
        [one] 1 song played to the end
       *[other] { $n } songs played to the end
    }
recap-finish-rate-tip = Plays that reached the song's end
recap-skip-rate = Skip rate
recap-skip-rate-sub = { $n ->
        [one] 1 skip
       *[other] { $n } skips
    }
recap-skip-rate-tip = Plays you moved on from within 30 seconds
recap-longest-streak = Longest streak
recap-longest-streak-tip = Days in a row with something played. Right now: { $n ->
        [one] 1 day
       *[other] { $n } days
    }
recap-when = When you listen
recap-when-note = By weekday and hour, in the time where you were
recap-monday = Monday
recap-tuesday = Tuesday
recap-wednesday = Wednesday
recap-thursday = Thursday
recap-friday = Friday
recap-saturday = Saturday
recap-sunday = Sunday
recap-mon = Mon
recap-tue = Tue
recap-wed = Wed
recap-thu = Thu
recap-fri = Fri
recap-sat = Sat
recap-sun = Sun
# $day: "Monday"; $from and $to: "9 PM"; $time: "1 h 20 m".
recap-heat-tip = { $day }, { $from } – { $to }
    { $plays ->
        [one] 1 play
       *[other] { $plays } plays
    } · { $time }
# $share: the part of all listening heard from 10 PM to 4 AM.
recap-peak-window = You listen most from { $from } to { $to }. { $share } of your listening is late at night.
recap-busiest-day = Your biggest day was { $day }, with { $time } of music.
recap-ranked-note = By time heard
recap-songs = { $n ->
        [one] 1 song
       *[other] { $n } songs
    }
recap-artist-top-song = Most played: { $song }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } m
recap-hours-minutes-short = { $h } h { $m } m
recap-percent = { $n }%
recap-plays = { $n ->
        [one] 1 play
       *[other] { $n } plays
    }
recap-days = { $n ->
        [one] 1 day
       *[other] { $n } days
    }
recap-month-1 = Jan
recap-month-2 = Feb
recap-month-3 = Mar
recap-month-4 = Apr
recap-month-5 = May
recap-month-6 = Jun
recap-month-7 = Jul
recap-month-8 = Aug
recap-month-9 = Sep
recap-month-10 = Oct
recap-month-11 = Nov
recap-month-12 = Dec
recap-date = { $month } { $day }
recap-date-year = { $month } { $day }, { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } AM
recap-hour-pm = { $h } PM
recap-period-week = Last 7 days
recap-period-month = Last 30 days
recap-period-all = All time
recap-source-album = Albums
recap-source-playlist = Playlists
recap-source-artist = Artists
recap-source-queue = Queue
recap-source-history = History
recap-source-downloads = Downloads
recap-source-uploads = Uploads
recap-source-other = Elsewhere

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-format = Format
recap-look = Look
recap-format-discord = Discord
recap-format-cassette = Cassette J-card
recap-format-poster = Editorial poster
recap-format-mosaic = Glass mosaic
recap-format-fingerprint = Audio fingerprint
recap-format-cassette-ratio = J-card
recap-look-cover = From the cover
recap-look-paper = Warm paper
recap-look-obsidian = Obsidian mono
recap-look-emerald = Deep emerald
recap-card-on-aeri = { $period } on Aeri
recap-card-hours-led-by = { $hours ->
        [one] 1 hour
       *[other] { $hours } hours
    }, led by { $artist }
recap-card-hours = { $hours ->
        [one] 1 hour
       *[other] { $hours } hours
    }
recap-card-hours-short = { $hours }h
recap-card-a-day = a day
recap-card-longest-run = longest run
recap-card-finished = heard to the end
recap-card-side-a = Side A
recap-card-side-b = Side B
recap-card-tape = { $minutes } min · { $range }
recap-card-heard-in = { $time } heard · { $period }
recap-card-blank-tape = Nothing on this tape yet
recap-card-side-a-length = Side A · { $length }
recap-card-spine = AERI · { $period } · { $plays } PLAYS
recap-card-carried-none = { $period ->
        [week] Nothing played this week yet.
        [month] Nothing played this month yet.
        [year] Nothing played in { $year } yet.
       *[all] Nothing played yet.
    }
recap-card-carried-1 = { $a } carried { $period ->
        [week] my week
        [month] my month
        [year] my { $year }
       *[all] my listening
    }, mostly around { $hour }.
recap-card-carried-2 = { $a } and { $b } carried { $period ->
        [week] my week
        [month] my month
        [year] my { $year }
       *[all] my listening
    }, mostly around { $hour }.
recap-card-carried-3 = { $a }, { $b } and { $c } carried { $period ->
        [week] my week
        [month] my month
        [year] my { $year }
       *[all] my listening
    }, mostly around { $hour }.
recap-card-heard = heard
recap-top-artists = Top artists
recap-top-songs = Top songs
recap-card-hour-by-hour = { $period ->
        [week] My week, hour by hour
        [month] My month, hour by hour
        [year] My { $year }, hour by hour
       *[all] My listening, hour by hour
    }
recap-card-busiest-at = busiest at
recap-card-loyalist = loyalty score: time on songs played 5 times or more
recap-card-heard-to-end = of plays heard to the end
recap-card-started-from = of plays started from { $source }

## The story.

recap-slide-time = Your time
recap-slide-artist = Your #1 artist
recap-slide-rhythm = Your rhythm
recap-slide-top = Your top five
recap-story-time-kicker = { $period ->
        [week] This week you listened for
        [month] This month you listened for
        [year] In { $year } you listened for
       *[all] So far you've listened for
    }
recap-story-hours-and-minutes = { $h ->
        [one] hour
       *[other] hours
    } and { $m ->
        [one] 1 minute
       *[other] { $m } minutes
    }
recap-story-time-line = That's { $daily } a day, with music on { $active } of { $days ->
        [one] 1 day
       *[other] { $days } days
    }.
recap-story-longest-run = Longest run: { $days ->
        [one] 1 day
       *[other] { $days } days in a row
    }, { $range }
recap-story-no-run = Play something on two days in a row to start a run.
recap-story-number-one = Your #1 artist
recap-story-no-artist = No artist stood out yet. Keep listening.
recap-story-artist-share = That's { $share } of everything you heard { $period ->
        [week] this week
        [month] this month
        [year] in { $year }
       *[all] so far
    }.
recap-story-heard = Heard
recap-story-top-song = Top song
recap-story-top-song-plays = { $plays ->
        [one] 1 play
       *[other] { $plays } plays
    }
recap-story-to-the-end = To the end
recap-story-stride = You hit your stride around { $hour }.
recap-story-no-rhythm = Your rhythm shows once you've listened a little more.
recap-story-late = late at night, 10 PM to 4 AM
recap-story-daytime = in the daytime, 8 AM to 6 PM
recap-story-how-songs-end = How songs end
recap-story-finished = Finished
recap-story-moved-on = Moved on
recap-story-skipped = Skipped
recap-story-in-full = { $period ->
        [week] Your week in full
        [month] Your month in full
        [year] Your { $year } in full
       *[all] Your listening in full
    }
recap-story-total = { $time } · { $songs } songs · { $plays } plays
recap-story-back = Previous slide
recap-story-next = Next slide
recap-story-close = Close
recap-save-slide = Save slide as PNG

## Saving pictures.

recap-copy-png = Copy PNG
recap-save-png = Save PNG
recap-save-as = Save as…
recap-save-note = Save PNG puts the picture in your Pictures folder.
recap-saving = Saving…
recap-making = Making the picture…
recap-copied = Picture copied
recap-saved = Saved { $name }
recap-save-failed = Couldn't save the picture: { $error }
recap-no-pictures-folder = there's no Pictures folder
