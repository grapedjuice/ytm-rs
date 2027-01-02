### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = 播放
settings-lyrics = 歌词
settings-appearance = 外观
settings-connections = 连接
settings-account = 账号
settings-general = 常规
settings-keyboard-shortcuts = 键盘快捷键
settings-about = 关于
settings-content-and-ratings = 内容与分级
settings-advanced = 高级
# The headings the categories are grouped under, down the side.
settings-group-listening = 收听
settings-group-look = 外观
settings-group-accounts = 账号
settings-group-app = 应用
settings-group-more = 更多
settings-section-text = 文字与大小
settings-section-layout = 布局
settings-section-motion = 动态效果
settings-section-between-songs = 歌曲之间
settings-section-translation = 翻译与拉丁字母转写
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = 搜索结果
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = 内容
settings-colours = 颜色
settings-no-match = 没有与“{ $query }”匹配的设置
settings-title = 设置
settings-search-box = 搜索设置
settings-clear = 清除
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = 重启后应用

## Account

settings-signed-in-desc = 使用 Google 登录。您的主页、图书馆和点赞都来自此帐户。在 Windows 凭证管理器中加密保存。
settings-signed-in-desc-system = 使用 Google 登录。您的主页、图书馆和点赞都来自此帐户。保存在系统密钥环中；如果用不了，就保存在只有你能读取的文件里。
settings-sign-out = 退出
settings-channel = 频道
settings-channel-desc = 您的 Google 帐户及其管理的每个 YouTube 频道都有自己的库、喜欢、历史记录和推荐。
settings-not-signed-in = 未登录
settings-not-signed-in-desc = 登录以获取您的主页、图书馆和点赞。
settings-sign-in-with-google = 使用 Google 登录
settings-sign-in-finish = 在打开的窗口中完成登录。
settings-sign-in-with-cookies = 用 Cookie 登录
settings-sign-in-with-cookies-desc = 粘贴浏览器里 youtube.com 或 music.youtube.com 的 Cookie 请求头。
settings-paste-cookies = 粘贴 Cookie
settings-open-in-browser = 在浏览器中打开
settings-cookie-instructions = 在浏览器的隐私窗口登录 youtube.com 或 music.youtube.com，并打开开发者工具（F12，Mac 上为 ⌥⌘I）。在 Network 中重新加载页面，点击任意请求并复制它的 Cookie 请求头。然后不要退出登录，直接关掉隐私窗口，这样浏览器就不会再使用那次登录。
settings-cookie-hint = Cookie 请求头（SAPISID=…; SID=…）
settings-sign-in = 登录
settings-no-channel = { $name }（无通道）
settings-another-channel = 另一个频道
settings-channel-not-during-transfer = 传输运行时不会
settings-switching = 切换…
settings-music-premium = 我的账号拥有 YouTube Music Premium
settings-music-premium-desc = 如果在登录 Music Premium 时歌曲开始播放较慢，请开启此项。歌曲将通过更快的内置播放器启动；若 YouTube 拒绝某首歌，则会按常规方式播放。

## Playback

settings-autoplay = 自动播放
settings-autoplay-desc = 当队列结束时继续播放类似的歌曲。
settings-autoplay-from = 自动播放来源
settings-autoplay-from-desc = 收音机播放风格相近的歌曲。相关推荐每次从“猜你喜欢”中添加一首歌，让音乐更丰富多变。
settings-pick-up-queue = 从其他设备接续队列
settings-pick-up-queue-desc = 当此处没有播放时，将您在手机或其他地方上次播放的队列以暂停状态取回。需要 Premium。
settings-resume-on-open = 打开应用时继续播放
settings-resume-on-open-desc = 从上次停下的地方继续播放最后一首歌，应用在登录时从托盘启动时也一样。
settings-shuffle-mode = 随机播放模式
settings-shuffle-mode-desc = “均衡”会将艺人和专辑均匀分布在队列中。“纯随机”则使用普通的随机打乱，不控制艺人间距。
settings-shuffle-mode-balanced = 均衡
settings-shuffle-mode-random = 纯随机
settings-shuffle-unplayed-albums = 只随机播放专辑中尚未播放的曲目
settings-shuffle-unplayed-albums-desc = 在播放专辑时打开随机播放，接下来只会打乱此队列里还没开始播放的曲目。
settings-smart-shuffle = 智能随机播放
settings-smart-shuffle-desc = 允许将随机播放切换为智能随机，按设定间隔穿插与当前歌曲相似的曲目。关闭后会移除穿插的推荐曲目，并将随机按钮保持为两态。
settings-shuffle-off = 随机播放已关闭
settings-shuffle-tip-off = 随机播放已关闭（单击以开启）
settings-shuffle-tip-off-menu = 单击以随机播放 · 右键查看选项
settings-shuffle-tip-on = 随机播放已开启（单击以关闭）
settings-shuffle-tip-on-smart = 随机播放已开启（单击切换为智能随机播放）
settings-shuffle-tip-smart = 智能随机播放已开启（单击以关闭）
settings-smart-shuffle-interval = 智能随机间隔
settings-smart-shuffle-interval-desc = 穿插一首推荐曲目前播放的队列歌曲数（默认：3）。
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } 首歌曲
       *[other] { $count } 首歌曲
    }
settings-gapless-playback = 无缝播放
settings-gapless-playback-desc = 连续播放歌曲，中间不停顿，适合本就连在一起的专辑和现场录音。
settings-crossfade-songs = 淡入淡出歌曲
settings-crossfade-songs-desc = 将每首歌曲的结尾融合到下一首歌曲的开头。
settings-crossfade-length = 淡入淡出长度
settings-crossfade-style = 交叉淡化方式
settings-crossfade-style-desc = 匀速混合、让淡入淡出的起止更平滑，或在接近中间时切换低音。
settings-crossfade-linear = 线性
settings-crossfade-smooth = 平滑
settings-crossfade-bass-swap = 低音切换
settings-crossfade-when-skipping = 跳过时交叉淡入淡出
settings-crossfade-when-skipping-desc = 当您向前跳时，也会淡入下一首歌曲。返回或选择一首歌曲仍然会立即切换。
settings-skip-silence = 跳过结尾的静音
settings-skip-silence-desc = 歌曲在后半段安静几秒时，就接着放下一首。会跳过很长的静音结尾，以及后面的隐藏曲目。
settings-keep-screen-on = 播放音乐时保持屏幕常亮
settings-keep-screen-on-desc = 播放歌曲时，应用会像播放音乐视频一样请求系统保持屏幕常亮。无论是否开启，播放音乐都会请求电脑不要进入睡眠。
settings-double-click-play = 双击播放歌曲
settings-double-click-play-desc = 单击歌曲行只会高亮显示而不会进入选择模式；双击（或单击封面上的播放图标）即可播放。按住 Ctrl 单击、按住 Shift 单击或使用“选择”仍可选中多行。
settings-queue-up-next = 添加到队列时插播在下一首
settings-queue-up-next-desc = 将添加到队列的曲目按添加顺序排在剩余播放列表和自动播放歌曲之前。关闭时，它们会排在下一首自动播放歌曲之前；如果没有自动播放歌曲，则排在末尾。
settings-keep-queued-on-play = 播放其他内容时保留队列歌曲
settings-keep-queued-on-play-desc = 将通过“下一首播放”或“添加到队列”加入的曲目保留在新播放列表、专辑或歌曲之前，而不是清空它们。
settings-hide-disconnected-outputs = 隐藏不可用的音频输出
settings-hide-disconnected-outputs-desc = 隐藏未连接显示器的已断开 HDMI 和 DisplayPort 音频输出。
settings-hide-explicit-songs = 隐藏露骨歌曲
settings-hide-explicit-songs-desc = 将标记为 E 的歌曲保留在列表、搜索、队列和自动播放之外。那些已经玩完了。
settings-hidden-artists = 已隐藏的艺人
settings-hidden-artists-none = 没有已隐藏的艺人。要隐藏艺人，请在其页面或歌曲菜单中使用“隐藏艺人”。
settings-hidden-songs = 已隐藏的歌曲
settings-hidden-songs-none = 没有已隐藏的歌曲。要隐藏歌曲，请在其菜单中使用“隐藏歌曲”。
settings-personal-search = 个性化搜索结果
settings-personal-search-desc = YouTube Music 会根据您的账号排序歌曲、视频和最佳匹配结果。关闭后将按未登录状态返回，往往更容易找到精确标题。
settings-playlist-suggestions = 播放列表中的推荐歌曲
settings-playlist-suggestions-desc = 在你自己的播放列表下方，显示 YouTube Music 为它们推荐的歌曲，每首旁边都有添加按钮。
settings-show-podcasts = 显示播客
settings-show-podcasts-desc = 播客节目和剧集：首页、搜索结果以及您保存在媒体库中的播客过滤器。
settings-show-comments = 显示评论
settings-show-comments-desc = 正在播放的“评论”选项卡，位于“下一个”和“歌词”旁边：人们对这首歌的评价（热门或最新）以及回复。登录后，您还可以评论、回复和点赞。
settings-use-youtubes-restricted-mode = 使用YouTube的受限模式
settings-use-youtubes-restricted-mode-desc = 更严格：YouTube 还忽略了它认为成熟的其他任何内容，而不仅仅是露骨的歌曲。适用于从现在开始加载的页面。

