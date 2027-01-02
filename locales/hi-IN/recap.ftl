### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = रीकैप

## The page.

recap-7-days = 7 दिन
recap-30-days = 30 दिन
recap-this-year = इस वर्ष
recap-all-time = अब तक
recap-this-account = यह खाता
recap-this-computer = इस PC पर सभी
recap-play-story = स्टोरी चलाएँ
recap-share-card = कार्ड साझा करें
recap-error = सुनने का इतिहास पढ़ा नहीं जा सका
recap-history-updating = सुनने का इतिहास अपडेट हो रहा है। थोड़ी देर बाद फिर कोशिश करें।
recap-empty = इस अवधि में अभी तक कुछ नहीं बजाया गया
recap-empty-all = अभी तक कुछ नहीं बजाया गया
recap-empty-desc = जैसे-जैसे आप इस कंप्यूटर पर सुनते हैं, आपका रीकैप भरता जाता है। 30 सेकंड या उससे अधिक का गाना आधा या 4 मिनट सुनने पर एक प्ले गिना जाता है।
recap-empty-go = बजाने के लिए कुछ खोजें

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 मिनट
       *[other] { $n } मिनट
    }
recap-led-by = संगीत, सबसे आगे { $artist }।
recap-of-music = संगीत।
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    आपने { $song } को { $plays ->
        [one] एक बार
       *[other] { $shown } बार
    } सुना।
recap-a-day = { $time } प्रति दिन
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $period ->
        [week] पिछले 7 दिनों से
        [month] पिछले 30 दिनों से
       *[year] पिछले वर्ष इस समय से
    } { $share } अधिक
recap-less-than =
    { $period ->
        [week] पिछले 7 दिनों से
        [month] पिछले 30 दिनों से
       *[year] पिछले वर्ष इस समय से
    } { $share } कम
# $times: 2, 3 or 4.
recap-times-as-much =
    { $period ->
        [week] पिछले 7 दिनों की तुलना में
        [month] पिछले 30 दिनों की तुलना में
       *[year] पिछले वर्ष इस समय की तुलना में
    } लगभग { $times ->
        [2] दोगुना
       *[other] { $times } गुना
    }
recap-same-as =
    लगभग { $period ->
        [week] पिछले 7 दिनों
        [month] पिछले 30 दिनों
       *[year] पिछले वर्ष इस समय
    } जितना ही
recap-active-days =
    { $days ->
        [one] 1 दिन
       *[other] { $days } दिनों
    } में से { $active } दिन संगीत
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = दिन के अनुसार
recap-by-week = सप्ताह के अनुसार
recap-by-month = महीने के अनुसार
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = मुख्य रूप से { $name }
recap-nothing = कुछ नहीं बजाया गया
recap-heard-through = कभी स्किप नहीं किया
recap-heard-through-note = { $plays } या अधिक बार बजाया गया, हर बार अंत तक
recap-when = आप कब सुनते हैं
recap-peak-hours = शीर्ष समय
recap-biggest-day = सबसे बड़ा दिन
recap-longest-streak = सबसे लंबी स्ट्रीक
recap-longest-streak-tip =
    लगातार वे दिन जब कुछ बजाया गया। अभी: { $n ->
        [one] 1 दिन
       *[other] { $n } दिन
    }
recap-finish-rate = अंत तक सुना गया
recap-finish-rate-tip = वे प्ले जो गाने के अंत तक पहुँचे
recap-skip-rate = स्किप किया गया
recap-skip-rate-tip = वे प्ले जिन्हें आपने 30 सेकंड के भीतर छोड़ दिया
recap-started-from = अधिकतर यहाँ से शुरू किया
recap-monday = सोमवार
recap-tuesday = मंगलवार
recap-wednesday = बुधवार
recap-thursday = गुरुवार
recap-friday = शुक्रवार
recap-saturday = शनिवार
recap-sunday = रविवार
recap-mon = सोम
recap-tue = मंगल
recap-wed = बुध
recap-thu = गुरु
recap-fri = शुक्र
recap-sat = शनि
recap-sun = रवि
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 गाना
       *[other] { $shown } गाने
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } मि
recap-hours-minutes-short = { $h } घं { $m } मि
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1 प्ले
       *[other] { $shown } प्ले
    }
recap-days =
    { $n ->
        [one] 1 दिन
       *[other] { $n } दिन
    }
