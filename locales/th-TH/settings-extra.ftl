### Options and descriptions used in Settings.

extra-renderer-desc = ใช้ { $api } (wgpu) แทน OpenGL ใช้เวลาประมาณสามเท่าของหน่วยความจำและมีประโยชน์หาก OpenGL ดึงข้อมูลไม่ถูกต้อง ย้อนกลับไปที่ OpenGL หาก { $api } ไม่สามารถสตาร์ทได้
extra-channel-release-desc = เวอร์ชันเสถียรพร้อมสำหรับการฟังทุกวัน งานสร้างทุกคืนเป็นการทดลองและอาจพังได้
extra-theme-accessible-name = ธีม: { $name }
extra-built-in = บิวท์อิน
extra-theme-author = โดย { $name }
extra-theme-source = จาก { $source }
extra-system-shortcuts = ทางลัดทั้งระบบ
extra-system-shortcuts-desc = การทำงานเหล่านี้จะทำงานในขณะที่มีแอปอื่นอยู่ข้างหน้า หรือหน้าต่างย่อเล็กสุดหรืออยู่ในถาด
extra-shortcut-failed = ไม่สามารถบันทึกทางลัดนั้นได้
extra-shortcut-missing = ไม่มีกุญแจเข้ามา แอปอื่นอาจใช้ทางลัดนั้นอยู่ ดังนั้นให้ลองใช้ทางลัดอื่น
extra-shortcut-hold = กด { $keys } ค้างไว้ด้วย จะได้ไม่พิมพ์จากแอปอื่น
extra-shortcut-occupied = กำหนดให้กับ “{ $command }” แล้ว
extra-shortcut-press = กดทางลัดใหม่
extra-shortcut-wait = กำลังรอกุญแจ
extra-shortcuts-wayland = Wayland ไม่อนุญาตให้แอปดูคีย์ในพื้นหลัง ใช้ทางลัดสื่อบนเดสก์ท็อปของคุณเพื่อควบคุม Aeri
extra-shortcuts-blocked = ระบบไม่อนุญาตให้ Aeri ตั้งค่าทางลัด
extra-unavailable-here = ไม่มีให้บริการที่นี่
extra-shortcut-app-conflict = แอปอื่นอาจใช้สิ่งนี้อยู่
extra-reset = รีเซ็ต
extra-shortcut-clear = ล้าง
extra-shortcuts-on = ใช้ทางลัดทั้งระบบ
extra-shortcuts-focused = เฉพาะเมื่อหน้าต่างนี้อยู่ด้านหน้า
extra-shortcuts-focused-desc = เมื่อแอปอื่นอยู่ด้านหน้า แอปนั้นจะได้รับปุ่มเหล่านี้ แสดงหรือซ่อนหน้าต่างยังใช้ได้
themes-installed = ติดตั้งแล้ว
themes-remove = ลบ
themes-update-available = มีอัปเดตพร้อมใช้งาน
themes-import = นำเข้าไฟล์ธีม
themes-community = ธีมจากชุมชน
themes-popular = ยอดนิยม
themes-new = ใหม่
themes-show-more = แสดงเพิ่มเติม
themes-all-installed = คุณมีธีมเหล่านี้ทั้งหมดแล้ว
themes-browse = เรียกดูธีมทั้งหมด
themes-downloads =
    { $count ->
       *[other] ดาวน์โหลด { $count } ครั้ง
    }
themes-by-and-downloads = โดย { $name } · { $downloads }
themes-by-and-age = โดย { $name } · { $age }
themes-age-today = วันนี้
themes-age-yesterday = เมื่อวาน
themes-age-days =
    { $count ->
       *[other] { $count } วันที่แล้ว
    }
themes-age-weeks =
    { $count ->
       *[other] { $count } สัปดาห์ที่แล้ว
    }
themes-age-months =
    { $count ->
       *[other] { $count } เดือนที่แล้ว
    }
themes-age-years =
    { $count ->
       *[other] { $count } ปีที่แล้ว
    }
themes-link-install = ติดตั้งธีมนี้
themes-applied = ใช้ธีม { $name } แล้ว
themes-installed-toast = ติดตั้ง { $name } แล้ว
themes-updated = { $name } เป็นเวอร์ชันล่าสุดแล้ว
themes-updated-several =
    { $count ->
       *[other] { $count } ธีมเป็นเวอร์ชันล่าสุดแล้ว
    }
themes-update-failed = ไม่สามารถอัปเดต { $name } ได้ { $reason }
themes-update-failed-several =
    { $count ->
       *[other] ไม่สามารถอัปเดต { $count } ธีมได้ { $reason }
    }
themes-removed = ลบ { $name } แล้ว
themes-remove-failed = ลบ { $name } ไม่ได้
themes-already-included = { $name } มีอยู่แล้ว
themes-failed-unreachable = ติดต่อเว็บไซต์ธีมไม่ได้ ตรวจสอบการเชื่อมต่อแล้วลองอีกครั้ง
themes-failed-no-site = การติดตั้งธีมจากเว็บไซต์ยังใช้ไม่ได้
themes-failed-not-found = ไม่พบธีมนั้น อาจถูกลบไปแล้ว
themes-failed-newer = ธีมนี้ต้องใช้ Aeri เวอร์ชันใหม่กว่า
themes-failed-invalid = นั่นไม่ใช่ไฟล์ธีมที่ถูกต้อง
themes-failed-save = บันทึกธีมไม่ได้
