### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = റീക്യാപ്പ്

## The page.

recap-7-days = 7 ദിവസം
recap-30-days = 30 ദിവസം
recap-this-year = ഈ വർഷം
recap-all-time = ഇതുവരെ
recap-this-account = ഈ അക്കൗണ്ട്
recap-this-computer = ഈ PC-യിലെ എല്ലാവരും
recap-play-story = സ്റ്റോറി പ്ലേ ചെയ്യുക
recap-share-card = ഷെയർ കാർഡ്
recap-error = കേട്ടതിന്റെ ചരിത്രം വായിക്കാനായില്ല
recap-empty = ഈ കാലയളവിൽ ഇതുവരെ ഒന്നും പ്ലേ ചെയ്തിട്ടില്ല
recap-empty-all = ഇതുവരെ ഒന്നും പ്ലേ ചെയ്തിട്ടില്ല
recap-empty-desc = ഈ കമ്പ്യൂട്ടറിൽ നിങ്ങൾ പാട്ട് കേൾക്കുന്നതിനനുസരിച്ച് റീക്യാപ്പ് നിറയും. 30 സെക്കൻഡോ അതിൽ കൂടുതലോ ഉള്ള പാട്ടിന്റെ പകുതിയോ 4 മിനിറ്റോ കേട്ടാൽ അത് ഒരു പ്ലേ ആയി കണക്കാക്കും.
recap-empty-go = പ്ലേ ചെയ്യാൻ എന്തെങ്കിലും കണ്ടെത്തുക

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
        [one] 1 മിനിറ്റ്
       *[other] { $n } മിനിറ്റ്
    }
recap-led-by = സംഗീതം, ഏറ്റവും കൂടുതൽ കേട്ടത് { $artist }.
recap-of-music = സംഗീതം.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = { $song } എന്ന പാട്ടിലേക്ക് നിങ്ങൾ { $plays ->
        [one] ഒരു തവണ
       *[other] { $shown } തവണ
    } മടങ്ങിവന്നു.
recap-a-day = ദിവസം { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $period ->
        [week] അതിനു മുമ്പുള്ള 7 ദിവസത്തേക്കാൾ
        [month] അതിനു മുമ്പുള്ള 30 ദിവസത്തേക്കാൾ
       *[year] കഴിഞ്ഞ വർഷം ഇതേ സമയത്തേക്കാൾ
    } { $share } കൂടുതൽ
recap-less-than = { $period ->
        [week] അതിനു മുമ്പുള്ള 7 ദിവസത്തേക്കാൾ
        [month] അതിനു മുമ്പുള്ള 30 ദിവസത്തേക്കാൾ
       *[year] കഴിഞ്ഞ വർഷം ഇതേ സമയത്തേക്കാൾ
    } { $share } കുറവ്
# $times: 2, 3 or 4.
recap-times-as-much = { $period ->
        [week] അതിനു മുമ്പുള്ള 7 ദിവസത്തിന്റെ
        [month] അതിനു മുമ്പുള്ള 30 ദിവസത്തിന്റെ
       *[year] കഴിഞ്ഞ വർഷം ഇതേ സമയത്തിന്റെ
    } ഏകദേശം { $times ->
        [2] ഇരട്ടി
       *[other] { $times } മടങ്ങ്
    }
recap-same-as = { $period ->
        [week] അതിനു മുമ്പുള്ള 7 ദിവസത്തിന്
        [month] അതിനു മുമ്പുള്ള 30 ദിവസത്തിന്
       *[year] കഴിഞ്ഞ വർഷം ഇതേ സമയത്തിന്
    } ഏകദേശം തുല്യം
recap-active-days = { $days ->
        [one] 1 ദിവസത്തിൽ
       *[other] { $days } ദിവസത്തിൽ
    } { $active } ദിവസം സംഗീതം കേട്ടു
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = ദിവസം തോറും
recap-by-week = ആഴ്ച തോറും
recap-by-month = മാസം തോറും
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = കൂടുതലും { $name }
recap-nothing = ഒന്നും പ്ലേ ചെയ്തില്ല
recap-heard-through = ഒരിക്കലും ഒഴിവാക്കാത്തവ
recap-heard-through-note = { $plays } തവണയോ അതിൽ കൂടുതലോ പ്ലേ ചെയ്തു, ഓരോ തവണയും അവസാനം വരെ
recap-when = നിങ്ങൾ കേൾക്കുന്ന സമയം
recap-peak-hours = ഏറ്റവും കൂടുതൽ കേൾക്കുന്ന സമയം
recap-biggest-day = ഏറ്റവും കൂടുതൽ കേട്ട ദിവസം
recap-longest-streak = തുടർച്ചയായി കേട്ട ദിവസങ്ങൾ
recap-longest-streak-tip = തുടർച്ചയായി എന്തെങ്കിലും പ്ലേ ചെയ്ത ഏറ്റവും കൂടുതൽ ദിവസങ്ങൾ. ഇപ്പോൾ: { $n ->
        [one] 1 ദിവസം
       *[other] { $n } ദിവസം
    }
