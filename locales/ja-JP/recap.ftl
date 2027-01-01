### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Recap

## The page.

recap-7-days = 7日間
recap-30-days = 30日間
recap-this-year = 今年
recap-all-time = 全期間
recap-this-account = このアカウント
recap-this-computer = このPCの全員
recap-play-story = ストーリーを再生
recap-share-card = カードを共有
recap-error = 再生履歴を読み込めませんでした
recap-history-updating = 再生履歴を更新しています。しばらくしてからもう一度お試しください。
recap-empty = この期間はまだ何も再生されていません
recap-empty-all = まだ何も再生されていません
recap-empty-desc = このコンピューターで聴くほど Recap が埋まっていきます。30秒以上の曲は、半分または4分聴くと1回再生として数えます。
recap-empty-go = 再生する曲を探す

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
       *[other] { $n } 分
    }
recap-led-by = の音楽。中心は { $artist }。
recap-of-music = の音楽。
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = { $song } に { $plays ->
       *[other] { $shown } 回
    } 戻ってきました。
recap-a-day = 1日あたり { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $period ->
        [week] 前の7日間
        [month] 前の30日間
       *[year] 昨年の同じ時期
    }より { $share } 多い
recap-less-than = { $period ->
        [week] 前の7日間
        [month] 前の30日間
       *[year] 昨年の同じ時期
    }より { $share } 少ない
# $times: 2, 3 or 4.
recap-times-as-much = { $period ->
        [week] 前の7日間
        [month] 前の30日間
       *[year] 昨年の同じ時期
    }の約 { $times ->
       *[other] { $times } 倍
    }
recap-same-as = { $period ->
        [week] 前の7日間
        [month] 前の30日間
       *[year] 昨年の同じ時期
    }とほぼ同じ
recap-active-days = { $days ->
       *[other] { $days } 日
    }中 { $active } 日音楽を聴きました
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = 日ごと
recap-by-week = 週ごと
recap-by-month = 月ごと
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = 主に { $name }
recap-nothing = 再生なし
recap-heard-through = 一度もスキップなし
recap-heard-through-note = { $plays } 回以上再生され、毎回最後まで聴かれました
recap-when = 聴く時間帯
recap-peak-hours = ピークの時間帯
recap-biggest-day = 最も聴いた日
recap-longest-streak = 最長連続記録
recap-longest-streak-tip = 何か再生した日が続いた日数。現在：{ $n ->
       *[other] { $n } 日
    }
recap-finish-rate = 最後まで再生
recap-finish-rate-tip = 曲の終わりまで到達した再生
recap-skip-rate = スキップ
recap-skip-rate-tip = 30秒以内に次へ進んだ再生
recap-started-from = 主に再生を始めた場所
recap-monday = 月曜日
recap-tuesday = 火曜日
recap-wednesday = 水曜日
recap-thursday = 木曜日
recap-friday = 金曜日
recap-saturday = 土曜日
recap-sunday = 日曜日
recap-mon = 月
recap-tue = 火
recap-wed = 水
recap-thu = 木
recap-fri = 金
recap-sat = 土
recap-sun = 日
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }、{ $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $n ->
       *[other] { $shown } 曲
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } 分
recap-hours-minutes-short = { $h } 時間 { $m } 分
recap-percent = { $n }%
recap-plays = { $n ->
       *[other] { $shown } 回再生
    }
recap-days = { $n ->
       *[other] { $n } 日
    }
