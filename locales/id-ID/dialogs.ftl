### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Bersihkan cache?
dialog-cache-freed-size = Ini membebaskan { $size }.
dialog-clear-history-title = Hapus riwayat dengar?
dialog-clear-history-body = Setiap pemutaran yang dicatat di komputer ini akan dihapus, untuk semua akun. Tindakan ini tidak dapat dibatalkan.
dialog-clear-recognized-title = Hapus lagu yang dikenali?
dialog-clear-recognized-body = Daftar lagu yang pernah Anda kenali akan dihapus dari komputer ini. Tindakan ini tidak dapat dibatalkan.
dialog-clear-recognized = Hapus lagu yang dikenali
dialog-cache-frees-space = Ini membebaskan ruang penyimpanan.
dialog-delete-playlist-title = Hapus playlist?
dialog-delete-playlist = Hapus playlist
dialog-delete-upload-title = Hapus unggahan?
dialog-delete-upload = Hapus unggahan
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Tambahkan sumber ini?
dialog-add-source = Tambah sumber
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Pasang tema ini?
dialog-theme-link-body = Aeri akan mengunduh tema { $id } dari galeri tema dan beralih ke tema itu.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Tema ini menggantikan tema terpasang { $name } yang punya ID sama.
dialog-theme-link-install = Pasang tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Ganti tema?
dialog-theme-switch-body = Beralih ke tema bawaan { $name }?
dialog-theme-switch = Ganti
dialog-theme-update-title = Perbarui { $name }?
dialog-theme-update-body = Versi baru tema ini sudah tersedia. Pengaturan Anda tetap sama.
dialog-theme-update-changelog = Yang baru: { $text }
dialog-theme-updates-title = Pembaruan tema
dialog-theme-update = Perbarui
dialog-theme-update-all = Perbarui semua
dialog-theme-updates-later = Nanti saja
dialog-theme-updating = Memperbarui…
dialog-theme-updated = Diperbarui
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) akan menerima judul dan artis lagu yang Anda putar dan yang berikutnya, serta lagu yang Anda unduh jika Unduh dari sumber diaktifkan, dan dapat melihat alamat IP Anda, atau IP proxy jika Anda menggunakannya. Aeri tidak menyediakan atau memeriksa sumber. Tambahkan hanya sumber yang Anda percayai dan berhak Anda gunakan.
dialog-name = Nama
dialog-my-playlist = Playlist Saya
dialog-search-playlists = Cari playlist
dialog-private-desc = Pribadi · hanya Anda yang dapat melihat
dialog-playlist-name = Nama playlist
dialog-description = Deskripsi
dialog-optional-description = Tambahkan deskripsi (opsional)
dialog-visibility = Visibilitas
dialog-private = Pribadi
dialog-unlisted = Tidak publik
dialog-public = Publik
dialog-visibility-prompt = Belum diubah. Pilih salah satu untuk mengubah siapa yang dapat melihatnya.
dialog-turn-off = Matikan
dialog-stop-collaboration = Matikan kolaborasi?
dialog-stop-collaboration-desc = Kolaborator akan dikeluarkan dari playlist. Lagu yang sudah mereka tambahkan tetap ada.
dialog-collaboration-allow = Kolaborator dapat menambahkan lagu.
dialog-collaboration-allow-private = Kolaborator dapat menambahkan lagu. Playlist pribadi ini akan berstatus tidak publik.
dialog-new-collaborators = Izinkan kolaborator baru
dialog-new-collaborators-desc = Nonaktifkan agar tidak ada kolaborator baru yang dapat bergabung melalui tautan.
dialog-copy-invite = Salin tautan undangan
dialog-invite-copied = Tautan undangan disalin. Siapa pun yang membukanya dapat menambahkan lagu.
dialog-invite-instructions = Kirim tautan kepada orang yang ingin Anda ajak. Mereka dapat bergabung melalui YouTube Music.
dialog-invites-off = Kolaborator baru tidak dapat bergabung. Aktifkan Izinkan kolaborator baru untuk mendapatkan tautan undangan.
dialog-collaborators = Kolaborator
dialog-no-collaborators = Belum ada yang bergabung.
dialog-no-credits = YouTube Music tidak memiliki kredit untuk ini. Hanya lagu yang memilikinya, bukan video.
dialog-credits-failed = Tidak dapat memuat kredit.
dialog-delete-playlist-body = “{ $title }” akan dihapus dari koleksi YouTube Music Anda. Tindakan ini tidak dapat dibatalkan.
dialog-delete-upload-body = “{ $title }” akan dihapus dari unggahan YouTube Music Anda. Tindakan ini tidak dapat dibatalkan.
dialog-download-count = Unduh ({ $count })
dialog-edit-playlist = Edit playlist
dialog-picture = Gambar
dialog-change-picture = Ubah gambar
dialog-remove-picture = Hapus
dialog-download-body = Lagu yang belum diunduh: { $count }. Pengunduhan berjalan di latar belakang, dimulai dari lagu yang sedang diputar.
dialog-download-collection-body = Lagu yang belum diunduh dari “{ $title }”: { $count }. Pengunduhan berjalan di latar belakang, dimulai dari lagu yang sedang diputar.
dialog-add-duplicates-title = Sudah ada di playlist
dialog-add-duplicates-some = Sebagian lagu ini sudah ada di “{ $title }”. Tetap tambahkan?
dialog-add-duplicates-body = { $count ->
   *[other] { $more ->
        [0] { $count } lagu ini sudah ada di “{ $title }”: { $songs }. Tetap tambahkan?
       *[other] { $count } lagu ini sudah ada di “{ $title }”: { $songs } dan { $more } lagi. Tetap tambahkan?
    }
}
dialog-add-anyway = Tetap tambahkan
dialog-skip-duplicates = Lewati duplikat
dialog-lyrics-title = Cari lirik
dialog-lyrics-field-title = Judul
dialog-lyrics-hint-title = Judul lagu
dialog-lyrics-field-artist = Artis
dialog-lyrics-hint-artist = Nama artis
dialog-lyrics-field-album = Album
dialog-lyrics-hint-album = Opsional
dialog-lyrics-field-duration = Durasi
dialog-lyrics-hint-duration = mis. 3:45
dialog-lyrics-search = Cari
dialog-lyrics-import = Impor file…
dialog-lyrics-searching = Mencari…
dialog-lyrics-no-results = Lirik tidak ditemukan. Coba sesuaikan judul atau artis, atau impor file.
dialog-lyrics-import-empty = File itu tidak berisi lirik yang dapat digunakan.
dialog-lyrics-import-failed = Tidak dapat membaca file: { $error }
dialog-lyrics-import-too-large = File itu terlalu besar untuk lirik (lebih dari { $limit } MB).
dialog-lyrics-import-not-utf8 = File itu bukan teks UTF-8 atau UTF-16, jadi tidak dapat dibaca sebagai lirik.
dialog-lyrics-search-failed = Tidak dapat menghubungi layanan lirik. Periksa koneksi Anda dan coba lagi.
dialog-lyrics-file-filter = Lirik
lyrics-source-local-file = File lokal
dialog-lyrics-lines =
    { $count ->
       *[other] { $count } baris
    }
