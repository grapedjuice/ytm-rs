### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = 播放
settings-lyrics = 歌詞
settings-appearance = 外觀
settings-connections = 連線
settings-account = 帳戶
settings-general = 一般
settings-keyboard-shortcuts = 鍵盤快速鍵
settings-about = 關於
settings-content-and-ratings = 內容與評分
settings-advanced = 進階
# The headings the categories are grouped under, down the side.
settings-group-listening = 聆聽
settings-group-look = 外觀
settings-group-accounts = 帳戶
settings-group-app = 應用程式
settings-group-more = 更多
settings-section-text = 文字與大小
settings-section-layout = 版面配置
settings-section-motion = 動態效果
settings-section-between-songs = 歌曲之間
settings-section-translation = 翻譯與羅馬拼音
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = 搜尋結果
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = 內容
settings-colours = 色彩
settings-no-match = 找不到符合「{ $query }」的設定
settings-title = 設定
settings-search-box = 搜尋設定
settings-clear = 清除
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = 重新啟動以套用

## Account

settings-signed-in-desc = 已用 Google 登入。首頁、媒體庫和喜歡的內容都來自這個帳戶。已加密並儲存在 Windows 認證管理員中。
settings-signed-in-desc-system = 已用 Google 登入。首頁、媒體庫和喜歡的內容都來自這個帳戶。存在系統鑰匙圈裡；不能用時，就存在只有你能讀的檔案裡。
settings-sign-out = 登出
settings-channel = 頻道
settings-channel-desc = 你的 Google 帳戶和它管理的每個 YouTube 頻道，都有各自的媒體庫、喜歡、歷史記錄和推薦。
settings-not-signed-in = 尚未登入
settings-not-signed-in-desc = 登入以取得你的首頁、媒體庫和喜歡的內容。
settings-sign-in-with-google = 用 Google 登入
settings-sign-in-finish = 在剛開啟的視窗裡完成登入。
settings-sign-in-with-cookies = 用 Cookie 登入
settings-sign-in-with-cookies-desc = 貼上瀏覽器裡 youtube.com 或 music.youtube.com 的 Cookie 標頭。
settings-paste-cookies = 貼上 Cookie
settings-open-in-browser = 在瀏覽器開啟
settings-cookie-instructions = 在瀏覽器的無痕視窗登入 youtube.com 或 music.youtube.com，再開開發人員工具（F12，Mac 是 ⌥⌘I）。到 Network 重新載入頁面，按任一請求並複製它的 Cookie 標頭。然後不要登出，直接關掉無痕視窗，瀏覽器就不會再拿那次登入來用。
settings-cookie-hint = Cookie 標頭（SAPISID=…; SID=…）
settings-sign-in = 登入
settings-no-channel = { $name }（沒有頻道）
settings-another-channel = 另一個頻道
settings-channel-not-during-transfer = 轉移執行時不能切換
settings-switching = 切換中…
settings-music-premium = 我的帳號有 YouTube Music Premium
settings-music-premium-desc = 如果在登入 Music Premium 時歌曲開始播放偏慢，請開啟此項。歌曲會透過更快的內建播放器啟動；若 YouTube 拒絕某首歌，就會照平常方式播放。

## Playback

settings-autoplay = 自動播放
settings-autoplay-desc = 待播清單播完後，繼續播類似的歌。
settings-autoplay-from = 自動播放來源
settings-autoplay-from-desc = 電台會播同風格的歌。相關內容會從「你可能也會喜歡」一首一首加進來，音樂變化比較多。
settings-pick-up-queue = 從其他裝置接續待播清單
settings-pick-up-queue-desc = 這裡沒播東西時，將上次在其他裝置上播放的待播清單匯入並暫停。需要 Premium。
settings-resume-on-open = 開啟應用程式時繼續播放
settings-resume-on-open-desc = 從上次停下的地方繼續播放最後一首歌，應用程式在登入時從系統匣啟動時也一樣。
settings-shuffle-mode = 隨機播放模式
settings-shuffle-mode-desc = 「平衡」會將藝人與專輯均勻分散在佇列中。「純隨機」則使用單純的隨機排序，不調整藝人間距。
settings-shuffle-mode-balanced = 平衡
settings-shuffle-mode-random = 純隨機
settings-shuffle-unplayed-albums = 只隨機播放專輯裡還沒播的曲目
settings-shuffle-unplayed-albums-desc = 播專輯時打開隨機播放，接下來只會打亂這個待播清單裡還沒開始播的曲目。
settings-smart-shuffle = 智慧隨機播放
settings-smart-shuffle-desc = 允許將隨機播放切換為智慧隨機，依設定間隔穿插與目前歌曲相似的曲目。關閉後會移除穿插的推薦曲目，並將隨機按鈕維持為兩種狀態。
settings-shuffle-off = 已關閉隨機播放
settings-shuffle-tip-off = 隨機播放已關閉（按一下以開啟）
settings-shuffle-tip-off-menu = 按一下以隨機播放 · 按右鍵查看選項
settings-shuffle-tip-on = 隨機播放已開啟（按一下以關閉）
settings-shuffle-tip-on-smart = 隨機播放已開啟（按一下以切換為智慧隨機播放）
settings-shuffle-tip-smart = 智慧隨機播放已開啟（按一下以關閉）
settings-smart-shuffle-interval = 智慧隨機間隔
settings-smart-shuffle-interval-desc = 穿插一首推薦曲目前要播放的佇列歌曲數（預設：3）。
settings-smart-shuffle-interval-songs =
    { $count ->
        [one] { $count } 首歌
       *[other] { $count } 首歌
    }
