### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Bersihkan cache?
dialog-cache-freed-size = Ini membebaskan { $size }.
dialog-clear-history-title = Hapus riwayat mendengarkan?
dialog-clear-history-body = Semua riwayat putar yang tercatat di komputer ini bakal dihapus, untuk semua akun. Ini tidak bisa dibatalkan.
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
dialog-theme-link-body = Aeri bakal mengunduh tema { $id } dari galeri tema lalu beralih ke tema itu.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Ini bakal mengganti tema terpasangmu { $name }, yang ID-nya sama.
dialog-theme-link-install = Pasang tema
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Ganti tema?
dialog-theme-switch-body = Pindah ke tema bawaan { $name }?
dialog-theme-switch = Ganti
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = Judul dan artis lagu yang kamu putar dan lagu berikutnya di antrean bakal dikirim ke { $name } ({ $host }), begitu juga lagu yang kamu unduh kalau Unduh dari sumber aktif. Sumber itu juga bisa lihat alamat IP-mu, atau IP proxy-mu kalau kamu pakai proxy. Aeri nggak menyediakan atau memeriksa sumber. Cuma tambahkan sumber yang kamu percaya dan boleh kamu pakai.
dialog-name = Nama
dialog-my-playlist = Playlist Saya
dialog-search-playlists = Cari playlist
dialog-private-desc = Pribadi · cuma kamu yang bisa lihat
dialog-playlist-name = Nama playlist
dialog-description = Deskripsi
dialog-optional-description = Tambahkan deskripsi (opsional)
dialog-visibility = Visibilitas
dialog-private = Pribadi
dialog-unlisted = Tidak publik
dialog-public = Publik
dialog-visibility-prompt = Belum diubah. Pilih salah satu untuk mengatur siapa yang bisa lihat.
dialog-turn-off = Matikan
dialog-stop-collaboration = Matikan kolaborasi?
dialog-stop-collaboration-desc = Kolaborator bakal dikeluarkan dari playlist. Lagu yang sudah mereka tambahkan tetap ada.
dialog-collaboration-allow = Kolaborator bisa menambahkan lagu.
dialog-collaboration-allow-private = Kolaborator bisa menambahkan lagu. Playlist pribadi ini bakal jadi tidak publik.
dialog-new-collaborators = Izinkan kolaborator baru
dialog-new-collaborators-desc = Matikan supaya nggak ada kolaborator baru yang bisa gabung lewat tautan.
dialog-copy-invite = Salin tautan undangan
dialog-invite-copied = Tautan undangan sudah disalin. Siapa pun yang membukanya bisa menambahkan lagu.
dialog-invite-instructions = Kirim tautannya ke orang yang mau kamu ajak. Mereka bisa gabung lewat YouTube Music.
dialog-invites-off = Kolaborator baru nggak bisa gabung. Aktifkan Izinkan kolaborator baru biar dapat tautan undangan.
dialog-collaborators = Kolaborator
dialog-no-collaborators = Belum ada yang bergabung.
dialog-no-credits = YouTube Music tidak memiliki kredit untuk ini. Hanya lagu yang memilikinya, bukan video.
dialog-credits-failed = Gagal memuat kredit.
dialog-delete-playlist-body = “{ $title }” bakal dihapus dari koleksi YouTube Music kamu. Ini nggak bisa dibatalkan.
dialog-delete-upload-body = “{ $title }” bakal dihapus dari unggahan YouTube Music kamu. Ini nggak bisa dibatalkan.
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
dialog-lyrics-no-results = Liriknya nggak ditemukan. Coba ubah judul atau artisnya, atau impor file.
dialog-lyrics-import-empty = File itu nggak berisi lirik yang bisa dipakai.
dialog-lyrics-import-failed = Gagal membaca file: { $error }
dialog-lyrics-import-too-large = File-nya terlalu besar buat lirik (lebih dari { $limit } MB).
dialog-lyrics-import-not-utf8 = File itu bukan teks UTF-8 atau UTF-16, jadi nggak bisa dibaca sebagai lirik.
dialog-lyrics-search-failed = Nggak bisa terhubung ke layanan lirik. Cek koneksimu lalu coba lagi.
dialog-lyrics-file-filter = Lirik
lyrics-source-local-file = File lokal
dialog-lyrics-lines = { $count } baris

dialog-export-playlist = Ekspor playlist
dialog-export-csv = Simpan sebagai CSV…
dialog-export-json = Simpan sebagai JSON…
dialog-export-extension = Pakai ekstensi file .{ $extension } untuk format ini.
# Asked once, on the first start since the app was renamed. ytm-rs is its old name, Aeri its new one.
dialog-move-downloads-title = ytm-rs sekarang bernama Aeri
dialog-move-downloads-body = Musik yang kamu unduh ada di folder lama. Pindahkan ke folder baru?
# Each before the folder's path, on a line of its own.
dialog-move-downloads-from = Folder lama
dialog-move-downloads-to = Folder baru
dialog-move-downloads = Pindahkan ke Aeri
dialog-move-downloads-keep = Tetap pakai folder lama
dialog-move-downloads-moving = Memindahkan musikmu…