## Song ratings

settings-song-ratings = 歌曲评分
settings-ratings-player-button = 播放器中的“不喜欢”按钮
settings-ratings-player-button-desc = 在心形旁边显示大拇指向下按钮。
settings-ratings-list-icons = 歌曲列表中的评级图标
settings-ratings-list-icons-desc = 在持续时间旁边显示评分。将鼠标悬停在未评级的歌曲上即可显示其“赞”按钮。
settings-ratings-dim-disliked = 昏暗不喜欢的歌曲
settings-ratings-dim-disliked-desc = 在歌曲列表中以柔和的颜色显示不喜欢的歌曲。
settings-ratings-skip-disliked = 不喜欢跳到下一首
settings-ratings-skip-disliked-desc = YouTube Music确认不喜欢后前进。 Listen中的嘉宾一起跟随主持人的播放。
settings-ratings-dislike-notices = 不喜欢通知
settings-ratings-dislike-notices-desc = 保存或删除不喜欢的内容时显示消息。
settings-ratings-unlike-notices = 喜欢删除通知
settings-ratings-unlike-notices-desc = 在将删除发送到 YouTube Music 之前显示撤消按钮。
settings-ratings-safe-likes = 安全喜欢的歌曲
settings-ratings-safe-likes-desc = 按住“赞”按钮可删除“赞”。
settings-ratings-hold-to-remove = 按住可删除类似

## Sound

settings-sound = 声音
settings-volume-normalization = 音量标准化
settings-logarithmic-volume = 对数体积
settings-logarithmic-volume-desc = 将音量滑块放置在耳朵听到响度的位置，这样安静的水平就不会被挤压到前几个像素中。
settings-volume-step = 音量步进
settings-volume-step-desc = 鼠标滚轮一格，或音量加/减一次，音量会变动多少。
settings-fade-when-pausing = 暂停时淡出音量
settings-fade-when-pausing-desc = 暂停时在 0.2 秒内逐渐降低音量，继续播放时恢复音量。关闭后会立即暂停和继续播放。
settings-high-quality-audio = 高品质音频
settings-high-quality-audio-desc = 对于 YouTube Premium 帐户，速度为 256 kbps，而不是 128 kbps。从下一首歌曲开始应用。
settings-output-device = 播放到
settings-output-device-desc = 音乐在哪里播放：这台电脑的扬声器或耳机，或你网络上的音箱（需打开 在你的网络上寻找音箱）。选中的不在时，在它回来之前使用 Windows 默认设备。
settings-output-device-desc-system = 音乐在哪里播放：这台电脑的扬声器或耳机，或你网络上的音箱（需打开 在你的网络上寻找音箱）。选中的不在时，在它回来之前使用系统默认设备。
settings-pinned-devices = 已固定的设备
settings-pinned-devices-desc = 固定两块声卡；键盘快捷键可在它们之间切换播放。快捷键在设置 > 键盘快捷键里设置。
settings-pin-a = 固定 A
settings-pin-b = 固定 B
settings-pin-none = 未固定
settings-this-computer = 这台电脑
settings-on-your-network = 在你的网络上
settings-playing-on = 正在 { $name } 上播放
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = 播放设备：{ $name }
settings-connecting-to = 正在连接到 { $name }…
settings-couldnt-play-on = 无法在 { $name } 上播放：改在这台电脑上播放
settings-windows-default = Windows 默认
settings-system-default = 系统默认
settings-not-connected = { $name }（未连接）
settings-normalization-off-desc = 歌曲按制作时的音量播放。“正常”把它们都调到同一音量，“大声”调到同一个更高的音量，“安静”调到同一个更低的音量。
settings-normalization-loud-desc = 歌曲以相同、更高的音量播放，比正常高 3 dB：大声的歌少降一点，小声的歌最多提高 6 dB。
settings-normalization-normal-desc = 歌曲以相同的音量播放：大声的歌曲被调低，如 YouTube Music，而安静的歌曲则调高 6 dB。
settings-normalization-quiet-desc = 歌曲以相同的较低音量播放：大声的歌曲进一步降低，因此安静的歌曲很少需要调高。
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = 此歌曲：YouTube 未提供响度数据，将按原样播放。
settings-normalization-song-level = 此歌曲：已处于目标音量。
settings-normalization-song-up = 此歌曲：已提高 { $db } dB。
settings-normalization-song-down = 此歌曲：已降低 { $db } dB。
settings-headphone-crossfeed = 耳机交叉馈送
settings-headphone-crossfeed-desc = 让每只耳朵都能听到另一侧的一点低音，例如来自您前面的扬声器的低音，这样通过耳机将很难移至一侧的歌曲更容易被耳朵听到。
settings-mono-audio = 单声道音频
settings-mono-audio-desc = 在每只耳朵中播放两个频道：用于一只耳塞，或用一只耳朵聆听。
settings-balance = 平衡
settings-balance-desc = 将声音移向左耳或右耳。总体而言，它的声音保持不变：它移动的一侧变得更响亮，而另一侧则变得更安静。
settings-centre = 中心

## Equalizer

