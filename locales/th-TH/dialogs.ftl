### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = ล้างแคช?
dialog-cache-freed-size = สิ่งนี้ทำให้ { $size } ว่างขึ้น
dialog-cache-frees-space = ซึ่งจะทำให้มีพื้นที่ว่างมากขึ้น
dialog-delete-playlist-title = ลบเพลย์ลิสต์ใช่ไหม
dialog-delete-playlist = ลบเพลย์ลิสต์
dialog-delete-upload-title = ลบการอัปโหลดใช่ไหม
dialog-delete-upload = ลบการอัพโหลด
# Before each of the listener's own audio sources is added.
dialog-add-source-title = เพิ่มแหล่งนี้หรือไม่
dialog-add-source = เพิ่มแหล่ง
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) จะได้รับชื่อเพลงและศิลปินของเพลงที่คุณเล่นและเพลงถัดไป รวมถึงเพลงที่คุณดาวน์โหลดหากเปิดดาวน์โหลดจากแหล่ง และอาจเห็นที่อยู่ IP ของคุณ หรือของพร็อกซีหากคุณใช้ ytm-rs ไม่ได้จัดหาหรือตรวจสอบแหล่ง เพิ่มเฉพาะแหล่งที่คุณไว้ใจและมีสิทธิ์ใช้
dialog-name = ชื่อ
dialog-my-playlist = เพลย์ลิสต์ของฉัน
dialog-search-playlists = ค้นหาเพลย์ลิสต์ของคุณ
dialog-private-desc = ส่วนตัว · มีเพียงคุณเท่านั้นที่สามารถเห็นได้
dialog-playlist-name = ชื่อเพลย์ลิสต์
dialog-description = คำอธิบาย
dialog-optional-description = เพิ่มคำอธิบายเพิ่มเติม
dialog-visibility = การมองเห็น
dialog-private = ส่วนตัว
dialog-unlisted = ไม่อยู่ในรายการ
dialog-public = สาธารณะ
dialog-visibility-prompt = ไม่เปลี่ยนแปลง เลือกหนึ่งรายการเพื่อเปลี่ยนผู้ที่สามารถเห็นได้
dialog-turn-off = ปิด
dialog-stop-collaboration = ปิดการทำงานร่วมกันใช่ไหม
dialog-stop-collaboration-desc = ผู้ทำงานร่วมกันจะถูกลบออกจากเพลย์ลิสต์ เพลงที่พวกเขาเพิ่มอยู่
dialog-collaboration-allow = ผู้ทำงานร่วมกันสามารถเพิ่มเพลงได้
dialog-collaboration-allow-private = ผู้ทำงานร่วมกันสามารถเพิ่มเพลงได้ ทำให้เพลย์ลิสต์ส่วนตัวนี้ไม่อยู่ในรายการ
dialog-new-collaborators = อนุญาตผู้ทำงานร่วมกันใหม่
dialog-new-collaborators-desc = ปิดเพื่อหยุดไม่ให้คนใหม่เข้าร่วมด้วยลิงก์
dialog-copy-invite = คัดลอกลิงก์คำเชิญ
dialog-invite-copied = คัดลอกลิงก์คำเชิญแล้ว ใครเปิดก็เติมเพลงได้
dialog-invite-instructions = ส่งลิงก์ไปยังบุคคลที่คุณต้องการเพิ่ม พวกเขาเข้าร่วมจาก YouTube Music
dialog-invites-off = ผู้ทำงานร่วมกันใหม่ไม่สามารถเข้าร่วมได้ เปิดอนุญาตผู้ทำงานร่วมกันใหม่สำหรับลิงก์คำเชิญ
dialog-collaborators = ผู้ร่วมงาน
dialog-no-collaborators = ยังไม่มีใครเข้าร่วมเลย
dialog-no-credits = YouTube Music ไม่มีเครดิตสำหรับรายการนี้ มีเฉพาะเพลง ไม่มีสำหรับวิดีโอ
dialog-credits-failed = ไม่สามารถโหลดเครดิตได้
dialog-delete-playlist-body = “{ $title }” จะถูกลบออกจากไลบรารี่ YouTube Music ของคุณ การดำเนินการนี้ไม่สามารถยกเลิกได้
dialog-delete-upload-body = “{ $title }” ถูกลบออกจากการอัปโหลด YouTube Music ของคุณ การดำเนินการนี้ไม่สามารถยกเลิกได้
dialog-download-count = ดาวน์โหลด ({ $count })
dialog-edit-playlist = แก้ไขเพลย์ลิสต์
dialog-picture = รูปภาพ
dialog-change-picture = เปลี่ยนรูปภาพ
dialog-remove-picture = ลบ
dialog-download-body = เพลงที่เหลือให้ดาวน์โหลด: { $count }. การดาวน์โหลดจะทำงานอยู่เบื้องหลังและเริ่มต้นด้วยแทร็กปัจจุบัน
dialog-download-collection-body = แทร็กที่เหลือให้ดาวน์โหลดจาก “{ $title }”: { $count } การดาวน์โหลดจะทำงานอยู่เบื้องหลังและเริ่มต้นด้วยแทร็กปัจจุบัน
dialog-add-duplicates-title = มีอยู่ในเพลย์ลิสต์แล้ว
dialog-add-duplicates-some = เพลงเหล่านี้บางเพลงมีอยู่ใน "{ $title }" แล้ว เพิ่มต่อไปไหม?
dialog-add-duplicates-body =
    { $count ->
       *[other] { $more ->
            [0] { $count } เพลงนี้อยู่ใน "{ $title }" แล้ว: { $songs } เพิ่มต่อไปไหม?
           *[other] { $count } เพลงนี้อยู่ใน "{ $title }" แล้ว: { $songs } และอีก { $more } เพลง เพิ่มต่อไปไหม?
        }
    }
