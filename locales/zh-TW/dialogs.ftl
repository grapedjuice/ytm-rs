### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = 清除快取？
dialog-cache-freed-size = 將釋放 { $size }。
dialog-clear-history-title = 清除聆聽紀錄？
dialog-clear-history-body = 這台電腦上記下的每次播放都會刪除，涵蓋所有帳戶。這項操作無法復原。
dialog-clear-recognized-title = 清除已辨識歌曲？
dialog-clear-recognized-body = 你辨識過的歌曲清單會從這台電腦中刪除。這項操作無法復原。
dialog-clear-recognized = 清除已辨識歌曲
dialog-cache-frees-space = 這將會釋放出一些空間。
dialog-delete-playlist-title = 刪除播放清單？
dialog-delete-playlist = 刪除播放清單
dialog-delete-upload-title = 刪除上傳內容？
dialog-delete-upload = 刪除上傳內容
# Before each of the listener's own audio sources is added.
dialog-add-source-title = 要加入這個來源嗎？
dialog-add-source = 加入來源
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = 安裝這個主題？
dialog-theme-link-body = Aeri 會從主題庫下載主題 { $id }，並切換到該主題。
# { $name }: the installed theme's name.
dialog-theme-link-replace = 它會取代已安裝、且 ID 相同的主題 { $name }。
dialog-theme-link-install = 安裝主題
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = 切換主題？
dialog-theme-switch-body = 切換到內建主題 { $name }？
dialog-theme-switch = 切換
dialog-theme-update-title = 要更新 { $name } 嗎？
dialog-theme-update-body = 這個主題有新版本了。你的設定會維持原樣。
dialog-theme-update-changelog = 更新內容：{ $text }
dialog-theme-updates-title = 主題更新
dialog-theme-update = 更新
dialog-theme-update-all = 全部更新
dialog-theme-updates-later = 暫時不要
dialog-theme-updating = 更新中…
dialog-theme-updated = 已更新
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name }（{ $host }）會收到你正在播和接下來要播的歌的歌名和藝人；如果打開「從來源下載」，也會收到你下載的歌。它還看得到你的 IP，有用 Proxy 的話就是 Proxy 的 IP。Aeri 不提供也不檢查來源。只加你信得過、而且有權使用的來源。
dialog-name = 名稱
dialog-my-playlist = 我的播放清單
dialog-search-playlists = 搜尋你的播放清單
dialog-private-desc = 私人 · 只有你看得到
dialog-playlist-name = 播放清單名稱
dialog-description = 簡介
dialog-optional-description = 加入選填描述
dialog-visibility = 可見性
dialog-private = 私人
dialog-unlisted = 不公開
dialog-public = 公開
dialog-visibility-prompt = 尚未變更。請選擇誰可以看到它。
dialog-turn-off = 關閉
dialog-stop-collaboration = 關閉協作？
dialog-stop-collaboration-desc = 協作者將從播放清單中移除，但他們新增的歌曲會保留。
dialog-collaboration-allow = 協作者可以新增歌曲。
dialog-collaboration-allow-private = 協作者可以新增歌曲。這會將此私人播放清單改為不公開。
dialog-new-collaborators = 允許新協作者
dialog-new-collaborators-desc = 關閉後，新使用者將無法透過此連結加入。
dialog-copy-invite = 複製邀請連結
dialog-invite-copied = 已複製邀請連結。取得連結的人都可以新增歌曲。
dialog-invite-instructions = 將連結傳送給你想邀請的人。他們將透過 YouTube Music 加入。
dialog-invites-off = 新協作者無法加入。請開啟「允許新協作者」以取得邀請連結。
dialog-collaborators = 協作者
dialog-no-collaborators = 尚未有人加入。
dialog-no-credits = YouTube Music 沒有這個項目的製作名單。只有歌曲有，影片沒有。
dialog-credits-failed = 無法載入製作名單。
dialog-delete-playlist-body = 「{ $title }」將從你的媒體庫中移除。此操作無法復原。
dialog-delete-upload-body = 「{ $title }」將從你上傳的音樂中刪除。此操作無法復原。
dialog-download-count = 下載 ({ $count })
dialog-edit-playlist = 編輯播放清單
dialog-picture = 圖片
dialog-change-picture = 更換圖片
dialog-remove-picture = 移除
dialog-download-body = 還有 { $count } 首曲目待下載。下載將在背景執行，並從目前的曲目開始。
dialog-download-collection-body = 從「{ $title }」待下載的曲目還有：{ $count } 首。下載將在背景執行，並從目前的曲目開始。
dialog-add-duplicates-title = 已在播放清單中
dialog-add-duplicates-some = 部分歌曲已在「{ $title }」中。仍要加入嗎？
dialog-add-duplicates-body =
    { $count ->
        [one] 「{ $songs }」已在「{ $title }」中。仍要加入嗎？
       *[other] { $more ->
            [0] 這 { $count } 首歌曲已在「{ $title }」中：{ $songs }。仍要加入嗎？
           *[other] 這 { $count } 首歌曲已在「{ $title }」中：{ $songs } 等另 { $more } 首。仍要加入嗎？
        }
    }
