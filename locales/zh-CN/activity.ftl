### Status messages and notifications.

status-link-copied = 链接已复制
status-starting-playback = 开始播放...
status-playing-next = 下一个播放
status-added-queue = 已添加到队列
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = 正在播放音乐
status-removed-queue = 已从队列中删除
status-cleared-queue = 队列已清除
status-removed-playlist = 已从播放列表中删除
status-not-added-duplicates =
    { $count ->
       *[other] 未添加：已在 “{ $title }” 中
    }
status-playlist-deleted = 播放列表已删除
status-added-liked = 已添加到喜欢的音乐
status-sign-in-like = 登录以喜欢歌曲
status-sign-in-rate = 登录以对歌曲进行评分
status-sign-in-edit = 登录以编辑播放列表
status-sign-in-create = 登录以创建播放列表
status-sign-in-save = 登录以保存到库
status-sign-in-subscribe = 登录订阅
status-sign-in-upload = 登录以上传音乐
status-upload-formats = YouTube Music 只接受 MP3、M4A、FLAC、OGG 和 WMA 文件
status-uploading = 上传曲目：{ $count }…
status-liking = 喜欢的曲目：{ $count }…
status-downloading = 正在下载“{ $title }”
status-downloaded = 已下载“{ $title }”
status-playlist-exported = 已导出“{ $title }”
status-export-repeated-page = YouTube Music 把这个播放列表的同一页发了两次，因此没有导出。请稍后再试。
status-deleted = 已删除“{ $title }”
status-playlist-loading = 该播放列表仍在加载中。稍后再试一次。
status-playlist-reload = YouTube Music 没有说明这些歌曲在播放列表中的位置。重新加载并重试。
status-song-sound-forgotten =
    { $count ->
        [one] 已清除这首歌的专属音效设置
       *[other] 已清除 { $count } 首歌的专属音效设置
    }
status-queue-changed = 队列自此发生更改，因此无法撤消
status-video-unavailable = 该视频无法显示
status-upload-deleted = 已从您的上传内容中删除
status-disliked = 不喜欢的歌曲
status-dislike-failed = 无法不喜欢这首歌
status-undisliked = 不喜欢已删除
status-undislike-failed = 无法消除不喜欢
status-unlike-failed = 无法删除喜欢
status-explicit-skipped = 跳过了一首露骨的歌曲
status-no-clean-tracks = 没有什么可以玩的
status-signed-in = 已登录
status-signed-out = 已退出
status-switched-channel = 切换至 { $name }
status-skipped-track = 跳过“{ $title }”：{ $reason }
status-track-failed = 无法播放“{ $title }”：{ $reason }
status-track-from-device = 从您的其他设备拾取了“{ $title }”。按播放继续。
status-track-disconnected = 播放“{ $title }”时失去连接。按播放继续。