dialog-add-anyway = เพิ่มต่อไป
dialog-skip-duplicates = ข้ามรายการซ้ำ
dialog-lyrics-title = ค้นหาเนื้อเพลง
dialog-lyrics-field-title = ชื่อเรื่อง
dialog-lyrics-hint-title = ชื่อเพลง
dialog-lyrics-field-artist = ศิลปิน
dialog-lyrics-hint-artist = ชื่อศิลปิน
dialog-lyrics-field-album = อัลบั้ม
dialog-lyrics-hint-album = ไม่บังคับ
dialog-lyrics-field-duration = ระยะเวลา
dialog-lyrics-hint-duration = เช่น 3:45
dialog-lyrics-search = ค้นหา
dialog-lyrics-import = นำเข้าไฟล์…
dialog-lyrics-searching = กำลังค้นหา…
dialog-lyrics-no-results = ไม่พบเนื้อเพลง ลองปรับชื่อเพลงหรือศิลปิน หรือนำเข้าไฟล์
dialog-lyrics-import-empty = ไฟล์นั้นไม่มีเนื้อเพลงที่ใช้ได้
dialog-lyrics-import-failed = อ่านไฟล์ไม่ได้: { $error }
dialog-lyrics-import-too-large = ไฟล์นั้นใหญ่เกินไปสำหรับเนื้อเพลง (เกิน { $limit } MB)
dialog-lyrics-import-not-utf8 = ไฟล์นั้นไม่ใช่ข้อความ UTF-8 หรือ UTF-16 จึงอ่านเป็นเนื้อเพลงไม่ได้
dialog-lyrics-search-failed = ติดต่อบริการเนื้อเพลงไม่ได้ ตรวจสอบการเชื่อมต่อแล้วลองอีกครั้ง
dialog-lyrics-file-filter = เนื้อเพลง
lyrics-source-local-file = ไฟล์ในเครื่อง
dialog-lyrics-lines =
    { $count ->
       *[other] { $count } บรรทัด
    }
dialog-export-playlist = ส่งออกเพลย์ลิสต์
dialog-export-csv = บันทึกเป็น CSV…
dialog-export-json = บันทึกเป็น JSON…
dialog-export-extension = ใช้ส่วนขยายไฟล์ .{ $extension } สำหรับรูปแบบนี้