settings-gapless-playback = 無縫播放
settings-gapless-playback-desc = 歌和歌之間不停頓直接接著播，適合本來就連在一起的專輯和現場錄音。
settings-crossfade-songs = 淡入淡出
settings-crossfade-songs-desc = 把上一首的結尾和下一首的開頭疊起來播。
settings-crossfade-length = 淡入淡出長度
settings-crossfade-style = 淡入淡出方式
settings-crossfade-style-desc = 用固定速度疊、讓淡入淡出的開頭結尾比較順，或在接近中間時換低音。
settings-crossfade-linear = 線性
settings-crossfade-smooth = 平滑
settings-crossfade-bass-swap = 低音切換
settings-crossfade-when-skipping = 跳歌時也淡入淡出
settings-crossfade-when-skipping-desc = 往前跳歌時也會淡入下一首。倒轉或直接點歌還是馬上切。
settings-skip-silence = 略過結尾的靜音
settings-skip-silence-desc = 歌曲後半段安靜幾秒就直接下一首。會略過很長的靜音結尾，以及藏在後面的隱藏曲目。
settings-keep-screen-on = 播音樂時保持螢幕開啟
settings-keep-screen-on-desc = 播歌時請系統保持螢幕開啟，就像播音樂影片時一樣。反正音樂本來就會請電腦不要睡著。
settings-double-click-play = 按兩下播放歌曲
settings-double-click-play-desc = 按一下歌曲列只會反白標示，不會進入選取模式；按兩下（或點封面的播放圖示）才會播放。按住 Ctrl 點選、按住 Shift 點選或使用「選取」仍可挑選多個項目。
settings-queue-up-next = 加入待播清單先播
settings-queue-up-next-desc = 加進待播清單的歌會排在播放清單剩下的歌和自動播放前面，依你加入的順序播放。關閉時，會排在第一首即將自動播放的歌前面；如果沒有，就排在最後。
settings-keep-queued-on-play = 播放其他內容時保留佇列歌曲
settings-keep-queued-on-play-desc = 將透過「下一首播放」或「加入佇列」新增的曲目保留在新播放清單、專輯或歌曲之前，而不是清除它們。
settings-hide-disconnected-outputs = 隱藏無法使用的音訊輸出
settings-hide-disconnected-outputs-desc = 隱藏未接上螢幕且已中斷連線的 HDMI 與 DisplayPort 音訊輸出。
settings-hide-explicit-songs = 隱藏兒童不宜歌曲
settings-hide-explicit-songs-desc = 標了 E 的歌不進清單、搜尋、待播清單和自動播放。已經在播的會播完。
settings-hidden-artists = 已隱藏的藝人
settings-hidden-artists-none = 沒有已隱藏的藝人。要隱藏藝人，請在其頁面或歌曲選單中使用「隱藏藝人」。
settings-hidden-songs = 已隱藏的歌曲
settings-hidden-songs-none = 沒有已隱藏的歌曲。要隱藏歌曲，請在其選單中使用「隱藏歌曲」。
settings-personal-search = 個人化搜尋結果
settings-personal-search-desc = YouTube Music 會依你的帳號排序歌曲、影片和最佳結果。關閉時就像沒登入一樣，通常比較容易找到完全符合的歌名。
settings-playlist-suggestions = 播放清單裡的推薦歌曲
settings-playlist-suggestions-desc = 在你自己的播放清單下面，顯示 YouTube Music 幫它們推薦的歌，每首都有加入按鈕。
settings-show-podcasts = 顯示 Podcast
settings-show-podcasts-desc = Podcast 節目和單集：首頁的 Podcast 篩選、搜尋結果，還有你存在媒體庫裡的。
settings-show-comments = 顯示留言
settings-show-comments-desc = 正在播放裡「接下來」和「歌詞」旁邊的「留言」分頁：大家對這首歌說了什麼，有熱門和最新留言，還有回覆。登入後你也可以留言、回覆和喜歡。
settings-use-youtubes-restricted-mode = 使用 YouTube 受限模式
settings-use-youtubes-restricted-mode-desc = 更嚴格：YouTube 還會拿掉它覺得成熟的其他內容，不只兒童不宜歌曲。只對之後載入的頁面有效。

## Song ratings

settings-song-ratings = 歌曲評分
settings-ratings-player-button = 播放器裡的「不喜歡」按鈕
settings-ratings-player-button-desc = 在愛心旁邊顯示「不喜歡」按鈕。
settings-ratings-list-icons = 歌曲清單裡的評分圖示
settings-ratings-list-icons-desc = 在時間長度旁顯示評分。停在還沒評分的歌上會出現喜歡按鈕。
settings-ratings-dim-disliked = 調暗不喜歡的歌
settings-ratings-dim-disliked-desc = 在歌曲清單裡用比較淡的顏色顯示不喜歡的歌。
settings-ratings-skip-disliked = 按不喜歡就跳下一首
settings-ratings-skip-disliked-desc = YouTube Music 確認不喜歡後就往前跳。一起聽裡的來賓會跟著主持人的播放。
settings-ratings-dislike-notices = 不喜歡通知
settings-ratings-dislike-notices-desc = 存下或移除不喜歡時顯示訊息。
settings-ratings-unlike-notices = 移除喜歡通知
settings-ratings-unlike-notices-desc = 在將移除同步到 YouTube Music 之前，先顯示復原按鈕。
settings-ratings-safe-likes = 保護喜歡的歌
settings-ratings-safe-likes-desc = 要按住喜歡按鈕才會移除喜歡。
settings-ratings-hold-to-remove = 按住以移除喜歡

## Sound

settings-sound = 聲音
settings-volume-normalization = 音量正規化
settings-logarithmic-volume = 對數音量
settings-logarithmic-volume-desc = 照人耳聽到的響度來拉開音量滑桿，小音量才不會全擠在前面幾個像素。
settings-volume-step = 音量級距
settings-volume-step-desc = 滑鼠滾輪一格，或調高／調低音量一次，音量會動多少。
settings-fade-when-pausing = 暫停時淡出
settings-fade-when-pausing-desc = 暫停時用 0.2 秒把音樂轉小，繼續播再轉回來。關掉就馬上停、馬上播。
settings-high-quality-audio = 高音質
settings-high-quality-audio-desc = 有 YouTube Premium 的帳戶用 256 kbps 而非 128 kbps。從下一首開始生效。
settings-output-device = 播放到
settings-output-device-desc = 音樂要在哪裡播：這部電腦的喇叭或耳機，或網路上的喇叭（要先開啟「在你的網路上尋找喇叭」）。選的裝置不在時，先用 Windows 預設裝置頂著，等它回來。
settings-output-device-desc-system = 音樂要在哪裡播：這部電腦的喇叭或耳機，或網路上的喇叭（要先開啟「在你的網路上尋找喇叭」）。選的裝置不在時，先用系統預設裝置頂著，等它回來。
settings-pinned-devices = 已釘選的裝置
settings-pinned-devices-desc = 釘選兩張音效卡；鍵盤快速鍵可以在它們之間切換播放。快速鍵到設定 > 鍵盤快速鍵裡設。
settings-pin-a = 釘選 A
settings-pin-b = 釘選 B
settings-pin-none = 沒有釘選
settings-this-computer = 這部電腦
settings-on-your-network = 在你的網路上
settings-playing-on = 正在 { $name } 上播放
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = 播放到：{ $name }
settings-connecting-to = 正在連到 { $name }…
settings-couldnt-play-on = 無法在 { $name } 上播放：改在這部電腦上播
settings-windows-default = Windows 預設
settings-system-default = 系統預設
settings-not-connected = { $name }（未連線）
settings-normalization-off-desc = 歌曲照做好時的大小聲播。「一般」把它們拉到同一響度，「大聲」拉到同一個比較大聲的響度，「安靜」拉到同一個比較小聲的響度。
settings-normalization-loud-desc = 歌曲都用同一個比較大聲的響度播，比一般高 3 dB：太大聲的少轉小一點，太小聲的最多轉大 6 dB。
settings-normalization-normal-desc = 歌曲都用同樣響度播：太大聲的轉小（和 YouTube Music 一樣），太小聲的最多轉大 6 dB。
settings-normalization-quiet-desc = 歌曲都用同一個比較小聲的響度播：大聲的再往下壓，小聲的就很少需要轉大了。
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = 這首歌：YouTube 沒有給響度資訊，照原樣播。
settings-normalization-song-level = 這首歌：本來就在那個響度。
settings-normalization-song-up = 這首歌：轉大了 { $db } dB。
settings-normalization-song-down = 這首歌：轉小了 { $db } dB。
settings-headphone-crossfeed = 耳機串音
settings-headphone-crossfeed-desc = 讓每隻耳朵聽到一點另一邊的低音，就像聽前面的喇叭一樣，偏一邊很嚴重的歌用耳機聽會舒服一點。
settings-mono-audio = 單聲道
settings-mono-audio-desc = 兩耳都播左右兩聲道：適合只戴一邊耳機，或一耳聽力不好時。
settings-balance = 左右平衡
settings-balance-desc = 把聲音往左耳或右耳移。整體一樣大聲：移過去那邊變大聲，另一邊變小聲。
settings-centre = 置中

## Equalizer

