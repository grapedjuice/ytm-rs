### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Nhìn lại

## The page.

recap-7-days = 7 ngày
recap-30-days = 30 ngày
recap-this-year = Năm nay
recap-all-time = Mọi thời điểm
recap-this-account = Tài khoản này
recap-this-computer = Mọi người trên PC này
recap-play-story = Phát câu chuyện
recap-share-card = Chia sẻ thẻ
recap-error = Không thể đọc lịch sử nghe nhạc
recap-history-updating = Lịch sử nghe đang được cập nhật. Hãy thử lại sau giây lát.
recap-empty = Chưa phát bài nào trong khoảng thời gian này
recap-empty-all = Chưa phát bài nào
recap-empty-desc = Bản nhìn lại của bạn sẽ tự cập nhật khi bạn nghe nhạc trên máy tính này. Một bài hát dài từ 30 giây trở lên được tính là một lượt phát khi bạn nghe được một nửa hoặc đủ 4 phút.
recap-empty-go = Tìm gì đó để nghe

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
       *[other] { $n } phút
    }
recap-led-by = nghe nhạc, dẫn đầu bởi { $artist }.
recap-of-music = nghe nhạc.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    Bạn đã nghe lại { $song } { $plays ->
       *[other] { $shown } lần
    }.
recap-a-day = { $time } mỗi ngày
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    nhiều hơn { $share } so với { $period ->
        [week] 7 ngày trước đó
        [month] 30 ngày trước đó
       *[year] cùng kỳ năm ngoái
    }
recap-less-than =
    ít hơn { $share } so với { $period ->
        [week] 7 ngày trước đó
        [month] 30 ngày trước đó
       *[year] cùng kỳ năm ngoái
    }
# $times: 2, 3 or 4.
recap-times-as-much =
    khoảng gấp { $times ->
        [2] đôi
       *[other] { $times } lần
    } so với { $period ->
        [week] 7 ngày trước đó
        [month] 30 ngày trước đó
       *[year] cùng kỳ năm ngoái
    }
recap-same-as =
    gần tương đương với { $period ->
        [week] 7 ngày trước đó
        [month] 30 ngày trước đó
       *[year] cùng kỳ năm ngoái
    }
recap-active-days =
    nghe nhạc trong { $active } trên { $days ->
       *[other] { $days } ngày
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Theo ngày
recap-by-week = Theo tuần
recap-by-month = Theo tháng
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Chủ yếu là { $name }
recap-nothing = Không phát bài nào
recap-heard-through = Chưa từng bỏ qua
recap-heard-through-note = Đã phát từ { $plays } lần trở lên và lần nào cũng nghe hết bài
recap-when = Thời điểm bạn nghe
recap-peak-hours = Giờ cao điểm
recap-biggest-day = Ngày nghe nhiều nhất
recap-longest-streak = Chuỗi dài nhất
recap-longest-streak-tip =
    Số ngày liên tiếp có nghe nhạc. Hiện tại: { $n ->
       *[other] { $n } ngày
    }
recap-finish-rate = Nghe hết bài
recap-finish-rate-tip = Các lượt phát đã nghe tới cuối bài
recap-skip-rate = Đã bỏ qua
recap-skip-rate-tip = Các lượt phát bạn chuyển bài trong vòng 30 giây
recap-started-from = Thường bắt đầu từ
recap-monday = Thứ Hai
recap-tuesday = Thứ Ba
recap-wednesday = Thứ Tư
recap-thursday = Thứ Năm
recap-friday = Thứ Sáu
recap-saturday = Thứ Bảy
recap-sunday = Chủ Nhật
recap-mon = T2
recap-tue = T3
recap-wed = T4
recap-thu = T5
recap-fri = T6
recap-sat = T7
recap-sun = CN
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
       *[other] { $shown } bài hát
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } phút
recap-hours-minutes-short = { $h } giờ { $m } phút
recap-percent = { $n }%
recap-plays =
    { $n ->
       *[other] { $shown } lượt phát
    }
recap-days =
    { $n ->
       *[other] { $n } ngày
    }
