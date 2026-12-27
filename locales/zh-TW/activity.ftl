### Status messages and notifications.

status-link-copied = 已複製連結
status-starting-playback = 開始播放…
status-playing-next = 接著播放
status-added-queue = 已新增至待播清單
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = 正在播放音樂
status-removed-queue = 已從待播清單中刪除
status-cleared-queue = 已清除待播清單
status-removed-playlist = 已從播放清單中刪除
status-not-added-duplicates =
    { $count ->
        [one] 未加入：已在「{ $title }」中
       *[other] 未加入：部分歌曲已在「{ $title }」中
    }
status-playlist-deleted = 播放清單已刪除
status-added-liked = 已加入喜歡的音樂
status-sign-in-like = 登入以喜歡歌曲
status-sign-in-rate = 登入以為歌曲評分
status-sign-in-edit = 登入以編輯播放清單
status-sign-in-create = 登入以建立播放清單
status-sign-in-save = 登入以儲存到媒體庫
status-sign-in-subscribe = 登入以訂閱
status-sign-in-upload = 登入以上傳音樂
status-upload-formats = YouTube Music 只接受 MP3、M4A、FLAC、OGG 和 WMA 格式
status-uploading = 正在上傳曲目：{ $count }…
status-liking = 正在將 { $count } 首歌曲標為喜歡…
status-downloading = 正在下載「{ $title }」
status-downloaded = 已下載「{ $title }」
status-playlist-exported = 已匯出「{ $title }」
status-export-repeated-page = YouTube Music 把這個播放清單的同一頁送了兩次，所以沒匯出。晚點再試。
status-deleted = 已刪除「{ $title }」
status-playlist-loading = 播放清單仍在載入中。請稍後再試。
status-playlist-reload = YouTube Music 沒有提供這些歌曲在播放清單中的位置。請重新載入並稍後再試。
status-song-sound-forgotten =
    { $count ->
        [one] 已忘記這首歌的專屬音效設定
       *[other] 已忘記 { $count } 首歌的專屬音效設定
    }
status-queue-changed = 待播清單已經變更，無法復原
status-video-unavailable = 無法顯示這部影片
status-upload-deleted = 已從你的上傳內容中刪除
status-disliked = 已將歌曲標為不喜歡
status-dislike-failed = 無法將歌曲標為不喜歡
status-undisliked = 已移除不喜歡標記
status-undislike-failed = 無法移除不喜歡標記
status-unlike-failed = 無法移除喜歡標記
status-explicit-skipped = 跳過了一首兒童不宜的歌曲
status-no-clean-tracks = 剩餘皆為兒童不宜歌曲，無法播放
status-signed-in = 已登入
status-signed-out = 已登出
status-switched-channel = 切換至 { $name }
status-skipped-track = 已跳過「{ $title }」：{ $reason }
status-track-failed = 無法播放「{ $title }」：{ $reason }
status-track-from-device = 已從其他裝置接續播放「{ $title }」。按播放繼續
status-track-disconnected = 播放「{ $title }」時失去連線。按播放繼續