recap-month-1 = 1月
recap-month-2 = 2月
recap-month-3 = 3月
recap-month-4 = 4月
recap-month-5 = 5月
recap-month-6 = 6月
recap-month-7 = 7月
recap-month-8 = 8月
recap-month-9 = 9月
recap-month-10 = 10月
recap-month-11 = 11月
recap-month-12 = 12月
recap-date = { $month }{ $day }日
recap-date-year = { $year }年{ $month }{ $day }日
recap-date-range = { $from } – { $to }
recap-hour-am = 午前{ $h }時
recap-hour-pm = 午後{ $h }時
recap-period-week = 過去7日間
recap-period-month = 過去30日間
recap-period-all = 全期間
recap-source-album = アルバム
recap-source-playlist = プレイリスト
recap-source-artist = アーティスト
recap-source-queue = キュー
recap-source-history = 履歴
recap-source-downloads = ダウンロード
recap-source-uploads = アップロード
recap-source-other = その他

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = 見た目
recap-format-discord = Discord
recap-format-cassette = カセット
recap-format-poster = フェスティバル
recap-format-mosaic = カバーマップ
recap-format-fingerprint = レコード
recap-look-cover = カバーから
recap-look-paper = 温かみのある紙
recap-look-obsidian = 黒曜石モノ
recap-look-emerald = 深いエメラルド
recap-card-hours = { $hours ->
       *[other] { $shown } 時間
    }
recap-card-hours-short = { $hours }時間
recap-card-side-a = A面
recap-card-side-b = B面
recap-card-heard-in = { $time } 聴きました · { $period }
recap-card-blank-tape = このテープにはまだ何もありません
recap-top-artists = トップアーティスト
recap-top-songs = トップソング
recap-card-led-by = 中心は { $artist }
recap-card-record = 曜日ごとに溝が1本。聴いた分だけ太くなります
recap-card-loudest = 最も盛り上がるのは { $hour }
recap-hours-unit = { $n ->
       *[other] 時間
    }
recap-minutes-unit = { $n ->
       *[other] 分
    }
recap-card-heard-to-end = の再生が最後まで聴かれました

## The story.

recap-slide-time = あなたの時間
recap-slide-artist = あなたのNo.1アーティスト
recap-slide-rhythm = あなたのリズム
recap-slide-top = あなたのトップ5
recap-story-time-kicker = { $period ->
        [week] 過去7日間に聴いたのは
        [month] 過去30日間に聴いたのは
        [year] { $year }年に聴いたのは
       *[all] これまでに聴いたのは
    }
recap-story-hours-and-minutes = { $h ->
       *[other] 時間
    } { $m ->
       *[other] { $m } 分
    }
recap-story-time-line = 1日あたり { $daily }、{ $days ->
       *[other] { $days } 日
    }中 { $active } 日音楽を聴きました。
recap-story-no-artist = まだ目立ったアーティストはいません。聴き続けてください。
recap-story-artist-share = { $period ->
        [week] 過去7日間
        [month] 過去30日間
        [year] { $year }年
       *[all] これまで
    }に聴いた全体の { $share } です。
recap-story-top-song = 主に { $title }：{ $plays ->
       *[other] { $plays } 回再生
    }
recap-story-stride = 最も盛り上がるのは
recap-story-no-rhythm = もう少し聴くと、あなたのリズムが見えてきます。
recap-story-late = 深夜、午後10時から午前4時
recap-story-daytime = 日中、午前8時から午後6時
recap-story-in-full = { $period ->
        [week] 過去7日間のすべて
        [month] 過去30日間のすべて
        [year] { $year }年のすべて
       *[all] あなたのリスニングのすべて
    }
recap-story-with-2 = 中心は { $a } と { $b }。
recap-story-with-3 = 中心は { $a }、{ $b }、{ $c }。
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = 前のスライド
recap-story-next = 次のスライド
recap-story-close = 閉じる
recap-save-slide = スライドをPNGで保存

## Saving pictures.

recap-copy-png = PNGをコピー
recap-save-png = PNGを保存
recap-save-as = 名前を付けて保存…
recap-save-note = PNGを保存すると、ピクチャフォルダーに入ります。
recap-saving = 保存中…
recap-making = 画像を作成中…
recap-copied = 画像をコピーしました
recap-saved = { $name } を保存しました
recap-save-failed = 画像を保存できませんでした：{ $error }
recap-no-pictures-folder = ピクチャフォルダーがありません