recap-finish-rate = അവസാനം വരെ കേട്ടവ
recap-finish-rate-tip = പാട്ടിന്റെ അവസാനം വരെ എത്തിയ പ്ലേകൾ
recap-skip-rate = ഒഴിവാക്കിയവ
recap-skip-rate-tip = 30 സെക്കൻഡിനുള്ളിൽ നിങ്ങൾ മാറ്റിയ പ്ലേകൾ
recap-started-from = കൂടുതലും തുടങ്ങിയത്
recap-monday = തിങ്കളാഴ്ച
recap-tuesday = ചൊവ്വാഴ്ച
recap-wednesday = ബുധനാഴ്ച
recap-thursday = വ്യാഴാഴ്ച
recap-friday = വെള്ളിയാഴ്ച
recap-saturday = ശനിയാഴ്ച
recap-sunday = ഞായറാഴ്ച
recap-mon = തിങ്കൾ
recap-tue = ചൊവ്വ
recap-wed = ബുധൻ
recap-thu = വ്യാഴം
recap-fri = വെള്ളി
recap-sat = ശനി
recap-sun = ഞായർ
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $n ->
        [one] 1 പാട്ട്
       *[other] { $shown } പാട്ടുകൾ
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } മി.
recap-hours-minutes-short = { $h } മണി. { $m } മി.
recap-percent = { $n }%
recap-plays = { $n ->
        [one] 1 പ്ലേ
       *[other] { $shown } പ്ലേകൾ
    }
recap-days = { $n ->
        [one] 1 ദിവസം
       *[other] { $n } ദിവസം
    }
recap-month-1 = ജനു
recap-month-2 = ഫെബ്രു
recap-month-3 = മാർച്ച്
recap-month-4 = ഏപ്രിൽ
recap-month-5 = മേയ്
recap-month-6 = ജൂൺ
recap-month-7 = ജൂലൈ
recap-month-8 = ഓഗ
recap-month-9 = സെപ്റ്റം
recap-month-10 = ഒക്ടോ
recap-month-11 = നവം
recap-month-12 = ഡിസം
recap-date = { $month } { $day }
recap-date-year = { $month } { $day }, { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } AM
recap-hour-pm = { $h } PM
recap-period-week = കഴിഞ്ഞ 7 ദിവസം
recap-period-month = കഴിഞ്ഞ 30 ദിവസം
recap-period-all = ഇതുവരെ
recap-source-album = ആൽബങ്ങൾ
recap-source-playlist = പ്ലേലിസ്റ്റുകൾ
recap-source-artist = ആർട്ടിസ്റ്റുകൾ
recap-source-queue = ക്യൂ
recap-source-history = ചരിത്രം
recap-source-downloads = ഡൗൺലോഡുകൾ
recap-source-uploads = അപ്‌ലോഡുകൾ
recap-source-other = മറ്റിടങ്ങൾ

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = രൂപം
recap-format-discord = Discord
recap-format-cassette = കാസറ്റ്
recap-format-poster = ഫെസ്റ്റിവൽ
recap-format-mosaic = കവർ മാപ്പ്
recap-format-fingerprint = റെക്കോർഡ്
recap-look-cover = കവറിൽ നിന്ന്
recap-look-paper = ഇളംചൂടുള്ള കടലാസ്
recap-look-obsidian = ഒബ്സിഡിയൻ മോണോ
recap-look-emerald = കടും മരതകം
recap-card-hours = { $hours ->
        [one] 1 മണിക്കൂർ
       *[other] { $shown } മണിക്കൂർ
    }
recap-card-hours-short = { $hours } മണി.
recap-card-side-a = സൈഡ് A
recap-card-side-b = സൈഡ് B
recap-card-heard-in = { $time } കേട്ടു · { $period }
recap-card-blank-tape = ഈ ടേപ്പിൽ ഇതുവരെ ഒന്നുമില്ല
recap-top-artists = മികച്ച ആർട്ടിസ്റ്റുകൾ
recap-top-songs = മികച്ച പാട്ടുകൾ
recap-card-led-by = ഏറ്റവും കൂടുതൽ കേട്ടത് { $artist }
recap-card-record = ആഴ്ചയിലെ ഓരോ ദിവസത്തിനും ഒരു ചാൽ, കൂടുതൽ കേട്ടിടത്ത് കട്ടി കൂടും
recap-card-loudest = ഏറ്റവും കൂടുതൽ കേട്ട സമയം: { $hour }
recap-hours-unit = { $n ->
        [one] മണിക്കൂർ
       *[other] മണിക്കൂർ
    }
