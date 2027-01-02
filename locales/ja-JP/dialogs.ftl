### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = キャッシュを削除しますか？
dialog-cache-freed-size = 空き容量が { $size } 増えます。
dialog-clear-history-title = 再生履歴を消去しますか？
dialog-clear-history-body = このパソコンに記録された再生は、すべてのアカウント分が削除されます。この操作は取り消せません。
dialog-clear-recognized-title = 認識した曲を消去しますか？
dialog-clear-recognized-body = 認識した曲のリストがこのコンピューターから削除されます。この操作は元に戻せません。
dialog-clear-recognized = 認識した曲を消去
dialog-cache-frees-space = 空き容量が増えます。
dialog-delete-playlist-title = プレイリストを削除しますか？
dialog-delete-playlist = プレイリストを削除
dialog-delete-upload-title = アップロードした曲を削除しますか？
dialog-delete-upload = アップロードした曲を削除
# Before each of the listener's own audio sources is added.
dialog-add-source-title = この音源の取得元を追加しますか？
dialog-add-source = 取得元を追加
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = このテーマをインストールしますか？
dialog-theme-link-body = Aeri がテーマギャラリーからテーマ { $id } をダウンロードし、それに切り替えます。
# { $name }: the installed theme's name.
dialog-theme-link-replace = 同じ ID のインストール済みテーマ { $name } を置き換えます。
dialog-theme-link-install = テーマをインストール
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = テーマを切り替えますか？
dialog-theme-switch-body = 内蔵テーマ { $name } に切り替えますか？
dialog-theme-switch = 切り替える
dialog-theme-update-title = { $name } を更新しますか？
dialog-theme-update-body = このテーマの新しいバージョンがあります。設定はそのまま維持されます。
dialog-theme-update-changelog = 新機能: { $text }
dialog-theme-updates-title = テーマの更新
dialog-theme-update = 更新
dialog-theme-update-all = すべて更新
dialog-theme-updates-later = 今はしない
dialog-theme-updating = 更新中…
dialog-theme-updated = 更新済み
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name }（{ $host }）には、再生する曲と再生待ちの曲の曲名・アーティスト名が送信されます。「追加した取得元からダウンロード」をオンにすると、ダウンロードする曲の情報も送信されます。また、接続元の IP アドレス（プロキシを使用している場合はその IP アドレス）も取得元に伝わります。Aeri は取得元の提供や検証を行っていません。信頼でき、利用する権利のある取得元のみを追加してください。
dialog-name = 名前
dialog-my-playlist = マイプレイリスト
dialog-search-playlists = プレイリストを検索
dialog-private-desc = 非公開 · 自分だけが閲覧できます
dialog-playlist-name = プレイリスト名
dialog-description = 説明
dialog-optional-description = 説明を追加（任意）
dialog-visibility = 公開設定
dialog-private = 非公開
dialog-unlisted = 限定公開
dialog-public = 公開
dialog-visibility-prompt = 現在の設定を維持します。公開範囲を変更する場合は選択してください。
dialog-turn-off = オフにする
dialog-stop-collaboration = 共同編集をオフにしますか？
dialog-stop-collaboration-desc = 共同編集者はプレイリストから削除されますが、共同編集者が追加した曲は残ります。
dialog-collaboration-allow = 共同編集者が曲を追加できます。
dialog-collaboration-allow-private = 共同編集者が曲を追加できるようになります。この非公開プレイリストは限定公開に変更されます。
dialog-new-collaborators = 新しい共同編集者を許可
dialog-new-collaborators-desc = オフにすると、招待リンクからの新規参加を停止します。
dialog-copy-invite = 招待リンクをコピー
dialog-invite-copied = 招待リンクをコピーしました。リンクを開いた人は曲を追加できます。
dialog-invite-instructions = 招待したい人にリンクを送ってください。YouTube Music から参加できます。
dialog-invites-off = 新しい共同編集者は参加できません。招待リンクを使うには「新しい共同編集者を許可」をオンにしてください。
dialog-collaborators = 共同編集者
dialog-no-collaborators = まだ誰も参加していません。
dialog-no-credits = YouTube Music にこのコンテンツのクレジットはありません。クレジットは曲にのみ対応しており、動画には表示されません。
dialog-credits-failed = クレジットを読み込めませんでした。
dialog-delete-playlist-body = 「{ $title }」を YouTube Music のライブラリから削除します。この操作は元に戻せません。
dialog-delete-upload-body = YouTube Music にアップロードした「{ $title }」を削除します。この操作は元に戻せません。
dialog-download-count = ダウンロード（{ $count } 件）
dialog-edit-playlist = プレイリストを編集
dialog-picture = 画像
dialog-change-picture = 画像を変更
dialog-remove-picture = 削除
dialog-download-body = ダウンロードする残りの曲数：{ $count } 曲。再生中の曲から順にバックグラウンドでダウンロードします。
dialog-download-collection-body = 「{ $title }」でダウンロードする残りの曲数：{ $count } 曲。再生中の曲から順にバックグラウンドでダウンロードします。
dialog-add-duplicates-title = すでにプレイリストに入っています
dialog-add-duplicates-some = 一部の曲はすでに「{ $title }」に入っています。それでも追加しますか？
dialog-add-duplicates-body =
    { $count ->
        [one] 「{ $songs }」はすでに「{ $title }」に入っています。それでも追加しますか？
       *[other] { $more ->
            [0] 次の { $count } 曲はすでに「{ $title }」に入っています：{ $songs }。それでも追加しますか？
           *[other] 次の { $count } 曲はすでに「{ $title }」に入っています：{ $songs }、ほか { $more } 曲。それでも追加しますか？
        }
    }