settings-equalizer = 均衡器
settings-equalizer-desc = 将声音塑造为从深沉的低音到高音。只有您听到的内容会发生变化：下载或其他人听到的内容不会发生变化。
settings-preset = 预设
settings-custom = 自定义
settings-equalizer-preset = 均衡器预设
# The equalizer's presets.
settings-eq-flat = 平直
settings-eq-bass-boost = 低音增强
settings-eq-treble-boost = 高音增强
settings-eq-vocal = 人声
settings-eq-rock = 摇滚
settings-eq-pop = 流行
settings-eq-electronic = 电子
settings-eq-acoustic = 原声
settings-eq-classical = 古典
settings-eq-late-night = 深夜
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = 均衡器频段低音中高音频率
settings-prevent-clipping = 防止削波
settings-prevent-clipping-desc = 将所有声音调低到乐队增强的程度，这样大声的歌曲就不太可能发出噼啪声。
settings-0-db = 0 分贝

## Speed and effects

settings-playback-speed = 速度与效果
settings-playback-speed-desc = 加快、放慢、变调、加入混响或增强低音播放歌曲，也可通过播放栏中的按钮调整。歌词保持同步。除你要求记住的歌曲外，每次启动 Aeri 时恢复正常。
settings-speed = 速度
settings-podcast-speed = 播客倍速
settings-podcast-speed-desc = 播客单集改用此速度播放，并在重新启动 Aeri 后保持不变。播放单集时，播放栏中的倍速会调整此设置。
settings-keep-pitch = 保持音高
settings-keep-pitch-desc = 加快或放慢，但不会变高或变低。关闭后，音高会随速度变化，像唱片一样。
settings-transpose = 变调
settings-transpose-desc = 在保持相同速度的情况下按半音升高或降低音调。12 为一个八度。
settings-reverb = 混响
settings-reverb-desc = 歌曲听起来像在房间或大厅中演奏。只有您能听到：下载文件不会包含该效果。
settings-reverb-room-size = 空间大小
settings-reverb-room = 房间
settings-reverb-hall = 大厅
settings-reverb-big-hall = 大礼堂
settings-bass-desc = 在均衡器之上增强低频。仅你能听到：下载的文件不会包含此效果。
settings-playback-speed-jam-note = 当你陷入困境时恢复正常，这样每个人都会听到同一首歌。
settings-playback-speed-phone-note = 当前正在你的手机上播放，使用手机自身的速度且不带这些效果。切回本电脑播放时效果会恢复。
settings-remembered-songs = 已记住的歌曲
settings-remembered-eq = 均衡器：{ $preset }
settings-remembered-forget = 清除
settings-remembered-forget-all = 全部清除
settings-remembered-count =
    { $count ->
        [one] { $count } 首歌曲
       *[other] { $count } 首歌曲
    }
settings-sources = 来源
settings-sources-empty = 添加你自己的音频来源后，来源里有的歌就会从那里播放。Aeri 不提供任何来源。
settings-sources-note = 按此顺序询问，并且先于 YouTube Music。更改从下一首歌开始生效。
settings-sources-downloads = 从来源下载
settings-sources-downloads-desc = 你下载的歌如果来源里有，就从来源获取。除非下载设为 MP3，否则保留原始文件。无损文件可能大十倍甚至更多，自动下载的歌也一样。
settings-source-address = 来源地址
settings-source-add = 添加
settings-source-kept-note = 地址保存在 Windows 凭证管理器中；如果用不了，就保存在只有你能读取的文件里。
settings-source-kept-note-system = 地址保存在系统密钥环中；如果用不了，就保存在只有你能读取的文件里。
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = 已添加 { $name }（{ $host }）。
# Under the source address, when it can't be added.
settings-source-bad-address = 这不是来源可以使用的地址。
settings-source-insecure = 请使用 https:// 地址。普通的 http:// 只在这台电脑或家庭网络上可用。
settings-source-unreachable = 无法连接到该地址。它可能已停止，或被你的网络或互联网服务商拦截。
settings-source-not-a-source = 该地址没有按来源的方式应答。
settings-source-no-search = 该来源无法查找歌曲，因此不能使用。
settings-source-declined = 此来源不接受来自 Aeri 的请求。
settings-source-already-added = 该来源已在你的列表中。
settings-source-save-failed = 无法保存你的来源：{ $error }
settings-source-answered = 此来源已响应。

## Music videos

settings-music-videos = 音乐视频
settings-songs-not-videos = 播放歌曲，而不是音乐视频
settings-songs-not-videos-desc = 当 YouTube Music 有一个官方音乐视频时，它会播放其歌曲（专辑录音）：没有前奏、小品或纯视频编辑。列表仍然显示它们所持有的内容。
settings-show-music-videos = 显示音乐视频
settings-show-music-videos-desc = 音乐视频作为移动视频播放，有自己的声音，没有歌词。歌曲原位播放时关闭，歌曲在播放时没有歌曲和视频开关；音乐视频保留他们的。
settings-video-quality = 视频质量
settings-video-quality-desc = 音乐视频播放得如此锐利，或者视频播放时最接近它。 1080p 的工作量大约是 720p 的三倍，速度较慢的计算机可能无法跟上。
settings-ambient-light = 环境光
settings-ambient-light-desc = 现在播放带有视频周围颜色的发光效果。
settings-animated-covers = 动画封面
settings-animated-covers-desc = 某些专辑的封面会移至“正在播放”，其中 Apple Music 提供了这些专辑的剪辑。找到它们会将每首歌曲的标题和艺术家发送到 Apple Music。
settings-hide-videos-in-search = 隐藏搜索中的视频
settings-hide-videos-in-search-desc = 搜索结果中仅包含歌曲、专辑、艺术家和播放列表。
settings-home-music-videos = 在首页显示音乐视频
settings-home-music-videos-desc = 在首页动态中包含音乐视频分区和视频，而不是把它们藏起来。
settings-widescreen-home-videos = 首页使用宽屏缩略图
settings-widescreen-home-videos-desc = 首页的音乐视频以 16:9 宽屏显示，而不是裁成正方形。
settings-skip-non-music-parts = 跳过非音乐部分
settings-skip-non-music-parts-desc = 跳过音乐视频中的谈话、短剧和赞助商中断，如 SponsorBlock 社区所标记。专辑里的歌曲都没有。

## Lyrics

settings-romanization = 拉丁字母转写
settings-romanization-desc = 日语、韩语、中文、西里尔字母和其他拉丁字母文字。当来源有歌词时，与歌词同步。
settings-skip-romanization = 不对这些语言进行罗马音标注
settings-skip-romanization-desc = 对这些语言保留原始文字，即使歌词来源未标注语言也是如此。翻译功能仍可正常使用。
settings-roman-only = 仅显示罗马音歌词
settings-roman-only-desc = 用罗马音替换每一行。没有罗马音的地方保留原文。
settings-translation = 翻译
settings-translation-desc = 优先使用歌词自带的译文。否则由 Unison 翻译，失败时使用 Google。
settings-translate-into = 翻译语言
settings-translate-fallback = 备用翻译语言
settings-translate-fallback-desc = 当歌曲歌词已是主翻译语言时使用。
settings-translate-fallback-none = 无
settings-skip-translation = 不翻译这些语言
settings-skip-translation-desc = 保留这些语言的原歌词。罗马音仍然可用。
settings-lyrics-look = 歌词样式
settings-lyrics-look-desc = 使用另一个已安装主题的歌词样式，而应用的其余部分保留你当前的主题。
settings-text-size = 文字大小
settings-text-size-desc = 放大或缩小歌词。在主题本身的大小之上工作。
settings-larger = 更大
settings-smaller = 较小
settings-line-weight = 字重
settings-line-weight-desc = 歌词有多粗，用来代替主题自己的字重。
settings-theme-default = 主题默认
settings-lyrics-font = 歌词字体
settings-lyrics-font-desc = 只用于歌词行。罗马音和翻译仍使用应用字体。
settings-lyrics-font-app = 应用字体
settings-weight-light = 细
settings-weight-regular = 常规
settings-weight-medium = 中等
settings-weight-semibold = 半粗
settings-weight-bold = 粗体
settings-weight-extra-bold = 特粗
settings-translation-size = 译文大小
settings-translation-size-desc = 把歌词旁边的译文和罗马音放大或缩小。100% 是主题自己的大小。
settings-quick-line-changes = 快速切换歌词行
settings-quick-line-changes-desc = 下一行快速卡入到位，Better Lyrics 方式。关闭后，每个主题都按照自己的节奏移动。
settings-lyrics-full-frame-rate = 屏幕刷新率下的歌词
settings-lyrics-full-frame-rate-desc = 同步歌词的动画效果与屏幕刷新的速度一样快，例如 144 Hz 显示器上的帧速率为 144 fps，而不是 60。在快速屏幕上更流畅，可用于更多的 CPU 和图形工作。