recap-minutes-unit = { $n ->
        [one] മിനിറ്റ്
       *[other] മിനിറ്റ്
    }
recap-card-heard-to-end = പ്ലേകൾ അവസാനം വരെ കേട്ടു

## The story.

recap-slide-time = നിങ്ങളുടെ സമയം
recap-slide-artist = നിങ്ങളുടെ #1 ആർട്ടിസ്റ്റ്
recap-slide-rhythm = നിങ്ങളുടെ താളം
recap-slide-top = നിങ്ങളുടെ മികച്ച അഞ്ച്
recap-story-time-kicker = { $period ->
        [week] കഴിഞ്ഞ 7 ദിവസത്തിൽ നിങ്ങൾ കേട്ടത്
        [month] കഴിഞ്ഞ 30 ദിവസത്തിൽ നിങ്ങൾ കേട്ടത്
        [year] { $year }-ൽ നിങ്ങൾ കേട്ടത്
       *[all] ഇതുവരെ നിങ്ങൾ കേട്ടത്
    }
recap-story-hours-and-minutes = { $h ->
        [one] മണിക്കൂർ
       *[other] മണിക്കൂർ
    } { $m ->
        [one] 1 മിനിറ്റ്
       *[other] { $m } മിനിറ്റ്
    }
recap-story-time-line = അതായത് ദിവസം { $daily }, { $days ->
        [one] 1 ദിവസത്തിൽ
       *[other] { $days } ദിവസത്തിൽ
    } { $active } ദിവസം സംഗീതം കേട്ടു.
recap-story-no-artist = ഒരു ആർട്ടിസ്റ്റും ഇതുവരെ മുന്നിലെത്തിയിട്ടില്ല. കേൾക്കുന്നത് തുടരുക.
recap-story-artist-share = { $period ->
        [week] കഴിഞ്ഞ 7 ദിവസത്തിൽ
        [month] കഴിഞ്ഞ 30 ദിവസത്തിൽ
        [year] { $year }-ൽ
       *[all] ഇതുവരെ
    } നിങ്ങൾ കേട്ടതിന്റെ { $share } ആണിത്.
recap-story-top-song = കൂടുതലും { $title }: { $plays ->
        [one] 1 പ്ലേ
       *[other] { $plays } പ്ലേകൾ
    }
recap-story-stride = നിങ്ങൾ ഏറ്റവും കൂടുതൽ കേൾക്കുന്ന സമയം
recap-story-no-rhythm = കുറച്ചുകൂടി കേട്ടുകഴിയുമ്പോൾ നിങ്ങളുടെ താളം ഇവിടെ കാണാം.
recap-story-late = രാത്രി വൈകി, 10 PM മുതൽ 4 AM വരെ
recap-story-daytime = പകൽ സമയത്ത്, 8 AM മുതൽ 6 PM വരെ
recap-story-in-full = { $period ->
        [week] നിങ്ങളുടെ കഴിഞ്ഞ 7 ദിവസം മുഴുവനായി
        [month] നിങ്ങളുടെ കഴിഞ്ഞ 30 ദിവസം മുഴുവനായി
        [year] നിങ്ങളുടെ { $year } മുഴുവനായി
       *[all] നിങ്ങൾ ഇതുവരെ കേട്ടത് മുഴുവനായി
    }
recap-story-with-2 = മുന്നിൽ { $a }, { $b } എന്നിവർ.
recap-story-with-3 = മുന്നിൽ { $a }, { $b }, { $c } എന്നിവർ.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = മുമ്പത്തെ സ്ലൈഡ്
recap-story-next = അടുത്ത സ്ലൈഡ്
recap-story-close = അടയ്ക്കുക
recap-save-slide = സ്ലൈഡ് PNG ആയി സേവ് ചെയ്യുക

## Saving pictures.

recap-copy-png = PNG പകർത്തുക
recap-save-png = PNG സേവ് ചെയ്യുക
recap-save-as = ഇങ്ങനെ സേവ് ചെയ്യുക…
recap-save-note = "PNG സേവ് ചെയ്യുക" അമർത്തിയാൽ ചിത്രം നിങ്ങളുടെ Pictures ഫോൾഡറിൽ സേവ് ചെയ്യും.
recap-saving = സേവ് ചെയ്യുന്നു…
recap-making = ചിത്രം തയ്യാറാക്കുന്നു…
recap-copied = ചിത്രം പകർത്തി
recap-saved = { $name } സേവ് ചെയ്തു
recap-save-failed = ചിത്രം സേവ് ചെയ്യാനായില്ല: { $error }
recap-no-pictures-folder = Pictures ഫോൾഡർ ഇല്ല
