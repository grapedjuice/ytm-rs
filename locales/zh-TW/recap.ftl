### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = 回顧

## The page.

recap-7-days = 過去 7 天
recap-30-days = 過去 30 天
recap-this-year = 今年
recap-all-time = 全部時間
recap-this-account = 這個帳戶
recap-this-computer = 這台電腦上的每個人
recap-play-story = 播放故事
recap-share-card = 分享卡片
recap-error = 無法讀取聆聽紀錄
recap-history-updating = 聆聽紀錄正在更新，請稍後再試。
recap-empty = 這段時間還沒有播放過任何內容
recap-empty-all = 還沒有播放過任何內容
recap-empty-desc = 你的回顧會隨你在這台電腦上聽歌的進度慢慢填滿。一首至少 30 秒的歌，聽到一半或滿 4 分鐘，就計為一次播放。
recap-empty-go = 找些音樂來播

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n } 分鐘
recap-led-by = 以 { $artist } 的音樂最多。
recap-of-music = 都是音樂。
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = 你回頭聽「{ $song }」共 { $shown } 次，播得比任何一首歌都多。
recap-a-day = 每天平均 { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = 比{ $period ->
        [week] 前 7 天
        [month] 前 30 天
       *[year] 去年同期
    }多 { $share }
recap-less-than = 比{ $period ->
        [week] 前 7 天
        [month] 前 30 天
       *[year] 去年同期
    }少 { $share }
# $times: 2, 3 or 4.
recap-times-as-much = 約是{ $period ->
        [week] 前 7 天
        [month] 前 30 天
       *[year] 去年同期
    }的 { $times } 倍
recap-same-as = 跟{ $period ->
        [week] 前 7 天
        [month] 前 30 天
       *[year] 去年同期
    }差不多
recap-active-days = 在 { $days } 天裡有 { $active } 天在播音樂
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = 逐日
recap-by-week = 逐週
recap-by-month = 逐月
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = 大多是 { $name }
recap-nothing = 沒有播放
recap-heard-through = 從不跳過
recap-heard-through-note = 至少播放 { $plays } 次，而且每次都播到最後
recap-when = 你聆聽的時間
recap-peak-hours = 高峰時段
recap-biggest-day = 聽最多的一天
recap-longest-streak = 最長連續天數
recap-longest-streak-tip = 連續有播放的天數。目前：{ $n } 天
recap-finish-rate = 播到最後
recap-finish-rate-tip = 有播到歌曲結尾的播放次數
recap-skip-rate = 跳過
recap-skip-rate-tip = 30 秒內就換歌的播放次數
recap-started-from = 主要播放來源
recap-monday = 星期一
recap-tuesday = 星期二
recap-wednesday = 星期三
recap-thursday = 星期四
recap-friday = 星期五
recap-saturday = 星期六
recap-sunday = 星期日
recap-mon = 週一
recap-tue = 週二
recap-wed = 週三
recap-thu = 週四
recap-fri = 週五
recap-sat = 週六
recap-sun = 週日
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }，{ $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $shown } 首歌

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } 分鐘
recap-hours-minutes-short = { $h } 小時 { $m } 分鐘
recap-percent = { $n }%
recap-plays = { $shown } 次播放
recap-days = { $n } 天
recap-month-1 = 1月
recap-month-2 = 2月
recap-month-3 = 3月
recap-month-4 = 4月
recap-month-5 = 5月
recap-month-6 = 6月
recap-month-7 = 7月
recap-month-8 = 8月
recap-month-9 = 9月
recap-month-10 = 10月
recap-month-11 = 11月
recap-month-12 = 12月
recap-date = { $month }{ $day }日
recap-date-year = { $year }年{ $month }{ $day }日
recap-date-range = { $from } – { $to }
recap-hour-am = 上午 { $h } 點
recap-hour-pm = 下午 { $h } 點
recap-period-week = 過去 7 天
recap-period-month = 過去 30 天
recap-period-all = 全部時間
recap-source-album = 專輯
recap-source-playlist = 播放清單
recap-source-artist = 藝人
recap-source-queue = 待播清單
recap-source-history = 歷史記錄
recap-source-downloads = 下載內容
recap-source-uploads = 上傳內容
recap-source-other = 其他

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = 外觀
recap-format-discord = Discord
recap-format-cassette = 卡帶
recap-format-poster = 音樂節
recap-format-mosaic = 封面地圖
recap-format-fingerprint = 唱片
recap-look-cover = 來自封面
recap-look-paper = 暖色紙面
recap-look-obsidian = 黑曜石單色
recap-look-emerald = 深祖母綠
recap-card-hours = { $shown } 小時
recap-card-hours-short = { $hours } 小時
recap-card-side-a = A 面
recap-card-side-b = B 面
recap-card-heard-in = 聆聽了 { $time } · { $period }
recap-card-blank-tape = 這捲卡帶還沒有錄任何東西
recap-top-artists = 熱門藝人
recap-top-songs = 熱門歌曲
recap-card-led-by = 以 { $artist } 最多
recap-card-record = 每天對應一道紋路，聽得越多紋路越粗
recap-card-loudest = 最常聽的時段：{ $hour }
recap-hours-unit = 小時
recap-minutes-unit = 分鐘
recap-card-heard-to-end = 的播放有聽到最後

## The story.

recap-slide-time = 你的聆聽時間
recap-slide-artist = 你的第 1 名藝人
recap-slide-rhythm = 你的節奏
recap-slide-top = 你的前五名
recap-story-time-kicker = { $period ->
        [week] 過去 7 天，你聽了
        [month] 過去 30 天，你聽了
        [year] { $year } 年，你聽了
       *[all] 目前為止，你聽了
    }
recap-story-hours-and-minutes = 小時 { $m } 分鐘
recap-story-time-line = 換算下來每天 { $daily }，在 { $days } 天裡有 { $active } 天在播音樂。
recap-story-no-artist = 還沒有哪位藝人特別突出。繼續聽下去吧。
recap-story-artist-share = 這佔了你{ $period ->
        [week] 過去 7 天
        [month] 過去 30 天
        [year] { $year } 年
       *[all] 目前為止
    }聽到的所有內容的 { $share }。
recap-story-top-song = 主要播「{ $title }」：{ $plays } 次播放
recap-story-stride = 你最常聽音樂的時段是
recap-story-no-rhythm = 多聽一點，你的節奏就會出現了。
recap-story-late = 深夜，晚上 10 點到凌晨 4 點
recap-story-daytime = 白天，上午 8 點到下午 6 點
recap-story-in-full = { $period ->
        [week] 過去 7 天的全部聆聽
        [month] 過去 30 天的全部聆聽
        [year] { $year } 年的全部聆聽
       *[all] 你的全部聆聽紀錄
    }
recap-story-with-2 = 由 { $a } 和 { $b } 最多。
recap-story-with-3 = 由 { $a }、{ $b } 和 { $c } 最多。
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = 上一張投影片
recap-story-next = 下一張投影片
recap-story-close = 關閉
recap-save-slide = 投影片存成 PNG

## Saving pictures.

recap-copy-png = 複製 PNG
recap-save-png = 儲存 PNG
recap-save-as = 另存為…
recap-save-note = 儲存 PNG 會把圖片放進你的圖片資料夾。
recap-saving = 正在儲存…
recap-making = 正在製作圖片…
recap-copied = 圖片已複製
recap-saved = 已儲存 { $name }
recap-save-failed = 無法儲存圖片：{ $error }
recap-no-pictures-folder = 沒有「圖片」資料夾
