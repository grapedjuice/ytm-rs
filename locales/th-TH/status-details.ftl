### App interface.

status-upload-complete = อัปโหลดเสร็จสมบูรณ์ ({ $count }) YouTube Music อาจใช้เวลาสักครู่ในการประมวลผลแทร็ก
status-upload-failed = การอัปโหลดล้มเหลว: { $details }
status-upload-partial = อัปโหลดแล้ว: { $count }. ล้มเหลว: { $details }
status-upload-duplicate = { $name } (อยู่ในรายการอัปโหลดของคุณแล้ว)
status-waiting-transfer = กำลังรอการถ่ายโอนเพื่อเพิ่มไปยังเพลงที่ชอบให้เสร็จสิ้น...
status-liking-progress = กำลังเพิ่มไลค์: { $done } ของ { $total }…
status-unliking-progress = กำลังลบไลค์: { $done } ของ { $total }…
status-playlist-created = สร้างเพลย์ลิสต์แล้ว
status-new-playlist-tracks = เพิ่มเพลงในเพลย์ลิสต์ใหม่: { $count }
status-playlist-added = เพิ่มไปยังเพลย์ลิสต์แล้ว
status-added-playlists =
    { $count ->
       *[other] เพิ่มใน { $count } เพลย์ลิสต์แล้ว
    }
status-removed-playlists =
    { $count ->
       *[other] ลบออกจาก { $count } เพลย์ลิสต์แล้ว
    }
status-saved-to = บันทึกไปยัง { $playlist } แล้ว
status-playlist-updated = อัปเดตเพลย์ลิสต์แล้ว
status-playlists-updated = อัปเดตเพลย์ลิสต์แล้ว
status-picture-unreadable = ไม่สามารถอ่านรูปภาพนั้นได้ ลองใช้ JPEG, PNG หรือ WebP
status-playlist-sorted = จัดเรียงเพลย์ลิสต์แล้ว
status-playlist-sort-failed = ไม่สามารถจัดเรียงเพลย์ลิสต์ได้
status-playlist-move-failed = YouTube Music ไม่ได้ทำท่านั้น
status-library-saved = บันทึกลงในห้องสมุดแล้ว
status-library-removed = ลบออกจากห้องสมุดแล้ว
status-speed-dial-pinned = ปักหมุดไว้ที่โปรดฟังอีกครั้ง
status-speed-dial-unpinned = เลิกปักหมุดจากโปรดฟังอีกครั้ง
status-not-interested = นำออกจากหน้าหลักแล้ว
status-artist-hidden = ซ่อน { $name } แล้ว นำกลับมาได้ที่ การตั้งค่า › เนื้อหาและการจัดอันดับ
status-hidden-from-sidebar = ซ่อนจากแถบด้านข้างแล้ว แสดงอีกครั้งจากเมนูของรายการนั้นใน คลังเพลง › เพลย์ลิสต์
status-unsubscribed = ยังไม่ได้ติดตาม
status-subscribe-failed = ไม่สามารถสมัครรับข้อมูลได้
status-unsubscribe-failed = ไม่สามารถยกเลิกการสมัครได้
status-like-success = เพิ่มไลค์: { $count }
status-like-refused = YouTube Music ไม่ยอมรับการเปลี่ยนแปลง โปรดลองอีกครั้งในอีกสักครู่
status-refused-count = YouTube Music ปฏิเสธ: { $count }
status-removed-liked = ลบออกจากเพลงที่ชอบ
status-download-batch = กำลังดาวน์โหลดแทร็ก: { $count }
status-download-collection = กำลังดาวน์โหลดจาก “{ $title }”: { $count }
status-download-stopped = หยุดการดาวน์โหลด { $name }: บันทึก { $songs } แล้ว
status-download-already = ดาวน์โหลดแล้ว
status-download-name-already = ดาวน์โหลด “{ $title }” แล้ว
status-download-done = ดาวน์โหลดแล้ว{ $name }: { $songs }
status-download-already-count = { $count } มาแล้ว
status-download-fail-count = ไม่สามารถดาวน์โหลด { $count } ได้ ({ $details })
status-play-premium = “{ $title }” ต้องใช้ YouTube Music Premium
status-play-sign-in = ลงชื่อเข้าใช้เพื่อเล่น “{ $title }”
status-age-restricted = มีการจำกัดอายุ
status-upload-premium = เพลงที่อัปโหลดต้องใช้ YouTube Music Premium ในแอปนี้ในตอนนี้
status-songs = { $count } เพลง
status-episodes = { $count } ตอน
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown } ครั้งที่เล่น
status-subscribers = ผู้ติดตาม { $shown } คน
status-monthly-audience = { $count ->
   *[other] ผู้ฟังรายเดือน { $shown } คน
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = ดูศิลปิน
discord-view-album = ดูอัลบั้ม
status-kept-downloaded = คงไว้ที่ดาวน์โหลด: เพลงที่เพิ่มในเพลย์ลิสต์นี้จะถูกดาวน์โหลดด้วย
status-not-kept-downloaded = ไม่คงไว้ที่ดาวน์โหลดแล้ว เพลงที่ดาวน์โหลดไว้ยังอยู่
status-kept-cleaned-up = { $count ->
   *[other] ลบเพลง { $count } เพลงที่ออกจากเพลย์ลิสต์ที่คงไว้ที่ดาวน์โหลดแล้ว
    }
status-resumed-at = เล่นต่อจากที่ค้างไว้ ที่ { $time }
status-settings-exported = ส่งออกการตั้งค่าแล้ว
status-settings-export-failed = ส่งออกการตั้งค่าไม่ได้: { $error }
status-settings-imported = นำเข้าการตั้งค่าแล้ว กำลังเปิดใหม่…
status-settings-not-a-settings-file = นั่นไม่ใช่ไฟล์การตั้งค่าจากแอปนี้ หรือไฟล์เสียหาย ไม่มีอะไรถูกเปลี่ยน
status-settings-from-newer-app = การตั้งค่านั้นมาจากแอปเวอร์ชันใหม่กว่า โปรดอัปเดตก่อน ไม่มีอะไรถูกเปลี่ยน
status-settings-file-empty = ไฟล์การตั้งค่านั้นไม่มีการตั้งค่า ไม่มีอะไรถูกเปลี่ยน
status-settings-file-unreadable = อ่านไฟล์นั้นไม่ได้ ไม่มีอะไรถูกเปลี่ยน
status-settings-bad-value = ไฟล์การตั้งค่านั้นมีค่าที่แอปใช้ไม่ได้สำหรับ “{ $setting }” ไม่มีอะไรถูกเปลี่ยน

status-downloads-moved = เพลงของคุณอยู่ในโฟลเดอร์ Aeri แล้ว
status-downloads-moved-but = ย้ายไม่ได้ { $count } ไฟล์ และยังอยู่ในโฟลเดอร์เก่า
status-downloads-not-moved = ย้ายเพลงของคุณไม่ได้ เพลงยังอยู่ในโฟลเดอร์เก่า