recap-month-1 = जन
recap-month-2 = फ़र
recap-month-3 = मार्च
recap-month-4 = अप्रैल
recap-month-5 = मई
recap-month-6 = जून
recap-month-7 = जुल
recap-month-8 = अग
recap-month-9 = सित
recap-month-10 = अक्टू
recap-month-11 = नव
recap-month-12 = दिस
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } AM
recap-hour-pm = { $h } PM
recap-period-week = पिछले 7 दिन
recap-period-month = पिछले 30 दिन
recap-period-all = अब तक
recap-source-album = एल्बम
recap-source-playlist = प्लेलिस्ट
recap-source-artist = कलाकार
recap-source-queue = कतार
recap-source-history = इतिहास
recap-source-downloads = डाउनलोड
recap-source-uploads = अपलोड
recap-source-other = अन्यत्र

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = रूप
recap-format-discord = Discord
recap-format-cassette = कैसेट
recap-format-poster = फ़ेस्टिवल
recap-format-mosaic = कवर मैप
recap-format-fingerprint = रिकॉर्ड
recap-look-cover = कवर से
recap-look-paper = वॉर्म पेपर
recap-look-obsidian = ओब्सीडियन मोनो
recap-look-emerald = गहरा पन्ना
recap-card-hours =
    { $hours ->
        [one] 1 घंटा
       *[other] { $shown } घंटे
    }
recap-card-hours-short = { $hours } घं
recap-card-side-a = साइड A
recap-card-side-b = साइड B
recap-card-heard-in = { $time } सुना · { $period }
recap-card-blank-tape = इस टेप पर अभी कुछ नहीं है
recap-top-artists = शीर्ष कलाकार
recap-top-songs = शीर्ष गाने
recap-card-led-by = सबसे आगे { $artist }
recap-card-record = हर सप्ताह के दिन के लिए एक खाँचा, जहाँ आपने सुना वहाँ अधिक गहरा
recap-card-loudest = { $hour } पर सबसे अधिक
recap-hours-unit =
    { $n ->
        [one] घंटा
       *[other] घंटे
    }
recap-minutes-unit =
    { $n ->
        [one] मिनट
       *[other] मिनट
    }
recap-card-heard-to-end = प्ले अंत तक सुने गए

## The story.

recap-slide-time = आपका समय
recap-slide-artist = आपके #1 कलाकार
recap-slide-rhythm = आपकी लय
recap-slide-top = आपके शीर्ष पाँच
recap-story-time-kicker =
    { $period ->
        [week] पिछले 7 दिनों में आपने सुना
        [month] पिछले 30 दिनों में आपने सुना
        [year] { $year } में आपने सुना
       *[all] अब तक आपने सुना
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] घंटा
       *[other] घंटे
    } और { $m ->
        [one] 1 मिनट
       *[other] { $m } मिनट
    }
recap-story-time-line =
    यह प्रति दिन { $daily } है, { $days ->
        [one] 1 दिन
       *[other] { $days } दिनों
    } में से { $active } दिन संगीत के साथ।
recap-story-no-artist = अभी तक कोई कलाकार अलग नहीं उभरा। सुनते रहें।
recap-story-artist-share =
    यह { $period ->
        [week] पिछले 7 दिनों में
        [month] पिछले 30 दिनों में
        [year] { $year } में
       *[all] अब तक
    } आपके द्वारा सुने गए कुल संगीत का { $share } है।
recap-story-top-song =
    मुख्य रूप से { $title }: { $plays ->
        [one] 1 प्ले
       *[other] { $plays } प्ले
    }
recap-story-stride = आप सबसे अधिक सुनते हैं
recap-story-no-rhythm = थोड़ा और सुनने के बाद आपकी लय दिखाई देगी।
recap-story-late = देर रात, 10 PM से 4 AM तक
recap-story-daytime = दिन में, 8 AM से 6 PM तक
recap-story-in-full =
    { $period ->
        [week] आपके पिछले 7 दिन विस्तार से
        [month] आपके पिछले 30 दिन विस्तार से
        [year] आपका { $year } विस्तार से
       *[all] आपका पूरा सुनना
    }
recap-story-with-2 = सबसे आगे { $a } और { $b }।
recap-story-with-3 = सबसे आगे { $a }, { $b } और { $c }।
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = पिछली स्लाइड
recap-story-next = अगली स्लाइड
recap-story-close = बंद करें
recap-save-slide = स्लाइड को PNG के रूप में सहेजें

## Saving pictures.

recap-copy-png = PNG कॉपी करें
recap-save-png = PNG सहेजें
recap-save-as = इस रूप में सहेजें…
recap-save-note = PNG सहेजें तस्वीर को आपके Pictures फ़ोल्डर में रखता है।
recap-saving = सहेजा जा रहा है…
recap-making = तस्वीर बनाई जा रही है…
recap-copied = तस्वीर कॉपी की गई
recap-saved = { $name } सहेजा गया
recap-save-failed = तस्वीर सहेजी नहीं जा सकी: { $error }
recap-no-pictures-folder = कोई Pictures फ़ोल्डर नहीं है
