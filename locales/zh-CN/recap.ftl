### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = 回顾

## The page.

recap-7-days = 7 天
recap-30-days = 30 天
recap-this-year = 今年
recap-all-time = 全部时间
recap-this-account = 此账号
recap-this-computer = 此电脑上的所有人
recap-play-story = 播放故事
recap-share-card = 分享卡片
recap-error = 无法读取收听历史记录
recap-history-updating = 收听历史正在更新，请稍后再试。
recap-empty = 这段时间还没有播放过歌曲
recap-empty-all = 还没有播放过歌曲
recap-empty-desc = 当你在本电脑上听歌时，回顾会自动生成。时长达到或超过 30 秒的歌曲，在收听一半或满 4 分钟后计为一次播放。
recap-empty-go = 找点歌听

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1 分钟
       *[other] { $n } 分钟
    }
recap-led-by = 的音乐，由 { $artist } 领衔。
recap-of-music = 的音乐。
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    你反复听了 { $song } { $plays ->
        [one] 1 次
       *[other] { $shown } 次
    }。
recap-a-day = 每天 { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    比{ $period ->
        [week] 之前 7 天
        [month] 之前 30 天
       *[year] 去年同期
    }多 { $share }
recap-less-than =
    比{ $period ->
        [week] 之前 7 天
        [month] 之前 30 天
       *[year] 去年同期
    }少 { $share }
# $times: 2, 3 or 4.
recap-times-as-much =
    约为{ $period ->
        [week] 之前 7 天
        [month] 之前 30 天
       *[year] 去年同期
    }的 { $times ->
        [2] 两倍
       *[other] { $times } 倍
    }
recap-same-as =
    与{ $period ->
        [week] 之前 7 天
        [month] 之前 30 天
       *[year] 去年同期
    }大致相同
recap-active-days =
    在 { $days ->
        [one] 1 天
       *[other] { $days } 天
    }中有 { $active } 天听了音乐
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = 按天
recap-by-week = 按周
recap-by-month = 按月
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = 主要是 { $name }
recap-nothing = 未播放
recap-heard-through = 从未跳过
recap-heard-through-note = 播放 { $plays } 次或以上，且每次都听完
recap-when = 你的收听时段
recap-peak-hours = 高峰时段
recap-biggest-day = 听歌最多的一天
recap-longest-streak = 最长连续听歌
recap-longest-streak-tip =
    连续每天都有播放记录的天数。当前：{ $n ->
        [one] 1 天
       *[other] { $n } 天
    }
recap-finish-rate = 听完率
recap-finish-rate-tip = 播放直到歌曲结束的次数
recap-skip-rate = 跳过率
recap-skip-rate-tip = 在 30 秒内切走的播放次数
recap-started-from = 最常从此开始播放
recap-monday = 星期一
recap-tuesday = 星期二
recap-wednesday = 星期三
recap-thursday = 星期四
recap-friday = 星期五
recap-saturday = 星期六
recap-sunday = 星期日
recap-mon = 周一
recap-tue = 周二
recap-wed = 周三
recap-thu = 周四
recap-fri = 周五
recap-sat = 周六
recap-sun = 周日
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }，{ $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
        [one] 1 首歌曲
       *[other] { $shown } 首歌曲
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } 分钟
recap-hours-minutes-short = { $h } 小时 { $m } 分钟
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1 次播放
       *[other] { $shown } 次播放
    }
recap-days =
    { $n ->
        [one] 1 天
       *[other] { $n } 天
    }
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
recap-hour-am = 上午 { $h } 点
recap-hour-pm = 下午 { $h } 点
recap-period-week = 过去 7 天
recap-period-month = 过去 30 天
recap-period-all = 全部时间
recap-source-album = 专辑
recap-source-playlist = 播放列表
recap-source-artist = 艺人
recap-source-queue = 播放队列
recap-source-history = 历史记录
recap-source-downloads = 下载
recap-source-uploads = 上传
recap-source-other = 其他位置

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = 外观
recap-format-discord = Discord
recap-format-cassette = 磁带
recap-format-poster = 音乐节海报
recap-format-mosaic = 封面墙
recap-format-fingerprint = 黑胶唱片
recap-look-cover = 取自封面
recap-look-paper = 暖色纸张
recap-look-obsidian = 曜石单色
recap-look-emerald = 深邃翡翠
recap-card-hours =
    { $hours ->
        [one] 1 小时
       *[other] { $shown } 小时
    }
recap-card-hours-short = { $hours }小时
recap-card-side-a = A 面
recap-card-side-b = B 面
recap-card-heard-in = 收听 { $time } · { $period }
recap-card-blank-tape = 这盘磁带上还没有内容
recap-top-artists = 热门艺人
recap-top-songs = 热门歌曲
recap-card-led-by = 由 { $artist } 领衔
recap-card-record = 每天一道纹路，听得越多纹路越粗
recap-card-loudest = { $hour } 最常听
recap-hours-unit =
    { $n ->
        [one] 小时
       *[other] 小时
    }
recap-minutes-unit =
    { $n ->
        [one] 分钟
       *[other] 分钟
    }
recap-card-heard-to-end = 的播放完整听完

## The story.

recap-slide-time = 你的收听时长
recap-slide-artist = 你的头号艺人
recap-slide-rhythm = 你的听歌节拍
recap-slide-top = 你的前五榜单
recap-story-time-kicker =
    { $period ->
        [week] 过去 7 天里你收听了
        [month] 过去 30 天里你收听了
        [year] 在 { $year } 年你收听了
       *[all] 截至目前你已收听了
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] 小时
       *[other] 小时
    } { $m ->
        [one] 1 分钟
       *[other] { $m } 分钟
    }
recap-story-time-line =
    平均每天 { $daily }，在 { $days ->
        [one] 1 天
       *[other] { $days } 天
    }中有 { $active } 天听了音乐。
recap-story-no-artist = 还没有哪位艺人脱颖而出。继续听歌吧。
recap-story-artist-share =
    这占了你{ $period ->
        [week] 过去 7 天
        [month] 过去 30 天
        [year] { $year } 年
       *[all] 截至目前
    }所有收听内容的 { $share }。
recap-story-top-song =
    听得最多的是《{ $title }》：{ $plays ->
        [one] 1 次播放
       *[other] { $plays } 次播放
    }
recap-story-stride = 你最活跃的时段是
recap-story-no-rhythm = 多听一会儿歌后，你的听歌节拍就会显现出来。
recap-story-late = 深夜，晚上 10 点到凌晨 4 点
recap-story-daytime = 白天，上午 8 点到下午 6 点
recap-story-in-full =
    { $period ->
        [week] 你的过去 7 天完整回顾
        [month] 你的过去 30 天完整回顾
        [year] 你的 { $year } 年完整回顾
       *[all] 你的完整收听回顾
    }
recap-story-with-2 = 由 { $a } 和 { $b } 领衔。
recap-story-with-3 = 由 { $a }、{ $b } 和 { $c } 领衔。
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = 上一页
recap-story-next = 下一页
recap-story-close = 关闭
recap-save-slide = 将此页保存为 PNG

## Saving pictures.

recap-copy-png = 复制 PNG
recap-save-png = 保存 PNG
recap-save-as = 另存为…
recap-save-note = “保存 PNG”会将图片存到你的“图片”文件夹中。
recap-saving = 正在保存…
recap-making = 正在生成图片…
recap-copied = 图片已复制
recap-saved = 已保存 { $name }
recap-save-failed = 无法保存图片：{ $error }
recap-no-pictures-folder = 找不到“图片”文件夹
