### Status messages and notifications.

status-link-copied = คัดลอกลิงก์แล้ว
status-starting-playback = กำลังเริ่มเล่น...
status-playing-next = กำลังเล่นถัดไป
status-added-queue = เพิ่มลงในคิวแล้ว
# In the system's list of what keeps the computer awake, while music plays.
status-keeping-awake = กำลังเล่นเพลง
status-removed-queue = ลบออกจากคิว
status-cleared-queue = ล้างคิวแล้ว
status-removed-playlist = ลบออกจากเพลย์ลิสต์
status-not-added-duplicates =
    { $count ->
       *[other] ไม่ได้เพิ่ม: มีอยู่แล้วใน "{ $title }"
    }
status-playlist-deleted = ลบเพลย์ลิสต์แล้ว
status-added-liked = เพิ่มไปยังเพลงที่ชอบแล้ว
status-sign-in-like = ลงชื่อเข้าใช้เพื่อชอบเพลง
status-sign-in-rate = ลงชื่อเข้าใช้เพื่อให้คะแนนเพลง
status-sign-in-edit = ลงชื่อเข้าใช้เพื่อแก้ไขเพลย์ลิสต์
status-sign-in-create = ลงชื่อเข้าใช้เพื่อสร้างเพลย์ลิสต์
status-sign-in-save = ลงชื่อเข้าใช้เพื่อบันทึกลงในห้องสมุด
status-sign-in-subscribe = ลงชื่อเข้าใช้เพื่อสมัครสมาชิก
status-sign-in-upload = ลงชื่อเข้าใช้เพื่ออัปโหลดเพลง
status-upload-formats = YouTube Music รับเฉพาะไฟล์ MP3, M4A, FLAC, OGG และ WMA
status-uploading = กำลังอัปโหลดแทร็ก: { $count }...
status-liking = เพลงที่ชอบ: { $count }…
status-downloading = กำลังดาวน์โหลด “{ $title }”
status-downloaded = ดาวน์โหลด “{ $title }” แล้ว
status-playlist-exported = ส่งออก “{ $title }” แล้ว
status-export-repeated-page = YouTube Music ส่งหน้าเดียวกันของเพลย์ลิสต์นี้มาสองครั้ง จึงไม่ได้ส่งออก ลองอีกครั้งในภายหลัง
status-deleted = ลบ “{ $title }” แล้ว
status-playlist-loading = เพลย์ลิสต์นี้ยังคงโหลดอยู่ โปรดลองอีกครั้งในอีกสักครู่
status-playlist-reload = YouTube Music ไม่ได้บอกว่าเพลงเหล่านี้อยู่ที่ไหนในเพลย์ลิสต์ โหลดซ้ำแล้วลองอีกครั้ง
status-song-sound-forgotten =
    { $count ->
       *[other] ลืมการตั้งค่าเสียงของ { $count } เพลงแล้ว
    }
status-queue-changed = คิวเปลี่ยนไปตั้งแต่นั้นมา ดังนั้นจึงไม่สามารถยกเลิกได้
status-video-unavailable = ไม่สามารถแสดงวิดีโอนี้ได้
status-upload-deleted = ลบออกจากการอัปโหลดของคุณ
status-disliked = เพลงที่ไม่ชอบ
status-dislike-failed = ไม่ชอบเพลงเลย
status-undisliked = ลบไม่ชอบแล้ว
status-undislike-failed = ไม่สามารถลบสิ่งที่ไม่ชอบได้
status-unlike-failed = ไม่สามารถลบการชอบได้
status-explicit-skipped = ข้ามเพลงที่อาจไม่เหมาะสม
status-no-clean-tracks = ไม่มีอะไรให้เล่นที่ไม่โจ่งแจ้ง
status-signed-in = ลงชื่อเข้าใช้แล้ว
status-signed-out = ออกจากระบบ
status-switched-channel = เปลี่ยนเป็น { $name }
status-skipped-track = ข้าม “{ $title }”: { $reason }
status-track-failed = ไม่สามารถเล่น “{ $title }”: { $reason }
status-track-from-device = รับ “{ $title }” จากอุปกรณ์อื่นของคุณ กดเล่นเพื่อดำเนินการต่อ
status-track-disconnected = สูญเสียการเชื่อมต่อขณะเล่น “{ $title }” กดเล่นเพื่อดำเนินการต่อ
