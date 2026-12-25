### Status messages and notifications.

status-link-copied = リンクをコピーしました
status-starting-playback = 再生を開始しています…
status-playing-next = 次に再生します
status-added-queue = 再生キューに追加しました
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = 音楽を再生中
status-removed-queue = 再生キューから削除しました
status-cleared-queue = 再生キューをクリアしました
status-removed-playlist = プレイリストから削除しました
status-not-added-duplicates =
    { $count ->
        [one] すでに「{ $title }」に入っているため、追加しませんでした
       *[other] 一部の曲がすでに「{ $title }」に入っているため、追加しませんでした
    }
status-playlist-deleted = プレイリストを削除しました
status-added-liked = 高く評価した曲に追加しました
status-sign-in-like = 高評価を付けるにはログインしてください
status-sign-in-rate = 曲を評価するにはログインしてください
status-sign-in-edit = プレイリストを編集するにはログインしてください
status-sign-in-create = プレイリストを作成するにはログインしてください
status-sign-in-save = ライブラリに保存するにはログインしてください
status-sign-in-subscribe = チャンネル登録するにはログインしてください
status-sign-in-upload = 音楽をアップロードするにはログインしてください
status-upload-formats = YouTube Music にアップロードできる形式は MP3、M4A、FLAC、OGG、WMA のみです
status-uploading = { $count } 曲をアップロード中…
status-liking = { $count } 曲に高評価を付けています…
status-downloading = 「{ $title }」をダウンロード中
status-downloaded = 「{ $title }」をダウンロードしました
status-playlist-exported = 「{ $title }」をエクスポートしました
status-export-repeated-page = YouTube Music からこのプレイリストの同じページが2回返されたため、エクスポートできませんでした。しばらくしてからもう一度お試しください。
status-deleted = 「{ $title }」を削除しました
status-playlist-loading = プレイリストを読み込み中です。少し待ってからもう一度お試しください。
status-playlist-reload = YouTube Music からこれらの曲のプレイリスト内の位置を取得できませんでした。プレイリストを更新してもう一度お試しください。
status-song-sound-forgotten =
    { $count ->
        [one] この曲のサウンド設定をリセットしました
       *[other] { $count } 曲のサウンド設定をリセットしました
    }
status-queue-changed = 再生キューが変わったため、元に戻せません
status-video-unavailable = この動画は表示できません
status-upload-deleted = アップロードから削除しました
status-disliked = 低評価を付けました
status-dislike-failed = 低評価を付けられませんでした
status-undisliked = 低評価を取り消しました
status-undislike-failed = 低評価を取り消せませんでした
status-unlike-failed = 高評価を取り消せませんでした
status-explicit-skipped = 露骨な表現を含む曲をスキップしました
status-no-clean-tracks = 露骨な表現を含まない再生可能な曲がありません
status-signed-in = ログインしました
status-signed-out = ログアウトしました
status-switched-channel = { $name } に切り替えました
status-skipped-track = 「{ $title }」をスキップしました：{ $reason }
status-track-failed = 「{ $title }」を再生できません：{ $reason }
status-track-from-device = 別のデバイスから「{ $title }」を引き継ぎました。再生ボタンを押すと続きから聴けます。
status-track-disconnected = 「{ $title }」の再生中に接続が切れました。再生ボタンを押すと再開できます。
