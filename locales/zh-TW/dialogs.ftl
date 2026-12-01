### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = 清除快取？
dialog-cache-freed-size = 這釋放了 { $size }。
dialog-cache-frees-space = 這可以釋放空間。
dialog-delete-playlist-title = 刪除播放清單？
dialog-delete-playlist = 刪除播放清單
dialog-delete-upload-title = 刪除上傳內容？
dialog-delete-upload = 刪除上傳
dialog-name = 姓名
dialog-my-playlist = 我的播放清單
dialog-search-playlists = 搜尋您的播放清單
dialog-private-desc = 私人·只有你能看到
dialog-playlist-name = 播放清單名稱
dialog-description = 說明
dialog-optional-description = 新增可選描述
dialog-visibility = 可見性
dialog-private = 私人
dialog-unlisted = 未列出
dialog-public = 公共
dialog-visibility-prompt = 不變。選擇一個來更改誰可以看到它。
dialog-turn-off = 關閉
dialog-stop-collaboration = 關閉協作？
dialog-stop-collaboration-desc = 協作者將從播放清單中刪除。他們添加的歌曲留下來。
dialog-collaboration-allow = 協作者可以加入歌曲。
dialog-collaboration-allow-private = 協作者可以加入歌曲。使該私人播放清單不公開。
dialog-new-collaborators = 允許新合作者
dialog-new-collaborators-desc = 關閉以阻止新人加入該連結。
dialog-copy-invite = 複製邀請鏈接
dialog-invite-copied = 已複製邀請連結。誰打開它就可以添加歌曲。
dialog-invite-instructions = 將連結傳送給您要新增的人員。他們從 YouTube Music 加入。
dialog-invites-off = 新合作者無法加入。開啟允許新協作者使用邀請連結。
dialog-collaborators = 合作者
dialog-no-collaborators = 尚未有人加入。
dialog-no-credits = YouTube Music 沒有此內容的製作資訊。只有歌曲有，影片沒有。
dialog-credits-failed = 無法載入製作資訊。
dialog-delete-playlist-body = “{ $title }”將從您的 YouTube Music 庫中刪除。這無法撤消。
dialog-delete-upload-body = 「{ $title }」已從您上傳的 YouTube Music 中刪除。這無法撤消。
dialog-download-count = 下載({ $count })
dialog-edit-playlist = 編輯播放清單
dialog-picture = 圖片
dialog-change-picture = 變更圖片
dialog-remove-picture = 移除
dialog-download-body = 尚待下載的曲目：{ $count }。下載在背景運行並從當前曲目開始。
dialog-download-collection-body = 剩餘曲目可從「{ $title }」下載：{ $count }。下載在背景運行並從當前曲目開始。
dialog-add-duplicates-title = 已在播放清單中
dialog-add-duplicates-some = 其中一些歌曲已在 「{ $title }」 中。仍要加入嗎？
dialog-add-duplicates-body =
    { $count ->
       *[other] { $more ->
            [0] 這 { $count } 首已在 「{ $title }」 中：{ $songs }。仍要加入嗎？
           *[other] 這 { $count } 首已在 「{ $title }」 中：{ $songs }，另有 { $more } 首。仍要加入嗎？
        }
    }
dialog-add-anyway = 仍要加入
dialog-skip-duplicates = 略過重複
