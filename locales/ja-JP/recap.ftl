### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = リキャップ

## The page.

recap-7-days = 7日間
recap-30-days = 30日間
recap-this-year = 今年
recap-all-time = 全期間
recap-this-account = このアカウント
recap-this-computer = この PC の全員
recap-play-story = ストーリーを再生
recap-share-card = カードを共有
recap-error = 再生履歴を読み込めませんでした
recap-empty = この期間にはまだ再生履歴がありません
recap-empty-all = まだ再生履歴がありません
recap-empty-desc = このコンピューターで聴くにつれてリキャップが作成されます。30秒以上の曲を半分または4分間聴くと1回の再生として記録されます。
recap-empty-go = 再生する曲を探す

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
        [one] 1分
       *[other] { $n }分
    }
recap-led-by = の音楽、トップは { $artist }。
recap-of-music = の音楽。
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    { $song } を { $plays ->
        [one] 1回
       *[other] { $shown }回
    } 聴きました。
recap-a-day = 1日あたり { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    { $period ->
        [week] その前の7日間より
        [month] その前の30日間より
       *[year] 去年の同時期より
    } { $share } 増加
recap-less-than =
    { $period ->
        [week] その前の7日間より
        [month] その前の30日間より
       *[year] 去年の同時期より
    } { $share } 減少
# $times: 2, 3 or 4.
recap-times-as-much =
    { $period ->
        [week] その前の7日間の
        [month] その前の30日間の
       *[year] 去年の同時期の
    } 約 { $times ->
        [2] 2倍
       *[other] { $times }倍
    }
recap-same-as =
    { $period ->
        [week] その前の7日間と
        [month] その前の30日間と
       *[year] 去年の同時期と
    } ほぼ同じ
recap-active-days =
    { $days ->
        [one] 1日中
       *[other] { $days }日中
    } { $active }日聴きました
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = 日別
recap-by-week = 週別
recap-by-month = 月別
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = 主に { $name }
recap-nothing = 再生なし
recap-heard-through = スキップなし
recap-heard-through-note = { $plays }回以上再生し、毎回最後まで聴いた曲
recap-when = よく聴く時間帯
recap-peak-hours = ピーク時間帯
recap-biggest-day = 最も多く聴いた日
recap-longest-streak = 最長連続記録
recap-longest-streak-tip =
    毎日1曲以上聴いた連続日数。現在: { $n ->
        [one] 1日
       *[other] { $n }日
    }
recap-finish-rate = 最後まで再生
recap-finish-rate-tip = 曲の最後まで聴いた再生の割合
recap-skip-rate = スキップ
recap-skip-rate-tip = 30秒以内に次の曲へ移った再生の割合
recap-started-from = 主な再生元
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
recap-songs =
    { $n ->
        [one] 1曲
       *[other] { $shown }曲
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m }分
recap-hours-minutes-short = { $h }時間 { $m }分
recap-percent = { $n }%
recap-plays =
    { $n ->
        [one] 1回再生
       *[other] { $shown }回再生
    }
recap-days =
    { $n ->
        [one] 1日
       *[other] { $n }日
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
recap-source-queue = 再生キュー
recap-source-history = 履歴
recap-source-downloads = ダウンロード
recap-source-uploads = アップロード
recap-source-other = その他

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = デザイン
recap-format-discord = Discord
recap-format-cassette = カセット
recap-format-poster = フェスティバル
recap-format-mosaic = カバーマップ
recap-format-fingerprint = レコード
recap-look-cover = カバーから
recap-look-paper = ウォームペーパー
recap-look-obsidian = オブシディアンモノ
recap-look-emerald = ディープエメラルド
recap-card-hours =
    { $hours ->
        [one] 1時間
       *[other] { $shown }時間
    }
recap-card-hours-short = { $hours }時間
recap-card-side-a = A面
recap-card-side-b = B面
recap-card-heard-in = { $time } 再生 · { $period }
recap-card-blank-tape = このテープにはまだ何も入っていません
recap-top-artists = トップアーティスト
recap-top-songs = トップソング
recap-card-led-by = トップは { $artist }
recap-card-record = 曜日ごとの溝。よく聴いた時間帯ほど太くなります
recap-card-loudest = { $hour } がピーク
recap-hours-unit =
    { $n ->
        [one] 時間
       *[other] 時間
    }
recap-minutes-unit =
    { $n ->
        [one] 分
       *[other] 分
    }
recap-card-heard-to-end = を最後まで聴きました

## The story.

recap-slide-time = 再生時間
recap-slide-artist = 1位のアーティスト
recap-slide-rhythm = あなたのリズム
recap-slide-top = トップ5
recap-story-time-kicker =
    { $period ->
        [week] 過去7日間に聴いた時間
        [month] 過去30日間に聴いた時間
        [year] { $year }年に聴いた時間
       *[all] これまでに聴いた時間
    }
recap-story-hours-and-minutes =
    { $h ->
        [one] 時間
       *[other] 時間
    }{ $m ->
        [one] 1分
       *[other] { $m }分
    }
recap-story-time-line =
    1日あたり { $daily }、{ $days ->
        [one] 1日中
       *[other] { $days }日中
    } { $active }日音楽を聴きました。
recap-story-no-artist = まだ際立ったアーティストはいません。もっと聴いてみましょう。
recap-story-artist-share =
    { $period ->
        [week] 過去7日間に
        [month] 過去30日間に
        [year] { $year }年に
       *[all] これまでに
    }聴いた音楽全体の { $share } を占めています。
recap-story-top-song =
    一番聴いた曲: { $title }（{ $plays ->
        [one] 1回
       *[other] { $plays }回
    }）
recap-story-stride = 最もよく聴くのは
recap-story-no-rhythm = もう少し聴くと、あなたのリズムが表示されます。
recap-story-late = 深夜、22:00〜4:00
recap-story-daytime = 日中、8:00〜18:00
recap-story-in-full =
    { $period ->
        [week] 過去7日間のまとめ
        [month] 過去30日間のまとめ
        [year] { $year }年のまとめ
       *[all] これまでのまとめ
    }
recap-story-with-2 = トップは { $a } と { $b }。
recap-story-with-3 = トップは { $a }、{ $b }、{ $c }。
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = 前のスライド
recap-story-next = 次のスライド
recap-story-close = 閉じる
recap-save-slide = スライドを PNG として保存

## Saving pictures.

recap-copy-png = PNG をコピー
recap-save-png = PNG を保存
recap-save-as = 名前を付けて保存…
recap-save-note = 「PNG を保存」を使うと、ピクチャフォルダーに画像が保存されます。
recap-saving = 保存中…
recap-making = 画像を作成中…
recap-copied = 画像をコピーしました
recap-saved = { $name } を保存しました
recap-save-failed = 画像を保存できませんでした: { $error }
recap-no-pictures-folder = ピクチャフォルダーが見つかりません