settings-equalizer = 等化器
settings-equalizer-desc = 從低音到高音調整音色。只有你聽到的會變：下載的不會，一起聽裡別人聽到的也不會。
settings-preset = 預設
settings-custom = 自訂
settings-equalizer-preset = 等化器預設
# The equalizer's presets.
settings-eq-flat = 平坦
settings-eq-bass-boost = 低音加強
settings-eq-treble-boost = 高音加強
settings-eq-vocal = 人聲
settings-eq-rock = 搖滾
settings-eq-pop = 流行
settings-eq-electronic = 電子
settings-eq-acoustic = 不插電
settings-eq-classical = 古典
settings-eq-late-night = 深夜
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = 等化器 頻段 低音 中音 高音 頻率
settings-prevent-clipping = 防止破音
settings-prevent-clipping-desc = 照推高的量把整體先轉小，大聲的歌比較不會滋滋叫。
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = 速度與效果
settings-playback-speed-desc = 歌可以播快播慢、升降調、加殘響或增強低音，也能從播放器列上的按鈕調。歌詞會跟著走。除了你要求記住的歌以外，每次重開 Aeri 就回到正常。
settings-speed = 速度
settings-podcast-speed = Podcast 播放速度
settings-podcast-speed-desc = Podcast 單集改以這個速度播放，重開 Aeri 後也會保留。播放單集時，播放器列的速度會跟著調整這個值。
settings-keep-pitch = 保持音高
settings-keep-pitch-desc = 播快播慢不變高變低。關掉的話，音高跟著速度變，像黑膠唱片一樣。
settings-transpose = 移調
settings-transpose-desc = 速度不變，音高升降幾個半音。12 就是一個八度。
settings-reverb = 殘響
settings-reverb-desc = 讓歌聽起來像在房間或大廳裡播。只有你聽得到：下載的不會有。
settings-reverb-room-size = 房間大小
settings-reverb-room = 房間
settings-reverb-hall = 大廳
settings-reverb-big-hall = 大禮堂
settings-bass-desc = 把低音往上提，效果疊在等化器之後。只有你聽得到：下載的不會有。
settings-playback-speed-jam-note = 在一起聽裡會回到正常，這樣大家聽到的才一樣。
settings-playback-speed-phone-note = 目前由你的手機播放，使用手機原本的速度且不含這些效果。切換回這台電腦播放時效果就會回來。
settings-remembered-songs = 已記住的歌曲
settings-remembered-eq = 等化器：{ $preset }
settings-remembered-forget = 忘記
settings-remembered-forget-all = 全部忘記
settings-remembered-count =
    { $count ->
        [one] { $count } 首歌
       *[other] { $count } 首歌
    }
settings-sources = 來源
settings-sources-empty = 加上你自己的音訊來源後，來源裡有的歌就從那裡播。Aeri 不提供任何來源。
settings-sources-note = 照這個順序問，而且比 YouTube Music 先問。變更從下一首開始生效。
settings-sources-downloads = 從來源下載
settings-sources-downloads-desc = 你下載的歌如果來源裡有，就從那裡拿。除非下載設成 MP3，否則留原本的檔。無損檔可能大十倍以上，自動下載的歌也一樣。
settings-source-address = 來源位址
settings-source-add = 加入
settings-source-kept-note = 位址存在 Windows 認證管理員裡；不能用時，就存在只有你能讀的檔案裡。
settings-source-kept-note-system = 位址存在系統鑰匙圈裡；不能用時，就存在只有你能讀的檔案裡。
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = 已加入 { $name }（{ $host }）。
# Under the source address, when it can't be added.
settings-source-bad-address = 那不是來源能用的位址。
settings-source-insecure = 請用 https:// 位址。一般的 http:// 只在這部電腦或家裡網路上能用。
settings-source-unreachable = 連不到那個位址。可能掛了，或被你的網路或網路業者擋住。
settings-source-not-a-source = 那個位址沒有用來源該有的方式回應。
settings-source-no-search = 那個來源不能查歌，所以不能用。
settings-source-declined = 這個來源不接受 Aeri 的請求。
settings-source-already-added = 那個來源已經在你的清單裡。
settings-source-save-failed = 存不了你的來源：{ $error }
settings-source-answered = 這個來源已回應。

## Music videos

settings-music-videos = 音樂影片
settings-songs-not-videos = 播歌曲，不要播音樂影片
settings-songs-not-videos-desc = 官方 MV 只播它的歌（專輯錄音）：沒有前奏口白、小短劇和影片限定版。清單還是照它原本收的顯示。
settings-show-music-videos = 顯示音樂影片
settings-show-music-videos-desc = 音樂影片用會動的畫面播，有自己的聲音、沒有歌詞。用歌曲代替播放時關掉的話，歌曲在正在播放裡就沒有歌曲/影片切換；音樂影片保有自己的切換。
settings-video-quality = 影片畫質
settings-video-quality-desc = 音樂影片最高播到這個畫質，沒有就播最接近的低一點的。1080p 的工作量大約是 720p 的三倍，慢一點的電腦可能跟不上。
settings-ambient-light = 環境光
settings-ambient-light-desc = 正在播放會跟著影片顏色發光。
settings-animated-covers = 動態封面
settings-animated-covers-desc = 有些專輯封面在正在播放裡會動，那是 Apple Music 提供的短片。找它們時會把每首歌的歌名和藝人傳給 Apple Music。
settings-hide-videos-in-search = 在搜尋裡隱藏影片
settings-hide-videos-in-search-desc = 搜尋結果只留歌曲、專輯、藝人和播放清單。
settings-home-music-videos = 在首頁顯示音樂影片
settings-home-music-videos-desc = 首頁動態裡留下音樂影片區塊和影片，不要藏起來。
settings-widescreen-home-videos = 首頁用寬螢幕縮圖
settings-widescreen-home-videos-desc = 首頁的音樂影片用 16:9 寬螢幕顯示，不要裁成正方形。
settings-skip-non-music-parts = 略過非音樂段落
settings-skip-non-music-parts-desc = 照 SponsorBlock 社群標的，把音樂影片裡的聊天、短劇和業配跳掉。專輯裡的歌本來就沒有。

## Lyrics

settings-romanization = 羅馬拼音
settings-romanization-desc = 日文、韓文、中文、西里爾字母等轉成拉丁字母。有來源的話會跟歌詞對時。
settings-skip-romanization = 這些語言不要轉羅馬拼音
settings-skip-romanization-desc = 這些語言都保留原本的文字，就算歌詞來源沒有標明語言也一樣。翻譯還是能用。
settings-roman-only = 只顯示拼音歌詞
settings-roman-only-desc = 用拼音取代每一行。沒有拼音的地方留原文。
settings-translation = 翻譯
settings-translation-desc = 有自帶譯文的歌詞優先用它。其餘由 Unison 翻，失敗改用 Google。
settings-translate-into = 翻成
settings-translate-fallback = 備用翻譯語言
settings-translate-fallback-desc = 當歌詞本來就是主要翻譯語言時使用。
settings-translate-fallback-none = 無
settings-skip-translation = 這些語言不要翻譯
settings-skip-translation-desc = 留下這些語言的原歌詞。拼音還是能用。
settings-lyrics-look = 歌詞樣式
settings-lyrics-look-desc = 使用另一個已安裝主題的歌詞樣式，應用程式其餘部分則維持你原本的主題。
settings-text-size = 文字大小
settings-text-size-desc = 把歌詞放大或縮小。在主題自己的大小上面再調。
settings-larger = 更大
settings-smaller = 更小
settings-line-weight = 字重
settings-line-weight-desc = 歌詞有多粗，取代主題自己的字重。
settings-theme-default = 主題預設
settings-lyrics-font = 歌詞字型
settings-lyrics-font-desc = 只套在歌詞行。拼音和翻譯還是用應用程式的字型。
settings-lyrics-font-app = 應用程式字型
settings-weight-light = 細
settings-weight-regular = 標準
settings-weight-medium = 中等
settings-weight-semibold = 半粗
settings-weight-bold = 粗體
settings-weight-extra-bold = 特粗
settings-translation-size = 譯文大小
settings-translation-size-desc = 把歌詞旁的譯文和拼音放大或縮小。100% 就是主題自己的大小。
settings-quick-line-changes = 快速切行
settings-quick-line-changes-desc = 下一行啪一聲直接卡到位，Better Lyrics 方式。關掉的話，每個主題照自己的步調走。
settings-lyrics-full-frame-rate = 用螢幕更新率播歌詞
settings-lyrics-full-frame-rate-desc = 對好時的歌詞動畫跟螢幕一樣快，例如 144 Hz 螢幕就跑 144 fps，而不是 60。在高更新率螢幕上比較順，會多用一點 CPU 和顯示資源。

