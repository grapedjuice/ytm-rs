### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. แสดงเวลาที่เหลือ
player-time-show-length = { $time }. แสดงความยาวเพลง
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, เนื้อหาไม่เหมาะสม
player-live = สด

# From the interface-wide catalog (#228).
player-full-screen = เต็มหน้าจอ
player-exit-full-screen = ออกจากโหมดเต็มหน้าจอ
player-pip = ภาพซ้อนภาพ
player-with-shortcut = { $action } ({ $key })
player-fit-video = พอดีกับหน้าจอ
player-fill-video = เติมเต็มหน้าจอ
player-comments = ความคิดเห็น
player-likes = ถูกใจ · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = เล่นซ้ำมากที่สุด
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = เล่นซ้ำมากที่สุด · { $time }
player-related = ที่เกี่ยวข้อง
player-loading-related = กำลังโหลดรายการที่เกี่ยวข้อง…
player-no-related = ไม่มีรายการที่เกี่ยวข้องสำหรับเพลงนี้
player-related-load-failed = ไม่สามารถโหลดเพลงที่เกี่ยวข้องได้
player-no-lyrics = ไม่มีเนื้อเพลงสำหรับเพลงนี้
player-video-lyrics = เนื้อเพลงตั้งเวลาให้กับเพลง: สลับไปที่เพลง
player-loading-lyrics = กำลังโหลดเนื้อเพลง...
player-resume-autoscroll = เลื่อนอัตโนมัติต่อ
player-lyrics-unsynced = เนื้อเพลงเหล่านี้ไม่ได้รับการซิงค์
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = คัดลอกบรรทัด
player-copy-lyrics = คัดลอกเนื้อเพลง
player-lyric-line-copied = คัดลอกบรรทัดแล้ว
player-lyrics-copied = คัดลอกเนื้อเพลงแล้ว
player-sync-syllable = พยางค์ซิงค์แล้ว
player-sync-word = ซิงค์คำแล้ว
player-sync-line = ซิงค์สายแล้ว
player-sync-none = ไม่ได้ซิงค์
player-lyrics-source = แหล่งที่มาของเนื้อเพลง
player-only-lyrics-source = แหล่งที่มาของเนื้อเพลง · พบเพียงอันเดียว
player-lyrics-source-name = แหล่งที่มาของเนื้อเพลง: { $name }
player-lyrics-original-retimed = ปรับจังหวะจากต้นฉบับ
player-lyrics-from-unison = เนื้อเพลงจาก Unison
player-lyrics-submitted-by = ส่งโดย { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = แต่งโดย { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = แต่งโดย { $names } และ { $last }
player-timing = จังหวะเวลา
player-lyrics-later = เนื้อเพลงภายหลัง (+0.1 วิ)
player-lyrics-earlier = เนื้อเพลงก่อนหน้า (−0.1 วินาที)
player-timing-reset = เนื้อเพลงของเพลงนี้จังหวะ. ดับเบิลคลิกเพื่อรีเซ็ต
player-translation-language = คำแปล · { $language }
player-nothing-playing = ไม่มีอะไรเล่น
player-full-window = เต็มหน้าต่าง
player-more = เพิ่มเติม
player-less = น้อยลง
player-volume-level = ปริมาณ { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $pitch } ครึ่งเสียง
player-reverb-amount = รีเวิร์บ { $percent }%
player-bass-amount = เบส +{ $percent }%
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = เร่งความเร็ว
player-sound-saved = บันทึกไว้สำหรับเพลงนี้แล้ว
player-remember-song = จดจำสำหรับเพลงนี้
player-playing-playlist = กำลังเล่นจากเพลย์ลิสต์
player-playing-album = กำลังเล่นจากอัลบั้ม
player-playing-artist = การเล่นจากศิลปิน
player-playing-podcast = กำลังเล่นจากพอดแคสต์
player-playing-library = กำลังเล่นจากคลังเพลง
player-playing-search = กำลังเล่นจากผลการค้นหา
player-playing-radio = กำลังเล่นจากวิทยุ
player-playing-from = กำลังเล่นจาก
player-reshuffle = สุ่มใหม่
player-shuffle-on = เล่นแบบสุ่ม
player-shuffle-off = ปิดการเล่นแบบสุ่ม
player-repeat-off = ปิดซ้ำ
player-repeat-all = ทำซ้ำทั้งหมด
player-repeat-one = เล่นเพลงนี้ซ้ำ
player-hide-queue = ซ่อนคิว
player-show-queue = แสดงคิว
player-play-item = เล่น { $title }
player-pause-item = หยุด { $title } ชั่วคราว
player-next-song = เพลงต่อไป
player-previous-song = เพลงก่อนหน้า
player-added-by = เพิ่มโดย { $name }
player-play-next = เล่นถัดไป
player-start-radio = เริ่มวิทยุ
player-go-to-album = ไปที่อัลบั้ม
player-go-to-artist = ไปที่ศิลปิน
player-sleep-timer = ตัวตั้งเวลาปิด
player-sleep-off = ปิด
player-sleep-minutes = { $minutes } นาที
player-sleep-song-end = จบเพลง
player-search-lyrics = ค้นหาเนื้อเพลง…
player-reset-lyrics = รีเซ็ตเป็นเนื้อเพลงอัตโนมัติ
np-look-theme = ปกอัลบั้ม
np-look-record = แผ่นเสียง
np-look-poster = โปสเตอร์
np-look-words = เฉพาะเนื้อเพลง
np-look-previous = รูปแบบก่อนหน้า
np-look-next = รูปแบบถัดไป
# Sing: turns the singer down so you can sing along
sing = ร้องตาม
sing-tip = ร้องตาม: ลดเสียงนักร้อง
sing-unavailable = ร้องตาม ใช้ไม่ได้กับพอดแคสต์ การถ่ายทอดสด หรือเพลงที่ไม่ทราบความยาว
sing-intro = ร้องตาม ลดเสียงนักร้องเพื่อให้คุณร้องตามได้กับทุกเพลง
sing-download = ต้องดาวน์โหลดครั้งเดียวขนาด { $size }
sing-local = ทำงานบนคอมพิวเตอร์นี้ ไม่ส่งอะไรไปที่ใด
sing-off-idle = ไม่มีอะไรทำงานขณะที่ปิดอยู่
sing-install = ดาวน์โหลด
sing-downloading = กำลังดาวน์โหลด { $done } จาก { $total }
sing-cancel = ยกเลิก
sing-install-failed = การดาวน์โหลดไม่เสร็จ: { $error }
sing-damaged = ไฟล์บางส่วนของ ร้องตาม เสียหาย ดาวน์โหลดอีกครั้งเพื่อซ่อม
sing-turn-on = เปิด
sing-turn-off = ปิด
sing-reset = รีเซ็ต
sing-vocals = เสียงร้อง
sing-preparing = กำลังเตรียมเสียงร้อง…
sing-full = เสียงร้องเต็ม: ไม่มีอะไรทำงานอยู่
sing-failed = ร้องตาม หยุดแล้ว: { $error }
sing-out-of-step = เสียงร้องไม่ตรงกับเพลงนี้ จึงเล่นตามเดิม
sing-jam = มีเพียงคุณที่ได้ยินสิ่งนี้ ไม่ใช่คนอื่นในแจม
sing-model = เสียงร้องแบบใด
sing-model-all = เสียงร้องทั้งหมด
sing-model-lead = เฉพาะเสียงร้องหลัก
sing-model-all-desc = ตัดทุกเสียง รวมถึงเสียงร้องประสาน
sing-model-lead-desc = คงเสียงร้องประสานและฮาร์โมนี เสียงหลักที่ซ้อนหรือเลเยอร์อาจยังอยู่
