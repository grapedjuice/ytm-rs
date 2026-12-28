### App interface.

status-upload-complete = アップロード完了（{ $count } 件）。YouTube Music での処理に 1 分ほどかかる場合があります。
status-upload-failed = アップロードできませんでした：{ $details }
status-upload-partial = アップロード済み：{ $count } 件。失敗：{ $details }
status-upload-duplicate = { $name }（すでにアップロード済み）
status-waiting-transfer = 移行処理が高く評価した曲への追加を終えるまで待機中…
status-liking-progress = 高評価を追加中：{ $total } 曲中 { $done } 曲…
status-unliking-progress = 高評価を取り消し中：{ $total } 曲中 { $done } 曲…
status-playlist-created = プレイリストを作成しました
status-new-playlist-tracks = 新しいプレイリストに { $count } 曲を追加しました
status-playlist-added = プレイリストに追加しました
status-added-playlists =
    { $count ->
        [one] プレイリストに追加しました
       *[other] { $count } 件のプレイリストに追加しました
    }
status-removed-playlists =
    { $count ->
        [one] プレイリストから削除しました
       *[other] { $count } 件のプレイリストから削除しました
    }
status-saved-to = { $playlist } に保存しました
status-playlist-updated = プレイリストを更新しました
status-playlists-updated = プレイリストを更新しました
status-picture-unreadable = 画像を読み込めませんでした。JPEG、PNG、WebP のいずれかをお試しください。
status-playlist-sorted = プレイリストを並べ替えました
status-playlist-sort-failed = プレイリストを並べ替えられませんでした
status-playlist-move-failed = YouTube Music が曲の移動を受け付けませんでした
status-library-saved = ライブラリに保存しました
status-library-removed = ライブラリから削除しました
status-speed-dial-pinned = 「もう一度聴く」にピン留めしました
status-speed-dial-unpinned = 「もう一度聴く」のピン留めを解除しました
status-not-interested = ホームから削除しました

status-artist-hidden = { $name } を非表示にしました。設定 › コンテンツとレーティングから元に戻せます。
status-hidden-from-sidebar = サイドバーから非表示にしました。再表示するには「ライブラリ › プレイリスト」の該当プレイリストのメニューを使用してください。
status-unsubscribed = 登録を解除しました
status-subscribe-failed = 登録できませんでした
status-unsubscribe-failed = 登録を解除できませんでした
status-like-success = { $count } 曲に高評価を付けました
status-like-refused = YouTube Music が変更を受け付けませんでした。しばらくしてからもう一度お試しください。
status-refused-count = YouTube Music が拒否した曲：{ $count } 件
status-removed-liked = 高く評価した曲から削除しました
status-download-batch = { $count } 曲をダウンロード中
status-download-collection = 「{ $title }」から { $count } 曲をダウンロード中
status-download-stopped = ダウンロードを停止しました{ $name }。保存済み：{ $songs }
status-download-already = ダウンロード済みです
status-download-name-already = 「{ $title }」はダウンロード済みです
status-download-done = ダウンロード済み{ $name }：{ $songs }
status-download-already-count = { $count } 件はダウンロード済み
status-download-fail-count = { $count } 件をダウンロードできませんでした（{ $details }）
status-play-premium = 「{ $title }」の再生には YouTube Music Premium が必要です
status-play-sign-in = 「{ $title }」を再生するにはログインしてください
status-age-restricted = 年齢制限があります
status-upload-premium = アップロードした曲の再生には、このアプリでは当面 YouTube Music Premium が必要です
status-songs = { $count } 曲
status-episodes = { $count } エピソード
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } 回再生
   *[other] { $shown } 回再生
}
status-subscribers = { $count ->
    [one] 登録者数 { $shown } 人
   *[other] 登録者数 { $shown } 人
}
status-monthly-audience = { $count ->
    [one] 月間リスナー数 { $shown } 人
   *[other] 月間リスナー数 { $shown } 人
}
status-download-quoted-title = 「{ $title }」
discord-view-artist = アーティストへ移動
discord-view-album = アルバムへ移動
status-kept-downloaded = ダウンロードの維持をオンにしました。このプレイリストに追加された曲も自動でダウンロードします
status-not-kept-downloaded = ダウンロードの維持をオフにしました。すでにダウンロードした曲はそのまま残ります
status-kept-cleaned-up = { $count ->
    [one] ダウンロードの維持を設定したプレイリストから外れた曲を1曲削除しました
   *[other] ダウンロードの維持を設定したプレイリストから外れた曲を { $count } 曲削除しました
}
status-resumed-at = 前回の続き（{ $time }）から再生します
status-settings-exported = 設定をエクスポートしました
status-settings-export-failed = 設定をエクスポートできませんでした：{ $error }
status-settings-imported = 設定をインポートしました。再起動中…
status-settings-not-a-settings-file = このアプリの設定ファイルではないか、ファイルが破損しています。設定は変更されていません。
status-settings-from-newer-app = より新しいバージョンのアプリの設定ファイルです。先にアプリを更新してください。設定は変更されていません。
status-settings-file-empty = 設定ファイルに設定が含まれていません。設定は変更されていません。
status-settings-file-unreadable = ファイルを読み込めませんでした。設定は変更されていません。
status-settings-bad-value = 設定ファイル内の「{ $setting }」に、このアプリで使用できない値が含まれています。設定は変更されていません。
status-downloads-moved = 音楽を Aeri フォルダーに移動しました
status-downloads-moved-but = { $count } 個のファイルは移動できず、以前のフォルダーに残っています
status-downloads-not-moved = 音楽を移動できませんでした。以前のフォルダーに残っています。