## Lyrics timing

settings-lyrics-timing = 歌詞時間
settings-timing-offset = 時間偏移
settings-timing-offset-desc = 把全部歌詞往後移（+）或往前移（−）。
settings-word-synced-trim = 逐字對時微調
settings-word-synced-trim-desc = 按音節和按字對的歌詞再多移一點。
settings-line-synced-trim = 逐行對時微調
settings-line-synced-trim-desc = 按行對的歌詞再多移一點。
settings-later = 晚一點
settings-earlier = 早一點

## Lyrics sources

settings-netease-source-desc = 用歌名、藝人和長度去網易雲音樂找。中文歌很齊，常有中文翻譯和拼音。
settings-lyrics-sources = 歌詞來源
settings-lyrics-sources-note = 照這個順序試。關掉一個就跳過它；在正在播放的 ⋯ 選單裡可以幫單首歌換來源。
settings-lyrics-sources-no-key = Better Lyrics、BiniLyrics、QQ 音樂（Portato）與酷狗（Legato）僅支援官方版本的 Aeri；其他來源在這裡也都能使用。
settings-lower = 往下
settings-higher = 往上

## Appearance

settings-mode-desc-windows = 任何主題的淺色或深色頁。跟隨系統就是跟 Windows 的應用程式模式。正在播放蓋在專輯封面上，維持深色。
settings-mode-desc = 任何主題的淺色或深色頁。跟隨系統就是跟你系統的設定。正在播放蓋在專輯封面上，維持深色。
settings-mode = 模式
settings-accent-desc-file = 跟著 theme.conf 走：強調色、文字，有需要的話連背景也跟。存檔幾秒後應用程式就跟上。wallust 或 pywal 也可以寫它。
settings-accent-desc-windows = 主題色、你的 Windows 強調色、色彩檔，或自己挑一個。
settings-accent-desc = 主題色、色彩檔，或自己挑一個。
settings-accent-colour = 強調色
settings-edit-file = 編輯檔案
settings-custom-accent-colour = 自訂強調色
settings-accent-coloured-controls = 強調色控制項
settings-accent-coloured-controls-desc = 播放鍵和音量滑桿用強調色，和進度線一樣。
settings-always-show-seek-knob = 永遠顯示進度把手
settings-always-show-seek-knob-desc = 進度線上的圓點一直留著，不只停在上面時才出現（有把手的主題才有效）。
settings-waveform-seek-bar = 波形進度條
settings-waveform-seek-bar-desc = 看得到整首歌各處的音量大小：正在播放的進度線上會有，滑鼠停在其他進度線上時也會出現。歌曲下載後才顯示。
settings-quality-badge = 歌名旁顯示音質
settings-quality-badge-desc = 把音質標籤顯示在歌名旁，而不是「正在播放」的標頭裡。
settings-centered-search-bar = 置中搜尋列
settings-centered-search-bar-desc = 把搜尋框放到頂端列中間，而不是導覽按鈕旁邊。
settings-artist-column = 歌曲清單裡的藝人欄
settings-artist-column-desc = 比較寬的歌曲清單裡，把藝人放在自己一欄，不要放在標題下面。
settings-playlist-track-numbers = 播放清單中的曲目編號
settings-playlist-track-numbers-desc = 在播放清單中於每首歌封面左側顯示其順序編號。
settings-hide-covers = 隱藏封面圖
settings-hide-covers-desc = 把每張封面保留為中性色塊且不抓圖，讓背景與強調色都來自主題而非歌曲。
settings-animated-background = 動態背景
settings-animated-background-desc = 專輯封面在背後慢慢漂，背景會動的主題才有效。
settings-background-speed = 背景速度
settings-background-speed-desc = 背景漂多快，背景會動的主題才有效。100% 就是主題自己的速度。
settings-faster = 更快
settings-slower = 更慢
settings-background-brightness = 背景亮度
settings-background-brightness-desc = 把正在播放和各頁面後面的封面調亮或調暗。100% 就是主題自己的亮度。
settings-brighter = 更亮
settings-darker = 更暗
settings-animation-speed = 動畫速度
settings-animation-speed-desc = 頁面、選單和面板淡入滑入多快。歌詞還是跟著歌走。100% 就是主題自己的速度。
settings-high-refresh = 高更新率
settings-high-refresh-desc = 播放和動畫以螢幕的更新率運行，例如 120 fps。視窗顯示時會多用一點電。
settings-smooth-scrolling = 平滑捲動
settings-smooth-scrolling-desc = 滑鼠滾輪一格一格滑順過去。關掉就一格跳一格。觸控板兩種一樣。
settings-always-show-scrollbars = 一律顯示捲軸
settings-always-show-scrollbars-desc = 即使在預設隱藏捲軸的主題中也顯示捲軸。
settings-compact-collection-actions = 精簡播放清單標題列操作
settings-compact-collection-actions-desc = 將「媒體庫」與「下載」改為圖示按鈕，將「選取」與「電台」移入更多選單，並將搜尋框與「排序」獨立放在歌曲上方一列。
settings-rubber-band-scrolling = 橡皮筋捲動
settings-rubber-band-scrolling-desc = 頁面可以拉過最上或最下再彈回來。關掉就停在兩端。
settings-flat-background = 純色背景
settings-flat-background-desc = 頁面和正在播放後面只用一種顏色，沒有專輯封面，也沒有漸層。
settings-flat-background-colour = 背景顏色
settings-frosted-glass = 毛玻璃
settings-frosted-glass-desc = 選單和浮動列把後面糊掉，有在用的主題才有效。關掉就實一點。
settings-np-playlist = 正在播放中顯示播放清單連結
settings-np-playlist-desc = 隱藏「即將播放」時，在標頭顯示播放清單。按一下清單名稱即可找到正在播的歌。
settings-up-next-beside-lyrics = 即將播放放在歌詞旁邊
settings-up-next-beside-lyrics-desc = 在正在播放裡，「歌詞」和「待播清單」按鈕（還有 L 和 Q 鍵）可以同時開啟，待播清單會在歌詞旁邊佔一欄。需要比較寬的視窗，而且主題要在歌詞旁邊顯示封面。
settings-np-look = 「正在播放」樣式
settings-np-look-desc = 「正在播放」呈現歌曲的方式。封面底下的圓點也能切換。
settings-np-rest = 淡出控制項
settings-np-rest-desc = 在「正在播放」播音樂而且沒有操作時，按鈕、播放器列和滑鼠指標會慢慢淡出。移動滑鼠就會再出現。
settings-lyrics-hide-bar = 顯示歌詞時隱藏播放器列
settings-lyrics-hide-bar-desc = 在「正在播放」顯示歌詞時，播放器列會自動滑開隱藏。把指標移到視窗底部就能叫回來。
settings-lyrics-hide-title = 在歌詞中隱藏歌名與藝人
settings-lyrics-hide-title-desc = 在「正在播放」顯示歌詞時，封面單獨呈現，不顯示歌名與藝人。
settings-classic-title-bar = 經典標題列
settings-classic-title-bar-desc = 方形視窗按鈕排在右上角，而不是嵌在凹槽裡。正在播放的按鈕和帳戶按鈕在它們旁邊。
settings-pulse-with-the-music = 跟著音樂跳
settings-pulse-with-the-music-desc = 背景跟著節拍脹大，背景會動的主題才有效。
settings-visualizer = 視覺化
settings-visualizer-desc = 正在播放底部的長條跟著音樂跳，用強調色。
settings-dim-bright-covers = 壓暗太亮的封面
settings-dim-bright-covers-desc = 專輯封面太亮就把背景壓暗，歌詞和標題才看得清楚。深色封面不動。
settings-font = 字型
settings-font-desc = 整個應用程式和歌詞都用它。這部電腦上裝的字型都能用，例如為你的語言做的字型。
settings-themes = 主題
settings-themes-included-note = 每個主題都會重新設計背景、歌詞、封面、播放器列和應用程式其餘部分，上面所有設定在每個主題裡都能用。Aeri 內建這兩個主題，下方還可以安裝更多。
settings-zoom = 縮放
settings-zoom-desc = 把全部東西放大或縮小。Ctrl + 加號和 Ctrl + 減號一樣，Ctrl + 0 回到 100%。
settings-window-material-desc = Windows 11 藏在頁面後面的材質，取代主題的背景。
settings-window-material-desc-needs-opengl = Windows 11 藏在頁面後面的材質。要 OpenGL，不要用 Vulkan。
settings-window-material = 視窗材質
settings-window-material-restart-desc = 下次啟動時視窗才換新材質。
settings-themes-font = 主題的字型
settings-installed-on-this-pc = 已裝在這部電腦上
settings-looking-for-fonts = 正在找字型…

