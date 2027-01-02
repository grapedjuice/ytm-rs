### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }。顯示剩餘時間
player-time-show-length = { $time }。顯示歌曲長度
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }，兒童不宜內容
player-live = 直播

# From the interface-wide catalog (#228).
player-full-screen = 全螢幕
player-exit-full-screen = 退出全螢幕
player-pip = 子母畫面
player-with-shortcut = { $action }（{ $key }）
player-fit-video = 符合螢幕大小
player-fill-video = 填滿螢幕
player-comments = 留言
player-likes = 喜歡 · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = 最多重播
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = 最多重播 · { $time }
player-related = 相關內容
player-loading-related = 正在載入相關內容…
player-no-related = 這首歌沒有相關內容
player-related-load-failed = 無法載入相關音樂
player-no-lyrics = 沒有歌詞
player-video-lyrics = 歌詞是跟著歌曲走的：請切換到歌曲模式
player-loading-lyrics = 正在載入歌詞…
player-resume-autoscroll = 繼續自動捲動
player-lyrics-unsynced = 這些歌詞沒有對時
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = 複製此行
player-copy-lyrics = 複製歌詞
player-lyric-line-copied = 已複製此行
player-lyrics-copied = 已複製歌詞
player-sync-syllable = 已按音節對時
player-sync-word = 已按字詞對時
player-sync-line = 已按行對時
player-sync-none = 未對時
player-lyrics-source = 歌詞來源
player-only-lyrics-source = 歌詞來源 · 只找到一個
player-lyrics-source-name = 歌詞來源：{ $name }
player-lyrics-original-retimed = 已按原版重新對時
player-lyrics-from-unison = 歌詞來自 Unison
player-lyrics-submitted-by = 由 { $name } 提供
# Under the lyrics, who wrote the song.
player-lyrics-written-by = 作詞：{ $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = 作詞：{ $names } 和 { $last }
player-timing = 時間校準
player-lyrics-later = 歌詞晚一點（+0.1 秒）
player-lyrics-earlier = 歌詞早一點（−0.1 秒）
player-timing-reset = 這首歌的歌詞時間。連按兩下可重設。
player-translation-language = 譯文 · { $language }
player-nothing-playing = 沒有在播放
player-full-window = 全視窗
player-more = 更多
player-less = 更少
player-volume-level = 音量 { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $pitch } 個半音
player-reverb-amount = 殘響 { $percent }%
player-bass-amount = 低音 +{ $percent }%
# Ready-made sounds in the speed button's card, named as such versions of songs are online.
player-vibe-slowed = 慢速版
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = 加速版
player-sound-saved = 已為這首歌儲存
player-remember-song = 為這首歌記住
player-playing-playlist = 來自播放清單
player-playing-album = 來自專輯
player-playing-artist = 來自藝人
player-playing-podcast = 來自 Podcast
player-playing-library = 正在從媒體庫播放
player-playing-search = 正在從搜尋結果播放
player-playing-radio = 正在從電台播放
player-playing-from = 播放自
player-reshuffle = 重新隨機播放
player-shuffle-on = 隨機播放開啟
player-shuffle-off = 隨機播放關閉
player-repeat-off = 關閉重複播放
player-repeat-all = 全部重複播放
player-repeat-one = 重複播放單一曲目
player-hide-queue = 隱藏待播清單
player-show-queue = 顯示待播清單
player-play-item = 播放「{ $title }」
player-pause-item = 暫停「{ $title }」
player-next-song = 下一首歌
player-previous-song = 上一首歌
player-added-by = 由 { $name } 加入
player-play-next = 接著播放
player-start-radio = 開始電台
player-go-to-album = 前往專輯
player-go-to-artist = 前往藝人
player-sleep-timer = 睡眠定時器
player-sleep-off = 關閉
player-sleep-minutes = { $minutes } 分鐘
player-sleep-song-end = 歌曲結束時
player-search-lyrics = 搜尋歌詞…
player-reset-lyrics = 回到自動歌詞
np-look-theme = 封面
np-look-record = 唱片
np-look-poster = 海報
np-look-words = 只顯示歌詞
np-look-previous = 上一個樣式
np-look-next = 下一個樣式
# Sing: turns the singer down so you can sing along
sing = 跟唱
sing-tip = 跟著唱：把歌手聲音轉小
sing-unavailable = Podcast、直播，還有長度不明的曲目不能用跟唱
sing-intro = 跟唱會把歌手聲音轉小，讓你跟著任何一首歌一起唱。
sing-download = 只要下載一次，大小 { $size }。
sing-local = 它在這部電腦上跑：什麼都不會送出去。
sing-off-idle = 關掉時什麼都不會跑。
sing-install = 下載
sing-downloading = 正在下載 { $done } / { $total }
sing-cancel = 取消
sing-install-failed = 下載沒完成：{ $error }
sing-damaged = 跟唱的有些檔案壞了。再下載一次就能修好。
sing-turn-on = 開啟
sing-turn-off = 關閉
sing-reset = 重設
sing-vocals = 人聲
sing-preparing = 正在準備人聲…
sing-full = 完整人聲：現在沒有在處理。
sing-failed = 跟唱停了：{ $error }
sing-out-of-step = 人聲跟這首歌對不上，所以照原樣播。
sing-jam = 只有你聽得到，一起聽裡的其他人聽不到。
sing-model = 拿掉哪些人聲
sing-model-all = 全部人聲
sing-model-lead = 只要主唱
sing-model-all-desc = 拿掉所有歌聲，和聲也拿掉。
sing-model-lead-desc = 留下和聲跟合唱。疊錄或分層的主唱可能還會在。