recap-month-1 = Th1
recap-month-2 = Th2
recap-month-3 = Th3
recap-month-4 = Th4
recap-month-5 = Th5
recap-month-6 = Th6
recap-month-7 = Th7
recap-month-8 = Th8
recap-month-9 = Th9
recap-month-10 = Th10
recap-month-11 = Th11
recap-month-12 = Th12
recap-date = { $day } { $month }
recap-date-year = { $day } { $month }, { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h } SA
recap-hour-pm = { $h } CH
recap-period-week = 7 ngày qua
recap-period-month = 30 ngày qua
recap-period-all = Mọi thời điểm
recap-source-album = Album
recap-source-playlist = Danh sách phát
recap-source-artist = Nghệ sĩ
recap-source-queue = Hàng đợi
recap-source-history = Lịch sử
recap-source-downloads = Tải xuống
recap-source-uploads = Tải lên
recap-source-other = Nơi khác

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Giao diện
recap-format-discord = Discord
recap-format-cassette = Băng cassette
recap-format-poster = Lễ hội âm nhạc
recap-format-mosaic = Bản đồ ảnh bìa
recap-format-fingerprint = Đĩa than
recap-look-cover = Từ ảnh bìa
recap-look-paper = Giấy ấm
recap-look-obsidian = Đơn sắc hắc diện
recap-look-emerald = Ngọc lục bảo đậm
recap-card-hours =
    { $hours ->
       *[other] { $shown } giờ
    }
recap-card-hours-short = { $hours } giờ
recap-card-side-a = Mặt A
recap-card-side-b = Mặt B
recap-card-heard-in = Đã nghe { $time } · { $period }
recap-card-blank-tape = Chưa có gì trên cuộn băng này
recap-top-artists = Nghệ sĩ hàng đầu
recap-top-songs = Bài hát hàng đầu
recap-card-led-by = dẫn đầu bởi { $artist }
recap-card-record = Mỗi ngày trong tuần một rãnh đĩa, càng dày nơi bạn nghe nhiều
recap-card-loudest = Sôi động nhất lúc { $hour }
recap-hours-unit =
    { $n ->
       *[other] giờ
    }
recap-minutes-unit =
    { $n ->
       *[other] phút
    }
recap-card-heard-to-end = lượt phát được nghe tới cuối

## The story.

recap-slide-time = Thời gian của bạn
recap-slide-artist = Nghệ sĩ số 1 của bạn
recap-slide-rhythm = Nhịp điệu của bạn
recap-slide-top = Top 5 của bạn
recap-story-time-kicker =
    { $period ->
        [week] Trong 7 ngày qua bạn đã nghe
        [month] Trong 30 ngày qua bạn đã nghe
        [year] Trong năm { $year } bạn đã nghe
       *[all] Cho đến nay bạn đã nghe
    }
recap-story-hours-and-minutes =
    { $h ->
       *[other] giờ
    } và { $m ->
       *[other] { $m } phút
    }
recap-story-time-line =
    Tức là { $daily } mỗi ngày, có nhạc trong { $active } trên { $days ->
       *[other] { $days } ngày
    }.
recap-story-no-artist = Chưa có nghệ sĩ nào nổi bật. Hãy tiếp tục nghe nhạc nhé.
recap-story-artist-share =
    Chiếm { $share } trong tất cả những gì bạn nghe { $period ->
        [week] trong 7 ngày qua
        [month] trong 30 ngày qua
        [year] trong năm { $year }
       *[all] cho đến nay
    }.
recap-story-top-song =
    Nghe nhiều nhất là { $title }: { $plays ->
       *[other] { $plays } lượt phát
    }
recap-story-stride = Bạn nghe nhiều nhất vào lúc
recap-story-no-rhythm = Nhịp điệu của bạn sẽ hiện ra khi bạn nghe thêm một chút nữa.
recap-story-late = đêm muộn, 22:00 đến 04:00
recap-story-daytime = ban ngày, 08:00 đến 18:00
recap-story-in-full =
    { $period ->
        [week] Trọn vẹn 7 ngày qua của bạn
        [month] Trọn vẹn 30 ngày qua của bạn
        [year] Trọn vẹn năm { $year } của bạn
       *[all] Trọn vẹn lịch sử nghe nhạc của bạn
    }
recap-story-with-2 = Dẫn đầu bởi { $a } và { $b }.
recap-story-with-3 = Dẫn đầu bởi { $a }, { $b } và { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Trang trước
recap-story-next = Trang tiếp theo
recap-story-close = Đóng
recap-save-slide = Lưu trang dưới dạng PNG

## Saving pictures.

recap-copy-png = Sao chép PNG
recap-save-png = Lưu PNG
recap-save-as = Lưu thành…
recap-save-note = Lưu PNG sẽ đặt hình ảnh vào thư mục Hình ảnh của bạn.
recap-saving = Đang lưu…
recap-making = Đang tạo hình ảnh…
recap-copied = Đã sao chép hình ảnh
recap-saved = Đã lưu { $name }
recap-save-failed = Không thể lưu hình ảnh: { $error }
recap-no-pictures-folder = không có thư mục Hình ảnh
