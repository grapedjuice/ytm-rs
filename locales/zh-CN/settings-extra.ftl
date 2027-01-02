### Options and descriptions used in Settings.

extra-renderer-desc = 使用 { $api } (wgpu) 而不是 OpenGL。它大约需要三倍的内存，并且在 OpenGL 绘制不正确时很有用。如果 { $api } 无法启动，则回退到 OpenGL。
extra-channel-release-desc = 稳定版本已准备好供日常收听。每晚构建是实验性的，可能会崩溃。
extra-theme-accessible-name = 主题：{ $name }
extra-built-in = 内置
extra-theme-author = 作者：{ $name }
extra-theme-source = 来自{ $source }
extra-system-shortcuts = 系统范围的快捷方式
extra-system-shortcuts-desc = 当另一个应用程序位于前面，或者窗口最小化或位于托盘中时，这些功能可以工作。
extra-shortcut-failed = 无法保存该快捷方式
extra-shortcut-missing = 没有钥匙通过。另一个应用程序可能正在使用该快捷方式，因此请尝试其他应用程序。
extra-shortcut-hold = 也按住 { $keys }，这样就不会从其他应用程序中获取输入内容。
extra-shortcut-occupied = 已分配给“{ $command }”。
extra-shortcut-press = 按新快捷键。
extra-shortcut-wait = 等待钥匙
extra-shortcuts-wayland = Wayland 不允许应用程序在后台监视按键。使用桌面的媒体快捷方式来控制 Aeri。
extra-shortcuts-blocked = 系统不允许Aeri设置快捷方式。
extra-unavailable-here = 此处不可用
extra-shortcut-app-conflict = 另一个应用程序可能正在使用此
extra-reset = 重置
extra-shortcut-clear = 清除
extra-shortcuts-on = 使用系统范围快捷键
extra-shortcuts-focused = 仅当此窗口在最前时
extra-shortcuts-focused-desc = 其他应用在最前时，这些按键会交给那个应用。显示或隐藏窗口仍然有效。
themes-installed = 已安装
themes-remove = 移除
themes-update-available = 有可用更新
themes-import = 导入主题文件
themes-community = 社区主题
themes-popular = 热门
themes-new = 最新
themes-show-more = 显示更多
themes-all-installed = 您已拥有全部主题。
themes-browse = 浏览全部主题
themes-downloads =
    { $count ->
        [one] 1 次下载
       *[other] { $count } 次下载
    }
themes-by-and-downloads = 作者 { $name } · { $downloads }
themes-by-and-age = 作者：{ $name } · { $age }
themes-age-today = 今天
themes-age-yesterday = 昨天
themes-age-days =
    { $count ->
        [one] { $count } 天前
       *[other] { $count } 天前
    }
themes-age-weeks =
    { $count ->
        [one] { $count } 周前
       *[other] { $count } 周前
    }
themes-age-months =
    { $count ->
        [one] { $count } 个月前
       *[other] { $count } 个月前
    }
themes-age-years =
    { $count ->
        [one] { $count } 年前
       *[other] { $count } 年前
    }
themes-link-install = 安装此主题
themes-applied = 已应用主题 { $name }
themes-installed-toast = 已安装 { $name }
themes-updated = { $name } 已是最新
themes-updated-several =
    { $count ->
        [one] { $count } 个主题已是最新
       *[other] { $count } 个主题已是最新
    }
themes-update-failed = 无法更新 { $name }。{ $reason }
themes-update-failed-several =
    { $count ->
        [one] 无法更新 { $count } 个主题。{ $reason }
       *[other] 无法更新 { $count } 个主题。{ $reason }
    }
themes-removed = 已移除 { $name }
themes-remove-failed = 无法移除 { $name }
themes-already-included = { $name } 已经包含在内
themes-failed-unreachable = 无法连接主题网站。请检查网络后再试。
themes-failed-no-site = 目前还不能从网站安装主题。
themes-failed-not-found = 找不到该主题。它可能已被移除。
themes-failed-newer = 此主题需要更新版本的 Aeri。
themes-failed-invalid = 这不是有效的主题文件。
themes-failed-save = 无法保存主题。
