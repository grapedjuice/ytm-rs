### The short notices at the bottom of the window.

# After unliking several songs at once; Undo sits beside it.
likes-removed = 高評価を { $count } 件取り消しました

# An AirPlay or Chromecast speaker picked as the output device wouldn't play; the music
# stays on this computer. { $reason } is one of the airplay- or cast- lines below,
# starting in lower case.
airplay-couldnt-play = { $name } で再生できませんでした：{ $reason }
airplay-unreachable = 接続できませんでした
airplay-busy = 別のデバイスからの再生に使用されています
airplay-needs-pairing = パスワードまたはペアリングが必要ですが、まだ対応していません
airplay-pairing-refused = ペアリングできませんでした（Apple TV では「設定 › AirPlayとHomeKit › アクセスを許可」で同じネットワーク上のすべての人を許可してください）
airplay-no-clock = クロック信号を受信できませんでした（ファイアウォールが UDP ポート 319 と 320 をブロックしている可能性があります）
airplay-clock-ports = クロック信号に使用する UDP ポート 319 と 320 を別のアプリ（別の AirPlay アプリや PTP サービス）が使用しています
# "sysctl …" and "CAP_NET_BIND_SERVICE" are a command and a Linux name: keep them as they are.
airplay-clock-ports-linux = クロック信号に使用する UDP ポート 319 と 320 は Linux では root 用に予約されているか、別のアプリが使用しています（"sudo sysctl net.ipv4.ip_unprivileged_port_start=319" で許可するか、アプリに CAP_NET_BIND_SERVICE を付与してください）
airplay-failed = エラーが発生しました
# The AirPlay speaker playing hung up (turned off, or another device took it over).
airplay-lost = AirPlay スピーカーとの接続が切れました
# Why a Chromecast (Google Cast) speaker wouldn't play, as the airplay- lines above.
cast-refused = 再生を開始できません（ステレオペアやグループに属している場合は、そちらを選択してください）
cast-unreachable = このパソコンに接続できませんでした（ファイアウォールがブロックしている可能性があります）
# The Chromecast speaker playing hung up (turned off, or another device took it over).
cast-lost = Chromecast スピーカーとの接続が切れました
dlna-refused = このコンピューターからの再生を拒否しました（画面に確認が表示された場合はそちらで許可してください）
dlna-lost = DLNA スピーカーの再生が停止しました

## Recognize song: the card by the player bar while it listens to what the computer
## plays, and with what Shazam heard.

# The card's window title. Experimental: it uses an unofficial Shazam service.
recognize-overline = 曲を認識 · 試験機能
# The command: in the tray menu, the shortcuts, the palette, and on the search box.
recognize-song = 曲を認識
recognize-experimental = 試験機能
recognize-waiting = 音声を待っています…
recognize-waiting-line = 別のアプリで曲を再生してください
recognize-listening = 音声を取得中…
recognize-listening-line = 音声を検出しました。再生を続けてください
recognize-identifying = 曲を識別中…
recognize-identifying-line = Shazam に問い合わせています
recognize-no-match = 曲が見つかりませんでした
recognize-no-match-line = Shazam で一致する曲が見つかりませんでした
recognize-failed = 曲を認識できませんでした
recognize-unsupported = このパソコンでは再生中の音声を取得できません
recognize-headset-output = ヘッドセットからの音声は取得できません。音声出力をスピーカーに切り替えて、もう一度お試しください。
recognize-no-device = 音声を取得できる出力デバイスがありません
recognize-nothing-playing = 何も再生していません
recognize-device-changed = 音声出力先が変更されました。もう一度お試しください。
recognize-offline = Shazam に接続できませんでした。接続を確認してください。
recognize-no-answer = Shazam が応答しませんでした。しばらくしてからもう一度試してください。
recognize-rate-limited = Shazam へのリクエストが制限されています。{ $secs } 秒後にもう一度お試しください。
# Buttons on the card.
recognize-playing = 再生中
recognize-play = 再生
recognize-playlist = プレイリストに追加
recognize-cancel = キャンセル
recognize-dismiss = 閉じる
toast-lyrics-saved = 歌詞を保存しました
toast-lyrics-reset-failed = 歌詞の自動取得に戻せませんでした
toast-sing-on-cpu = グラフィックカードで Sing を実行できませんでした。CPU に切り替えたため、処理が遅くなります。
