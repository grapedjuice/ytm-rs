### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = สรุปการฟัง

## The page.

recap-7-days = 7 วัน
recap-30-days = 30 วัน
recap-this-year = ปีนี้
recap-all-time = ตลอดเวลา
recap-this-account = บัญชีนี้
recap-this-computer = ทุกคนบนพีซีเครื่องนี้
recap-play-story = เล่นเรื่องราว
recap-share-card = แชร์การ์ด
recap-error = ไม่สามารถอ่านประวัติการฟังได้
recap-history-updating = กำลังอัปเดตประวัติการฟัง โปรดลองอีกครั้งในอีกสักครู่
recap-empty = ยังไม่มีการเล่นเพลงในช่วงเวลานี้
recap-empty-all = ยังไม่มีการเล่นเพลง
recap-empty-desc = สรุปการฟังของคุณจะค่อยๆ เติมเต็มเมื่อคุณฟังเพลงบนคอมพิวเตอร์เครื่องนี้ เพลงที่ยาว 30 วินาทีขึ้นไปจะนับเป็นหนึ่งครั้งเมื่อคุณฟังไปครึ่งเพลงหรือครบ 4 นาที
recap-empty-go = หาเพลงมาฟัง

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes =
    { $n ->
       *[other] { $n } นาที
    }
recap-led-by = ของเสียงเพลง นำโดย { $artist }
recap-of-music = ของเสียงเพลง
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played =
    คุณกลับมาฟัง { $song } { $plays ->
       *[other] { $shown } ครั้ง
    }
recap-a-day = { $time } ต่อวัน
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than =
    มากกว่า{ $period ->
        [week] ช่วง 7 วันก่อนหน้า
        [month] ช่วง 30 วันก่อนหน้า
       *[year] ช่วงเดียวกันของปีที่แล้ว
    } { $share }
recap-less-than =
    น้อยกว่า{ $period ->
        [week] ช่วง 7 วันก่อนหน้า
        [month] ช่วง 30 วันก่อนหน้า
       *[year] ช่วงเดียวกันของปีที่แล้ว
    } { $share }
# $times: 2, 3 or 4.
recap-times-as-much =
    ประมาณ { $times ->
        [2] 2 เท่า
       *[other] { $times } เท่า
    } ของ{ $period ->
        [week] ช่วง 7 วันก่อนหน้า
        [month] ช่วง 30 วันก่อนหน้า
       *[year] ช่วงเดียวกันของปีที่แล้ว
    }
recap-same-as =
    พอๆ กับ{ $period ->
        [week] ช่วง 7 วันก่อนหน้า
        [month] ช่วง 30 วันก่อนหน้า
       *[year] ช่วงเดียวกันของปีที่แล้ว
    }
recap-active-days =
    ฟังเพลงไป { $active } จาก { $days ->
       *[other] { $days } วัน
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = รายวัน
recap-by-week = รายสัปดาห์
recap-by-month = รายเดือน
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = ส่วนใหญ่เป็น { $name }
recap-nothing = ไม่มีการเล่นเพลง
recap-heard-through = ไม่เคยกดข้าม
recap-heard-through-note = เล่น { $plays } ครั้งขึ้นไป และฟังจนจบทุกครั้ง
recap-when = ช่วงเวลาที่คุณฟัง
recap-peak-hours = ช่วงเวลายอดนิยม
recap-biggest-day = วันที่ฟังมากที่สุด
recap-longest-streak = สถิติฟังต่อเนื่องนานที่สุด
recap-longest-streak-tip =
    จำนวนวันติดต่อกันที่มีการเปิดเพลง ปัจจุบัน: { $n ->
       *[other] { $n } วัน
    }
recap-finish-rate = ฟังจนจบเพลง
recap-finish-rate-tip = จำนวนครั้งที่เล่นจนจบเพลง
recap-skip-rate = กดข้าม
recap-skip-rate-tip = จำนวนครั้งที่คุณกดข้ามภายใน 30 วินาที
recap-started-from = เริ่มเล่นบ่อยที่สุดจาก
recap-monday = วันจันทร์
recap-tuesday = วันอังคาร
recap-wednesday = วันพุธ
recap-thursday = วันพฤหัสบดี
recap-friday = วันศุกร์
recap-saturday = วันเสาร์
recap-sunday = วันอาทิตย์
recap-mon = จ.
recap-tue = อ.
recap-wed = พ.
recap-thu = พฤ.
recap-fri = ศ.
recap-sat = ส.
recap-sun = อา.
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs =
    { $n ->
       *[other] { $shown } เพลง
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } นาที
recap-hours-minutes-short = { $h } ชม. { $m } นาที
recap-percent = { $n }%
recap-plays =
    { $n ->
       *[other] { $shown } ครั้ง
    }
recap-days =
    { $n ->
       *[other] { $n } วัน
    }
recap-month-1 = ม.ค.
recap-month-2 = ก.พ.
recap-month-3 = มี.ค.
recap-month-4 = เม.ย.
recap-month-5 = พ.ค.
recap-month-6 = มิ.ย.
recap-month-7 = ก.ค.
recap-month-8 = ส.ค.
recap-month-9 = ก.ย.
recap-month-10 = ต.ค.
recap-month-11 = พ.ย.
recap-month-12 = ธ.ค.
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
        [12] 00:00
        [10] 10:00
        [11] 11:00
       *[other] 0{ $h }:00
    }
