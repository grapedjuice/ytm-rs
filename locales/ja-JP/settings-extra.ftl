### Options and descriptions used in Settings.

extra-renderer-desc = OpenGL の代わりに { $api }（wgpu）を使用します。メモリ使用量は約3倍になりますが、OpenGL で表示に問題がある場合に有効です。{ $api } を起動できない場合は OpenGL に戻ります。
extra-channel-release-desc = 安定版は日常利用向けです。Nightly ビルドは試験的なもので、不具合が発生する可能性があります。
extra-theme-accessible-name = テーマ：{ $name }
extra-built-in = 組み込み
extra-theme-author = 作者：{ $name }
extra-theme-source = 出典：{ $source }
extra-system-shortcuts = グローバルショートカット
extra-system-shortcuts-desc = ほかのアプリの使用中や、最小化・通知領域への格納中も使えます。
extra-shortcut-failed = ショートカットを保存できませんでした
extra-shortcut-missing = キーを検出できませんでした。別のアプリが使っている可能性があります。別の組み合わせを試してください。
extra-shortcut-hold = ほかのアプリでのキー入力を妨げないよう、{ $keys } も押してください。
extra-shortcut-occupied = すでに「{ $command }」に割り当てられています。
extra-shortcut-press = 新しいショートカットを押してください。
extra-shortcut-wait = キー入力待ち
extra-shortcuts-wayland = Wayland ではバックグラウンドのキー入力を取得できません。デスクトップのメディアキーで Aeri を操作してください。
extra-shortcuts-blocked = OS が Aeri のショートカット登録を許可しませんでした。
extra-unavailable-here = ここでは利用できません
extra-shortcut-app-conflict = 別のアプリが使用している可能性があります
extra-reset = リセット
extra-shortcut-clear = 未設定にする
extra-shortcuts-on = グローバルショートカットを使う
extra-shortcuts-focused = このウィンドウがアクティブなときのみ
extra-shortcuts-focused-desc = 別のアプリがアクティブな場合、キー入力はそのアプリに送られます。ウィンドウの表示・非表示を切り替えるショートカットは引き続き使えます。
themes-installed = インストール済み
themes-remove = 削除
themes-update-available = 更新あり
themes-import = テーマファイルをインポート
themes-community = コミュニティのテーマ
themes-popular = 人気
themes-new = 新着
themes-show-more = もっと見る
themes-all-installed = これらはすべてインストール済みです。
themes-browse = すべてのテーマを見る
themes-downloads =
    { $count ->
        [one] 1 回ダウンロード
       *[other] { $count } 回ダウンロード
    }
themes-by-and-downloads = 作者：{ $name } · { $downloads }
themes-by-and-age = { $name } 作 · { $age }
themes-age-today = 今日
themes-age-yesterday = 昨日
themes-age-days =
    { $count ->
        [one] { $count } 日前
       *[other] { $count } 日前
    }
themes-age-weeks =
    { $count ->
        [one] { $count } 週間前
       *[other] { $count } 週間前
    }
themes-age-months =
    { $count ->
        [one] { $count } か月前
       *[other] { $count } か月前
    }
themes-age-years =
    { $count ->
        [one] { $count } 年前
       *[other] { $count } 年前
    }
themes-link-install = このテーマをインストール
themes-applied = テーマ「{ $name }」を適用しました
themes-installed-toast = 「{ $name }」をインストールしました
themes-updated = { $name } は最新です
themes-updated-several =
    { $count ->
        [one] { $count } 件のテーマが最新です
       *[other] { $count } 件のテーマが最新です
    }
themes-update-failed = { $name } を更新できませんでした。{ $reason }
themes-update-failed-several =
    { $count ->
        [one] { $count } 件のテーマを更新できませんでした。{ $reason }
       *[other] { $count } 件のテーマを更新できませんでした。{ $reason }
    }
themes-removed = 「{ $name }」を削除しました
themes-remove-failed = 「{ $name }」を削除できませんでした
themes-already-included = 「{ $name }」はすでに含まれています
themes-failed-unreachable = テーマサイトに接続できませんでした。接続を確認してもう一度お試しください。
themes-failed-no-site = サイトからのテーマインストールにはまだ対応していません。
themes-failed-not-found = テーマが見つかりませんでした。削除された可能性があります。
themes-failed-newer = このテーマを使用するには、より新しいバージョンの Aeri が必要です。
themes-failed-invalid = 有効なテーマファイルではありません。
themes-failed-save = テーマを保存できませんでした。
