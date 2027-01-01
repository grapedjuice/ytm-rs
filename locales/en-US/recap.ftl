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
recap-this-computer = Everyone on this PC
recap-play-story = Play the story
recap-share-card = Share card
recap-error = Couldn't read the listening history
recap-history-updating = The listening history is being updated. Try again in a moment.
recap-empty = Nothing played in this stretch yet
recap-empty-all = Nothing played yet
recap-empty-desc = Your Recap fills in as you listen on this computer. A song of 30 seconds or more counts as a play once you've heard half of it, or 4 minutes.
recap-empty-go = Find something to play

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
        [one] 1 minute
       *[other] { $n } minutes
    }
recap-led-by = of music, led by { $artist }.
recap-of-music = of music.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = You came back to { $song } { $plays ->
        [one] once
       *[other] { $shown } times
    }.
recap-a-day = { $time } a day
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $share } more than { $period ->
        [week] the 7 days before
        [month] the 30 days before
       *[year] this time last year
    }
recap-less-than = { $share } less than { $period ->
        [week] the 7 days before
        [month] the 30 days before
       *[year] this time last year
    }
# $times: 2, 3 or 4.
recap-times-as-much = about { $times ->
        [2] twice
       *[other] { $times } times
    } as much as { $period ->
        [week] the 7 days before
        [month] the 30 days before
       *[year] this time last year
    }
recap-same-as = about the same as { $period ->
        [week] the 7 days before
        [month] the 30 days before
       *[year] this time last year
    }
recap-active-days = music on { $active } of { $days ->
        [one] 1 day
       *[other] { $days } days
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Day by day
recap-by-week = Week by week
recap-by-month = Month by month
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Mostly { $name }
recap-nothing = Nothing played
recap-heard-through = Never skipped
recap-heard-through-note = Played { $plays } times or more, to the end every time
recap-when = When you listen
recap-peak-hours = Peak hours
recap-biggest-day = Biggest day
recap-longest-streak = Longest streak
recap-longest-streak-tip = Days in a row with something played. Right now: { $n ->
        [one] 1 day
       *[other] { $n } days
    }
recap-finish-rate = Played to the end
recap-finish-rate-tip = Plays that reached the song's end
recap-skip-rate = Skipped
recap-skip-rate-tip = Plays you moved on from within 30 seconds
recap-started-from = Mostly started from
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
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $n ->
        [one] 1 song
       *[other] { $shown } songs
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } m
recap-hours-minutes-short = { $h } h { $m } m
recap-percent = { $n }%
recap-plays = { $n ->
        [one] 1 play
       *[other] { $shown } plays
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

recap-look = Look
recap-format-discord = Discord
recap-format-cassette = Cassette
recap-format-poster = Festival
recap-format-mosaic = Cover map
recap-format-fingerprint = Record
recap-look-cover = From the cover
recap-look-paper = Warm paper
recap-look-obsidian = Obsidian mono
recap-look-emerald = Deep emerald
recap-card-hours = { $hours ->
        [one] 1 hour
       *[other] { $shown } hours
    }
recap-card-hours-short = { $hours }h
recap-card-side-a = Side A
recap-card-side-b = Side B
recap-card-heard-in = { $time } heard · { $period }
recap-card-blank-tape = Nothing on this tape yet
recap-top-artists = Top artists
recap-top-songs = Top songs
recap-card-led-by = led by { $artist }
recap-card-record = A groove for every weekday, thicker where you listened
recap-card-loudest = Loudest at { $hour }
recap-hours-unit = { $n ->
        [one] hour
       *[other] hours
    }
recap-minutes-unit = { $n ->
        [one] minute
       *[other] minutes
    }
recap-card-heard-to-end = of plays heard to the end

## The story.

recap-slide-time = Your time
recap-slide-artist = Your #1 artist
recap-slide-rhythm = Your rhythm
recap-slide-top = Your top five
recap-story-time-kicker = { $period ->
        [week] In the last 7 days you heard
        [month] In the last 30 days you heard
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
recap-story-no-artist = No artist stood out yet. Keep listening.
recap-story-artist-share = That's { $share } of everything you heard { $period ->
        [week] in the last 7 days
        [month] in the last 30 days
        [year] in { $year }
       *[all] so far
    }.
recap-story-top-song = Mostly { $title }: { $plays ->
        [one] 1 play
       *[other] { $plays } plays
    }
recap-story-stride = You're loudest at
recap-story-no-rhythm = Your rhythm shows once you've listened a little more.
recap-story-late = late at night, 10 PM to 4 AM
recap-story-daytime = in the daytime, 8 AM to 6 PM
recap-story-in-full = { $period ->
        [week] Your last 7 days in full
        [month] Your last 30 days in full
        [year] Your { $year } in full
       *[all] Your listening in full
    }
recap-story-with-2 = Led by { $a } and { $b }.
recap-story-with-3 = Led by { $a }, { $b } and { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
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
