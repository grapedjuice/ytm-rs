### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. बचा हुआ समय दिखाएँ
player-time-show-length = { $time }. गाने की लंबाई दिखाएँ
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, स्पष्ट
player-live = लाइव

# From the interface-wide catalog (#228).
player-full-screen = पूर्ण स्क्रीन
player-exit-full-screen = पूर्ण स्क्रीन से बाहर निकलें
player-pip = चित्र में चित्र
player-with-shortcut = { $action } ({ $key })
player-fit-video = स्क्रीन पर फिट
player-fill-video = स्क्रीन भरें
player-comments = टिप्पणियाँ
player-likes = लाइक · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = सबसे ज़्यादा दोहराया गया
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = सबसे ज़्यादा दोहराया गया · { $time }
player-related = संबंधित
player-loading-related = संबंधित संगीत लोड हो रहा है…
player-no-related = इस गाने से संबंधित कुछ नहीं है
player-related-load-failed = संबंधित संगीत लोड नहीं किया जा सका
player-no-lyrics = इस गीत के लिए कोई गीत नहीं है
player-video-lyrics = बोल गाने के समय पर हैं: गाने पर स्विच करें
player-loading-lyrics = गीत लोड हो रहे हैं...
player-resume-autoscroll = ऑटोस्क्रॉल फिर से शुरू करें
player-lyrics-unsynced = ये गीत समन्वयित नहीं हैं
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = पंक्ति कॉपी करें
player-copy-lyrics = गीत कॉपी करें
player-lyric-line-copied = पंक्ति कॉपी की गई
player-lyrics-copied = गीत कॉपी किए गए
player-sync-syllable = शब्दांश समन्वयित
player-sync-word = शब्द समन्वयित
player-sync-line = लाइन सिंक हो गई
player-sync-none = समन्वयित नहीं
player-lyrics-source = गीत स्रोत
player-only-lyrics-source = गीत स्रोत · केवल एक ही मिला
player-lyrics-source-name = गीत स्रोत: { $name }
player-lyrics-original-retimed = मूल से समयबद्ध
player-lyrics-from-unison = Unison के बोल
player-lyrics-submitted-by = { $name } ने भेजा
# Under the lyrics, who wrote the song.
player-lyrics-written-by = लेखक: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = लेखक: { $names } और { $last }
player-timing = समय
player-lyrics-later = गीत बाद में (+0.1 सेकेंड)
player-lyrics-earlier = पहले के बोल (−0.1 सेकंड)
player-timing-reset = इस गाने के बोल की टाइमिंग। रीसेट करने के लिए डबल-क्लिक करें।
player-translation-language = अनुवाद · { $language }
player-nothing-playing = कुछ भी नहीं चल रहा है
player-full-window = पूर्ण विंडो
player-more = और अधिक
player-less = कम
player-volume-level = वॉल्यूम { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $count ->
    [one] { $pitch } सेमीटोन
   *[other] { $pitch } सेमीटोन
}
player-reverb-amount = रिवर्ब { $percent }%
player-bass-amount = बास +{ $percent }%
player-vibe-slowed = स्लोड
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = तेज़ गति
player-sound-saved = इस गाने के लिए सहेजा गया
player-remember-song = इस गाने के लिए याद रखें
player-playing-playlist = प्लेलिस्ट से चलाया जा रहा है
player-playing-album = एल्बम से चलाया जा रहा है
player-playing-artist = कलाकार से बजाना
player-playing-podcast = पॉडकास्ट से खेल रहा हूं
player-playing-library = लाइब्रेरी से बज रहा है
player-playing-search = खोज से बज रहा है
player-playing-radio = रेडियो से चल रहा है
player-playing-from = यहाँ से चल रहा है
player-reshuffle = फिर से शफल करें
player-shuffle-on = शफ़ल करें
player-shuffle-off = शफ़ल बंद करें
player-repeat-off = दोहराएँ
player-repeat-all = सभी को दोहराएं
player-repeat-one = इस गीत को दोहराएँ
player-hide-queue = कतार छिपाएँ
player-show-queue = कतार दिखाएँ
player-play-item = { $title } चलायें
player-pause-item = { $title } को रोकें
player-next-song = अगला गाना
player-previous-song = पिछला गाना
player-added-by = { $name } द्वारा जोड़ा गया
player-play-next = अगला खेलें
player-start-radio = रेडियो प्रारंभ करें
player-go-to-album = एल्बम पर जाएँ
player-go-to-artist = कलाकार के पास जाएँ
player-sleep-timer = स्लीप टाइमर
player-sleep-off = बंद
player-sleep-minutes = { $minutes } मि
player-sleep-song-end = गाने का अंत
player-search-lyrics = बोल खोजें…
player-reset-lyrics = अपने आप वाले बोल पर लौटें
np-look-theme = कवर
np-look-record = रिकॉर्ड
np-look-poster = पोस्टर
np-look-words = केवल बोल
np-look-previous = पिछला रूप
np-look-next = अगला रूप
# Sing: turns the singer down so you can sing along
sing = साथ गाएँ
sing-tip = साथ गाएँ: गायक की आवाज़ कम करें
sing-unavailable = पॉडकास्ट, लाइव स्ट्रीम, या अज्ञात लंबाई वाले ट्रैक के लिए साथ गाएँ उपलब्ध नहीं है
sing-intro = साथ गाएँ गायक की आवाज़ कम करता है, ताकि आप किसी भी गाने के साथ गा सकें।
sing-download = इसके लिए { $size } का एक बार डाउनलोड चाहिए।
sing-local = यह इसी कंप्यूटर पर चलता है: कुछ भी कहीं नहीं भेजा जाता।
sing-off-idle = बंद होने पर कुछ नहीं चलता।
sing-install = डाउनलोड करें
sing-downloading = { $total } में से { $done } डाउनलोड हो रहा है
sing-cancel = रद्द करें
sing-install-failed = डाउनलोड पूरा नहीं हुआ: { $error }
sing-damaged = साथ गाएँ की कुछ फ़ाइलें खराब हो गईं। उन्हें ठीक करने के लिए फिर डाउनलोड करें।
sing-turn-on = चालू करें
sing-turn-off = बंद करें
sing-reset = रीसेट करें
sing-vocals = वोकल
sing-preparing = वोकल तैयार हो रहे हैं…
sing-full = पूरे वोकल: कुछ नहीं चल रहा।
sing-failed = साथ गाएँ रुक गया: { $error }
sing-out-of-step = वोकल इस गाने से मेल नहीं खाए, इसलिए यह जैसा है वैसा ही चलता है।
sing-jam = यह केवल आप सुनते हैं, जाम में बाकी लोग नहीं।
sing-model = कौन से वोकल
sing-model-all = सभी वोकल
sing-model-lead = केवल मुख्य वोकल
sing-model-all-desc = हर आवाज़ हटाता है, बैकिंग वोकल भी।
sing-model-lead-desc = बैकिंग वोकल और हार्मनी रखता है। दोहरी या परतदार मुख्य आवाज़ रह सकती है।