## Lyrics timing

settings-lyrics-timing = 歌词时间轴
settings-timing-offset = 时序偏移
settings-timing-offset-desc = 将所有歌词向后移动 (+) 或向前移动 (−)。
settings-word-synced-trim = 字同步修剪
settings-word-synced-trim-desc = 音节和词同步歌词的额外转换。
settings-line-synced-trim = 线同步修剪
settings-line-synced-trim-desc = 行同步歌词的额外移位。
settings-later = 稍后
settings-earlier = 早些时候

## Lyrics sources

settings-netease-source-desc = 按歌名、艺人和时长在网易云音乐上查找歌曲。对中文歌曲表现出色，通常还提供中文翻译和罗马音。
settings-lyrics-sources = 歌词来源
settings-lyrics-sources-note = 按此顺序尝试。关闭其中一项即可跳过它；在正在播放的 ⋯ 菜单里可以为单首歌曲选择其他来源。
settings-lyrics-sources-no-key = Better Lyrics、BiniLyrics、QQ Music (Portato) 和 KuGou (Legato) 仅在官方 Aeri 发行版中可用。其他来源在此处也能正常使用。
settings-lower = 降低
settings-higher = 更高

## Appearance

settings-mode-desc-windows = 任何主题的浅色或深色页面。系统遵循Windows的应用程序模式。现在播放仍然是黑暗的，在专辑封面上。
settings-mode-desc = 任何主题的浅色或深色页面。系统遵循您的系统设置。现在播放仍然是黑暗的，在专辑封面上。
settings-mode = 模式
settings-accent-desc-file = 遵循 theme.conf 中的颜色：重音、文本以及背景（如果您愿意）。保存文件，应用程序将在几秒钟内运行。 wallust 或 pywal 也可以写。
settings-accent-desc-windows = 主题的颜色、您的 Windows 强调色、颜色文件或您选择的颜色。
settings-accent-desc = 主题的颜色、颜色文件或您选择的颜色。
settings-accent-colour = 强调色
settings-edit-file = 编辑文件
settings-custom-accent-colour = 自定义强调色
settings-accent-coloured-controls = 强调色控件
settings-accent-coloured-controls-desc = 播放按钮和音量滑块采用强调色，就像进度线一样。
settings-always-show-seek-knob = 始终显示搜索旋钮
settings-always-show-seek-knob-desc = 进度线上的旋钮保持向上状态，不仅是当您指向它时，在有进度线上的主题中也是如此。
settings-waveform-seek-bar = 波形进度条
settings-waveform-seek-bar-desc = 在“正在播放”的进度条上，以及在其他界面将指针移到进度条上时，查看整首歌的响度变化。歌曲下载完成后即会显示。
settings-quality-badge = 在歌名旁显示音质
settings-quality-badge-desc = 将音质标识显示在歌曲标题旁，而不是“正在播放”的顶部标题栏中。
settings-centered-search-bar = 居中搜索栏
settings-centered-search-bar-desc = 将搜索框置于顶部栏中央，而不是导航按钮旁边。
settings-artist-column = 歌曲列表中的艺术家列
settings-artist-column-desc = 在较宽的歌曲列表里，把艺术家显示在单独一列，而不是标题下面。
settings-playlist-track-numbers = 播放列表中的曲目编号
settings-playlist-track-numbers-desc = 在播放列表中于每首歌曲封面左侧显示其序号。
settings-hide-covers = 隐藏封面图
settings-hide-covers-desc = 将所有封面保留为中性色块且不获取图片，使背景与强调色来自主题而非歌曲。
settings-animated-background = 动画背景
settings-animated-background-desc = 专辑艺术在背景移动的主题中慢慢地漂移到一切后面。
settings-background-speed = 背景速度
settings-background-speed-desc = 在背景会动的主题里，背景漂移有多快。100% 是主题自己的速度。
settings-faster = 更快
settings-slower = 更慢
settings-background-brightness = 背景亮度
settings-background-brightness-desc = 让正在播放和各页面后面的封面更亮或更暗。100% 是主题自己的亮度。
settings-brighter = 更亮
settings-darker = 更暗
settings-animation-speed = 动画速度
settings-animation-speed-desc = 页面、菜单和面板移动及淡入的速度。歌词仍与歌曲保持同步。100% 为主题默认速度。
settings-high-refresh = 高刷新率
settings-high-refresh-desc = 播放与动画以屏幕的刷新率运行（例如 120 fps）。窗口可见时会消耗更多电量。
settings-smooth-scrolling = 平滑滚动
settings-smooth-scrolling-desc = 鼠标滚轮每一格平滑滑动。关闭后每格立即滚动。触控板在两种情况下滚动方式相同。
settings-always-show-scrollbars = 始终显示滚动条
settings-always-show-scrollbars-desc = 即使在隐藏滚动条的主题中也显示滚动条。
settings-compact-collection-actions = 紧凑的播放列表标题栏操作
settings-compact-collection-actions-desc = 将“媒体库”和“下载”改为图标按钮，将“选择”和“电台”移入更多菜单，并将搜索框和“排序”单独放在歌曲列表上方一行。
settings-rubber-band-scrolling = 橡皮筋滚动
settings-rubber-band-scrolling-desc = 页面可以拉过顶部或底部再弹回来。关闭后会停在两端。
settings-flat-background = 纯色背景
settings-flat-background-desc = 页面和正在播放后面只用一种颜色，没有专辑封面，也没有渐变。
settings-flat-background-colour = 背景颜色
settings-frosted-glass = 磨砂玻璃
settings-frosted-glass-desc = 在使用菜单和浮动栏的主题中，菜单和浮动栏会模糊其后面的内容。关闭，它们更坚固一些。
settings-np-playlist = 在“正在播放”中显示播放列表链接
settings-np-playlist-desc = 隐藏“接下来”时，在顶部标题栏显示当前播放列表。点击名称即可定位当前歌曲。
settings-up-next-beside-lyrics = 在歌词旁显示接下来播放
settings-up-next-beside-lyrics-desc = 在“正在播放”中，“歌词”和“队列”按钮（以及 L 和 Q 键）可同时开启，队列会显示在歌词旁的一列中。需要较宽的窗口以及支持在歌词旁显示封面的主题。
settings-np-look = “正在播放”样式
settings-np-look-desc = “正在播放”界面展示歌曲的方式。点击封面下方的圆点也可以切换。
settings-np-rest = 淡出控制元素
settings-np-rest-desc = 在“正在播放”中播放音乐且无操作时，按钮、播放栏和鼠标指针会逐渐淡出。移动鼠标即可恢复显示。
settings-lyrics-hide-bar = 显示歌词时隐藏播放栏
settings-lyrics-hide-bar-desc = 在“正在播放”中显示歌词时，播放栏会自动滑出隐藏。将指针移至窗口底部即可重新显示。
settings-lyrics-hide-title = 显示歌词时隐藏标题和艺人
settings-lyrics-hide-title-desc = 在“正在播放”中显示歌词时，仅单独显示封面。
settings-classic-title-bar = 经典标题栏
settings-classic-title-bar-desc = 方形窗口按钮排在右上角，而不是嵌在凹槽里。正在播放的按钮和账号按钮在它们旁边。
settings-pulse-with-the-music = 与音乐一起脉动
settings-pulse-with-the-music-desc = 在背景移动的主题中，背景随着节拍而膨胀。
settings-visualizer = 可视化
settings-visualizer-desc = 正在播放底部的条形会随音乐起伏，使用强调色。
settings-dim-bright-covers = 昏暗明亮的封面
settings-dim-bright-covers-desc = 当专辑封面明亮时使背景变暗，以便其上的歌词和标题易于阅读。深色封面保持原样。
settings-font = 字体
settings-font-desc = 对于整个应用程序和歌词。此电脑上安装的任何字体都可以使用，例如专为您的语言而设计的。
settings-themes = 主题
settings-themes-included-note = 每个主题都会重新设计背景、歌词、封面、播放栏以及应用的其余部分，且上方所有设置在每个主题中都有效。Aeri 自带这两个主题，你可以在下方安装更多。
settings-zoom = 缩放
settings-zoom-desc = 使一切变大或变小。 Ctrl + 加号和 Ctrl + 减号执行相同操作，Ctrl + 0 返回到 100%。
settings-window-material-desc = Windows 11 的材料位于页面后面，代替主题背景。
settings-window-material-desc-needs-opengl = Windows 11 的材料在页面后面。需要 OpenGL，而不是 Vulkan。
settings-window-material = 窗户材质
settings-window-material-restart-desc = 窗口从下一次开始时获取新材料。
settings-themes-font = 主题的字体
settings-installed-on-this-pc = 已安装在此电脑上
settings-looking-for-fonts = 正在寻找字体...

