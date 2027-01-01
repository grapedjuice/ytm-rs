### App interface.

status-upload-complete = 上传完成({ $count })。 YouTube Music 可能需要一分钟来处理曲目。
status-upload-failed = 上传失败：{ $details }
status-upload-partial = 已上传：{ $count }。失败：{ $details }
status-upload-duplicate = { $name }（已在您的上传中）
status-waiting-transfer = 正在等待传输完成添加到“喜欢的音乐”...
status-liking-progress = 添加赞：{ $total } 的 { $done }…
status-unliking-progress = 删除点赞：{ $total } 的 { $done }…
status-playlist-created = 播放列表已创建
status-new-playlist-tracks = 曲目已添加到新播放列表：{ $count }
status-playlist-added = 已添加到播放列表
status-added-playlists =
    { $count ->
        [one] 已添加到播放列表
       *[other] 已添加到 { $count } 个播放列表
    }
status-removed-playlists =
    { $count ->
        [one] 已从播放列表中移除
       *[other] 已从 { $count } 个播放列表中移除
    }
status-saved-to = 已保存到 { $playlist }
status-playlist-updated = 播放列表已更新
status-playlists-updated = 播放列表已更新
status-picture-unreadable = 无法读取该图片。请尝试 JPEG、PNG 或 WebP。
status-playlist-sorted = 播放列表已排序
status-playlist-sort-failed = 无法对播放列表进行排序
status-playlist-move-failed = YouTube Music 没有采取那一步
status-library-saved = 已保存到库
status-library-removed = 已从库中删除
status-speed-dial-pinned = 已固定到再听一遍
status-speed-dial-unpinned = 已从再听一遍取消固定
status-not-interested = 已从首页移除
status-artist-hidden = 已隐藏 { $name }。可在 设置 › 内容与分级 中恢复显示。
status-hidden-from-sidebar = 已从侧边栏隐藏。可在音乐库 › 播放列表的菜单里重新显示。
status-unsubscribed = 取消订阅
status-subscribe-failed = 无法订阅
status-unsubscribe-failed = 无法取消订阅
status-like-success = 已添加赞：{ $count }
status-like-refused = YouTube Music 不接受更改。过一会儿再试一次。
status-refused-count = YouTube Music 拒绝：{ $count }
status-removed-liked = 从喜欢的歌曲中删除
status-download-batch = 正在下载曲目：{ $count }
status-download-collection = 从“{ $title }”下载：{ $count }
status-download-stopped = 停止下载{ $name }: { $songs } 已保存
status-download-already = 已下载
status-download-name-already = “{ $title }”已下载
status-download-done = 已下载{ $name }：{ $songs }
status-download-already-count = { $count } 已经在那里
status-download-fail-count = { $count } 无法下载 ({ $details })
status-play-premium = “{ $title }”需要YouTube Music Premium
status-play-sign-in = 登录玩“{ $title }”
status-age-restricted = 有年龄限制
status-upload-premium = 上传的歌曲目前在此应用中需要 YouTube Music Premium
status-songs = { $count } 首歌曲
status-episodes = { $count } 集
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown } 次播放
status-subscribers = { $shown } 位订阅者
status-monthly-audience = { $count ->
    [one] { $shown } 位月度听众
   *[other] { $shown } 位月度听众
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = 查看艺术家
discord-view-album = 查看相册
status-kept-downloaded = 保持已下载：加入此播放列表的歌曲也会下载
status-not-kept-downloaded = 不再保持已下载。已经下载的歌曲还在
status-kept-cleaned-up = { $count ->
    [one] 已删除 1 首离开已保留播放列表的歌
   *[other] 已删除 { $count } 首离开已保留播放列表的歌
    }
status-resumed-at = 从上次停下的地方继续，在 { $time }
status-settings-exported = 设置已导出
status-settings-export-failed = 无法导出设置：{ $error }
status-settings-imported = 设置已导入。正在重新启动…
status-settings-not-a-settings-file = 这不是本应用的设置文件，或文件已损坏。没有做任何更改。
status-settings-from-newer-app = 这些设置来自更新版本的应用。请先更新应用。没有做任何更改。
status-settings-file-empty = 该设置文件里没有任何设置。没有做任何更改。
status-settings-file-unreadable = 无法读取该文件。没有做任何更改。
status-settings-bad-value = 该设置文件里有应用无法用于“{ $setting }”的值。没有做任何更改。

status-downloads-moved = 你的音乐现已在 Aeri 文件夹中
status-downloads-moved-but = 有 { $count } 个文件无法移动，仍在旧文件夹中
status-downloads-not-moved = 无法移动你的音乐，它们仍在旧文件夹中。