dialog-add-anyway = それでも追加
dialog-skip-duplicates = 重複をスキップ
dialog-lyrics-title = 歌詞を検索
dialog-lyrics-field-title = 曲名
dialog-lyrics-hint-title = 曲名
dialog-lyrics-field-artist = アーティスト
dialog-lyrics-hint-artist = アーティスト名
dialog-lyrics-field-album = アルバム
dialog-lyrics-hint-album = 任意
dialog-lyrics-field-duration = 再生時間
dialog-lyrics-hint-duration = 例：3:45
dialog-lyrics-search = 検索
dialog-lyrics-import = ファイルをインポート…
dialog-lyrics-searching = 検索中…
dialog-lyrics-no-results = 歌詞が見つかりませんでした。曲名やアーティスト名を変更するか、ファイルをインポートしてください。
dialog-lyrics-import-empty = このファイルには利用できる歌詞が含まれていません。
dialog-lyrics-import-failed = ファイルを読み込めませんでした：{ $error }
dialog-lyrics-import-too-large = 歌詞ファイルのサイズが上限（{ $limit } MB）を超えています。
dialog-lyrics-import-not-utf8 = このファイルは UTF-8 または UTF-16 のテキストではないため、歌詞として読み込めません。
dialog-lyrics-search-failed = 歌詞の配信サービスに接続できませんでした。接続を確認してもう一度お試しください。
dialog-lyrics-file-filter = 歌詞
lyrics-source-local-file = ローカルファイル
dialog-lyrics-lines =
    { $count ->
        [one] { $count } 行
       *[other] { $count } 行
    }

dialog-export-playlist = プレイリストをエクスポート
dialog-export-csv = CSV 形式で保存…
dialog-export-json = JSON 形式で保存…
dialog-export-extension = この形式では拡張子 .{ $extension } を使用してください。
dialog-move-downloads-title = ytm-rs は Aeri になりました
dialog-move-downloads-body = ダウンロードした音楽は以前のフォルダーにあります。新しいフォルダーに移動しますか？
dialog-move-downloads-from = 以前のフォルダー
dialog-move-downloads-to = 新しいフォルダー
dialog-move-downloads = Aeri に移動
dialog-move-downloads-keep = 以前のフォルダーを使う
dialog-move-downloads-moving = 音楽を移動しています…
dialog-pair-phone-title = スマホとペアリング
dialog-pair-phone-body = スマホで設定 › コンピューターを開いて、このコードを入力してください。2分間有効です。
dialog-pair-phone-left = 残り { $time }
dialog-pair-phone-out = コードの有効期限が切れました。
dialog-pair-phone-new = 新しいコード
dialog-pair-phone-address = { $count ->
       *[other] スマホにこのコンピューターが表示されない場合は、スマホでこのアドレスを入力してください：{ $address }
    }
dialog-pair-phone-firewall = スマートフォンが接続できない場合、このコンピューターのファイアウォールでブロックされている可能性があります。ネットワークからの TCP ポート { $port } を許可してください。
