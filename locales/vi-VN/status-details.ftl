### App interface.

status-upload-complete = Tải lên hoàn tất ({ $count }). YouTube Music có thể mất một phút để xử lý các bản nhạc.
status-upload-failed = Tải lên không thành công: { $details }
status-upload-partial = Đã tải lên: { $count }. Không thành công: { $details }
status-upload-duplicate = { $name } (đã có trong mục tải lên của bạn)
status-waiting-transfer = Đang đợi quá trình thêm vào Nhạc đã thích hoàn tất…
status-liking-progress = Thêm lượt thích: { $done } của { $total }…
status-unliking-progress = Đang xóa lượt thích: { $done } của { $total }…
status-playlist-created = Đã tạo danh sách phát
status-new-playlist-tracks = Các bản nhạc được thêm vào danh sách phát mới: { $count }
status-playlist-added = Đã thêm vào danh sách phát
status-added-playlists =
    { $count ->
       *[other] Đã thêm vào { $count } danh sách phát
    }
status-removed-playlists =
    { $count ->
       *[other] Đã xóa khỏi { $count } danh sách phát
    }
status-saved-to = Đã lưu vào { $playlist }
status-playlist-updated = Đã cập nhật danh sách phát
status-playlists-updated = Đã cập nhật danh sách phát
status-picture-unreadable = Không thể đọc hình ảnh đó. Hãy thử JPEG, PNG hoặc WebP.
status-playlist-sorted = Danh sách phát được sắp xếp
status-playlist-sort-failed = Không thể sắp xếp danh sách phát
status-playlist-move-failed = YouTube Music đã không thực hiện động thái đó
status-library-saved = Đã lưu vào thư viện
status-library-removed = Đã xóa khỏi thư viện
status-speed-dial-pinned = Đã ghim vào Nghe lại
status-speed-dial-unpinned = Đã bỏ ghim khỏi Nghe lại
status-not-interested = Đã xóa khỏi Trang chủ
status-artist-hidden = Đã ẩn { $name }. Bạn có thể hiện lại trong Cài đặt › Nội dung & xếp hạng.
status-hidden-from-sidebar = Đã ẩn khỏi thanh bên. Hiện lại từ menu của mục đó trong Thư viện › Danh sách phát.
status-unsubscribed = Hủy đăng ký
status-subscribe-failed = Không thể đăng ký
status-unsubscribe-failed = Không thể hủy đăng ký
status-like-success = Đã thêm lượt thích: { $count }
status-like-refused = YouTube Music không chấp nhận thay đổi. Hãy thử lại sau một thời gian.
status-refused-count = YouTube Music từ chối: { $count }
status-removed-liked = Đã xóa khỏi bài hát đã thích
status-download-batch = Đang tải xuống bản nhạc: { $count }
status-download-collection = Đang tải xuống từ “{ $title }”: { $count }
status-download-stopped = Đã dừng tải xuống{ $name }: Đã lưu { $songs }
status-download-already = Đã tải xuống rồi
status-download-name-already = “{ $title }” đã được tải xuống rồi
status-download-done = Đã tải xuống{ $name }: { $songs }
status-download-already-count = { $count } đã có rồi
status-download-fail-count = Không thể tải xuống { $count } ({ $details })
status-play-premium = “{ $title }” cần YouTube Music Premium
status-play-sign-in = Đăng nhập để chơi “{ $title }”
status-age-restricted = nó bị giới hạn độ tuổi
status-upload-premium = bài hát đã tải lên hiện cần YouTube Music Premium trong ứng dụng này
status-songs = { $count } bài hát
status-episodes = { $count } tập
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown } lượt phát
status-subscribers = { $shown } người đăng ký
status-monthly-audience = { $count ->
   *[other] { $shown } người nghe hàng tháng
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = Xem nghệ sĩ
discord-view-album = Xem album
status-kept-downloaded = Giữ đã tải: bài thêm vào danh sách phát này cũng được tải
status-not-kept-downloaded = Không còn giữ đã tải. Bài đã tải vẫn còn
status-kept-cleaned-up = { $count ->
   *[other] Đã xóa { $count } bài hát rời khỏi danh sách phát được giữ đã tải
    }
status-resumed-at = Tiếp từ chỗ bạn dừng, tại { $time }
status-settings-exported = Đã xuất cài đặt
status-settings-export-failed = Không xuất được cài đặt: { $error }
status-settings-imported = Đã nhập cài đặt. Đang khởi động lại…
status-settings-not-a-settings-file = Đó không phải tệp cài đặt từ ứng dụng này, hoặc tệp bị hỏng. Không có gì bị thay đổi.
status-settings-from-newer-app = Các cài đặt đó đến từ phiên bản ứng dụng mới hơn. Hãy cập nhật trước. Không có gì bị thay đổi.
status-settings-file-empty = Tệp cài đặt đó không có cài đặt nào. Không có gì bị thay đổi.
status-settings-file-unreadable = Không đọc được tệp đó. Không có gì bị thay đổi.
status-settings-bad-value = Tệp cài đặt đó có giá trị ứng dụng không dùng được cho “{ $setting }”. Không có gì bị thay đổi.

status-downloads-moved = Nhạc của bạn hiện ở trong thư mục Aeri
status-downloads-moved-but = Không thể chuyển { $count } tệp, các tệp này vẫn ở thư mục cũ
status-downloads-not-moved = Không thể chuyển nhạc của bạn. Nhạc vẫn ở thư mục cũ.
