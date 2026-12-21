### App interface.

status-upload-complete = Unggahan selesai ({ $count }). YouTube Music mungkin memerlukan waktu sekitar satu menit untuk memproses lagu.
status-upload-failed = Gagal mengunggah: { $details }
status-upload-partial = Berhasil diunggah: { $count }. Gagal: { $details }
status-upload-duplicate = { $name } (sudah ada di unggahan Anda)
status-waiting-transfer = Menunggu transfer selesai menambahkan ke Musik yang Disukai…
status-liking-progress = Menambahkan suka: { $done } dari { $total }…
status-unliking-progress = Menghapus suka: { $done } dari { $total }…
status-playlist-created = Playlist dibuat
status-new-playlist-tracks = Lagu ditambahkan ke playlist baru: { $count }
status-playlist-added = Ditambahkan ke playlist
status-added-playlists =
    { $count ->
       *[other] Ditambahkan ke { $count } playlist
    }
status-removed-playlists =
    { $count ->
       *[other] Dihapus dari { $count } playlist
    }
status-playlist-updated = Playlist diperbarui
status-playlists-updated = Playlist diperbarui
status-picture-unreadable = Tidak dapat membaca gambar tersebut. Coba format JPEG, PNG, atau WebP.
status-playlist-sorted = Playlist diurutkan
status-playlist-sort-failed = Gagal mengurutkan playlist
status-playlist-move-failed = YouTube Music tidak menerima pemindahan tersebut
status-library-saved = Disimpan ke koleksi
status-library-removed = Dihapus dari koleksi
status-speed-dial-pinned = Disematkan ke Dengarkan lagi
status-speed-dial-unpinned = Lepas sematan dari Dengarkan lagi
status-hidden-from-sidebar = Disembunyikan dari bilah sisi. Tampilkan kembali dari menunya di Koleksi › Playlist.
status-unsubscribed = Unsubscribe
status-subscribe-failed = Gagal subscribe
status-unsubscribe-failed = Gagal unsubscribe
status-like-success = Suka ditambahkan: { $count }
status-like-refused = YouTube Music tidak menerima perubahan tersebut. Coba lagi nanti.
status-refused-count = Ditolak YouTube Music: { $count }
status-removed-liked = Dihapus dari lagu yang disukai
status-download-batch = Mengunduh lagu: { $count }
status-download-collection = Mengunduh dari “{ $title }”: { $count }
status-download-stopped = Unduhan{ $name } dihentikan: { $songs } tersimpan
status-download-already = Sudah diunduh
status-download-name-already = “{ $title }” sudah diunduh
status-download-done = Unduhan{ $name } selesai: { $songs }
status-download-already-count = { $count } sudah ada
status-download-fail-count = { $count } gagal diunduh ({ $details })
status-play-premium = “{ $title }” memerlukan YouTube Music Premium
status-play-sign-in = Masuk untuk memutar “{ $title }”
status-age-restricted = dibatasi usia
status-upload-premium = lagu yang diunggah memerlukan YouTube Music Premium di aplikasi ini untuk sementara
status-songs = { $count ->
   *[other] { $count } lagu
}
status-episodes = { $count ->
   *[other] { $count } episode
}
# { $shown } is { $count } written short: "1.2M".
status-plays = { $shown } pemutaran
status-subscribers = { $shown } subscriber
status-monthly-audience = { $count ->
   *[other] { $shown } pendengar bulanan
}
status-download-quoted-title = “{ $title }”
discord-view-artist = Lihat artis
discord-view-album = Lihat album
status-kept-downloaded = Tetap terunduh: lagu yang ditambahkan ke playlist ini juga akan diunduh
status-not-kept-downloaded = Tidak lagi tetap terunduh. Lagu yang telah diunduh akan tetap tersimpan
status-kept-cleaned-up = { $count ->
   *[other] Menghapus { $count } lagu yang keluar dari playlist tersimpan
}
status-resumed-at = Melanjutkan dari sebelumnya, pada { $time }
status-settings-exported = Pengaturan diekspor
status-settings-export-failed = Gagal mengekspor pengaturan: { $error }
status-settings-imported = Pengaturan diimpor. Memulai ulang…
status-settings-not-a-settings-file = Ini bukan file pengaturan dari aplikasi ini, atau filenya rusak. Tidak ada yang diubah.
status-settings-from-newer-app = Pengaturan tersebut berasal dari versi aplikasi yang lebih baru. Perbarui aplikasi terlebih dahulu. Tidak ada yang diubah.
status-settings-file-empty = File pengaturan tersebut tidak berisi pengaturan apa pun. Tidak ada yang diubah.
status-settings-file-unreadable = Tidak dapat membaca file tersebut. Tidak ada yang diubah.
status-settings-bad-value = File pengaturan tersebut memiliki nilai yang tidak dapat digunakan aplikasi untuk “{ $setting }”. Tidak ada yang diubah.
# The downloads moved from the folder by the app's old name to the one by its new name, Aeri.
status-downloads-moved = Musikmu sekarang ada di folder Aeri
status-downloads-moved-but = { $count } file tidak bisa dipindahkan dan masih ada di folder lama
status-downloads-not-moved = Musikmu tidak bisa dipindahkan. Semuanya masih di folder lama.
