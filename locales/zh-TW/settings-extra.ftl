### Options and descriptions used in Settings.

extra-renderer-desc = 使用 { $api }（wgpu）而非 OpenGL。它大約使用三倍記憶體，適合 OpenGL 無法正常繪製的時候。如果 { $api } 無法啟動，會退回 OpenGL。
extra-channel-release-desc = 穩定版適合日常收聽。Nightly 是實驗版本，可能會壞掉。
extra-theme-accessible-name = 主題：{ $name }
extra-built-in = 內建
extra-theme-author = 作者：{ $name }
extra-theme-source = 來源：{ $source }
extra-system-shortcuts = 全域快速鍵
extra-system-shortcuts-desc = 即使別的應用程式在前面，或視窗最小化、收到系統匣裡，都能用。
extra-shortcut-failed = 無法儲存這組快速鍵
extra-shortcut-missing = 沒有收到按鍵。可能有別的應用程式佔用了這組快速鍵，換一組試試。
extra-shortcut-hold = 也按住 { $keys }，才不會把你在別的應用程式裡打的字搶走。
extra-shortcut-occupied = 已經指派給「{ $command }」了。
extra-shortcut-press = 請按新的快速鍵。
extra-shortcut-wait = 等待按鍵
extra-shortcuts-wayland = Wayland 不允許應用程式在背景監聽按鍵。請改用桌面環境的媒體快速鍵來控制 Aeri。
extra-shortcuts-blocked = 系統不允許 Aeri 設定快速鍵。
extra-unavailable-here = 在這裡無法使用
extra-shortcut-app-conflict = 可能有別的應用程式也在用這組快速鍵
extra-reset = 重設
extra-shortcut-clear = 清除
extra-shortcuts-on = 使用全域快速鍵
extra-shortcuts-focused = 只有這個視窗在前面時
extra-shortcuts-focused-desc = 別的應用程式在前面時，這些鍵會給那個程式。顯示或隱藏視窗還是能用。
themes-installed = 已安裝
themes-remove = 移除
themes-update-available = 有可用更新
themes-import = 匯入主題檔
themes-community = 社群主題
themes-popular = 熱門
themes-new = 最新
themes-show-more = 查看更多
themes-all-installed = 這些主題你都已經安裝了。
themes-browse = 瀏覽全部主題
themes-downloads =
    { $count ->
        [one] 1 次下載
       *[other] { $count } 次下載
    }
themes-by-and-downloads = 作者 { $name } · { $downloads }
themes-by-and-age = 作者 { $name } · { $age }
themes-age-today = 今天
themes-age-yesterday = 昨天
themes-age-days =
    { $count ->
        [one] { $count } 天前
       *[other] { $count } 天前
    }
themes-age-weeks =
    { $count ->
        [one] { $count } 週前
       *[other] { $count } 週前
    }
themes-age-months =
    { $count ->
        [one] { $count } 個月前
       *[other] { $count } 個月前
    }
themes-age-years =
    { $count ->
        [one] { $count } 年前
       *[other] { $count } 年前
    }
themes-link-install = 安裝這個主題
themes-applied = 已套用主題 { $name }
themes-installed-toast = 已安裝 { $name }
themes-updated = { $name } 已是最新
themes-updated-several =
    { $count ->
        [one] { $count } 個主題已是最新
       *[other] { $count } 個主題已是最新
    }
themes-update-failed = 無法更新 { $name }。{ $reason }
themes-update-failed-several =
    { $count ->
        [one] 無法更新 { $count } 個主題。{ $reason }
       *[other] 無法更新 { $count } 個主題。{ $reason }
    }
themes-removed = 已移除 { $name }
themes-remove-failed = 無法移除 { $name }
themes-already-included = { $name } 本來就有了
themes-failed-unreachable = 連不到主題網站。檢查網路後再試一次。
themes-failed-no-site = 還不能從網站安裝主題。
themes-failed-not-found = 找不到那個主題。可能已經被拿掉了。
themes-failed-newer = 這個主題需要比較新的 Aeri。
themes-failed-invalid = 那不是有效的主題檔。
themes-failed-save = 存不了主題。