## Mini player

settings-pill-mini-player-desc = 實驗功能。一顆小膠囊，停在上面才顯示控制項。按兩下回到完整視窗。
settings-pill-mini-player-desc-needs-opengl = 實驗功能。一顆小膠囊，停在上面才顯示控制項。要 OpenGL，不要用 Vulkan。
settings-mini-player = 迷你播放器
settings-auto-mini-player = 沒在前景時切到迷你播放器
settings-auto-mini-player-desc = 切到別的應用程式時，視窗會變成迷你播放器。回到 Aeri 會變回完整視窗；按迷你播放器就維持迷你播放器。
settings-pill-mini-player = 膠囊迷你播放器
settings-mini-autohide = 自動隱藏控制項
settings-mini-scroll-action = 捲動動作
settings-mini-scroll-action-desc = 在迷你播放器上捲動滑鼠滾輪時執行的動作。
settings-mini-scroll-volume = 音量
settings-mini-scroll-seek = 跳轉播放進度
settings-mini-swipe = 滑到角落
settings-mini-autohide-desc = 歌詞模式下，頂端列和播放控制項滑開，只留歌詞。停在迷你播放器上它們就回來。
settings-mini-next-line = 顯示下一行歌詞
settings-mini-next-line-desc = 兩行都放得下時，在目前這行下方以較淡的顏色顯示下一行。
settings-mini-translation = 顯示歌詞譯文
settings-mini-translation-desc = 歌詞裡打開翻譯後，卡片上會在每行下面顯示譯文，膠囊上則用譯文取代那一行。
settings-mini-pill-extended = 歌詞模式下保持膠囊展開
settings-mini-pill-extended-desc = 顯示歌詞時，迷你播放器保持停在上面時的寬度，一行比較多字。停在上面還是會顯示控制項。
settings-mini-pill-snap = 拖曳後自動貼齊
settings-mini-pill-snap-desc = 把膠囊放在螢幕角落或上下邊緣中點附近時，會自動滑進那個位置；放在其他地方就會停在你放下的位置。
settings-mini-cover-bg = 封面背景
settings-mini-cover-bg-desc = 歌曲封面鋪滿迷你播放器卡片，在歌詞和控制項後面調暗。
settings-mini-cover-blur = 封面模糊程度
settings-mini-cover-opacity = 封面不透明度
settings-mini-pill-opacity = 膠囊不透明度
settings-mini-pill-opacity-desc = 膠囊背景，以及沒有封面時卡片背景有多不透明。文字、封面和按鈕維持不透明。
settings-mini-scale = 迷你播放器縮放
settings-mini-scale-desc = 迷你播放器的文字、封面和控制項大小，和主視窗縮放分開算。開著迷你播放器時，也能按 Ctrl + 加號 / 減號 / 0 調整。
settings-keep-on-top = 保持最上層
settings-keep-on-top-desc = 迷你播放器一直在其他視窗上面。
settings-mini-all-spaces = 在所有桌面顯示
settings-mini-all-spaces-desc = 關掉後，釘選的迷你播放器只留在一個桌面。
settings-pill-mini-player-restart-desc = 下次啟動時迷你播放器才換樣式。
settings-keep-on-top-wayland = 在 Wayland 上保持最上層
settings-keep-on-top-wayland-desc = Wayland 不讓應用程式把視窗留在最上面，所以應用程式改走 XWayland 開。觸控板捲動不會慣性滑，開分數縮放時字可能比較糊。
settings-keep-on-top-wayland-restart-desc = 下次啟動時視窗才換。

## App icon