dialog-export-playlist = Ekspor playlist
dialog-export-csv = Simpan sebagai CSV…
dialog-export-json = Simpan sebagai JSON…
dialog-export-extension = Gunakan ekstensi file .{ $extension } untuk format ini.

dialog-move-downloads-title = ytm-rs sekarang bernama Aeri
dialog-move-downloads-body = Musik yang Anda unduh ada di folder lama. Pindahkan ke folder baru?
dialog-move-downloads-from = Folder lama
dialog-move-downloads-to = Folder baru
dialog-move-downloads = Pindahkan ke Aeri
dialog-move-downloads-keep = Tetap pakai folder lama
dialog-move-downloads-moving = Memindahkan musik Anda…
# The code to pair a phone by, from Settings › Connections › Aeri on your phone.
dialog-pair-phone-title = Pasangkan ponsel
dialog-pair-phone-body = Di ponsel Anda, buka Pengaturan › Komputer dan ketik kode ini. Berfungsi selama dua menit.
# { $time } counts down, such as "1:45".
dialog-pair-phone-left = { $time } tersisa
dialog-pair-phone-out = Kode ini sudah habis.
dialog-pair-phone-new = Kode baru
# { $address } is where the phone reaches this computer, such as "192.168.1.20", or several of them, separated by commas.
dialog-pair-phone-address =
    { $count ->
        [1] Jika perangkat ini tidak tercantum di ponsel Anda, ketik alamat ini di sana: { $address }
       *[other] Jika perangkat ini tidak tercantum di ponsel Anda, ketik salah satu alamat ini di sana: { $address }
    }
# Below that, on Linux. { $port } is a number, such as 26541.
dialog-pair-phone-firewall = Jika ponsel Anda tidak dapat terhubung, firewall komputer ini mungkin memblokirnya. Izinkan port TCP { $port } dari jaringan Anda.
