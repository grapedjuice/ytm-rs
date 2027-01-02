### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }。残り時間を表示
player-time-show-length = { $time }。曲の長さを表示
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }、露骨な表現を含む曲
player-live = ライブ
# Shown in place of the song length or progress bar while an artist live station is playing.
player-station = ステーション

# From the interface-wide catalog (#228).
player-full-screen = 全画面表示
player-exit-full-screen = 全画面表示を終了
player-pip = ピクチャーインピクチャー
player-with-shortcut = { $action }（{ $key }）
player-fit-video = 画面内に収める
player-fill-video = 画面いっぱいに表示
player-comments = コメント
# The player bar heart's tooltip: how many people like the song on YouTube, "Likes · 69.7K". { $shown } is the count written short.
player-likes = 高評価 · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = 最も繰り返し再生された部分
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = 最も繰り返し再生された部分 · { $time }
player-related = 関連コンテンツ
player-loading-related = 関連コンテンツを読み込み中…
player-no-related = この曲に関連するコンテンツはありません
player-related-load-failed = 関連コンテンツを読み込めませんでした
player-no-lyrics = この曲の歌詞はありません
player-video-lyrics = 歌詞は音源に合わせて同期されています。「曲」に切り替えてください。
player-loading-lyrics = 歌詞を読み込み中…
player-resume-autoscroll = 自動スクロールを再開
player-lyrics-unsynced = この歌詞は同期されていません
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = この行をコピー
player-copy-lyrics = 歌詞をコピー
player-lyric-line-copied = 歌詞の行をコピーしました
player-lyrics-copied = 歌詞をコピーしました
player-sync-syllable = 音節同期
player-sync-word = 単語同期
player-sync-line = 行同期
player-sync-none = 同期なし
player-lyrics-source = 歌詞の配信元
player-only-lyrics-source = 歌詞の配信元 · 1 件のみ見つかりました
player-lyrics-source-name = 歌詞の配信元：{ $name }
player-lyrics-original-retimed = 原曲に合わせて同期調整済み
player-lyrics-from-unison = Unison の歌詞
player-lyrics-submitted-by = 提供：{ $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = 作詞：{ $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = 作詞：{ $names }、{ $last }
player-timing = タイミング
player-lyrics-later = 歌詞を遅らせる（+0.1 秒）
player-lyrics-earlier = 歌詞を早める（−0.1 秒）
player-timing-reset = この曲の歌詞の同期タイミングです。ダブルクリックでリセットできます。
player-translation-language = 翻訳 · { $language }
player-nothing-playing = 再生中の曲はありません
player-full-window = 通常ウィンドウ
player-more = もっと見る
player-less = 折りたたむ
player-volume-level = 音量 { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones =
    { $count ->
       *[other] { $pitch } 半音
    }
player-reverb-amount = リバーブ { $percent }%
player-bass-amount = 低音 +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = この曲用に保存済み
player-remember-song = この曲用に記憶する
player-playing-playlist = プレイリストから再生中
player-playing-album = アルバムから再生中
player-playing-artist = アーティストから再生中
player-playing-podcast = ポッドキャストから再生中
player-playing-library = ライブラリから再生中
player-playing-search = 検索から再生中
player-playing-radio = ラジオから再生中
player-playing-from = 再生元
player-reshuffle = シャッフルし直す
player-shuffle-on = シャッフルをオン
player-shuffle-off = シャッフルをオフ
player-repeat-off = リピートをオフ
player-repeat-all = すべてリピート
player-repeat-one = この曲をリピート
player-hide-queue = 再生キューを非表示
player-show-queue = 再生キューを表示
player-play-item = { $title } を再生
player-pause-item = { $title } を一時停止
player-next-song = 次の曲
player-previous-song = 前の曲
player-added-by = 追加した人：{ $name }
player-play-next = 次に再生
player-start-radio = ラジオを開始
player-go-to-album = アルバムへ移動
player-go-to-artist = アーティストへ移動
player-sleep-timer = スリープタイマー
player-sleep-off = オフ
player-sleep-minutes = { $minutes } 分
player-sleep-song-end = 曲の終了時
player-search-lyrics = 歌詞を検索…
player-reset-lyrics = 歌詞の自動取得に戻す
np-look-theme = カバー
np-look-record = レコード
np-look-poster = ポスター
np-look-words = 歌詞のみ
np-look-previous = 前の表示スタイル
np-look-next = 次の表示スタイル

# Sing: turns the singer down so you can sing along
sing = Sing
sing-tip = ボーカルの音量を下げて、曲に合わせて歌う
sing-unavailable = ポッドキャスト、ライブ配信、再生時間が不明な曲では Sing を利用できません
sing-intro = Sing は、どんな曲でもボーカルの音量を下げて一緒に歌える機能です。
sing-download = 初回のみ { $size } のダウンロードが必要です。
sing-local = 処理はこのパソコン上で行われ、データは外部に送信されません。
sing-off-idle = オフの間は処理を行いません。
sing-install = ダウンロード
sing-downloading = ダウンロード中：{ $done } / { $total }
sing-cancel = キャンセル
sing-install-failed = ダウンロードに失敗しました：{ $error }
sing-damaged = Sing の一部のファイルが破損しています。再ダウンロードして修復してください。
sing-turn-on = オンにする
sing-turn-off = オフにする
sing-reset = リセット
sing-vocals = ボーカル
sing-preparing = ボーカルを分離中…
sing-full = ボーカル音量は元のまま（処理なし）
sing-failed = Sing が停止しました：{ $error }
sing-on-cpu = グラフィックカードで Sing を実行できなかったため、CPU で実行しています。処理が遅くなり、メモリの使用量も増えます。
sing-try-gpu = グラフィックカードでもう一度試す
sing-out-of-step = 分離したボーカルのタイミングが曲と合わなかったため、元の音源を再生します。
sing-jam = この効果は自分にのみ適用され、一緒に聴いている他の参加者には影響しません。
sing-model = 除去するボーカル
sing-model-all = すべてのボーカル
sing-model-lead = メインボーカルのみ
sing-model-all-desc = コーラスを含むすべての歌声を除去します。
sing-model-lead-desc = コーラスやハモリを残します。重ね録りされたメインボーカルが残る場合があります。