## Mini player

settings-pill-mini-player-desc = 实验性的。一个小药丸，当您指向它时就会显示其控件。双击它可查看完整窗口。
settings-pill-mini-player-desc-needs-opengl = 实验性的。一个小药丸，当您指向它时就会显示其控件。需要 OpenGL，而不是 Vulkan。
settings-mini-player = 迷你播放器
settings-auto-mini-player = 失去焦点时切换到迷你播放器
settings-auto-mini-player-desc = 切换到其他应用时，窗口会变成迷你播放器。回到 Aeri 会恢复完整窗口；点击迷你播放器则保持迷你播放器。
settings-pill-mini-player = 药丸迷你播放器
settings-mini-autohide = 自动隐藏控件
settings-mini-scroll-action = 滚轮操作
settings-mini-scroll-action-desc = 在迷你播放器上滚动鼠标滚轮时执行的操作。
settings-mini-scroll-volume = 音量
settings-mini-scroll-seek = 调整进度
settings-mini-swipe = 滑动到角落
settings-mini-autohide-desc = 歌词模式下，顶栏和播放控件滑开，只留下歌词。指向迷你播放器时它们会回来。
settings-mini-next-line = 显示下一行歌词
settings-mini-next-line-desc = 空间足够容纳两行时，在当前行下方以较暗的颜色显示下一行。
settings-mini-translation = 显示歌词翻译
settings-mini-translation-desc = 歌词里打开翻译后，卡片上会在每行下方显示翻译，药丸上则用翻译替换该行。
settings-mini-pill-extended = 歌词模式下保持药丸展开
settings-mini-pill-extended-desc = 显示歌词时，迷你播放器保持悬停时的宽度，一行有更多空间。指向它仍会显示控件。
settings-mini-pill-snap = 拖动后自动贴靠
settings-mini-pill-snap-desc = 将胶囊拖放到屏幕角落或顶部、底部边缘中点附近时，会自动滑入该位置；放到其他地方则停留在原处。
settings-mini-cover-bg = 封面背景
settings-mini-cover-bg-desc = 歌曲封面铺满迷你播放器卡片，在歌词和控件后面变暗。
settings-mini-cover-blur = 封面模糊指数
settings-mini-cover-opacity = 封面不透明度
settings-mini-pill-opacity = 药丸不透明度
settings-mini-pill-opacity-desc = 药丸背景，以及没有封面时卡片背景的不透明程度。文字、封面和按钮保持不透明。
settings-mini-scale = 迷你播放器缩放
settings-mini-scale-desc = 迷你播放器的文字、封面和控制按钮大小，独立于主窗口缩放。打开迷你播放器时，也可以按 Ctrl + 加号 / 减号 / 0 调整。
settings-keep-on-top = 保持领先
settings-keep-on-top-desc = 迷你播放器位于其他窗口之上。
settings-mini-all-spaces = 在所有桌面上显示
settings-mini-all-spaces-desc = 关闭后，固定的迷你播放器只留在一个桌面上。
settings-pill-mini-player-restart-desc = 迷你玩家从下一次开始就会改变风格。
settings-keep-on-top-wayland = 在 Wayland 上保持在最前
settings-keep-on-top-wayland-desc = Wayland 不允许应用把窗口保持在其他窗口之上，所以应用会通过 XWayland 打开。那里的触控板滚动不会惯性滑动，分数缩放时文字可能更糊。
settings-keep-on-top-wayland-restart-desc = 窗口从下次启动起改变。

## App icon