dialog-add-anyway = 仍要加入
dialog-skip-duplicates = 略過重複項目
dialog-lyrics-title = 搜尋歌詞
dialog-lyrics-field-title = 標題
dialog-lyrics-hint-title = 歌名
dialog-lyrics-field-artist = 藝人
dialog-lyrics-hint-artist = 藝人名稱
dialog-lyrics-field-album = 專輯
dialog-lyrics-hint-album = 選填
dialog-lyrics-field-duration = 長度
dialog-lyrics-hint-duration = 例如 3:45
dialog-lyrics-search = 搜尋
dialog-lyrics-import = 匯入檔案…
dialog-lyrics-searching = 搜尋中…
dialog-lyrics-no-results = 找不到歌詞。改改歌名或藝人，或匯入檔案試試。
dialog-lyrics-import-empty = 那個檔案裡沒有能用的歌詞。
dialog-lyrics-import-failed = 讀不到檔案：{ $error }
dialog-lyrics-import-too-large = 那個檔案當歌詞太大（超過 { $limit } MB）。
dialog-lyrics-import-not-utf8 = 那個檔案不是 UTF-8 或 UTF-16 文字，沒辦法當歌詞讀。
dialog-lyrics-search-failed = 連不到歌詞服務。檢查網路後再試一次。
dialog-lyrics-file-filter = 歌詞
lyrics-source-local-file = 本機檔案
dialog-lyrics-lines =
    { $count ->
        [one] { $count } 行
       *[other] { $count } 行
    }
dialog-export-playlist = 匯出播放清單
dialog-export-csv = 另存成 CSV…
dialog-export-json = 另存成 JSON…
dialog-export-extension = 這個格式請用 .{ $extension } 副檔名。

dialog-move-downloads-title = ytm-rs 現已更名為 Aeri
dialog-move-downloads-body = 你下載的音樂在舊資料夾中。要移到新資料夾嗎？
dialog-move-downloads-from = 舊資料夾
dialog-move-downloads-to = 新資料夾
dialog-move-downloads = 移到 Aeri
dialog-move-downloads-keep = 保留舊資料夾
dialog-move-downloads-moving = 正在移動你的音樂…
dialog-pair-phone-title = 配對手機
dialog-pair-phone-body = 在手機上開啟「設定 › 電腦」，並輸入這組代碼。代碼有效時間為兩分鐘。
dialog-pair-phone-left = 剩餘 { $time }
dialog-pair-phone-out = 該代碼已過期。
dialog-pair-phone-new = 新代碼
dialog-pair-phone-address =
    { $count ->
        [one] 如果手機沒有列出這台電腦，請在那裡輸入這個位址：{ $address }
       *[other] 如果手機沒有列出這台電腦，請在那裡輸入其中一個位址：{ $address }
    }
dialog-pair-phone-firewall = 如果手機連不上，可能是這部電腦的防火牆擋住了。請允許來自你網路的 TCP 連接埠 { $port }。
