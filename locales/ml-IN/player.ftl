### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. ബാക്കിയുള്ള സമയം കാണിക്കുക
player-time-show-length = { $time }. പാട്ടിന്റെ ദൈർഘ്യം കാണിക്കുക
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, എക്സ്പ്ലിസിറ്റ്
# Shown in place of the song length or progress bar while a live stream is playing.
player-live = ലൈവ്

# From the interface-wide catalog (#228).
player-full-screen = പൂർണ്ണ സ്ക്രീൻ
player-exit-full-screen = പൂർണ്ണ സ്ക്രീനിൽ നിന്ന് പുറത്തുകടക്കുക
player-pip = പിക്ചർ ഇൻ പിക്ചർ
player-with-shortcut = { $action } ({ $key })
player-fit-video = സ്ക്രീനിന് ഒതുങ്ങും വിധം
player-fill-video = സ്ക്രീൻ നിറയ്ക്കുക
player-comments = കമന്റുകൾ
# A song's heart button's tooltip: how many people like the song on YouTube, "Likes · 69.7K". { $shown } is the count written short.
player-likes = ലൈക്കുകൾ · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = ഏറ്റവുമധികം വീണ്ടും കേട്ടത്
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = ഏറ്റവുമധികം വീണ്ടും കേട്ടത് · { $time }
player-related = ബന്ധപ്പെട്ടവ
player-loading-related = ബന്ധപ്പെട്ടവ ലോഡ് ചെയ്യുന്നു…
player-no-related = ഈ പാട്ടുമായി ബന്ധപ്പെട്ട ഒന്നുമില്ല
player-related-load-failed = ബന്ധപ്പെട്ട സംഗീതം ലോഡ് ചെയ്യാനായില്ല
player-no-lyrics = ഈ പാട്ടിന് വരികൾ ലഭ്യമല്ല
player-video-lyrics = വരികളുടെ സമയം പാട്ടിന് അനുസരിച്ചാണ്: പാട്ടിലേക്ക് മാറുക
player-loading-lyrics = വരികൾ ലോഡ് ചെയ്യുന്നു…
player-resume-autoscroll = ഓട്ടോസ്ക്രോൾ പുനരാരംഭിക്കുക
player-lyrics-unsynced = ഈ വരികൾ സിങ്ക് ചെയ്തിട്ടില്ല
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = വരി പകർത്തുക
player-copy-lyrics = എല്ലാ വരികളും പകർത്തുക
player-lyric-line-copied = വരി പകർത്തി
player-lyrics-copied = എല്ലാ വരികളും പകർത്തി
player-sync-syllable = അക്ഷരം തോറും സിങ്ക് ചെയ്തത്
player-sync-word = വാക്ക് തോറും സിങ്ക് ചെയ്തത്
player-sync-line = വരി തോറും സിങ്ക് ചെയ്തത്
player-sync-none = സിങ്ക് ചെയ്തിട്ടില്ല
player-lyrics-source = വരികളുടെ ഉറവിടം
player-only-lyrics-source = വരികളുടെ ഉറവിടം · ഒന്ന് മാത്രം കണ്ടെത്തി
player-lyrics-source-name = വരികളുടെ ഉറവിടം: { $name }
player-lyrics-original-retimed = ഒറിജിനലിൽ നിന്ന് സമയം ക്രമീകരിച്ചത്
player-lyrics-from-unison = വരികൾ Unison-ൽ നിന്ന്
player-lyrics-submitted-by = സമർപ്പിച്ചത്: { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = രചന: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = രചന: { $names }, { $last }
player-timing = സമയക്രമം
player-lyrics-later = വരികൾ വൈകിക്കുക (+0.1 സെ.)
player-lyrics-earlier = വരികൾ നേരത്തെയാക്കുക (−0.1 സെ.)
player-timing-reset = ഈ പാട്ടിന്റെ വരികളുടെ സമയക്രമം. റീസെറ്റ് ചെയ്യാൻ ഡബിൾ ക്ലിക്ക് ചെയ്യുക.
player-translation-language = വിവർത്തനം · { $language }
player-nothing-playing = ഒന്നും പ്ലേ ചെയ്യുന്നില്ല
player-full-window = പൂർണ്ണ വിൻഡോ
player-more = കൂടുതൽ
player-less = കുറവ്
player-volume-level = ശബ്ദം { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones =
    { $count ->
        [one] { $pitch } സെമിടോൺ
       *[other] { $pitch } സെമിടോൺ
    }
player-reverb-amount = റിവേർബ് { $percent }%
player-bass-amount = ബാസ് +{ $percent }%
# Ready-made sounds in the speed button's card, named as such versions of songs are online.
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
# In the speed button's tooltip, under what's set, while the song playing has a sound of its own.
player-sound-saved = ഈ പാട്ടിനായി സേവ് ചെയ്തു
# A switch: the song playing always plays with the speed, effects and equalizer it has now.
player-remember-song = ഈ പാട്ടിനായി ഓർത്തുവെക്കുക
player-playing-playlist = പ്ലേലിസ്റ്റിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-album = ആൽബത്തിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-artist = ആർട്ടിസ്റ്റിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-podcast = പോഡ്‌കാസ്റ്റിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-library = ലൈബ്രറിയിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-search = തിരയലിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-radio = റേഡിയോയിൽ നിന്ന് പ്ലേ ചെയ്യുന്നു
player-playing-from = പ്ലേ ചെയ്യുന്നത് ഇതിൽ നിന്ന്
player-reshuffle = വീണ്ടും ഷഫിൾ ചെയ്യുക
player-shuffle-on = ഷഫിൾ ഓൺ
player-shuffle-off = ഷഫിൾ ഓഫ്
player-repeat-off = ആവർത്തനം ഓഫ്
player-repeat-all = എല്ലാം ആവർത്തിക്കുക
player-repeat-one = ഈ പാട്ട് ആവർത്തിക്കുക
player-hide-queue = ക്യൂ മറയ്ക്കുക
player-show-queue = ക്യൂ കാണിക്കുക
player-play-item = { $title } പ്ലേ ചെയ്യുക
player-pause-item = { $title } താൽക്കാലികമായി നിർത്തുക
player-next-song = അടുത്ത പാട്ട്
player-previous-song = മുമ്പത്തെ പാട്ട്
player-added-by = ചേർത്തത്: { $name }
player-play-next = അടുത്തതായി പ്ലേ ചെയ്യുക
player-start-radio = റേഡിയോ തുടങ്ങുക
player-go-to-album = ആൽബത്തിലേക്ക് പോകുക
player-go-to-artist = ആർട്ടിസ്റ്റിലേക്ക് പോകുക
player-sleep-timer = സ്ലീപ്പ് ടൈമർ
player-sleep-off = ഓഫ്
player-sleep-minutes = { $minutes } മിനിറ്റ്
player-sleep-song-end = പാട്ട് തീരുമ്പോൾ
player-search-lyrics = വരികൾ തിരയുക…
player-reset-lyrics = ഓട്ടോമാറ്റിക് വരികളിലേക്ക് മടങ്ങുക

# Sing: turns the singer down so you can sing along
sing = പാടാം
sing-tip = കൂടെ പാടാം: ഗായകശബ്ദം കുറയ്ക്കുക
sing-unavailable = പോഡ്‌കാസ്റ്റുകൾക്കും ലൈവ് സ്ട്രീമുകൾക്കും ദൈർഘ്യം അറിയാത്ത ട്രാക്കുകൾക്കും ഇത് ലഭ്യമല്ല
sing-intro = ഏത് പാട്ടിനൊപ്പവും പാടാൻ ഇത് ഗായകശബ്ദം കുറയ്ക്കുന്നു.
sing-download = ഇതിന് ഒരു തവണ { $size } ഡൗൺലോഡ് ചെയ്യണം.
sing-local = ഇത് ഈ കമ്പ്യൂട്ടറിൽ തന്നെ പ്രവർത്തിക്കുന്നു: ഒന്നും എവിടേക്കും അയയ്ക്കുന്നില്ല.
sing-off-idle = ഓഫായിരിക്കുമ്പോൾ ഒന്നും പ്രവർത്തിക്കില്ല.
sing-install = ഡൗൺലോഡ് ചെയ്യുക
sing-downloading = ഡൗൺലോഡ് ചെയ്യുന്നു: { $done } / { $total }
sing-cancel = റദ്ദാക്കുക
sing-install-failed = ഡൗൺലോഡ് പൂർത്തിയായില്ല: { $error }
sing-damaged = ആവശ്യമായ ചില ഫയലുകൾ കേടായി. ശരിയാക്കാൻ അവ വീണ്ടും ഡൗൺലോഡ് ചെയ്യുക.
sing-turn-on = ഓണാക്കുക
sing-turn-off = ഓഫാക്കുക
sing-reset = റീസെറ്റ് ചെയ്യുക
sing-vocals = ഗായകശബ്ദം
sing-preparing = ഗായകശബ്ദം തയ്യാറാക്കുന്നു…
sing-full = ഗായകശബ്ദം പൂർണ്ണമാണ്: ഒന്നും പ്രവർത്തിക്കുന്നില്ല.
sing-failed = പ്രവർത്തനം നിലച്ചു: { $error }
sing-out-of-step = ഗായകശബ്ദം ഈ പാട്ടുമായി ഒത്തുവന്നില്ല, അതിനാൽ പാട്ട് അതേപടി പ്ലേ ചെയ്യുന്നു.
sing-jam = ഇത് നിങ്ങൾക്ക് മാത്രമേ കേൾക്കൂ, ജാമിലെ മറ്റുള്ളവർക്ക് കേൾക്കില്ല.
sing-model = ഏത് ശബ്ദങ്ങൾ
sing-model-all = എല്ലാ ശബ്ദങ്ങളും
sing-model-lead = പ്രധാന ശബ്ദം മാത്രം
sing-model-all-desc = പിന്നണി ശബ്ദങ്ങൾ ഉൾപ്പെടെ എല്ലാ ശബ്ദങ്ങളും നീക്കുന്നു.
sing-model-lead-desc = പിന്നണി ശബ്ദങ്ങളും ഹാർമണികളും നിലനിർത്തുന്നു. ഇരട്ടിപ്പിച്ചതോ അടുക്കുകളുള്ളതോ ആയ പ്രധാന ശബ്ദം ബാക്കിയായേക്കാം.