settings-app-icon-note-linux = 更改应用程序菜单、窗口和托盘中的图标
settings-app-icon-note = 更改窗口、任务栏、托盘和开始菜单上的图标
settings-app-icon-note-desktop = 桌面快捷方式是为所有用户安装的，因此会保留安装时的图标
settings-app-icon = 应用程序图标
settings-preview = 预览
settings-preview-desc = 它在任务栏和托盘中的外观。
settings-app-icon-named = 应用程序图标：{ $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = 经典
settings-app-icon-smile-ring = 微笑圆环
settings-app-icon-rust-gear = Rust 齿轮
settings-app-icon-waveform = 波形
settings-app-icon-record = 唱片
settings-app-icon-lit-line = 光轨
settings-app-icon-duet = 二重奏
settings-app-icon-warp = 跃迁

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = 让这台计算机上的 Stream Deck 插件或其他应用控制播放并显示歌词。
settings-stream-deck-playlists = 管理播放列表
settings-stream-deck-playlists-desc = 允许 Stream Deck 插件或其他控制器列出你的播放列表并向其中添加歌曲。
settings-link-phone = 手机上的 Aeri
settings-link = Aeri Link
settings-link-desc = 在家庭网络上通过这台电脑或已配对的手机播放，互相控制并保持两者同步。
settings-link-pair = 配对手机
settings-link-pair-desc = 获取一个用于在手机上输入的代码。两台设备需要在同一网络中。
settings-link-show-code = 显示代码
settings-link-paired = 已与 { $name } 配对。
settings-link-here-now = 当前已连接
settings-link-here-moment = 片刻前曾在线
settings-link-here-minutes =
    { $count ->
        [one] 上次在线于 { $count } 分钟前
       *[other] 上次在线于 { $count } 分钟前
    }
settings-link-here-hours =
    { $count ->
        [one] 上次在线于 { $count } 小时前
       *[other] 上次在线于 { $count } 小时前
    }
settings-link-here-days =
    { $count ->
        [one] 上次在线于 { $count } 天前
       *[other] 上次在线于 { $count } 天前
    }
settings-link-forget = 忘记
settings-link-not-forgotten = 无法永久忘记 { $name }，因此下次启动 Aeri 时它还会回来。
settings-link-your-phone = 你的手机
settings-link-open-there = 在手机上打开 Aeri 以连接
settings-link-reconnecting = 正在重新连接…
settings-link-reconnecting-to = 正在重新连接到 { $name }…
settings-link-not-moved = 无法将音乐移至 { $name }
settings-link-not-back = 无法从 { $name } 切回音乐播放
settings-link-cant-play = { $name } 无法播放此电脑上的文件
settings-link-their-song = { $name } 上的一首歌
settings-link-share-sources = 与 { $name } 共享我的来源
settings-link-share-sources-desc = 通过加密连接将你的来源地址（包含其中的任何密钥）发送到 { $name }。
settings-link-share-sources-left-out =
    { $count ->
        [one] 已排除此电脑本地的 { $count } 个来源。
       *[other] 已排除此电脑本地的 { $count } 个来源。
    }
settings-link-sources-added =
    { $count ->
        [one] 已从 { $name } 添加 { $count } 个来源。已启用，但不会用于下载。
       *[other] 已从 { $name } 添加 { $count } 个来源。已启用，但不会用于下载。
    }
settings-link-share-plays = 与 { $name } 共享我的收听历史
settings-link-share-plays-desc = 通过加密连接将你的播放历史发送给 { $name } 并接收对方的记录。合并后的历史很难再拆分，因此在此处和 { $name } 上都开启之前默认关闭。
settings-link-sync = 立即同步
settings-link-sync-desc = 立即向手机发送此处的更改并获取那边的更改，而无需等待自动同步。
settings-link-sync-done = 已检查所有同步项并通知手机。
settings-lastfm-connected = 将您所玩的内容记录到 { $name } 的个人资料中。
settings-lastfm-allow = 允许在浏览器中打开的 Last.fm 页面上使用 Aeri。
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = Last.fm 未在规定时间内获得授权
settings-lastfm-desc = 将您播放的内容记录到您的 Last.fm 个人资料中。
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = 此 Aeri 构建中无法使用 Last.fm。
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm 已将您退出登录。请在设置中重新连接以继续记录听歌记录。
settings-disconnect = 断开连接
settings-connect = 连接
settings-listenbrainz-connected = 正在将您播放的内容发送到 { $name } 的个人资料。
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = 正在将您播放的内容发送到 { $server } 上 { $name } 的个人资料。
settings-listenbrainz-desc = 将您玩的内容发送到您的 ListenBrainz 个人资料。
settings-user-token = 用户令牌
settings-listenbrainz-token-hint = 粘贴您的 ListenBrainz 用户令牌
settings-listenbrainz-token-link = 在 Listenbrainz.org 上获取您的令牌
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = 请先粘贴您的用户令牌
settings-listenbrainz-token-refused = ListenBrainz 未接受该令牌
settings-listenbrainz-server = 服务器
settings-listenbrainz-server-hint = ListenBrainz 可留空，或粘贴其他服务器的 API 地址
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = 服务器应为网址，例如 https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = 该服务器地址未按 ListenBrainz API 方式响应

## Language

# { $language } is the system's language, in its own name.
settings-language-system = 跟随系统（{ $language }）
settings-language = 语言
settings-language-desc = 应用界面的语言。歌曲标题、名称和 YouTube Music 内容分区使用下方选择的歌曲信息语言。
settings-language-restart-desc = 下次打开应用时将使用新的语言。

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = 歌曲信息
settings-song-info-language = 歌曲信息语言
settings-song-info-language-desc = 歌曲标题、歌手和专辑名称以及 YouTube Music 内容分区的语言，取决于是否有相应翻译。
settings-song-info-country = 排行榜和推荐的国家/地区
settings-song-info-country-desc = 排行榜和推荐内容所面向的国家/地区。
settings-sharing = 分享
settings-youtube-links = 复制为 YouTube 链接
settings-youtube-links-desc = 复制和分享的链接指向 youtube.com，而不是 music.youtube.com。
settings-hidden-home = 首页已隐藏
settings-hidden-home-none = 没有隐藏任何内容。要隐藏首页上的分区，请使用标题旁的 ⋮。
settings-hidden-home-show = 显示

## Window

settings-window = 窗口
settings-window-on-top = 保持窗口置顶
settings-window-on-top-desc = 完整窗口保持在其他窗口之上。迷你播放器有单独的设置。
settings-open-on = 启动页面
settings-open-on-desc = 应用程序启动的页面。图书馆自己的选项卡需要您登录（下载除外）；注销后，应用程序将在主页上打开。
settings-home = 首页
settings-close-to-tray-desc-linux = 在托盘中保留图标。单击 × 隐藏窗口并保持音乐播放。单击该图标可显示或隐藏窗口，或使用菜单显示、隐藏或退出。在 GNOME 等部分桌面上，单击会打开菜单。如果桌面环境支持，在图标上滚动鼠标滚轮可调节音量。单击系统媒体控件中的歌曲也会恢复窗口，按 Ctrl+Q 退出。
settings-close-to-tray-desc-macos = 在菜单栏保留图标。单击 × 将窗口隐藏至此处并继续播放音乐。单击图标可显示或隐藏窗口，右键单击可隐藏、显示或退出。在图标上滚动可调节音量。
settings-close-to-tray-desc = 在托盘中保留图标。单击 × 隐藏窗口并保持音乐播放。单击该图标可显示或隐藏窗口，或右键单击以隐藏、显示或退出。
settings-close-to-tray = 关闭时隐藏到系统托盘
settings-autostart = 登录时打开
settings-autostart-desc = 登录电脑时启动应用。选择“在托盘中”会同时开启“关闭到托盘”。
settings-autostart-off = 关闭
settings-autostart-window = 在窗口中
settings-autostart-minimized = 最小化
settings-autostart-tray = 在托盘中
settings-autostart-failed = 无法更改开机启动设置：{ $error }
settings-tray-click-plays = 点击托盘图标播放或暂停
settings-tray-click-plays-desc = 单击图标后稍候片刻即可播放或暂停，而不会显示或隐藏窗口。双击可显示或隐藏窗口，无播放内容时单击也可。
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = 这个桌面没有可放置图标的托盘。在 GNOME 上，AppIndicator 扩展会添加一个。
settings-song-notifications-desc = 当窗口最小化时在托盘中或其他窗口后面开始播放新歌曲时，会在通知中显示其标题、艺术家和封面。
settings-song-notifications-unavailable = 需要安装的应用程序：Windows 仅在“开始”菜单中显示来自应用程序的通知。
settings-song-notifications = 歌曲通知
settings-media-controls = 媒体控件
settings-media-controls-desc = 在系统的媒体控件里显示歌曲，例如 Windows 在按媒体键和音量键时出现的浮层。关闭后，键盘上的媒体键不再作用到本应用。
settings-close-to-tray-restart-desc = 在Wayland上，窗口只能隐藏在托盘中，并在重新启动后返回。直到那时×将其最小化。
settings-title-bar = 标题栏
settings-title-bar-desc = 谁绘制窗口的标题栏和按钮。自动使用 Aeri，桌面不绘制（GNOME 在 Wayland 上）。
settings-title-bar-restart-desc = 标题栏从下次开始时发生变化。
settings-collapse-sidebar = 折叠侧边栏
settings-collapse-sidebar-desc = 对于狭窄的窗口，仅在侧边栏中显示图标。顶部的菜单按钮具有相同的作用。
settings-draw-with = 用{ $api }抽奖
settings-renderer-restart-desc = 应用程序从下次开始时使用新的渲染器进行绘制。
settings-disable-rtss = 禁用 RTSS 悬浮窗
settings-disable-rtss-desc = 阻止 RivaTuner Statistics Server 在此窗口上显示 FPS 和硬件监控悬浮窗。
settings-settings-file = 设置文件
settings-settings-file-desc = 把偏好设置保存到文件，或从文件导入，例如换到另一台电脑时。登录和账号不在里面，这台电脑的窗口、音频设备和下载文件夹也不在。导入后应用会重新启动。
settings-export-settings = 导出…
settings-import-settings = 导入…
settings-export-settings-title = 导出设置
settings-import-settings-title = 导入设置
settings-rtss-restart-desc = RTSS 悬浮窗设置将在下次启动时生效。

## Downloads

settings-downloads = 下载
settings-downloads-note = 从他们的菜单下载歌曲，或从他们的页面下载整个专辑和播放列表。它们以您帐户获得的最佳质量保存，并标有封面艺术，并可以从文件中播放，甚至可以离线播放。
settings-download-folder = 下载文件夹
settings-change = 改变
settings-open = 打开
settings-download-liked = 下载喜欢的歌曲
settings-download-liked-desc = 你喜欢的歌会马上下载。打开此项时，以及每次启动应用时，尚未下载的喜欢的歌也会下载。仅在已登录时；每首大约 4 MB。
settings-keep-downloaded-playlists = 保持已下载的播放列表同步
settings-keep-downloaded-playlists-desc = 下载播放列表时也会打开“保持已下载”，之后加入的歌也会下载。仅在已登录时可用。
settings-kept-cleanup = 删除离开已保留播放列表的歌曲
settings-kept-cleanup-desc = 歌曲离开保持下载的播放列表，或在打开“下载喜欢的歌曲”时取消喜欢，就会删除该歌曲文件。你自己下载的歌、其他已保留播放列表里的歌，以及打开此设置之前下载的歌都会留下。
settings-folder-per-list = 为每个专辑和播放列表单独创建文件夹
settings-folder-per-list-desc = 从专辑或播放列表的页面或菜单下载时，会将歌曲保存在以其命名的文件夹中。已下载的歌曲保留在原位置。
settings-folder-per-artist = 把专辑放进以艺术家命名的文件夹
settings-folder-per-artist-desc = 打开上面的设置后，专辑文件夹会放进以其艺术家命名的文件夹。每首歌没有同一位艺术家的专辑，以及播放列表，仍留在下载文件夹。已经下载的专辑保持原位。
settings-file-lyrics = 歌词写入文件
settings-file-lyrics-desc = 下载的歌曲会带上你看到的歌词，方便其他播放器使用。带时间的歌词存为 LRC。
settings-file-lyrics-synced = 带时间轴
settings-file-lyrics-plain = 仅歌词
settings-file-lyrics-off = 无
settings-file-format = 文件格式
settings-file-format-desc = 用于今后下载的歌曲。AAC 几乎在哪都能播放。Opus 在同样大小下音质稍好，但有些播放器和设备无法播放。
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3（已转换）
settings-file-format-mp3-desc = 用于今后下载的歌曲。MP3 几乎能在所有播放器和设备上播放，但它是从 YouTube 的流转换而来，所以听起来比 AAC 或 Opus 稍差，文件也更大。
settings-no-opus = 歌曲没有 Opus 时
settings-no-opus-desc = 少数歌曲只有 AAC。
settings-no-opus-aac = 保存为 AAC
settings-no-opus-skip = 跳过
settings-opus-as-ogg = 将 Opus 下载保存为 .ogg
settings-opus-as-ogg-desc = 使用 .ogg 文件扩展名而非 .opus，以便更好地兼容其他播放器。不进行转码；音频、封面、元数据和歌词均保持完全一致。
settings-opus-as-ogg-prompt = 是否同时将现有的 { $count } 个 .opus 文件重命名为 .ogg？
settings-opus-as-ogg-rename = 立即重命名
settings-opus-as-ogg-keep = 保留为 .opus
settings-opus-as-ogg-renamed = 已将 { $count } 个 .opus 文件重命名为 .ogg。

## Network

settings-network = 网络
settings-backup-stream = 歌曲停止时使用备用流
settings-backup-stream-desc = 登录后，如果 YouTube 为验证你是否为机器人而停止播放歌曲（使用 VPN 时可能发生），则使用包含视频的流播放。会消耗更多流量。
settings-local-network = 在你的网络上寻找音箱
settings-local-network-desc = 在您的网络中查找 AirPlay、Chromecast 和 DLNA 扬声器（许多电视和智能显示器都支持）以在其上播放音乐。防火墙可能会询问一次是否允许此应用。
settings-local-network-hint = 防火墙可能会询问是否放行此应用
settings-airplay-searching = 正在寻找音箱…
settings-speakers-searching-more = 正在继续寻找…
settings-speakers-none = 没有找到音箱
settings-backup-stream-prompt-title = 播放已停止
settings-backup-stream-prompt-body = YouTube 为验证你是否为机器人而停止了这首歌。使用 VPN 时可能发生。备用流可以继续播放，但它包含视频，因此会消耗更多流量。
settings-backup-stream-prompt-enable = 启用并重试
settings-backup-stream-prompt-settings = 设置
settings-backup-stream-prompt-dismiss = 暂不
settings-proxy = 代理
settings-proxy-use-system = 使用 Windows 设置
settings-proxy-use-system-system = 使用系统设置
settings-proxy-off = 不使用代理
settings-proxy-desc = 发送 Aeri 通过代理获取的所有内容：歌曲、歌词、登录并一起收听。
settings-proxy-windows-uses = Windows 设置为使用 { $proxy }。
settings-proxy-windows-none = Windows 未设置为使用代理，因此 Aeri 直接连接。
settings-proxy-environment-sets = 环境设置{ $proxy }。
settings-proxy-environment-none = 没有设置HTTPS_PROXY或ALL_PROXY，所以Aeri直接连接。
settings-windows-proxy = Windows代理
settings-system-proxy = 系统代理
settings-proxy-address = 代理地址
settings-address = 地址
settings-saved = 已保存
settings-save = 保存
settings-proxy-password-note = 地址中的密码保存在 Windows 凭证管理器中。
settings-proxy-password-note-system = 地址中的密码保存在系统密钥环中；如果用不了，就保存在只有你能读取的文件里。
settings-checking = 正在检查……
settings-proxy-test-desc = 检查 YouTube Music 是否通过此设置应答。
settings-test-connection = 测试连接
settings-test = 测试
settings-test-working = 工作：YouTube Music 在 { $ms } 毫秒内应答。
settings-test-failed = 未连接：{ $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = 这不是代理地址，例如 http://127.0.0.1:8080
settings-proxy-scheme = 请使用 http:// 或 socks5:// 地址
settings-proxy-no-host = 地址缺少主机
settings-proxy-no-port = 地址缺少端口，例如 :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = { $address } 无响应。代理正在运行吗？
settings-proxy-timed-out = 代理未在规定时间内响应。
settings-proxy-sign-in-refused = 代理未接受用户名或密码。
settings-proxy-not-found = 找不到该代理的地址。
settings-proxy-restart-desc = 下次启动时将使用新的代理设置。
settings-dns = DNS over HTTPS
settings-dns-desc = 通过 HTTPS 而非系统 DNS 解析服务器地址。启用代理时忽略此设置。
settings-dns-desc-macos = 通过 HTTPS 而非系统 DNS 解析服务器地址。启用代理时忽略此设置；在 macOS 上登录窗口仍使用系统 DNS。
settings-dns-system = 使用系统 DNS
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = DNS-over-HTTPS URL
settings-dns-custom-note = 任意符合 RFC 8484 的 DNS-over-HTTPS 服务器地址（https://）。
settings-dns-not-an-address = 这不是有效的 DNS-over-HTTPS URL，例如 https://1.1.1.1/dns-query
settings-dns-scheme = 请使用 https:// 地址
settings-dns-no-host = 该地址需要包含主机名
settings-dns-restart-desc = 新的 DNS 设置将在下次启动时生效。

## Storage

settings-cache-cleared = 缓存已清除：{ $size } 已释放
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = 小于 1 MB
settings-storage = 存储
settings-clearing = 正在清理……
settings-measuring = 测量……
settings-cache = 缓存
settings-clear-cache = 清除缓存
settings-audio-cache = 把播放过的歌留在磁盘上
settings-audio-cache-desc = 你播放过的歌会留在缓存里，再播一次就不用重新下载。已下载的歌仍然优先。关闭后，已保留的歌会一直留着，直到你清除缓存。
settings-audio-cache-limit = 播放过的歌可用空间
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = 已用 { $used } / { $limit }
settings-history = 保留收听记录
settings-history-desc = 记录你播放的内容和收听时长以生成收听统计。除非你通过 Aeri Link 与手机共享，否则仅保存在这台电脑上。关闭后不再记录新内容。
settings-history-data = 收听记录
settings-clear-history = 清除记录
settings-export-history = 导出记录
settings-history-cleared = 已清除收听记录
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] 已导出 { $count } 次播放
   *[other] 已导出 { $count } 次播放
    }

