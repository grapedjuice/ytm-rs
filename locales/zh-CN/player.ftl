### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }。显示剩余时间
player-time-show-length = { $time }。显示歌曲长度
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }，儿童不宜
player-live = 直播

# From the interface-wide catalog (#228).
player-full-screen = 全屏
player-exit-full-screen = 退出全屏
player-pip = 画中画
player-with-shortcut = { $action }（{ $key }）
player-fit-video = 适合屏幕
player-fill-video = 填满屏幕
player-comments = 评论
player-likes = 点赞 · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = 最多重播
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = 最多重播 · { $time }
player-related = 相关推荐
player-loading-related = 正在加载相关推荐…
player-no-related = 此歌曲没有相关推荐
player-related-load-failed = 无法加载相关音乐
player-no-lyrics = 这首歌没有歌词
player-video-lyrics = 歌词与歌曲同步：切换到歌曲
player-loading-lyrics = 正在加载歌词...
player-resume-autoscroll = 恢复自动滚动
player-lyrics-unsynced = 这些歌词未同步
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = 复制此行
player-copy-lyrics = 复制歌词
player-lyric-line-copied = 已复制此行
player-lyrics-copied = 已复制歌词
player-sync-syllable = 音节已同步
player-sync-word = 字词已同步
player-sync-line = 线路已同步
player-sync-none = 未同步
player-lyrics-source = 歌词来源
player-only-lyrics-source = 歌词来源·仅找到一首
player-lyrics-source-name = 歌词来源：{ $name }
player-lyrics-original-retimed = 按原曲重新对时
player-lyrics-from-unison = 来自 Unison 的歌词
player-lyrics-submitted-by = 由 { $name } 提交
# Under the lyrics, who wrote the song.
player-lyrics-written-by = 作词：{ $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = 作词：{ $names } 和 { $last }
player-timing = 时机
player-lyrics-later = 稍后歌词（+0.1 秒）
player-lyrics-earlier = 较早的歌词（−0.1 秒）
player-timing-reset = 这首歌的歌词时序。双击即可重置。
player-translation-language = 翻译 · { $language }
player-nothing-playing = 没有播放
player-full-window = 全窗口
player-more = 更多
player-less = 少
player-volume-level = 体积{ $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $pitch } 个半音
player-reverb-amount = 混响 { $percent }%
player-bass-amount = 低音 +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = 加速
player-sound-saved = 已为此歌曲保存
player-remember-song = 为此歌曲记住
player-playing-playlist = 从播放列表中播放
player-playing-album = 从专辑中播放
player-playing-artist = 从艺术家处播放
player-playing-podcast = 从播客播放
player-playing-library = 正在从媒体库播放
player-playing-search = 正在从搜索结果播放
player-playing-radio = 正在从电台播放
player-playing-from = 播放自
player-reshuffle = 重新随机
player-shuffle-on = 随机播放
player-shuffle-off = 关闭随机播放
player-repeat-off = 重复关闭
player-repeat-all = 重复所有
player-repeat-one = 重复这首歌
player-hide-queue = 隐藏队列
player-show-queue = 显示队列
player-play-item = 播放 { $title }
player-pause-item = 暂停{ $title }
player-next-song = 下一首歌
player-previous-song = 上一首歌曲
player-added-by = 由 { $name } 添加
player-play-next = 播放下一个
player-start-radio = 开始广播
player-go-to-album = 前往相册
player-go-to-artist = 前往艺术家
player-sleep-timer = 睡眠定时器
player-sleep-off = 关闭
player-sleep-minutes = { $minutes } 分钟
player-sleep-song-end = 歌曲结束时
player-search-lyrics = 搜索歌词…
player-reset-lyrics = 恢复为自动歌词
np-look-theme = 封面
np-look-record = 唱片
np-look-poster = 海报
np-look-words = 仅歌词
np-look-previous = 上一个样式
np-look-next = 下一个样式
# Sing: turns the singer down so you can sing along
sing = 跟唱
sing-tip = 跟着唱：把歌手声音调低
sing-unavailable = 播客、直播，以及时长未知的曲目无法使用跟唱
sing-intro = 跟唱会把歌手声音调低，方便你跟着任何一首歌一起唱。
sing-download = 需要一次性下载 { $size }。
sing-local = 它在这台电脑上运行：不会把任何内容发到别处。
sing-off-idle = 关闭时不会运行任何处理。
sing-install = 下载
sing-downloading = 正在下载 { $done } / { $total }
sing-cancel = 取消
sing-install-failed = 下载没有完成：{ $error }
sing-damaged = 跟唱的部分文件已损坏。请重新下载以修复。
sing-turn-on = 打开
sing-turn-off = 关闭
sing-reset = 重置
sing-vocals = 人声
sing-preparing = 正在准备人声…
sing-full = 完整人声：当前没有在处理。
sing-failed = 跟唱已停止：{ $error }
sing-out-of-step = 人声和这首歌对不上，因此按原样播放。
sing-jam = 只有你听得到，一起听里的其他人听不到。
sing-model = 去掉哪些人声
sing-model-all = 全部人声
sing-model-lead = 仅主唱
sing-model-all-desc = 去掉所有歌声，包括和声。
sing-model-lead-desc = 保留和声与合唱。叠录或分层的主唱可能会留下来。
