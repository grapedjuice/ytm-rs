### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = 清除缓存？
dialog-cache-freed-size = 这释放了 { $size }。
dialog-clear-history-title = 清除收听记录？
dialog-clear-history-body = 这台电脑上记下的每次播放都会删除，涵盖所有账户。此操作无法撤销。
dialog-clear-recognized-title = 清空已识别的歌曲？
dialog-clear-recognized-body = 您识别过的歌曲列表将从此计算机中删除。此操作无法撤销。
dialog-clear-recognized = 清空已识别的歌曲
dialog-cache-frees-space = 这可以释放空间。
dialog-delete-playlist-title = 删除播放列表？
dialog-delete-playlist = 删除播放列表
dialog-delete-upload-title = 删除上传内容？
dialog-delete-upload = 删除上传
# Before each of the listener's own audio sources is added.
dialog-add-source-title = 添加这个来源？
dialog-add-source = 添加来源
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = 安装这个主题？
dialog-theme-link-body = Aeri 会从主题库下载主题 { $id }，并切换到该主题。
# { $name }: the installed theme's name.
dialog-theme-link-replace = 它会替换已安装、且 ID 相同的主题 { $name }。
dialog-theme-link-install = 安装主题
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = 切换主题？
dialog-theme-switch-body = 切换到内置主题 { $name }？
dialog-theme-switch = 切换
dialog-theme-update-title = 更新 { $name }？
dialog-theme-update-body = 此主题有新版本可用。你的设置将保持不变。
dialog-theme-update-changelog = 更新内容：{ $text }
dialog-theme-updates-title = 主题更新
dialog-theme-update = 更新
dialog-theme-update-all = 全部更新
dialog-theme-updates-later = 暂不
dialog-theme-updating = 正在更新…
dialog-theme-updated = 已更新
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name }（{ $host }）会收到你正在播放和接下来要播的歌曲的标题和艺术家；如果打开“从来源下载”，还会收到你下载的歌曲信息，并且能看到你的 IP 地址，若使用代理则是代理的 IP。Aeri 不提供也不检查来源。只添加你信任、并且有权使用的来源。
dialog-name = 姓名
dialog-my-playlist = 我的播放列表
dialog-search-playlists = 搜索您的播放列表
dialog-private-desc = 私人·只有你能看到
dialog-playlist-name = 播放列表名称
dialog-description = 说明
dialog-optional-description = 添加可选描述
dialog-visibility = 可见性
dialog-private = 私人
dialog-unlisted = 未列出
dialog-public = 公共
dialog-visibility-prompt = 不变。选择一个来更改谁可以看到它。
dialog-turn-off = 关闭
dialog-stop-collaboration = 关闭协作？
dialog-stop-collaboration-desc = 协作者将从播放列表中删除。他们添加的歌曲留下来。
dialog-collaboration-allow = 协作者可以添加歌曲。
dialog-collaboration-allow-private = 协作者可以添加歌曲。使该私人播放列表不公开。
dialog-new-collaborators = 允许新合作者
dialog-new-collaborators-desc = 关闭以阻止新人加入该链接。
dialog-copy-invite = 复制邀请链接
dialog-invite-copied = 已复制邀请链接。谁打开它就可以添加歌曲。
dialog-invite-instructions = 将链接发送给您要添加的人员。他们从 YouTube Music 加入。
dialog-invites-off = 新合作者无法加入。打开允许新协作者使用邀请链接。
dialog-collaborators = 合作者
dialog-no-collaborators = 尚未有人加入。
dialog-no-credits = YouTube Music 没有此内容的制作信息。只有歌曲有，视频没有。
dialog-credits-failed = 无法加载制作信息。
dialog-delete-playlist-body = “{ $title }”将从您的 YouTube Music 库中删除。这无法撤消。
dialog-delete-upload-body = “{ $title }”已从您上传的 YouTube Music 中删除。这无法撤消。
dialog-download-count = 下载({ $count })
dialog-edit-playlist = 编辑播放列表
dialog-picture = 图片
dialog-change-picture = 更换图片
dialog-remove-picture = 移除
dialog-download-body = 尚待下载的曲目：{ $count }。下载在后台运行并从当前曲目开始。
dialog-download-collection-body = 剩余曲目可从“{ $title }”下载：{ $count }。下载在后台运行并从当前曲目开始。
dialog-add-duplicates-title = 已在播放列表中
dialog-add-duplicates-some = 其中一些歌曲已在 “{ $title }” 中。仍然添加吗？
dialog-add-duplicates-body =
    { $count ->
       *[other] { $more ->
            [0] 这 { $count } 首已在 “{ $title }” 中：{ $songs }。仍然添加吗？
           *[other] 这 { $count } 首已在 “{ $title }” 中：{ $songs }，另有 { $more } 首。仍然添加吗？
        }
    }
dialog-add-anyway = 仍然添加
dialog-skip-duplicates = 跳过重复
dialog-lyrics-title = 搜索歌词
dialog-lyrics-field-title = 标题
dialog-lyrics-hint-title = 歌曲标题
dialog-lyrics-field-artist = 艺术家
dialog-lyrics-hint-artist = 艺术家名称
dialog-lyrics-field-album = 专辑
dialog-lyrics-hint-album = 可选
dialog-lyrics-field-duration = 时长
dialog-lyrics-hint-duration = 例如 3:45
dialog-lyrics-search = 搜索
dialog-lyrics-import = 导入文件…
dialog-lyrics-searching = 正在搜索…
dialog-lyrics-no-results = 没有找到歌词。试试改标题或艺术家，或导入一个文件。
dialog-lyrics-import-empty = 该文件里没有可用的歌词。
dialog-lyrics-import-failed = 无法读取文件：{ $error }
dialog-lyrics-import-too-large = 该文件作为歌词太大（超过 { $limit } MB）。
dialog-lyrics-import-not-utf8 = 该文件不是 UTF-8 或 UTF-16 文本，无法当作歌词读取。
dialog-lyrics-search-failed = 无法连接歌词服务。请检查网络后再试。
dialog-lyrics-file-filter = 歌词
lyrics-source-local-file = 本地文件
dialog-lyrics-lines =
    { $count ->
        [one] { $count } 行
       *[other] { $count } 行
    }
dialog-export-playlist = 导出播放列表
dialog-export-csv = 另存为 CSV…
dialog-export-json = 另存为 JSON…
dialog-export-extension = 此格式请使用 .{ $extension } 扩展名。

dialog-move-downloads-title = ytm-rs 现已更名为 Aeri
dialog-move-downloads-body = 你下载的音乐在旧文件夹中。要移到新文件夹吗？
dialog-move-downloads-from = 旧文件夹
dialog-move-downloads-to = 新文件夹
dialog-move-downloads = 移到 Aeri
dialog-move-downloads-keep = 保留旧文件夹
dialog-move-downloads-moving = 正在移动你的音乐…
dialog-pair-phone-title = 配对手机
dialog-pair-phone-body = 在手机上打开“设置 › 电脑”并输入此代码。该代码两分钟内有效。
dialog-pair-phone-left = 剩余 { $time }
dialog-pair-phone-out = 该代码已过期。
dialog-pair-phone-new = 新代码
dialog-pair-phone-address =
    { $count ->
        [one] 如果你的手机没有列出这台电脑，请在那里输入此地址：{ $address }
       *[other] 如果你的手机没有列出这台电脑，请在那里输入以下地址之一：{ $address }
    }
dialog-pair-phone-firewall = 如果手机无法连接，可能是此计算机的防火墙阻止了连接。请允许来自您网络的 TCP 端口 { $port }。