recap-hour-pm = { $h ->
        [1] 13:00
        [2] 14:00
        [3] 15:00
        [4] 16:00
        [5] 17:00
        [6] 18:00
        [7] 19:00
        [8] 20:00
        [9] 21:00
        [10] 22:00
        [11] 23:00
       *[other] { $h }:00
    }
recap-period-week = 7 วันที่ผ่านมา
recap-period-month = 30 วันที่ผ่านมา
recap-period-all = ตลอดเวลา
recap-source-album = อัลบั้ม
recap-source-playlist = เพลย์ลิสต์
recap-source-artist = ศิลปิน
recap-source-queue = คิว
recap-source-history = ประวัติ
recap-source-downloads = ดาวน์โหลด
recap-source-uploads = อัปโหลด
recap-source-other = ที่อื่น

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = รูปแบบ
recap-format-discord = Discord
recap-format-cassette = เทปคาสเซ็ต
recap-format-poster = เทศกาลดนตรี
recap-format-mosaic = แผนที่ปกอัลบั้ม
recap-format-fingerprint = แผ่นเสียง
recap-look-cover = จากปกอัลบั้ม
recap-look-paper = กระดาษโทนอุ่น
recap-look-obsidian = ออบซิเดียนโมโน
recap-look-emerald = มรกตเข้ม
recap-card-hours =
    { $hours ->
       *[other] { $shown } ชั่วโมง
    }
recap-card-hours-short = { $hours } ชม.
recap-card-side-a = หน้า A
recap-card-side-b = หน้า B
recap-card-heard-in = ฟังไป { $time } · { $period }
recap-card-blank-tape = ยังไม่มีเพลงในเทปม้วนนี้
recap-top-artists = ศิลปินยอดนิยม
recap-top-songs = เพลงยอดนิยม
recap-card-led-by = นำโดย { $artist }
recap-card-record = หนึ่งร่องเสียงต่อวัน ยิ่งฟังมาก ร่องยิ่งหนา
recap-card-loudest = ฟังบ่อยสุดตอน { $hour }
recap-hours-unit =
    { $n ->
       *[other] ชั่วโมง
    }
recap-minutes-unit =
    { $n ->
       *[other] นาที
    }
recap-card-heard-to-end = ของการเล่นที่ฟังจนจบ

## The story.

recap-slide-time = เวลาการฟังของคุณ
recap-slide-artist = ศิลปินอันดับ 1 ของคุณ
recap-slide-rhythm = จังหวะการฟังของคุณ
recap-slide-top = ห้าอันดับแรกของคุณ
recap-story-time-kicker =
    { $period ->
        [week] ในช่วง 7 วันที่ผ่านมา คุณฟังไป
        [month] ในช่วง 30 วันที่ผ่านมา คุณฟังไป
        [year] ในปี { $year } คุณฟังไป
       *[all] จนถึงตอนนี้ คุณฟังไปแล้ว
    }
recap-story-hours-and-minutes =
    { $h ->
       *[other] ชั่วโมง
    } กับอีก { $m ->
       *[other] { $m } นาที
    }
recap-story-time-line =
    เฉลี่ยวันละ { $daily } โดยมีเสียงเพลงใน { $active } จาก { $days ->
       *[other] { $days } วัน
    }
recap-story-no-artist = ยังไม่มีศิลปินที่โดดเด่น ฟังต่อไปเรื่อยๆ นะ
recap-story-artist-share =
    คิดเป็น { $share } ของทุกอย่างที่คุณฟัง{ $period ->
        [week] ในช่วง 7 วันที่ผ่านมา
        [month] ในช่วง 30 วันที่ผ่านมา
        [year] ในปี { $year }
       *[all] จนถึงตอนนี้
    }
recap-story-top-song =
    ฟังบ่อยที่สุดคือ { $title }: { $plays ->
       *[other] { $plays } ครั้ง
    }
recap-story-stride = ช่วงเวลาที่คุณฟังมากที่สุดคือ
recap-story-no-rhythm = จังหวะการฟังของคุณจะปรากฏขึ้นเมื่อคุณฟังเพิ่มขึ้นอีกนิด
recap-story-late = ดึกดื่น 22:00 ถึง 04:00 น.
recap-story-daytime = ตอนกลางวัน 08:00 ถึง 18:00 น.
recap-story-in-full =
    { $period ->
        [week] สรุป 7 วันที่ผ่านมาแบบเต็มของคุณ
        [month] สรุป 30 วันที่ผ่านมาแบบเต็มของคุณ
        [year] สรุปปี { $year } แบบเต็มของคุณ
       *[all] สรุปการฟังแบบเต็มของคุณ
    }
recap-story-with-2 = นำโดย { $a } และ { $b }
recap-story-with-3 = นำโดย { $a }, { $b } และ { $c }
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = สไลด์ก่อนหน้า
recap-story-next = สไลด์ถัดไป
recap-story-close = ปิด
recap-save-slide = บันทึกสไลด์เป็น PNG

## Saving pictures.

recap-copy-png = คัดลอก PNG
recap-save-png = บันทึก PNG
recap-save-as = บันทึกเป็น…
recap-save-note = บันทึก PNG จะเก็บภาพไว้ในโฟลเดอร์รูปภาพของคุณ
recap-saving = กำลังบันทึก…
recap-making = กำลังสร้างรูปภาพ…
recap-copied = คัดลอกรูปภาพแล้ว
recap-saved = บันทึก { $name } แล้ว
recap-save-failed = ไม่สามารถบันทึกรูปภาพได้: { $error }
recap-no-pictures-folder = ไม่มีโฟลเดอร์รูปภาพ
