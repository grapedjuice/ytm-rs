### App interface.

status-upload-complete = 上傳完成（{ $count }）。YouTube Music 可能要一分鐘才會處理完這些曲目。
status-upload-failed = 上傳失敗：{ $details }
status-upload-partial = 已上傳：{ $count }。失敗：{ $details }
status-upload-duplicate = { $name }（已經在你的上傳內容裡）
status-waiting-transfer = 正在等待轉移完成、加入喜歡的音樂…
status-liking-progress = 正在加入喜歡：{ $done } / { $total }…
status-unliking-progress = 正在移除喜歡：{ $done } / { $total }…
status-playlist-created = 已建立播放清單
status-new-playlist-tracks = 已將曲目加入新播放清單：{ $count }
status-playlist-added = 已加入播放清單
status-added-playlists =
    { $count ->
        [one] 已加入播放清單
       *[other] 已加入 { $count } 個播放清單
    }
status-removed-playlists =
    { $count ->
        [one] 已從播放清單移除
       *[other] 已從 { $count } 個播放清單移除
    }
status-saved-to = 已儲存到 { $playlist }
status-playlist-updated = 已更新播放清單
status-playlists-updated = 已更新播放清單
status-picture-unreadable = 讀不到這張圖片。請用 JPEG、PNG 或 WebP。
status-playlist-sorted = 已排序播放清單
status-playlist-sort-failed = 無法排序這個播放清單
status-playlist-move-failed = YouTube Music 不接受這次移動
status-library-saved = 已儲存到媒體庫
status-library-removed = 已從媒體庫移除
status-speed-dial-pinned = 已釘選到再聽一次
status-speed-dial-unpinned = 已從再聽一次取消釘選
status-not-interested = 已從首頁移除
status-artist-hidden = 已隱藏 { $name }。可在 設定 › 內容與評分 中恢復顯示。
status-hidden-from-sidebar = 已從側邊欄隱藏。到媒體庫 › 播放清單的選單就能再顯示。
status-unsubscribed = 已取消訂閱
status-subscribe-failed = 無法訂閱
status-unsubscribe-failed = 無法取消訂閱
status-like-success = 已加入喜歡：{ $count }
status-like-refused = YouTube Music 不接受這次變更。過一會兒再試一次。
status-refused-count = YouTube Music 已拒絕：{ $count }
status-removed-liked = 已從喜歡的音樂移除
status-download-batch = 正在下載曲目：{ $count }
status-download-collection = 正在從「{ $title }」下載：{ $count }
status-download-stopped = 已停止下載{ $name }：已儲存 { $songs }
status-download-already = 已經下載過了
status-download-name-already = 「{ $title }」已經下載過了
status-download-done = 已下載{ $name }：{ $songs }
status-download-already-count = { $count } 個已經在那裡了
status-download-fail-count = { $count } 個無法下載（{ $details }）
status-play-premium = 「{ $title }」需要 YouTube Music Premium
status-play-sign-in = 請登入以播放「{ $title }」
status-age-restricted = 有年齡限制
status-upload-premium = 上傳的歌目前在這個應用程式裡需要 YouTube Music Premium
status-songs = { $count } 首歌
status-episodes = { $count } 集
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown } 次播放
status-subscribers = { $shown } 位訂閱者
status-monthly-audience = { $count ->
    [one] { $shown } 位每月聽眾
   *[other] { $shown } 位每月聽眾
    }
status-download-quoted-title = 「{ $title }」
discord-view-artist = 查看藝人
discord-view-album = 查看專輯
status-kept-downloaded = 已設為保留下載：加入這個播放清單的歌也會一起下載
status-not-kept-downloaded = 已不再保留下載。已經下載的歌會留著
status-kept-cleaned-up = { $count ->
    [one] 已刪除 1 首離開保留播放清單的歌
   *[other] 已刪除 { $count } 首離開保留播放清單的歌
    }
status-resumed-at = 從上次停下的地方繼續，在 { $time }
status-settings-exported = 已匯出設定
status-settings-export-failed = 無法匯出設定：{ $error }
status-settings-imported = 已匯入設定。正在重新啟動…
status-settings-not-a-settings-file = 那不是這個應用程式的設定檔，或檔案壞了。什麼都沒改。
status-settings-from-newer-app = 那些設定來自比較新的應用程式。請先更新。什麼都沒改。
status-settings-file-empty = 那個設定檔裡沒有任何設定。什麼都沒改。
status-settings-file-unreadable = 讀不到那個檔案。什麼都沒改。
status-settings-bad-value = 那個設定檔裡有應用程式不能拿來用在「{ $setting }」的值。什麼都沒改。

status-downloads-moved = 你的音樂現已在 Aeri 資料夾中
status-downloads-moved-but = 有 { $count } 個檔案無法移動，仍在舊資料夾中
status-downloads-not-moved = 無法移動你的音樂，它們仍在舊資料夾中。