settings-app-icon-note-linux = 換應用程式選單、視窗和系統匣裡的圖示
settings-app-icon-note = 換視窗、工作列、系統匣和開始功能表上的圖示
settings-app-icon-note-desktop = 桌面捷徑是幫所有使用者裝的，所以會留著安裝時的圖示
settings-app-icon = 應用程式圖示
settings-preview = 預覽
settings-preview-desc = 在工作列和系統匣裡長這樣。
settings-app-icon-named = 應用程式圖示：{ $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = 經典
settings-app-icon-smile-ring = 微笑圈
settings-app-icon-rust-gear = 鏽齒輪
settings-app-icon-waveform = 波形
settings-app-icon-record = 唱片
settings-app-icon-lit-line = 發光線
settings-app-icon-duet = 二重唱
settings-app-icon-warp = 穿梭

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = 讓這部電腦上的 Stream Deck 外掛或其他應用程式控制播放並顯示歌詞。
settings-stream-deck-playlists = 管理播放清單
settings-stream-deck-playlists-desc = 讓 Stream Deck 外掛或其他控制器列出你的播放清單並加入歌曲。
settings-link-phone = 手機上的 Aeri
settings-link = Aeri Link
settings-link-desc = 在家庭網路上透過這台電腦或已配對的手機播放音樂，彼此遙控並保持同步。
settings-link-pair = 配對手機
settings-link-pair-desc = 取得一組代碼以便在手機上輸入。兩台裝置必須連上同一個網路。
settings-link-show-code = 顯示代碼
settings-link-paired = 已與 { $name } 配對。
settings-link-here-now = 目前已連線
settings-link-here-moment = 剛才還在線上
settings-link-here-minutes =
    { $count ->
        [one] 上次在線是 { $count } 分鐘前
       *[other] 上次在線是 { $count } 分鐘前
    }
settings-link-here-hours =
    { $count ->
        [one] 上次在線是 { $count } 小時前
       *[other] 上次在線是 { $count } 小時前
    }
settings-link-here-days =
    { $count ->
        [one] 上次在線是 { $count } 天前
       *[other] 上次在線是 { $count } 天前
    }
settings-link-forget = 忘記
settings-link-not-forgotten = 無法永久忘記 { $name }，下次啟動 Aeri 時它仍會出現。
settings-link-your-phone = 你的手機
settings-link-open-there = 在手機上開啟 Aeri 以連線
settings-link-reconnecting = 正在重新連線…
settings-link-reconnecting-to = 正在重新連線到 { $name }…
settings-link-not-moved = 無法將音樂移轉到 { $name }
settings-link-not-back = 無法從 { $name } 取回音樂播放
settings-link-cant-play = { $name } 無法播放這台電腦上的檔案
settings-link-their-song = { $name } 上的一首歌
settings-link-share-sources = 與 { $name } 分享我的來源
settings-link-share-sources-desc = 透過加密連線將你的來源位址（包含其中的任何金鑰）傳送到 { $name }。
settings-link-share-sources-left-out =
    { $count ->
        [one] 已排除這台電腦本機上的 { $count } 個來源。
       *[other] 已排除這台電腦本機上的 { $count } 個來源。
    }
settings-link-sources-added =
    { $count ->
        [one] 已從 { $name } 新增 { $count } 個來源。已啟用，但不會用於下載。
       *[other] 已從 { $name } 新增 { $count } 個來源。已啟用，但不會用於下載。
    }
settings-link-share-plays = 與 { $name } 分享我的收聽紀錄
settings-link-share-plays-desc = 透過加密連線將你的收聽紀錄傳送給 { $name } 並接收對方的紀錄。合併後的紀錄很難再拆分，因此在這裡與 { $name } 上都開啟前會維持關閉。
settings-link-sync = 立即同步
settings-link-sync-desc = 立即向手機傳送這裡的變更並取得那邊的變更，不必等它自動同步。
settings-link-sync-done = 已檢查所有同步項目並通知手機。
settings-lastfm-connected = 正在把你聽的歌記錄到 { $name } 的個人檔案。
settings-lastfm-allow = 在瀏覽器開啟的 Last.fm 頁面上允許 Aeri。
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = 來不及在那頁允許
settings-lastfm-desc = 把你聽的歌記錄到你的 Last.fm 個人檔案。
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = 這個版本的 Aeri 無法使用 Last.fm。
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm 已將你登出，請在設定中重新連線以繼續記錄。
settings-disconnect = 中斷連線
settings-connect = 連線
settings-listenbrainz-connected = 正在把你聽的歌傳到 { $name } 的個人檔案。
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = 正在將您播放的內容傳送到 { $server } 上 { $name } 的個人檔案。
settings-listenbrainz-desc = 把你聽的歌傳到你的 ListenBrainz 個人檔案。
settings-user-token = 使用者 token
settings-listenbrainz-token-hint = 貼上你的 ListenBrainz 使用者 token
settings-listenbrainz-token-link = 到 listenbrainz.org 拿你的 token
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = 請先貼上你的使用者 token
settings-listenbrainz-token-refused = ListenBrainz 不接受這個 token
settings-listenbrainz-server = 伺服器
settings-listenbrainz-server-hint = ListenBrainz 可留空，或貼上其他伺服器的 API 位址
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = 伺服器應為網址，例如 https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = 該伺服器位址未以 ListenBrainz API 方式回應

## Language

# { $language } is the system's language, in its own name.
settings-language-system = 跟隨系統（{ $language }）
settings-language = 語言
settings-language-desc = 應用程式自己的文字。歌名、人名和 YouTube Music 的內容區塊用下面的歌曲資訊語言。
settings-language-restart-desc = 下次啟動時應用程式才換語言。

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = 歌曲資訊
settings-song-info-language = 歌曲資訊語言
settings-song-info-language-desc = 歌名、藝人和專輯名，還有 YouTube Music 內容區塊的語言，有那個語言的翻譯才會用。
settings-song-info-country = 歌曲資訊地區
settings-song-info-country-desc = 排行榜和推薦要用的地區。
settings-sharing = 分享
settings-youtube-links = 複製成 YouTube 連結
settings-youtube-links-desc = 複製和分享的連結會指向 youtube.com，而不是 music.youtube.com。
settings-hidden-home = 首頁已隱藏
settings-hidden-home-none = 沒有隱藏任何東西。要藏首頁上的區塊，用標題旁邊的 ⋮。
settings-hidden-home-show = 顯示

## Window

settings-window = 視窗
settings-window-on-top = 視窗保持在最上層
settings-window-on-top-desc = 完整視窗會一直停在其他視窗上面。迷你播放器有它自己的設定。
settings-open-on = 啟動頁面
settings-open-on-desc = 應用程式開啟時停哪一頁。媒體庫的分頁要登入才進得去（下載除外）；沒登入就停在首頁。
settings-home = 首頁
settings-close-to-tray-desc-linux = 在系統匣留一個圖示。按 × 把視窗收到那裡，音樂繼續播。按一下圖示可顯示或隱藏視窗，或用選單顯示、隱藏或結束。在 GNOME 等部分桌面上，按一下會打開選單。若桌面環境支援，在圖示上滾動滑鼠滾輪可調整音量。點系統媒體控制裡的歌也可以叫回視窗，Ctrl+Q 直接結束。
settings-close-to-tray-desc-macos = 在選單列留一個圖示。按 × 把視窗收到那裡，音樂繼續播。按一下圖示可顯示或隱藏，右鍵可以隱藏、顯示或結束。在圖示上滾動可以調音量。
settings-close-to-tray-desc = 在系統匣留一個圖示。按 × 把視窗收到那裡，音樂繼續播。按一下圖示可顯示或隱藏視窗，右鍵可以隱藏、顯示或結束。
settings-close-to-tray = 關閉時收到系統匣
settings-autostart = 隨系統啟動
settings-autostart-desc = 登入電腦時就啟動應用程式。選「收到系統匣」也會一起開啟「關閉時收到系統匣」。
settings-autostart-off = 關閉
settings-autostart-window = 視窗化
settings-autostart-minimized = 最小化
settings-autostart-tray = 收到系統匣
settings-autostart-failed = 改不了開機啟動：{ $error }
settings-tray-click-plays = 按系統匣圖示就播/暫停
settings-tray-click-plays-desc = 按一下圖示，過一下就播或暫停，而不是顯示或隱藏視窗。按兩下可顯示或隱藏視窗；沒東西可播時按一下也是。
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = 這個桌面沒有可放置圖示的系統匣。在 GNOME 上，AppIndicator 擴充功能會加上一個。
settings-song-notifications-desc = 視窗最小化、收到系統匣或被別的視窗蓋住時換了新歌，用通知顯示歌名、藝人和封面。
settings-song-notifications-unavailable = 需要安裝版才有：Windows 只會顯示開始功能表裡有的應用程式的通知。
settings-song-notifications = 歌曲通知
settings-media-controls = 媒體控制
settings-media-controls-desc = 在系統的媒體控制裡顯示歌曲，例如 Windows 按媒體鍵和音量鍵時出現的浮層。關掉後，鍵盤上的媒體鍵就碰不到這個應用程式。
settings-close-to-tray-restart-desc = 在 Wayland 上，視窗重開後才能收到系統匣、叫回來。在那之前 × 只是最小化。
settings-title-bar = 標題列
settings-title-bar-desc = 誰來畫視窗的標題列和按鈕。自動就是桌面不畫的地方（Wayland 上的 GNOME）用 Aeri 的。
settings-title-bar-restart-desc = 下次啟動時標題列才換。
settings-collapse-sidebar = 收合側邊欄
settings-collapse-sidebar-desc = 窄視窗只顯示側邊欄圖示。頂端的選單鍵一樣可以切。
settings-draw-with = 用 { $api } 畫
settings-renderer-restart-desc = 下次啟動時應用程式才換新的畫法。
settings-disable-rtss = 停用 RTSS 懸浮窗
settings-disable-rtss-desc = 請 RivaTuner Statistics Server 不要在這個視窗上顯示 FPS 和硬體監控懸浮窗。
settings-settings-file = 設定檔
settings-settings-file-desc = 把偏好設定存成檔案，或從檔案匯入，例如換到另一部電腦時。登入和帳戶不在裡面，這部電腦的視窗、音訊裝置和下載資料夾也不在。匯入後應用程式會重新啟動。
settings-export-settings = 匯出…
settings-import-settings = 匯入…
settings-export-settings-title = 匯出設定
settings-import-settings-title = 匯入設定
settings-rtss-restart-desc = 下次啟動時 RTSS 懸浮窗設定才生效。

## Downloads

settings-downloads = 下載
settings-downloads-note = 從歌曲選單下一首，整張專輯和播放清單從它的頁面下。用你帳戶能拿到的最好音質存，帶封面，直接從檔案播，離線也能聽。
settings-download-folder = 下載資料夾
settings-change = 變更
settings-open = 開啟
settings-download-liked = 下載喜歡的歌
settings-download-liked-desc = 你標為喜歡的歌馬上就下。開啟時，以及每次啟動應用程式時，還沒下的喜歡歌曲也會補下。只有登入才有；一首大約 4 MB。
settings-keep-downloaded-playlists = 讓已下載的播放清單保持同步
settings-keep-downloaded-playlists-desc = 下載播放清單時也會打開「保留已下載項目」，之後加進去的歌也會下載。只有登入才有。
settings-kept-cleanup = 刪除離開保留播放清單的歌
settings-kept-cleanup-desc = 歌離開保留下載的播放清單，或在打開「下載喜歡的歌」時取消喜歡，就會刪那首歌的檔。你自己下的歌、其他保留播放清單裡的歌，以及打開這項之前下的歌都會留著。
settings-folder-per-list = 專輯和播放清單各存一個資料夾
settings-folder-per-list-desc = 從專輯或播放清單的頁面、選單下載時，存在以它命名的資料夾裡。已經下好的歌留在原地。
settings-folder-per-artist = 把專輯放進以藝人命名的資料夾
settings-folder-per-artist-desc = 打開上面那項後，專輯資料夾會放進以它的藝人命名的資料夾。每首歌沒有同一位藝人的專輯，還有播放清單，仍留在下載資料夾。已經下好的專輯留在原地。
settings-file-lyrics = 歌詞寫進檔案
settings-file-lyrics-desc = 下載的歌帶上你看到的歌詞，給別的播放器用。對好時的歌詞存成 LRC。
settings-file-lyrics-synced = 含時間
settings-file-lyrics-plain = 只有字
settings-file-lyrics-off = 不要
settings-file-format = 檔案格式
settings-file-format-desc = 只對之後下的歌有效。AAC 幾乎哪裡都能播。Opus 同樣大小好聽一點，但有些播放器和裝置播不出來。
settings-file-format-aac = AAC（.m4a）
settings-file-format-opus = Opus（.opus）
settings-file-format-mp3 = MP3（已轉換）
settings-file-format-mp3-desc = 只對之後下的歌有效。MP3 幾乎哪裡都能播，但它是從 YouTube 的串流轉出來的，所以聽起來比 AAC 或 Opus 差一點，檔也比較大。
settings-no-opus = 歌沒有 Opus 時
settings-no-opus-desc = 少數歌只有 AAC。
settings-no-opus-aac = 存成 AAC
settings-no-opus-skip = 略過
settings-opus-as-ogg = 將 Opus 下載存成 .ogg
settings-opus-as-ogg-desc = 使用 .ogg 副檔名而非 .opus，以獲得更好的其他播放器相容性。不會進行轉檔；音訊、封面、中繼資料與歌詞皆維持完全相同。
settings-opus-as-ogg-prompt = 是否也將 { $count } 個現有的 .opus 檔案重新命名為 .ogg？
settings-opus-as-ogg-rename = 立即重新命名
settings-opus-as-ogg-keep = 保留為 .opus
settings-opus-as-ogg-renamed = 已將 { $count } 個 .opus 檔案重新命名為 .ogg。

## Network

settings-network = 網路
settings-backup-stream = 歌被卡住時用備用串流
settings-backup-stream-desc = 登入後，YouTube 用驗證把歌卡掉時（用 VPN 可能會遇到），改播影片帶的那個串流。會多用一點流量。
settings-local-network = 在你的網路上尋找喇叭
settings-local-network-desc = 在網路上找 AirPlay、Chromecast 和 DLNA 喇叭（很多電視和智慧螢幕都算）來播音樂。防火牆可能會跳出來問一次要不要放行。
settings-local-network-hint = 防火牆可能會問要不要放行
settings-airplay-searching = 正在找喇叭…
settings-speakers-searching-more = 正在繼續找…
settings-speakers-none = 找不到喇叭
settings-backup-stream-prompt-title = 播放停止了
settings-backup-stream-prompt-body = YouTube 用驗證把這首歌卡掉了，用 VPN 時可能遇到。備用串流可以接著播，它帶著影片，會多用一點流量。
settings-backup-stream-prompt-enable = 開啟並重試
settings-backup-stream-prompt-settings = 設定
settings-backup-stream-prompt-dismiss = 先不要
settings-proxy = Proxy
settings-proxy-use-system = 使用 Windows 設定
settings-proxy-use-system-system = 使用系統設定
settings-proxy-off = 不用 Proxy
settings-proxy-desc = Aeri 抓的所有東西都走 Proxy：歌曲、歌詞、登入和一起聽。
settings-proxy-windows-uses = Windows 設了用 { $proxy }。
settings-proxy-windows-none = Windows 沒設 Proxy，Aeri 直接連。
settings-proxy-environment-sets = 環境變數設了 { $proxy }。
settings-proxy-environment-none = 沒設 HTTPS_PROXY 或 ALL_PROXY，Aeri 直接連。
settings-windows-proxy = Windows Proxy
settings-system-proxy = 系統 Proxy
settings-proxy-address = Proxy 位址
settings-address = 位址
settings-saved = 已儲存
settings-save = 儲存
settings-proxy-password-note = 位址裡的密碼存在 Windows 認證管理員裡。
settings-proxy-password-note-system = 位址裡的密碼存在系統鑰匙圈裡；不能用時，就存在只有你能讀的檔案裡。
settings-checking = 檢查中…
settings-proxy-test-desc = 檢查 YouTube Music 透過這個設定回不回應。
settings-test-connection = 測試連線
settings-test = 測試
settings-test-working = 可以用：YouTube Music 在 { $ms } 毫秒內回應了。
settings-test-failed = 連不上：{ $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = 那不是 Proxy 位址，例如 http://127.0.0.1:8080
settings-proxy-scheme = 要用 http:// 或 socks5:// 開頭的位址
settings-proxy-no-host = 位址要有主機
settings-proxy-no-port = 位址要有連接埠，例如 :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = { $address } 那裡沒東西在聽。Proxy 有在跑嗎？
settings-proxy-timed-out = Proxy 來不及回應。
settings-proxy-sign-in-refused = Proxy 不接受帳號或密碼。
settings-proxy-not-found = 找不到那個 Proxy 位址。
settings-proxy-restart-desc = 下次啟動時才用新的 Proxy 設定。
settings-dns = DNS over HTTPS
settings-dns-desc = 用 HTTPS 查詢伺服器位址，不用系統 DNS。開啟 Proxy 時會略過這項。
settings-dns-desc-macos = 用 HTTPS 查詢伺服器位址，不用系統 DNS。開啟 Proxy 時會略過這項；在 macOS 上，登入視窗還是用系統 DNS。
settings-dns-system = 使用系統 DNS
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = DNS-over-HTTPS URL
settings-dns-custom-note = 任何符合 RFC 8484 的 DNS-over-HTTPS 伺服器位址（https://）。
# Under the DNS URL, when it isn't a valid DoH address.
settings-dns-not-an-address = 那不是 DNS-over-HTTPS URL，例如 https://1.1.1.1/dns-query
settings-dns-scheme = 要用 https:// 開頭的位址
settings-dns-no-host = 位址要有主機
settings-dns-restart-desc = 下次啟動時才用新的 DNS 設定。

## Storage

settings-cache-cleared = 已清除快取：清出 { $size }
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = 不到 1 MB
settings-storage = 儲存空間
settings-clearing = 正在清除…
settings-measuring = 正在測量…
settings-cache = 快取
settings-clear-cache = 清除快取
settings-audio-cache = 把播過的歌留在磁碟上
settings-audio-cache-desc = 你播過的歌會留在快取裡，再播一次就不用重下。已經下載的歌還是優先。關掉後，留下來的歌會一直在，直到你清快取。
settings-audio-cache-limit = 播過的歌可用空間
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = 已用 { $used } / { $limit }
settings-history = 保留聆聽紀錄
settings-history-desc = 記下你播了什麼、聽了多少，用來產生收聽統計。除非透過 Aeri Link 與手機分享，否則只會留在這台電腦上。關掉後不會再記新的。
settings-history-data = 聆聽紀錄
settings-clear-history = 清除紀錄
settings-export-history = 匯出紀錄
settings-history-cleared = 已清除聆聽紀錄
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
    [one] 已匯出 { $count } 次播放
   *[other] 已匯出 { $count } 次播放
    }

## Keyboard shortcuts

settings-play-pause = 播放 / 暫停
settings-space = 空白鍵
settings-next-previous-song = 下一首 / 上一首歌
settings-ctrl = Ctrl
settings-volume-up-down = 調高 / 調低音量
settings-shortcut-seek = 在歌裡後退 / 前進 5 秒
settings-shortcut-jump = 跳到歌曲的 0%、10% … 90%
settings-shortcut-now-playing = 開啟 / 關閉正在播放
settings-shortcut-device = 在兩個已釘選的輸出裝置之間切換
settings-shortcut-like = 喜歡正在播的歌，或取消喜歡
settings-shortcut-command-palette = 指令面板：頁面、設定、播放清單和動作
settings-shortcut-open-settings = 開啟設定
settings-shortcut-toggle-window = 顯示或隱藏視窗
settings-other-keyboard-shortcuts = 應用程式裡的其他鍵盤快速鍵
settings-search = 搜尋
settings-shortcut-find-in-list = 在歌曲清單裡找
settings-shift = Shift
settings-lyrics-and-now-playing = 歌詞和正在播放
settings-shortcut-queue = 顯示 / 隱藏待播清單
settings-shortcut-full-screen = 正在播放全螢幕：歌詞或影片
settings-shortcut-video-fill = 全螢幕影片：填滿螢幕或符合大小
settings-mini-player-on-off = 迷你播放器開 / 關
settings-back-forward = 上一頁 / 下一頁
settings-alt = Alt
settings-shortcut-back-forward-mouse = 用滑鼠上一頁 / 下一頁
settings-side-buttons = 側鍵
settings-refresh-the-page = 重新整理頁面
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = 放大 / 縮小
settings-shortcut-zoom-reset = 縮放回 100%
settings-shortcut-leave = 離開全螢幕、正在播放或選取
settings-shortcut-undo = 復原上一則訊息提供的復原
settings-shortcut-quit = 就算打開關閉時收到系統匣也結束
settings-esc = Esc

## Updates

settings-updates = 更新
settings-updates-dev-build = 只有裝好的版和免安裝版才能更新（這是開發版）。
settings-checking-for-updates = 正在檢查更新…
settings-up-to-date = 已經是最新版（{ $version }）。
settings-update-downloading = 正在下載 { $version }… { $percent }%
settings-update-ready = { $version } 版已就緒。關掉 Aeri 時就會裝好。
settings-update-available = { $version } 版出了。{ $step }
settings-update-failed = 查不到更新：{ $error }
settings-update-rate-limited = GitHub 在限制你這個網路的更新檢查。{ $minutes } 分鐘後再試。
settings-version = 版本 { $version }。
settings-automatic-updates-desc-packaged = 有新版時檢查並告訴你。
settings-automatic-updates-desc = 在背景下好新版，關掉應用程式時裝好。
settings-automatic-updates = 自動更新
settings-update-channel = 更新頻道
settings-nightly = Nightly
settings-stable = 穩定版
settings-status = 狀態
settings-restart-to-update = 重新啟動以更新
settings-download = 下載
settings-check-now = 立即檢查
settings-another-copy = 另一份
settings-another-copy-desc = Aeri 還從 { $kind } 裝了一份。要刪那份請跑 { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = .deb 那份
settings-another-copy-arch = Arch 套件那份
settings-another-copy-rpm = .rpm 那份
settings-whats-new = 新功能
settings-whats-new-in = { $version } 的新功能

## About

settings-about-tagline = 又快又原生的 YouTube Music 客戶端。
settings-copy = 複製
settings-copy-version-tip = 按兩下複製版本
settings-version-copied = 已複製版本
settings-log-files = 記錄檔
settings-log-files-desc = 這次跑的 aeri.log 和上次跑的 aeri.prev.log，回報問題時可以附上。
settings-about-lyrics-sources = Better Lyrics API：LRCLIB、QQ、酷狗和 Better Lyrics TTML
settings-about-themes-credit = 由社群製作，許多改編自 Better Lyrics 主題商店；每張卡片都有標註創作者
settings-background = 背景
settings-about-background-credit = 移植 Kawarp，MIT © Better Lyrics
settings-fonts-and-icons = 字型和圖示
settings-about-fonts-credit = Inter、DM Sans、Google Sans Flex、Figtree、Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = 已下載 { $shown } 首，還在計算。
settings-counting-downloads = 正在數下載量…
settings-sing-desc = 跟唱的下載：{ $size }
settings-sing-none = 尚未下載
settings-sing-remove = 移除
settings-sing-removed = 已移除跟唱的下載
settings-sing-remove-failed = 無法完全移除跟唱的下載：{ $error }