## Keyboard shortcuts

settings-play-pause = 播放/暂停
settings-space = 空间
settings-next-previous-song = 下一首/上一首歌曲
settings-ctrl = Ctrl
settings-volume-up-down = 音量增大/减小
settings-shortcut-seek = 在歌曲中后退 / 前进 5 秒
settings-shortcut-jump = 跳到歌曲的 0%、10% … 90%
settings-shortcut-now-playing = 打开 / 关闭正在播放
settings-shortcut-device = 在两个已固定的输出设备之间切换
settings-shortcut-like = 喜欢正在播放的歌，或取消喜欢
settings-shortcut-command-palette = 命令选项板：页面、设置、播放列表和操作
settings-shortcut-open-settings = 打开设置
settings-shortcut-toggle-window = 显示或隐藏窗口
settings-other-keyboard-shortcuts = 应用内的其他键盘快捷键
settings-search = 搜索
settings-shortcut-find-in-list = 在歌曲列表中查找
settings-shift = 转变
settings-lyrics-and-now-playing = 歌词并正在播放
settings-shortcut-queue = 显示 / 隐藏播放队列
settings-shortcut-full-screen = 全屏正在播放：歌词或视频
settings-shortcut-video-fill = 全屏视频：填满屏幕或适合屏幕
settings-mini-player-on-off = 迷你播放器开/关
settings-back-forward = 后退/前进
settings-alt = 替代
settings-shortcut-back-forward-mouse = 用鼠标后退/前进
settings-side-buttons = 侧面按钮
settings-refresh-the-page = 刷新页面
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = 放大/缩小
settings-shortcut-zoom-reset = 缩放回 100%
settings-shortcut-leave = 保持全屏，现在播放或选择
settings-shortcut-undo = 撤销上一条消息提供的撤销操作
settings-shortcut-quit = 即使打开了关闭到托盘也退出
settings-esc = 退出

## Updates

settings-updates = 更新
settings-updates-dev-build = 更新仅适用于已安装或便携式应用程序（这是开发版本）。
settings-checking-for-updates = 正在检查更新...
settings-up-to-date = 您使用的是最新版本 ({ $version })。
settings-update-downloading = 正在下载{ $version }…{ $percent }%
settings-update-ready = { $version } 版本已准备就绪。它会在您关闭 Aeri 时安装。
settings-update-available = 版本 { $version } 已发布。 { $step }
settings-update-failed = 无法检查更新：{ $error }
settings-update-rate-limited = GitHub 正在限制你所在网络的更新检查。请在 { $minutes } 分钟后再试。
settings-version = 版本 { $version }。
settings-automatic-updates-desc-packaged = 检查新版本并在新版本发布时通知您。
settings-automatic-updates-desc = 在后台下载新版本，并在关闭应用程序时安装它们。
settings-automatic-updates = 自动更新
settings-update-channel = 更新频道
settings-nightly = 每晚
settings-stable = 稳定
settings-status = 状态
settings-restart-to-update = 重新启动以更新
settings-download = 下载
settings-check-now = 立即检查
settings-another-copy = 另一份
settings-another-copy-desc = Aeri 也是从 { $kind } 安装的。要删除该副本，请运行 { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = .deb 包
settings-another-copy-arch = Arch 包
settings-another-copy-rpm = .rpm 包
settings-whats-new = 最新消息
settings-whats-new-in = { $version } 的新功能

## About

settings-about-tagline = 快速、本机 YouTube Music 客户端。
settings-copy = 复制
settings-copy-version-tip = 双击以复制版本
settings-version-copied = 已复制版本
settings-log-files = 日志文件
settings-log-files-desc = 本次运行的 aeri.log 和上次运行的 aeri.prev.log，可用于附在错误报告中。
settings-about-lyrics-sources = Better Lyrics API：LRCLIB、QQ、KuGou 和 Better Lyrics TTML
settings-about-themes-credit = 由社区制作，许多改编自 Better Lyrics 主题商店；每张卡片均注明了创作者
settings-background = 背景
settings-about-background-credit = Kawarp 的端口，麻省理工学院 © Better Lyrics
settings-fonts-and-icons = 字体和图标
settings-about-fonts-credit = Inter、DM Sans、Google Sans Flex、Figtree、Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = 截至目前已下载 { $shown } 次
settings-counting-downloads = 正在计算下载量...
settings-sing-desc = 跟唱的下载：{ $size }
settings-sing-none = 未下载
settings-sing-remove = 移除
settings-sing-removed = 已移除跟唱的下载
settings-sing-remove-failed = 无法完全移除跟唱的下载：{ $error }
