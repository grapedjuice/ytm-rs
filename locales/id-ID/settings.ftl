### Settings: the page's categories, sections, rows and their descriptions.
###
### Each line is a message: its id, then `=`, then the text. Translate the text only.
### Keep { $name }-style variables as they are; they can go anywhere in the sentence.
### The descriptions under a setting say what it does in a sentence or two; buttons and
### row titles have less room, so keep those short.

## The page and its categories

settings-playback = Pemutaran
settings-lyrics = Lirik
settings-appearance = Tampilan
settings-connections = Koneksi
settings-account = Akun
settings-general = Umum
settings-keyboard-shortcuts = Pintasan keyboard
settings-about = Tentang
settings-content-and-ratings = Konten & rating
settings-advanced = Lanjutan
# The headings the categories are grouped under, down the side.
settings-group-listening = Mendengarkan
settings-group-look = Tampilan
settings-group-accounts = Akun
settings-group-app = Aplikasi
settings-group-more = Lainnya
settings-section-text = Teks dan ukuran
settings-section-layout = Tata letak
settings-section-motion = Gerakan
settings-section-between-songs = Di antara lagu
settings-section-translation = Terjemahan dan romanisasi
# Above the settings a search finds, where a category's name goes otherwise.
settings-search-results = Hasil pencarian
# Sections: what's shown (Content & ratings), and light or dark and the accent (Themes).
settings-content = Konten
settings-colours = Warna
settings-no-match = Tidak ada pengaturan yang cocok dengan “{ $query }”
settings-title = Pengaturan
settings-search-box = Cari pengaturan
settings-clear = Hapus
# A button above the settings, there while one changed here waits for the next start.
settings-restart-to-apply = Mulai ulang untuk menerapkan

## Account

settings-signed-in-desc = Masuk dengan Google. Beranda, koleksi, dan lagu yang Anda sukai diambil dari akun ini. Disimpan terenkripsi di Windows Credential Manager.
settings-signed-in-desc-system = Masuk dengan Google. Beranda, koleksi, dan lagu yang Anda sukai diambil dari akun ini. Disimpan di keyring sistem, atau jika tidak tersedia, disimpan dalam file yang hanya dapat dibaca oleh Anda.
settings-sign-out = Keluar
settings-channel = Channel
settings-channel-desc = Akun Google Anda dan setiap channel YouTube yang dikelolanya memiliki koleksi, lagu yang disukai, riwayat, dan rekomendasi masing-masing.
settings-not-signed-in = Belum masuk
settings-not-signed-in-desc = Masuk untuk mengakses beranda, koleksi, dan lagu yang Anda sukai.
settings-sign-in-with-google = Masuk dengan Google
settings-sign-in-finish = Selesaikan proses masuk pada jendela yang baru terbuka.
settings-sign-in-with-cookies = Masuk dengan cookie
settings-sign-in-with-cookies-desc = Tempel header Cookie dari youtube.com atau music.youtube.com di browser Anda.
settings-paste-cookies = Tempel cookie
settings-open-in-browser = Buka di browser
settings-cookie-instructions = Masuk di youtube.com atau music.youtube.com pada jendela browser pribadi dan buka alat pengembang (F12, atau ⌥⌘I di Mac). Di Network, muat ulang halaman, klik permintaan mana pun, lalu salin header Cookie-nya. Kemudian tutup jendela pribadi tanpa keluar, agar browser berhenti memakai proses masuk itu.
settings-cookie-hint = Header Cookie (SAPISID=…; SID=…)
settings-sign-in = Masuk
settings-no-channel = { $name } (Tanpa channel)
settings-another-channel = Channel lain
settings-channel-not-during-transfer = Tidak dapat dilakukan saat transfer sedang berjalan
settings-switching = Beralih channel…
settings-music-premium = Akun saya memiliki YouTube Music Premium
settings-music-premium-desc = Aktifkan jika lagu lambat mulai saat masuk dengan Music Premium. Lagu akan mulai lewat pemutar bawaan yang lebih cepat, dan jika YouTube menolaknya, lagu diputar seperti biasa.

## Playback

settings-autoplay = Putar otomatis
settings-autoplay-desc = Tetap memutar lagu yang serupa saat antrean habis.
settings-autoplay-from = Putar otomatis dari
settings-autoplay-from-desc = Radio memutar lagu dengan gaya yang sama. Terkait menambahkan satu lagu setiap kali dari "Anda mungkin juga menyukai", sehingga musik lebih bervariasi.
settings-pick-up-queue = Ambil antrean dari perangkat lain
settings-pick-up-queue-desc = Saat tidak ada yang diputar di sini, ambil antrean yang terakhir diputar di ponsel atau tempat lain, dalam keadaan dijeda. Memerlukan Premium.
settings-resume-on-open = Lanjutkan pemutaran saat aplikasi dibuka
settings-resume-on-open-desc = Putar lagu terakhir dari tempat Anda berhenti, juga saat aplikasi dimulai di baki saat Anda masuk ke komputer.
settings-shuffle-mode = Mode acak
settings-shuffle-mode-desc = Seimbang menyebar artis dan album secara merata di sepanjang antrean. Acak murni mengacak biasa tanpa mengatur jarak antar artis.
settings-shuffle-mode-balanced = Seimbang
settings-shuffle-mode-random = Acak murni
settings-shuffle-unplayed-albums = Acak hanya trek album yang belum diputar
settings-shuffle-unplayed-albums-desc = Saat Anda menyalakan acak selama album, hanya trek yang belum mulai diputar di antrean ini yang diacak berikutnya.
settings-smart-shuffle = Acak pintar
settings-smart-shuffle-desc = Izinkan beralih ke Acak cerdas, yang menyelipkan lagu serupa pada interval tertentu. Mematikannya akan menghapus rekomendasi yang diselipkan dan menjaga tombol acak tetap 2 status.
settings-shuffle-off = Acak nonaktif
settings-shuffle-tip-off = Acak nonaktif (klik untuk mengacak)
settings-shuffle-tip-off-menu = Klik untuk mengacak · Klik kanan untuk opsi
settings-shuffle-tip-on = Acak aktif (klik untuk mematikan)
settings-shuffle-tip-on-smart = Acak aktif (klik untuk Acak pintar)
settings-shuffle-tip-smart = Acak pintar aktif (klik untuk mematikan)
settings-smart-shuffle-interval = Interval acak cerdas
settings-smart-shuffle-interval-desc = Jumlah lagu antrean yang diputar sebelum menyelipkan trek rekomendasi (bawaan: 3).
settings-smart-shuffle-interval-songs =
    { $count ->
       *[other] { $count } lagu
    }
settings-gapless-playback = Putar tanpa jeda
settings-gapless-playback-desc = Putar lagu berurutan tanpa jeda, untuk album dan rekaman live yang nyambung.
settings-crossfade-songs = Crossfade lagu
settings-crossfade-songs-desc = Memudarkan akhir setiap lagu dengan awal lagu berikutnya agar transisi mulus.
settings-crossfade-length = Durasi crossfade
settings-crossfade-style = Gaya crossfade
settings-crossfade-style-desc = Campur dengan laju tetap, masuk dan keluar dari fade secara bertahap, atau tukar bass di sekitar tengah.
settings-crossfade-linear = Linear
settings-crossfade-smooth = Halus
settings-crossfade-bass-swap = Tukar bass
settings-crossfade-when-skipping = Crossfade saat lompat lagu
settings-crossfade-when-skipping-desc = Lagu juga memudar ke lagu berikutnya saat Anda beralih maju. Saat beralih mundur atau memilih lagu secara langsung, pemutaran tetap berpindah seketika.
settings-skip-silence = Lewati hening di akhir
settings-skip-silence-desc = Jika lagu hening selama beberapa detik di paruh akhir, pemutaran akan beralih ke lagu berikutnya. Fitur ini melewati bagian akhir yang hening lama dan trek tersembunyi sesudahnya.
settings-keep-screen-on = Biarkan layar tetap menyala saat musik diputar
settings-keep-screen-on-desc = Saat lagu diputar, aplikasi meminta sistem agar layar tetap menyala, seperti saat memutar video musik. Bagaimanapun, musik meminta komputer agar tidak tidur.
settings-double-click-play = Klik dua kali untuk memutar lagu
settings-double-click-play-desc = Klik sekali menyorot baris lagu tanpa masuk ke mode pilih; klik dua kali (atau klik ikon putar di sampul) untuk memutar. Ctrl-klik, Shift-klik, atau Pilih tetap memilih baris.
settings-queue-up-next = Tambahkan ke antrean diputar berikutnya
settings-queue-up-next-desc = Lagu yang ditambahkan ke antrean ditempatkan di depan lagu playlist dan putar otomatis yang tersisa, sesuai urutan Anda menambahkannya. Saat mati, lagu ditempatkan sebelum lagu putar otomatis pertama yang akan datang, atau di akhir jika tidak ada.
settings-keep-queued-on-play = Pertahankan lagu antrean saat memutar yang lain
settings-keep-queued-on-play-desc = Pertahankan trek yang ditambahkan dengan Putar berikutnya atau Tambahkan ke antrean di depan playlist, album, atau lagu baru alih-alih menghapusnya.
settings-hide-disconnected-outputs = Sembunyikan output audio yang tidak tersedia
settings-hide-disconnected-outputs-desc = Sembunyikan output audio HDMI dan DisplayPort yang terputus tanpa monitor terpasang.
settings-hide-explicit-songs = Sembunyikan lagu eksplisit
settings-hide-explicit-songs-desc = Lagu bertanda E tidak ditampilkan di daftar lagu, hasil pencarian, antrean, dan putar otomatis. Lagu yang sedang diputar tetap dilanjutkan hingga selesai.
settings-hidden-artists = Artis tersembunyi
settings-hidden-artists-none = Tidak ada artis yang disembunyikan. Untuk menyembunyikan artis, gunakan Sembunyikan artis di halamannya atau di menu lagu.
settings-hidden-songs = Lagu tersembunyi
settings-hidden-songs-none = Tidak ada lagu yang disembunyikan. Untuk menyembunyikan lagu, gunakan Sembunyikan lagu di menunya.
settings-personal-search = Hasil pencarian yang dipersonalisasi
settings-personal-search-desc = YouTube Music mengurutkan lagu, video, dan hasil teratas untuk akun Anda. Jika mati, hasilnya muncul seperti saat keluar, yang sering kali lebih baik menemukan judul persisnya.
settings-playlist-suggestions = Lagu yang disarankan di playlist
settings-playlist-suggestions-desc = Di bawah playlist Anda sendiri, lagu yang disarankan YouTube Music untuk playlist itu, masing-masing dengan tombol untuk menambahkannya.
settings-show-podcasts = Tampilkan podcast
settings-show-podcasts-desc = Acara dan episode podcast: filter Podcast akan muncul di Beranda, pada hasil pencarian, serta podcast yang telah Anda simpan di koleksi.
settings-show-comments = Tampilkan komentar
settings-show-comments-desc = Tab Komentar di layar Sedang Diputar. Lihat ulasan tentang lagu, urutkan berdasarkan Teratas atau Terbaru, lengkap dengan balasan. Jika sudah masuk, Anda dapat berkomentar, membalas, dan memberikan tanda suka.
settings-use-youtubes-restricted-mode = Pakai Mode Terbatas YouTube
settings-use-youtubes-restricted-mode-desc = Lebih ketat: YouTube juga menyaring konten lain yang dianggap dewasa, tidak hanya lagu eksplisit. Berlaku untuk halaman yang dimuat mulai saat ini.

## Song ratings

settings-song-ratings = Penilaian lagu
settings-ratings-player-button = Tombol "tidak suka" di pemutar
settings-ratings-player-button-desc = Tampilkan tombol jempol ke bawah di samping tombol hati.
settings-ratings-list-icons = Ikon penilaian di daftar lagu
settings-ratings-list-icons-desc = Tampilkan penilaian di samping durasi. Arahkan kursor ke lagu yang belum dinilai untuk memunculkan tombol Suka.
settings-ratings-dim-disliked = Redupkan lagu yang tidak disuka
settings-ratings-dim-disliked-desc = Lagu yang tidak Anda sukai ditampilkan dengan warna pudar di daftar lagu.
settings-ratings-skip-disliked = Tidak suka langsung lompat ke lagu berikutnya
settings-ratings-skip-disliked-desc = Lanjut ke lagu berikutnya setelah YouTube Music mengonfirmasi tidak suka. Tamu di Mendengarkan bersama mengikuti pemutaran host.
settings-ratings-dislike-notices = Notifikasi tidak suka
settings-ratings-dislike-notices-desc = Munculkan pesan saat "tidak suka" disimpan atau dibatalkan.
settings-ratings-unlike-notices = Notifikasi hapus suka
settings-ratings-unlike-notices-desc = Tampilkan tombol Urungkan sebelum penghapusan dikirim ke YouTube Music.
settings-ratings-safe-likes = Perlindungan suka
settings-ratings-safe-likes-desc = Tahan tombol suka untuk menghapus suka.
settings-ratings-hold-to-remove = Tahan untuk menghapus suka

## Sound

settings-sound = Suara
settings-volume-normalization = Normalisasi volume
settings-logarithmic-volume = Volume logaritmik
settings-logarithmic-volume-desc = Kurva penggeser volume disesuaikan dengan persepsi pendengaran manusia terhadap kenyaringan suara, sehingga tingkat volume rendah tidak menumpuk di beberapa piksel pertama.
settings-volume-step = Langkah volume
settings-volume-step-desc = Seberapa jauh satu takik roda tetikus, atau Volume naik / turun, menggeser volume.
settings-fade-when-pausing = Memudar saat jeda
settings-fade-when-pausing-desc = Volume musik diturunkan perlahan saat dijeda, dan dinaikkan kembali saat diputar, selama seperlima detik. Jika dinonaktifkan, musik langsung berhenti dan mulai seketika.
settings-high-quality-audio = Audio kualitas tinggi
settings-high-quality-audio-desc = 256 kbps, bukan 128 kbps, untuk akun YouTube Premium. Berlaku mulai lagu berikutnya.
settings-output-device = Putar di
settings-output-device-desc = Perangkat pemutaran musik: speaker atau headphone komputer ini, atau speaker di jaringan Anda (dengan Cari speaker di jaringan aktif). Jika perangkat yang dipilih tidak ada, sistem akan menggunakan perangkat default Windows hingga perangkat tersebut tersedia kembali.
settings-output-device-desc-system = Tempat musik diputar: speaker atau headphone komputer ini, atau speaker di jaringan Anda (dengan Cari speaker di jaringan Anda aktif). Perangkat yang dipilih, jika tidak ada, memakai default sistem sampai kembali.
settings-pinned-devices = Perangkat yang disematkan
settings-pinned-devices-desc = Menyematkan dua kartu suara; pintasan keyboard beralih pemutaran di antara keduanya. Atur pintasan di Pengaturan > Pintasan keyboard.
settings-pin-a = Sematan A
settings-pin-b = Sematan B
settings-pin-none = Tidak ada yang disematkan
settings-this-computer = Komputer ini
settings-on-your-network = Di jaringan Anda
settings-playing-on = Diputar di { $name }
# The player bar's "Play on" button, with speakers picked that aren't playing (not found yet, or let go of while nothing plays).
settings-play-on-picked = Putar di: { $name }
settings-connecting-to = Menyambung ke { $name }…
settings-couldnt-play-on = Tidak dapat memutar di { $name }: diputar di komputer ini
settings-windows-default = Default Windows
settings-system-default = Default sistem
settings-not-connected = { $name } (tidak tersambung)
settings-normalization-off-desc = Lagu diputar sekeras saat dibuat. Normal menyamakan semuanya ke tingkat yang sama, Keras ke tingkat yang sama dan lebih tinggi, dan Pelan ke tingkat yang sama dan lebih rendah.
settings-normalization-loud-desc = Lagu diputar di tingkat yang sama dan lebih tinggi, 3 dB di atas Normal: lagu yang keras diturunkan lebih sedikit, dan lagu yang pelan dinaikkan hingga 6 dB.
settings-normalization-normal-desc = Semua lagu diputar di tingkat volume yang sama: lagu yang keras diturunkan seperti di YouTube Music, dan lagu yang pelan dinaikkan hingga 6 dB.
settings-normalization-quiet-desc = Semua lagu diputar di tingkat volume yang sama tetapi lebih rendah: lagu yang keras diturunkan lebih jauh, sehingga lagu yang pelan jarang perlu dinaikkan.
# After the level's description, while a song plays: what normalization does to it. { $db } is a number of decibels, such as 3.2.
settings-normalization-song-no-figure = Lagu ini: tidak ada data kenyaringan dari YouTube, sehingga diputar apa adanya.
settings-normalization-song-level = Lagu ini: sudah sesuai level standar.
settings-normalization-song-up = Lagu ini: dinaikkan { $db } dB.
settings-normalization-song-down = Lagu ini: diturunkan { $db } dB.
settings-headphone-crossfeed = Crossfeed headphone
settings-headphone-crossfeed-desc = Tiap telinga dapat mendengar sedikit bass dari kanal lainnya seperti dari speaker di depan Anda, sehingga lagu yang audionya hanya berada di satu sisi lebih nyaman didengar melalui headphone.
settings-mono-audio = Audio mono
settings-mono-audio-desc = Putar kedua kanal di tiap telinga: cocok jika Anda menggunakan satu earbud, atau jika Anda hanya mendengar dari satu telinga.
settings-balance = Keseimbangan
settings-balance-desc = Geser suara ke telinga kiri atau kanan. Total kerasnya tetap: sisi yang dituju makin keras, sisi lainnya makin pelan.
settings-centre = Tengah

## Equalizer

settings-equalizer = Equalizer
settings-equalizer-desc = Atur suara dari bass rendah hingga treble. Hanya audio yang Anda dengar yang terpengaruh; tidak mengubah file unduhan atau audio yang didengar peserta lain di sesi Mendengarkan bersama.
settings-preset = Preset
settings-custom = Kustom
settings-equalizer-preset = Preset equalizer
# The equalizer's presets.
settings-eq-flat = Datar
settings-eq-bass-boost = Penguat bass
settings-eq-treble-boost = Penguat treble
settings-eq-vocal = Vokal
settings-eq-rock = Rock
settings-eq-pop = Pop
settings-eq-electronic = Elektronik
settings-eq-acoustic = Akustik
settings-eq-classical = Klasik
settings-eq-late-night = Larut malam
# Not shown: words a search in Settings finds the equalizer by.
settings-equalizer-search-words = Equalizer pita bass mid treble frekuensi
settings-prevent-clipping = Cegah clipping
settings-prevent-clipping-desc = Seluruh suara diturunkan sebesar penguatan pada pita frekuensi, sehingga memperkecil kemungkinan audio pecah pada lagu yang bervolume tinggi.
settings-0-db = 0 dB

## Speed and effects

settings-playback-speed = Kecepatan dan efek
settings-playback-speed-desc = Putar lagu lebih cepat atau lebih lambat, dalam kunci nada lain, dengan reverb atau bass lebih kuat, juga dari tombol di bilah pemutar. Lirik tetap sinkron. Kembali normal setiap kali Aeri dimulai, kecuali untuk lagu yang Anda minta diingat.
settings-speed = Kecepatan
settings-podcast-speed = Kecepatan podcast
settings-podcast-speed-desc = Episode podcast diputar dengan kecepatan ini dan tetap tersimpan saat Aeri dibuka lagi. Kecepatan di bilah pemutar mengubahnya saat episode diputar.
settings-keep-pitch = Jaga nada
settings-keep-pitch-desc = Lebih cepat atau lebih lambat tanpa bunyinya jadi lebih tinggi atau lebih rendah. Jika dimatikan, nadanya ikut berubah mengikuti kecepatan, seperti piringan hitam.
settings-transpose = Transposisi
settings-transpose-desc = Menaikkan atau menurunkan nada per seminada dengan kecepatan tetap. 12 adalah satu oktaf.
settings-reverb = Reverb
settings-reverb-desc = Lagu terdengar seolah diputar di ruangan atau aula. Hanya Anda yang mendengarnya: unduhan tidak mendapatkannya.
settings-reverb-room-size = Ukuran ruangan
settings-reverb-room = Ruangan
settings-reverb-hall = Aula
settings-reverb-big-hall = Aula besar
settings-bass-desc = Mengangkat bass, di atas equalizer. Hanya Anda yang mendengarnya: unduhan tidak mendapatkannya.
settings-playback-speed-jam-note = Kembali ke normal selama Anda berada di sesi Jam, agar semua orang mendengarkan lagu yang sama.
settings-playback-speed-phone-note = Ponsel Anda yang memutar, dengan kecepatannya sendiri dan tanpa efek ini. Efek kembali saat musik diputar di komputer ini.
settings-remembered-songs = Lagu yang diingat
settings-remembered-eq = Equalizer: { $preset }
settings-remembered-forget = Lupakan
settings-remembered-forget-all = Lupakan semua
settings-remembered-count =
    { $count ->
       *[other] { $count } lagu
    }
settings-sources = Sumber
settings-sources-empty = Tambahkan sumber audio Anda sendiri, dan lagu diputar darinya jika sumber itu memilikinya. Aeri tidak menyediakan sumber apa pun.
settings-sources-note = Ditanyakan dalam urutan ini, sebelum YouTube Music. Perubahan berlaku mulai lagu berikutnya.
settings-sources-downloads = Unduh dari sumber
settings-sources-downloads-desc = Lagu yang Anda unduh berasal dari sumber Anda jika sumber itu memilikinya. File asli disimpan kecuali unduhan diatur ke MP3. File lossless dapat sepuluh kali lebih besar atau lebih, termasuk lagu yang diunduh secara otomatis.
settings-source-address = Alamat sumber
settings-source-add = Tambah
settings-source-kept-note = Alamat disimpan di Windows Credential Manager, atau, jika tidak dapat digunakan, dalam file yang hanya dapat dibaca oleh Anda.
settings-source-kept-note-system = Alamat disimpan di keyring sistem, atau, jika tidak dapat digunakan, dalam file yang hanya dapat dibaca oleh Anda.
# { $name }: what the source calls itself. { $host }: the host name in its address.
settings-source-added = { $name } ({ $host }) ditambahkan.
# Under the source address, when it can't be added.
settings-source-bad-address = Itu bukan alamat yang dapat dimiliki sumber.
settings-source-insecure = Gunakan alamat https://. http:// biasa hanya berfungsi di komputer ini atau jaringan rumah Anda.
settings-source-unreachable = Tidak dapat terhubung ke alamat itu. Mungkin sedang tidak aktif, atau diblokir oleh jaringan atau penyedia internet Anda.
settings-source-not-a-source = Alamat itu tidak menjawab seperti sumber.
settings-source-no-search = Sumber itu tidak dapat mencari lagu, jadi tidak dapat digunakan.
settings-source-declined = Sumber ini tidak menerima permintaan dari Aeri.
settings-source-already-added = Sumber itu sudah ada di daftar Anda.
settings-source-save-failed = Tidak dapat menyimpan sumber Anda: { $error }
settings-source-answered = Sumber ini merespons.

## Music videos

settings-music-videos = Video musik
settings-songs-not-videos = Putar lagu, bukan video musik
settings-songs-not-videos-desc = Jika rekaman album tersedia di YouTube Music, rekaman tersebut diputar sebagai pengganti video musik resmi, tanpa intro, skit, atau suntingan khusus video. Isi daftar tetap ditampilkan seperti semula.
settings-show-music-videos = Tampilkan video musik
settings-show-music-videos-desc = Video musik diputar dengan gambar bergerak dan suara aslinya, tanpa lirik. Jika pengaturan ini dinonaktifkan dan versi lagu diputar sebagai gantinya, tombol untuk beralih antara Lagu dan Video tidak muncul di layar Sedang diputar. Tombol itu tetap tersedia untuk video musik.
settings-video-quality = Kualitas video
settings-video-quality-desc = Video musik diputar dengan ketajaman ini, atau sedekat mungkin di bawahnya sesuai ketersediaan. Kualitas 1080p memerlukan daya pemrosesan sekitar tiga kali lipat dibanding 720p, yang mungkin membebani komputer berspesifikasi rendah.
settings-ambient-light = Cahaya ambien
settings-ambient-light-desc = Lampu di belakang yang warnanya berubah sesuai video
settings-animated-covers = Sampul bergerak
settings-animated-covers-desc = Sampul beberapa album bergerak di layar Sedang diputar jika Apple Music punya klipnya.
settings-hide-videos-in-search = Sembunyikan video dari pencarian
settings-hide-videos-in-search-desc = Hasil pencarian hanya menampilkan lagu, album, artis, dan playlist.
settings-home-music-videos = Tampilkan video musik di Beranda
settings-home-music-videos-desc = Sertakan rak video musik dan video di umpan Beranda Anda, bukan menyembunyikannya.
settings-widescreen-home-videos = Thumbnail layar lebar di Beranda
settings-widescreen-home-videos-desc = Tampilkan video musik di Beranda dalam layar lebar 16:9, bukan memotongnya menjadi persegi.
settings-skip-non-music-parts = Lewati bagian non-musik
settings-skip-non-music-parts-desc = Lompati bagian percakapan, skit, dan jeda sponsor pada video musik berdasarkan penanda komunitas SponsorBlock. Tidak berlaku untuk versi album lagu.

## Lyrics

settings-romanization = Romanisasi
settings-romanization-desc = Aksara Jepang, Korea, Mandarin, Kiril, dan lainnya ditampilkan dalam huruf Latin. Sinkron dengan lirik jika sumbernya menyediakan.
settings-skip-romanization = Jangan romanisasi bahasa ini
settings-skip-romanization-desc = Pertahankan aksara aslinya untuk bahasa-bahasa ini, meskipun sumber lirik tidak menyebutkan bahasanya. Terjemahan tetap berfungsi.
settings-roman-only = Hanya lirik yang diromanisasi
settings-roman-only-desc = Tampilkan romanisasi sebagai pengganti setiap baris. Pertahankan yang asli jika romanisasi tidak tersedia.
settings-translation = Terjemahan
settings-translation-desc = Diterjemahkan oleh Unison, atau Google jika Unison tidak tersedia. Lirik yang menyertakan terjemahan bawaan akan menggunakan terjemahan tersebut.
settings-translate-into = Terjemahkan ke
settings-translate-fallback = Bahasa terjemahan cadangan
settings-translate-fallback-desc = Digunakan saat lirik lagu sudah dalam bahasa terjemahan utama.
settings-translate-fallback-none = Tidak ada
settings-skip-translation = Jangan terjemahkan bahasa ini
settings-skip-translation-desc = Pertahankan lirik asli dalam bahasa-bahasa ini. Romanisasi tetap berfungsi.
settings-lyrics-look = Gaya lirik
settings-lyrics-look-desc = Lirik dari tema terpasang lainnya, sementara bagian aplikasi lainnya tetap memakai tema Anda.
settings-text-size = Ukuran teks
settings-text-size-desc = Mengatur ukuran teks lirik menjadi lebih besar atau lebih kecil. Diterapkan di atas ukuran bawaan tema.
settings-larger = Lebih besar
settings-smaller = Lebih kecil
settings-line-weight = Ketebalan huruf
settings-line-weight-desc = Seberapa tebal liriknya, menggantikan bawaan tema.
settings-theme-default = Bawaan tema
settings-lyrics-font = Font lirik
settings-lyrics-font-desc = Hanya untuk baris lirik. Romanisasi dan terjemahan tetap memakai font aplikasi.
settings-lyrics-font-app = Font aplikasi
settings-weight-light = Tipis
settings-weight-regular = Biasa
settings-weight-medium = Sedang
settings-weight-semibold = Agak tebal
settings-weight-bold = Tebal
settings-weight-extra-bold = Ekstra tebal
settings-translation-size = Ukuran terjemahan
settings-translation-size-desc = Membesarkan atau mengecilkan baris terjemahan dan romanisasi di samping lirik. 100% adalah bawaan tema.
settings-quick-line-changes = Pindah baris cepat
settings-quick-line-changes-desc = Baris berikutnya langsung pindah ke tempatnya dengan cepat, ala Better Lyrics. Jika mati, tiap tema menggerakkan barisnya dengan kecepatannya sendiri.
settings-lyrics-full-frame-rate = Lirik sesuai refresh rate layar
settings-lyrics-full-frame-rate-desc = Lirik yang tersinkron beranimasi secepat refresh rate layar Anda, misalnya 144 fps di monitor 144 Hz, bukan 60. Lebih mulus di layar cepat, tapi kerja CPU dan grafis lebih berat.

## Lyrics timing

settings-lyrics-timing = Waktu lirik
settings-timing-offset = Geser waktu
settings-timing-offset-desc = Geser semua lirik jadi lebih lambat (+) atau lebih cepat (−).
settings-word-synced-trim = Penyesuaian sinkron kata
settings-word-synced-trim-desc = Geseran tambahan untuk lirik yang sinkron per suku kata dan kata.
settings-line-synced-trim = Penyesuaian sinkron baris
settings-line-synced-trim-desc = Geseran tambahan untuk lirik yang sinkron per baris.
settings-later = Lebih lambat
settings-earlier = Lebih cepat

## Lyrics sources

settings-netease-source-desc = Mencari lagu di NetEase Cloud Music berdasarkan judul, artis, dan durasi. Unggul untuk lagu berbahasa Mandarin, dan sering menyertakan terjemahan bahasa Mandarin serta romanisasi.
settings-lyrics-sources = Sumber lirik
settings-lyrics-sources-note = Dicoba sesuai urutan ini. Nonaktifkan salah satu untuk melewatinya; menu ⋯ di Sedang diputar dapat digunakan untuk memilih sumber lain untuk satu lagu.
settings-lyrics-sources-no-key = Better Lyrics, BiniLyrics, QQ Music (Portato), dan KuGou (Legato) hanya berfungsi di rilis resmi Aeri. Sumber lainnya tetap berfungsi di sini.
settings-lower = Turun
settings-higher = Naik

## Appearance

settings-mode-desc-windows = Halaman terang atau gelap, di tema apa pun. Sistem mengikuti mode aplikasi Windows. Layar Sedang diputar tetap gelap, di atas sampul album.
settings-mode-desc = Halaman terang atau gelap, di tema apa pun. Sistem mengikuti pengaturan sistem Anda. Layar Sedang diputar tetap gelap, di atas sampul album.
settings-mode = Mode
settings-accent-desc-file = Mengikuti warna di theme.conf: aksen, teks, dan jika perlu, latar belakang. Simpan filenya dan aplikasi ikut berubah dalam beberapa detik. wallust atau pywal juga bisa menulisnya.
settings-accent-desc-windows = Warna tema, warna aksen Windows Anda, file warna, atau warna pilihan Anda sendiri.
settings-accent-desc = Warna tema, file warna, atau warna pilihan Anda sendiri.
settings-accent-colour = Warna aksen
settings-edit-file = Edit file
settings-custom-accent-colour = Warna aksen kustom
settings-accent-coloured-controls = Kontrol berwarna aksen
settings-accent-coloured-controls-desc = Tombol putar dan slider volume pakai warna aksen, sama seperti garis progres.
settings-always-show-seek-knob = Selalu tampilkan seek bar
settings-always-show-seek-knob-desc = Kenop pada garis progres selalu ditampilkan, bukan hanya saat kursor diarahkan, pada tema yang memiliki kenop.
settings-waveform-seek-bar = Garis progres gelombang suara
settings-waveform-seek-bar-desc = Lihat seberapa keras lagu sepanjang jalannya, di atas garis progres di Sedang diputar, dan di tempat lain saat Anda mengarahkan kursor ke garisnya. Muncul setelah lagu diunduh.
settings-quality-badge = Kualitas di samping judul lagu
settings-quality-badge-desc = Tampilkan lencana kualitas audio di samping judul lagu, bukan di header Sedang diputar.
settings-centered-search-bar = Bilah pencarian di tengah
settings-centered-search-bar-desc = Letakkan kotak pencarian di tengah bilah atas, bukan di samping tombol navigasi.
settings-artist-column = Kolom artis di daftar lagu
settings-artist-column-desc = Tampilkan artis di kolomnya sendiri pada daftar lagu yang lebar, bukan di bawah judul.
settings-playlist-track-numbers = Nomor trek di playlist
settings-playlist-track-numbers-desc = Tampilkan nomor posisi setiap lagu di sebelah kiri sampulnya pada playlist.
settings-hide-covers = Sembunyikan sampul album
settings-hide-covers-desc = Biarkan setiap sampul sebagai ubin netral tanpa memuatnya, sehingga latar belakang dan warna aksen berasal dari tema, bukan dari lagu.
settings-animated-background = Latar belakang bergerak
settings-animated-background-desc = Sampul album bergeser pelan di belakang semuanya, di tema yang latarnya bergerak.
settings-background-speed = Kecepatan latar
settings-background-speed-desc = Seberapa cepat latar bergeser, di tema yang latarnya bergerak. 100% adalah bawaan tema.
settings-faster = Lebih cepat
settings-slower = Lebih lambat
settings-background-brightness = Kecerahan latar
settings-background-brightness-desc = Membuat sampul di belakang Sedang diputar dan halaman lebih terang atau lebih gelap. 100% adalah bawaan tema.
settings-brighter = Lebih terang
settings-darker = Lebih gelap
settings-animation-speed = Kecepatan animasi
settings-animation-speed-desc = Seberapa cepat halaman, menu, dan panel bergerak serta memudar masuk. Lirik tetap mengikuti tempo lagu. 100% adalah bawaan tema.
settings-high-refresh = Laju penyegaran tinggi
settings-high-refresh-desc = Pemutaran dan animasi berjalan secepat layar Anda menyegarkan, seperti 120 fps. Memakai daya lebih saat jendela terlihat.
settings-smooth-scrolling = Gulir halus
settings-smooth-scrolling-desc = Putaran roda tetikus meluncur halus. Jika mati, setiap langkah langsung bergulir. Panel sentuh menggulir sama saja dalam kedua kondisi.
settings-always-show-scrollbars = Selalu tampilkan bilah gulir
settings-always-show-scrollbars-desc = Tampilkan bilah gulir meskipun pada tema yang menyembunyikannya.
settings-compact-collection-actions = Tombol header playlist ringkas
settings-compact-collection-actions-desc = Gunakan tombol ikon untuk Koleksi dan Unduh, pindahkan Pilih dan Radio ke menu tambahan, serta letakkan kotak cari dan Urutkan di baris tersendiri di atas daftar lagu.
settings-rubber-band-scrolling = Gulir karet gelang
settings-rubber-band-scrolling-desc = Halaman tertarik melewati atas atau bawahnya lalu memantul kembali. Jika mati, gulir berhenti di ujungnya.
settings-flat-background = Latar datar
settings-flat-background-desc = Satu warna di belakang halaman dan Sedang diputar, tanpa sampul dan tanpa gradien.
settings-flat-background-colour = Warna latar
settings-frosted-glass = Kaca buram
settings-frosted-glass-desc = Menu dan bilah melayang mengaburkan apa yang ada di belakangnya, di tema yang memakainya. Jika mati, tampilannya sedikit lebih solid.
settings-np-playlist = Tautan playlist di Sedang diputar
settings-np-playlist-desc = Saat Selanjutnya disembunyikan, tampilkan playlist di header. Klik namanya untuk menemukan lagu yang sedang diputar.
settings-up-next-beside-lyrics = Berikutnya di samping lirik
settings-up-next-beside-lyrics-desc = Di Sedang diputar, tombol Lirik dan Antrean (dan L dan Q) dapat menyala bersama, dengan antrean dalam kolom di samping lirik. Butuh jendela lebar, dan tema yang menampilkan sampul di samping lirik.
settings-np-look = Tampilan Sedang diputar
settings-np-look-desc = Cara Sedang diputar menampilkan lagu. Titik-titik di bawah sampul juga mengubahnya.
settings-np-rest = Pudarkan kontrol
settings-np-rest-desc = Di Sedang diputar, tombol, bilah pemutar, dan kursor mouse memudar saat musik diputar dan tidak ada gerakan. Gerakkan mouse untuk memunculkannya kembali.
settings-lyrics-hide-bar = Sembunyikan bilah pemutar saat lirik tampil
settings-lyrics-hide-bar-desc = Di Sedang diputar, bilah akan bergeser menghilang saat lirik ditampilkan. Arahkan kursor ke bagian bawah jendela untuk menampilkannya lagi.
settings-lyrics-hide-title = Sembunyikan judul dan artis saat lirik tampil
settings-lyrics-hide-title-desc = Di Sedang diputar, hanya sampul yang tampil saat lirik ditampilkan.
settings-classic-title-bar = Bilah judul klasik
settings-classic-title-bar-desc = Tombol jendela kotak di kanan atas, bukan di lekukan. Tombol Sedang diputar dan tombol akun ada di sampingnya.
settings-pulse-with-the-music = Berdenyut ikut musik
settings-pulse-with-the-music-desc = Latar belakang membesar mengikuti beat, di tema yang latarnya bergerak.
settings-visualizer = Visualisasi
settings-visualizer-desc = Batang di bawah Sedang diputar bergerak mengikuti musik, dengan warna aksen.
settings-dim-bright-covers = Redupkan sampul terang
settings-dim-bright-covers-desc = Gelapkan latar belakang jika sampul album terang, agar lirik dan judul di atasnya tetap nyaman dibaca. Sampul gelap dibiarkan apa adanya.
settings-font = Font
settings-font-desc = Untuk seluruh aplikasi dan lirik. Font apa pun yang terpasang di PC ini bisa dipakai, misalnya yang dibuat khusus untuk bahasa Anda.
settings-themes = Tema
settings-themes-included-note = Setiap tema menata ulang latar belakang, lirik, sampul, bilah pemutar, dan bagian lain aplikasi, dan semua pengaturan di atas berfungsi di semuanya. Aeri menyertakan kedua tema ini, dan Anda dapat memasang lainnya di bawah.
settings-zoom = Zoom
settings-zoom-desc = Mengatur ukuran tampilan antarmuka menjadi lebih besar atau lebih kecil. Pintasan Ctrl + plus dan Ctrl + minus memiliki fungsi serupa, dan Ctrl + 0 untuk mengembalikan ke 100%.
settings-window-material-desc = Material Windows 11 di belakang halaman, menggantikan latar belakang tema.
settings-window-material-desc-needs-opengl = Material Windows 11 di belakang halaman. Butuh OpenGL, bukan Vulkan.
settings-window-material = Material jendela
settings-window-material-restart-desc = Jendela dapat material barunya mulai dari peluncuran berikutnya.
settings-themes-font = Font tema
settings-installed-on-this-pc = Terpasang di PC ini
settings-looking-for-fonts = Mencari font…

## Mini player

settings-pill-mini-player-desc = Eksperimental. Tampilan pil ringkas yang menampilkan kontrol saat kursor diarahkan. Klik dua kali untuk membuka jendela penuh.
settings-pill-mini-player-desc-needs-opengl = Eksperimental. Tampilan pil ringkas yang menampilkan kontrol saat kursor diarahkan. Memerlukan OpenGL, bukan Vulkan.
settings-mini-player = Mini player
settings-auto-mini-player = Beralih ke mini player saat tidak fokus
settings-auto-mini-player-desc = Saat Anda beralih ke aplikasi lain, jendela menjadi mini player. Kembali ke Aeri mengembalikan jendela penuh; mengklik mini player mempertahankannya.
settings-pill-mini-player = Mini player model pil
settings-mini-autohide = Sembunyikan kontrol otomatis
settings-mini-scroll-action = Aksi gulir
settings-mini-scroll-action-desc = Apa yang terjadi saat menggulir di atas mini player.
settings-mini-scroll-volume = Volume
settings-mini-scroll-seek = Geser posisi lagu
settings-mini-swipe = Geser ke sudut
settings-mini-autohide-desc = Di mode lirik, bilah atas dan kontrol pemutar masuk, tinggal liriknya. Mereka kembali saat Anda menunjuk mini player.
settings-mini-next-line = Tampilkan baris lirik berikutnya
settings-mini-next-line-desc = Tampilkan baris berikutnya di bawah baris saat ini dengan warna lebih redup saat kedua baris muat.
settings-mini-translation = Tampilkan terjemahan lirik
settings-mini-translation-desc = Saat terjemahan aktif di Lirik, tampilkan terjemahan di bawah setiap baris pada kartu atau di tempatnya pada pil.
settings-mini-pill-extended = Biarkan pil tetap terbuka di mode lirik
settings-mini-pill-extended-desc = Mini player tetap selebar saat ditunjuk selama lirik tampil, jadi barisnya lebih lega. Menunjuknya tetap menampilkan kontrol.
settings-mini-pill-snap = Tempel ke posisi setelah diseret
settings-mini-pill-snap-desc = Pil yang dilepas dekat sudut layar, atau dekat tengah tepi atas atau bawah, akan meluncur ke titik itu. Jika dilepas di tempat lain, pil tetap di posisi tersebut.
settings-mini-cover-bg = Latar sampul
settings-mini-cover-bg-desc = Sampul lagu mengisi kartu mini player, diredupkan di belakang lirik dan kontrol.
settings-mini-cover-blur = Indeks blur sampul
settings-mini-cover-opacity = Opasitas sampul
settings-mini-pill-opacity = Opasitas pil
settings-mini-pill-opacity-desc = Seberapa padat latar pil, dan latar kartu tanpa sampul. Teks, sampul, dan tombol tetap padat.
settings-mini-scale = Skala mini player
settings-mini-scale-desc = Ukuran teks, sampul, dan kontrol mini player, terpisah dari zoom jendela utama. Ctrl + plus / minus / 0 juga menyesuaikannya saat mini player terbuka.
settings-keep-on-top = Selalu di atas
settings-keep-on-top-desc = Mini player tetap di atas jendela lain.
settings-mini-all-spaces = Tampilkan di semua desktop
settings-mini-all-spaces-desc = Matikan ini agar mini player yang disematkan tetap di satu desktop.
settings-pill-mini-player-restart-desc = Gaya mini player berubah mulai dari peluncuran berikutnya.
settings-keep-on-top-wayland = Selalu di atas di Wayland
settings-keep-on-top-wayland-desc = Wayland tidak mengizinkan aplikasi menahan jendelanya di atas yang lain, jadi aplikasi terbuka lewat XWayland. Guliran touchpad di sana tidak meluncur terus, dan teks bisa terlihat lebih lembut dengan skala pecahan.
settings-keep-on-top-wayland-restart-desc = Jendelanya berubah mulai peluncuran berikutnya.

## App icon

settings-app-icon-note-linux = Mengubah ikon di menu aplikasi, di jendela, dan di tray
settings-app-icon-note = Mengubah ikon di jendela, taskbar, tray, dan menu Start
settings-app-icon-note-desktop = Pintasan desktop dipasang untuk semua pengguna, jadi ikonnya tetap seperti saat dipasang
settings-app-icon = Ikon aplikasi
settings-preview = Pratinjau
settings-preview-desc = Tampilannya di taskbar dan di tray.
settings-app-icon-named = Ikon aplikasi: { $name }
# The app icons' names. "YT Music" and "Fluent" stay as they are.
settings-app-icon-classic = Klasik
settings-app-icon-smile-ring = Cincin senyum
settings-app-icon-rust-gear = Roda gigi Rust
settings-app-icon-waveform = Bentuk gelombang
settings-app-icon-record = Piringan hitam
settings-app-icon-lit-line = Garis menyala
settings-app-icon-duet = Duet
settings-app-icon-warp = Warp

## Connections

settings-stream-deck = Stream Deck
settings-stream-deck-desc = Izinkan plugin Stream Deck atau aplikasi lain di komputer ini untuk mengontrol pemutaran dan menampilkan lirik.
settings-stream-deck-playlists = Kelola playlist
settings-stream-deck-playlists-desc = Izinkan plugin Stream Deck atau pengontrol lain melihat daftar playlist Anda dan menambahkan lagu ke dalamnya.
# The heading above Aeri Link, the direct connection with Aeri on a phone. The phone's own help calls it by this name.
settings-link-phone = Aeri di ponsel Anda
# A name, like the app's own.
settings-link = Aeri Link
settings-link-desc = Putar di komputer ini atau ponsel yang dipasangkan, kendalikan keduanya dari satu sama lain dan jaga sinkron, di jaringan rumah Anda.
settings-link-pair = Pasangkan ponsel
settings-link-pair-desc = Dapatkan kode untuk diketik di ponsel. Keduanya harus di jaringan yang sama.
settings-link-show-code = Tampilkan kode
# A notice once a phone typed the code. { $name } is the phone's name.
settings-link-paired = Dipasangkan dengan { $name }.
# Under a paired phone's name: it's connected at this moment, or when it last was.
settings-link-here-now = Terhubung sekarang
settings-link-here-moment = Terakhir di sini sesaat lalu
settings-link-here-minutes =
    { $count ->
       *[other] Terakhir di sini { $count } menit yang lalu
    }
settings-link-here-hours =
    { $count ->
       *[other] Terakhir di sini { $count } jam yang lalu
    }
settings-link-here-days =
    { $count ->
       *[other] Terakhir di sini { $count } hari yang lalu
    }
# The button beside a paired phone's name: it has to be paired again to connect after this.
settings-link-forget = Lupakan
# A notice after that, when it couldn't be saved. { $name } is the phone's name.
settings-link-not-forgotten = Tidak dapat melupakan { $name } selamanya, jadi akan kembali saat Aeri dimulai berikutnya.
# The heading above the paired phones in the "Play on" menu, where a click moves the music to one.
settings-link-your-phone = Ponsel Anda
# There, under the name of a phone that isn't connected. "It" is the phone.
settings-link-open-there = Buka Aeri di sana untuk terhubung
# There, under the name of the phone that plays, while the connection to it is lost.
settings-link-reconnecting = Menyambung ulang…
# The player bar's "Play on" button then. { $name } is the phone's name.
settings-link-reconnecting-to = Menyambung ulang ke { $name }…
# A notice when the phone { $name } didn't take over the music: it plays on here.
settings-link-not-moved = Musik tidak dapat dipindahkan ke { $name }
# A notice when the music, which plays on the phone { $name }, didn't come back to this computer.
settings-link-not-back = Musik tidak dapat dikembalikan dari { $name }
# A notice when a song that's a file on this computer was to play on the phone { $name }.
settings-link-cant-play = { $name } tidak dapat memutar file dari komputer ini
# In place of its title, a song that only exists on the phone { $name }, which plays it.
settings-link-their-song = Lagu di { $name }
# The sources are the ones added under Playback › Sources. { $name } is the phone's name.
settings-link-share-sources = Bagikan sumber saya dengan { $name }
settings-link-share-sources-desc = Mengirim alamat sumber Anda, beserta kunci apa pun di dalamnya, ke { $name } melalui koneksi terenkripsi.
# After the line above, for sources whose address is of this computer itself.
settings-link-share-sources-left-out =
    { $count ->
       *[other] { $count } sumber di komputer ini sendiri dikecualikan.
    }
# A notice when sources arrived from the phone { $name }.
settings-link-sources-added =
    { $count ->
       *[other] { $count } sumber ditambahkan dari { $name }. Sudah aktif, tetapi tidak dipakai untuk unduhan.
    }
settings-link-share-plays = Bagikan riwayat pemutaran saya dengan { $name }
settings-link-share-plays-desc = Mengirim pemutaran dari riwayat Anda ke { $name } dan menerima miliknya melalui koneksi terenkripsi. Nonaktif hingga Anda mengaktifkannya di sini dan di { $name }, karena riwayat yang sudah digabung sulit dipisahkan lagi.
settings-link-sync = Sinkronkan sekarang
settings-link-sync-desc = Kirim perubahan di sini ke ponsel dan minta perubahan di sana sekarang juga, tanpa menunggu otomatis.
settings-link-sync-done = Semua yang disinkronkan sudah diperiksa dan diberitahukan ke ponsel.
settings-lastfm-connected = Lagu yang Anda putar di-scrobble ke profil { $name }.
settings-lastfm-allow = Izinkan Aeri di halaman Last.fm yang terbuka di browser Anda.
# After "Last.fm: ", when signing in wasn't allowed on that page in time.
settings-lastfm-not-allowed = izin Last.fm melewati batas waktu
settings-lastfm-desc = Scrobble lagu yang Anda putar ke profil Last.fm Anda.
# When this copy of Aeri was built without a Last.fm API key, as builds from source are.
settings-lastfm-unavailable = Last.fm tidak tersedia di build Aeri ini.
# A notice when Last.fm no longer accepts the saved sign-in, for example after an update.
settings-lastfm-signed-out = Last.fm mengeluarkan Anda. Hubungkan lagi di Pengaturan agar scrobbling tetap berjalan.
settings-disconnect = Putuskan
settings-connect = Sambungkan
settings-listenbrainz-connected = Lagu yang Anda putar dikirim ke profil { $name }.
# When connected to a server other than listenbrainz.org. { $server } is its host name, such as "music.example.com".
settings-listenbrainz-connected-server = Mengirim lagu yang Anda putar ke profil { $name } di { $server }.
settings-listenbrainz-desc = Kirim lagu yang Anda putar ke profil ListenBrainz Anda.
settings-user-token = Token pengguna
settings-listenbrainz-token-hint = Tempel token pengguna ListenBrainz Anda
settings-listenbrainz-token-link = Ambil token Anda di listenbrainz.org
# After "ListenBrainz: ", when Connect is pressed.
settings-listenbrainz-token-missing = tempel token pengguna Anda terlebih dahulu
settings-listenbrainz-token-refused = ListenBrainz tidak menerima token tersebut
settings-listenbrainz-server = Server
settings-listenbrainz-server-hint = Kosongkan untuk ListenBrainz, atau tempel alamat API server lain
# After "ListenBrainz: ", when the Server field isn't a web address.
settings-listenbrainz-server-invalid = server harus berupa alamat web, misalnya https://music.example.com/apis/listenbrainz/1
# After "ListenBrainz: ", when the Server address answers, but not as a ListenBrainz API.
settings-listenbrainz-not-a-server = alamat server itu tidak menjawab seperti API ListenBrainz

## Language

# { $language } is the system's language, in its own name.
settings-language-system = Sistem ({ $language })
settings-language = Bahasa
settings-language-desc = Teks di dalam aplikasi. Judul lagu, nama, dan rak YouTube Music tampil dalam bahasa Info lagu di bawah.
settings-language-restart-desc = Bahasa aplikasi berubah mulai dari peluncuran berikutnya.

## Song info: the language and country YouTube Music answers in. Separate from Language above.

settings-song-info = Info lagu
settings-song-info-language = Bahasa info lagu
settings-song-info-language-desc = Bahasa yang digunakan untuk judul lagu, nama artis dan album, serta rak YouTube Music, selama YouTube Music menyediakannya.
settings-song-info-country = Negara info lagu
settings-song-info-country-desc = Negara yang jadi acuan tangga lagu dan rekomendasi.
settings-sharing = Berbagi
settings-youtube-links = Salin sebagai tautan YouTube
settings-youtube-links-desc = Tautan yang disalin dan dibagikan mengarah ke youtube.com, bukan music.youtube.com.
settings-hidden-home = Disembunyikan di Beranda
settings-hidden-home-none = Tidak ada yang disembunyikan. Untuk menyembunyikan bagian di Beranda, gunakan ⋮ di samping judulnya.
settings-hidden-home-show = Tampilkan

## Window

settings-window = Jendela
settings-window-on-top = Jaga jendela di atas
settings-window-on-top-desc = Jendela penuh tetap di atas jendela lain. Mini player punya pengaturan sendiri.
settings-open-on = Halaman awal
settings-open-on-desc = Halaman awal saat aplikasi dibuka. Tab di Koleksi butuh Anda masuk dulu, kecuali Unduhan; jika belum masuk, aplikasi dibuka di Beranda.
settings-home = Beranda
settings-close-to-tray-desc-linux = Menyimpan ikon di tray. Mengklik × menyembunyikan jendela ke tray dan musik tetap diputar. Klik ikon untuk menampilkan atau menyembunyikan jendela, atau gunakan menunya untuk menampilkan, menyembunyikan, atau keluar. Di beberapa desktop seperti GNOME, klik membuka menu. Roda gulir mouse di atas ikon mengubah volume, jika desktop mendukungnya. Mengklik lagu pada kontrol media sistem juga menampilkan jendela kembali, dan Ctrl+Q keluar.
settings-close-to-tray-desc-macos = Menyimpan ikon di bilah menu. Mengklik × menyembunyikan jendela ke sana dan musik tetap diputar. Klik ikon untuk menampilkan atau menyembunyikannya, atau klik kanan untuk menyembunyikan, menampilkan, atau keluar. Menggulir di atas ikon mengubah volume.
settings-close-to-tray-desc = Menyimpan ikon di tray. Mengklik × menyembunyikan jendela ke tray dan musik tetap diputar. Klik ikon untuk menampilkan atau menyembunyikan jendela, atau klik kanan untuk menyembunyikan, menampilkan, atau keluar.
settings-close-to-tray = Tutup ke tray
settings-autostart = Buka saat masuk
settings-autostart-desc = Menjalankan aplikasi saat Anda masuk ke komputer. Di baki juga mengaktifkan Tutup ke baki.
settings-autostart-off = Mati
settings-autostart-window = Di jendela
settings-autostart-minimized = Diminimalkan
settings-autostart-tray = Di baki
settings-autostart-failed = Tidak dapat mengubah aplikasi yang berjalan bersama komputer: { $error }
settings-tray-click-plays = Klik ikon tray untuk memutar atau menjeda
settings-tray-click-plays-desc = Klik pada ikon akan memutar atau menjeda sesaat kemudian, alih-alih menampilkan atau menyembunyikan jendela. Klik dua kali menampilkan atau menyembunyikannya, begitu pula klik saat tidak ada yang bisa diputar.
# Under Close to tray on Linux, when the desktop has no tray to put the icon in.
settings-tray-no-host = Desktop ini tidak punya tray untuk ikon. Di GNOME, ekstensi AppIndicator menambahkan satu.
settings-song-notifications-desc = Saat lagu baru mulai diputar ketika jendela diminimalkan, berada di tray, atau tertutup jendela lain, tampilkan judul, artis, dan sampulnya melalui notifikasi.
settings-song-notifications-unavailable = Memerlukan aplikasi yang sudah terpasang: Windows hanya menampilkan notifikasi dari aplikasi di menu Start.
settings-song-notifications = Notifikasi lagu
settings-media-controls = Kontrol media
settings-media-controls-desc = Menampilkan lagu di kontrol media sistem, seperti overlay yang ditampilkan Windows untuk tombol media dan volume. Jika mati, tombol media keyboard tidak lagi sampai ke aplikasi.
settings-close-to-tray-restart-desc = Di Wayland, jendela hanya dapat disembunyikan di tray dan ditampilkan kembali setelah aplikasi dimulai ulang. Hingga saat itu, tombol × hanya akan meminimalkannya.
settings-title-bar = Bilah judul
settings-title-bar-desc = Menentukan dekorasi bilah judul dan tombol jendela. Opsi Otomatis akan menggunakan dekorasi bawaan Aeri jika lingkungan desktop tidak menyediakannya (misalnya GNOME di Wayland).
settings-title-bar-restart-desc = Bilah judul berubah mulai dari peluncuran berikutnya.
settings-collapse-sidebar = Ciutkan bilah samping
settings-collapse-sidebar-desc = Hanya menampilkan ikon pada bilah samping, cocok untuk layar sempit. Tombol menu di bagian atas juga dapat digunakan.
settings-draw-with = Gambar pakai { $api }
settings-renderer-restart-desc = Aplikasi menggambar pakai renderer baru mulai dari peluncuran berikutnya.
settings-disable-rtss = Nonaktifkan overlay RTSS
settings-disable-rtss-desc = Minta RivaTuner Statistics Server untuk tidak menampilkan overlay FPS dan perangkat keras di atas jendela ini.
settings-settings-file = File pengaturan
settings-settings-file-desc = Simpan preferensi Anda ke file, atau bawa masuk dari file, misalnya di komputer lain. Proses masuk dan akun Anda tidak ada di dalamnya, begitu juga jendela, perangkat audio, dan folder unduhan komputer ini. Mengimpor memulai ulang aplikasi.
settings-export-settings = Ekspor…
settings-import-settings = Impor…
settings-export-settings-title = Ekspor pengaturan
settings-import-settings-title = Impor pengaturan
settings-rtss-restart-desc = Pengaturan overlay RTSS berlaku mulai pemulaian berikutnya.

## Downloads

settings-downloads = Unduhan
settings-downloads-note = Unduh lagu dari menunya, atau satu album dan playlist utuh dari halamannya. Disimpan dengan kualitas terbaik yang didapat akun Anda, lengkap dengan sampul, dan diputar dari file-nya, bahkan tanpa internet.
settings-download-folder = Folder unduhan
settings-change = Ubah
settings-open = Buka
settings-download-liked = Unduh lagu yang disukai
settings-download-liked-desc = Lagu yang Anda suka langsung diunduh. Saat ini dinyalakan, dan setiap aplikasi dibuka, lagu suka yang belum terunduh ikut diunduh. Hanya jika sudah masuk; sekitar 4 MB per lagu.
settings-keep-downloaded-playlists = Jaga playlist yang diunduh tetap tersinkron
settings-keep-downloaded-playlists-desc = Mengunduh playlist juga menyalakan Tetap terunduh, jadi lagu yang ditambahkan kemudian juga diunduh. Hanya jika sudah masuk.
settings-kept-cleanup = Hapus lagu yang keluar dari playlist yang tetap terunduh
settings-kept-cleanup-desc = Menghapus file lagu saat lagu itu keluar dari playlist yang tetap terunduh, atau batal disukai saat Unduh lagu yang disukai aktif. Lagu yang Anda unduh sendiri atau yang ada di playlist tetap terunduh lain tetap ada, begitu juga lagu yang diunduh sebelum ini dinyalakan.
settings-folder-per-list = Taruh album dan playlist di foldernya sendiri
settings-folder-per-list-desc = Jika Anda mengunduh album atau playlist dari halaman atau menunya, lagunya disimpan di folder yang dinamai sesuai album atau playlist itu. Lagu yang sudah diunduh sebelumnya tetap di tempatnya.
settings-folder-per-artist = Taruh album di folder artisnya
settings-folder-per-artist-desc = Dengan pengaturan di atas aktif, folder album masuk ke dalam folder yang dinamai sesuai artisnya. Album tanpa satu artis di setiap lagu, dan playlist, tetap di folder unduhan. Album yang sudah diunduh tetap di tempatnya.
settings-file-lyrics = Lirik di file
settings-file-lyrics-desc = Lagu yang diunduh membawa lirik yang Anda lihat untuk lagu itu, untuk pemutar musik lain. Lirik tersinkron disimpan sebagai LRC.
settings-file-lyrics-synced = Tersinkron
settings-file-lyrics-plain = Teks saja
settings-file-lyrics-off = Tidak ada
settings-file-format = Format file
settings-file-format-desc = Untuk lagu yang diunduh mulai sekarang. AAC bisa diputar hampir di mana saja. Opus terdengar sedikit lebih baik dengan ukuran yang sama, tetapi beberapa pemutar dan perangkat tidak bisa memutarnya.
settings-file-format-aac = AAC (.m4a)
settings-file-format-opus = Opus (.opus)
settings-file-format-mp3 = MP3 (dikonversi)
settings-file-format-mp3-desc = Untuk lagu yang diunduh mulai sekarang. MP3 dapat diputar di setiap pemutar dan perangkat, tetapi dikonversi dari stream YouTube, jadi suaranya sedikit lebih buruk daripada AAC atau Opus dan filenya lebih besar.
settings-no-opus = Jika lagu tidak punya Opus
settings-no-opus-desc = Beberapa lagu hanya ada dalam AAC.
settings-no-opus-aac = Simpan sebagai AAC
settings-no-opus-skip = Lewati
settings-opus-as-ogg = Simpan unduhan Opus sebagai .ogg
settings-opus-as-ogg-desc = Gunakan ekstensi file .ogg alih-alih .opus agar lebih kompatibel dengan pemutar lain. Tidak ada konversi; audio, sampul, metadata, dan lirik tetap sama persis.
settings-opus-as-ogg-prompt = Ubah nama { $count } file .opus yang sudah ada menjadi .ogg juga?
settings-opus-as-ogg-rename = Ubah nama sekarang
settings-opus-as-ogg-keep = Tetap sebagai .opus
settings-opus-as-ogg-renamed = Berhasil mengubah nama { $count } file .opus menjadi .ogg.

## Network

settings-network = Jaringan
settings-backup-stream = Stream cadangan saat lagu berhenti
settings-backup-stream-desc = Saat sudah masuk, jika YouTube menghentikan lagu karena cek bot (bisa terjadi jika memakai VPN), lagu diputar dari stream bawaan videonya. Pakai lebih banyak data.
settings-local-network = Cari speaker di jaringan Anda
settings-local-network-desc = Cari speaker AirPlay, Chromecast, dan DLNA (banyak TV dan monitor pintar mendukungnya) di jaringan Anda agar musik dapat diputar di sana. Firewall Anda mungkin meminta izin sekali untuk aplikasi ini.
settings-local-network-hint = Firewall mungkin bertanya untuk mengizinkan aplikasi
settings-airplay-searching = Mencari speaker…
settings-speakers-searching-more = Mencari lagi…
settings-speakers-none = Speaker tidak ditemukan
settings-backup-stream-prompt-title = Pemutaran berhenti
settings-backup-stream-prompt-body = YouTube menghentikan lagu ini karena cek bot, yang bisa terjadi jika memakai VPN. Stream cadangan bisa memutarnya sebagai gantinya. Stream ini bawaan videonya, jadi pakai lebih banyak data.
settings-backup-stream-prompt-enable = Aktifkan dan coba lagi
settings-backup-stream-prompt-settings = Pengaturan
settings-backup-stream-prompt-dismiss = Nanti saja
settings-proxy = Proxy
settings-proxy-use-system = Pakai pengaturan Windows
settings-proxy-use-system-system = Pakai pengaturan sistem
settings-proxy-off = Tanpa proxy
settings-proxy-desc = Kirim semua yang diambil Aeri lewat proxy: lagu, lirik, proses masuk, dan Mendengarkan bersama.
settings-proxy-windows-uses = Windows dikonfigurasi untuk menggunakan { $proxy }.
settings-proxy-windows-none = Windows tidak dikonfigurasi menggunakan proxy, sehingga Aeri terhubung langsung.
settings-proxy-environment-sets = Environment mengatur { $proxy }.
settings-proxy-environment-none = HTTPS_PROXY atau ALL_PROXY tidak disetel, sehingga Aeri terhubung langsung.
settings-windows-proxy = Proxy Windows
settings-system-proxy = Proxy sistem
settings-proxy-address = Alamat proxy
settings-address = Alamat
settings-saved = Tersimpan
settings-save = Simpan
settings-proxy-password-note = Kata sandi di dalam alamat disimpan di Windows Credential Manager.
settings-proxy-password-note-system = Kata sandi di dalam alamat disimpan pada keyring sistem, atau jika tidak tersedia, disimpan dalam file yang hanya dapat dibaca oleh Anda.
settings-checking = Lagi ngecek…
settings-proxy-test-desc = Cek apakah YouTube Music merespons lewat pengaturan ini.
settings-test-connection = Tes koneksi
settings-test = Tes
settings-test-working = Berhasil: YouTube Music merespons dalam { $ms } ms.
settings-test-failed = Tidak dapat terhubung: { $error }
# Under the proxy address, when it isn't one.
settings-proxy-not-an-address = alamat tersebut bukan alamat proxy, contoh: http://127.0.0.1:8080
settings-proxy-scheme = gunakan alamat http:// atau socks5://
settings-proxy-no-host = alamat memerlukan host
settings-proxy-no-port = alamat memerlukan port, contoh: :8080
# After "Didn't connect: ", why the proxy didn't work. { $address } is its host and port.
settings-proxy-not-answering = tidak ada respons dari { $address }. Apakah proxy sedang berjalan?
settings-proxy-timed-out = proxy tidak merespons tepat waktu.
settings-proxy-sign-in-refused = proxy tidak menerima nama pengguna atau kata sandi.
settings-proxy-not-found = tidak dapat menemukan alamat proxy tersebut.
settings-proxy-restart-desc = Pengaturan proxy baru dipakai mulai dari peluncuran berikutnya.
settings-dns = DNS over HTTPS
settings-dns-desc = Cari alamat server lewat HTTPS sebagai pengganti DNS sistem. Diabaikan saat proxy aktif.
settings-dns-desc-macos = Cari alamat server lewat HTTPS sebagai pengganti DNS sistem. Diabaikan saat proxy aktif; jendela login di macOS tetap memakai DNS sistem.
settings-dns-system = Pakai DNS sistem
settings-dns-cloudflare = Cloudflare (1.1.1.1)
settings-dns-google = Google (8.8.8.8)
settings-dns-address = URL DNS-over-HTTPS
settings-dns-custom-note = Alamat server DNS-over-HTTPS RFC 8484 apa saja (https://).
# Under the DNS URL, when it isn't a valid DoH address.
settings-dns-not-an-address = alamat tersebut bukan URL DNS-over-HTTPS, contoh: https://1.1.1.1/dns-query
settings-dns-scheme = gunakan alamat https://
settings-dns-no-host = alamat memerlukan host
settings-dns-restart-desc = Pengaturan DNS baru dipakai mulai dari peluncuran berikutnya.

## Storage

settings-cache-cleared = Cache dibersihkan: { $size } lega
# How much the cache takes up, or a clear freed. { $size } is a number, such as 12 or 1.4.
settings-size-mb = { $size } MB
settings-size-gb = { $size } GB
settings-size-under-mb = Kurang dari 1 MB
settings-storage = Penyimpanan
settings-clearing = Lagi dibersihin…
settings-measuring = Lagi ngukur…
settings-cache = Cache
settings-clear-cache = Bersihkan cache
settings-audio-cache = Simpan lagu yang diputar di disk
settings-audio-cache-desc = Lagu yang Anda putar disimpan di cache, jadi memutarnya lagi tidak mengunduhnya lagi. Unduhan tetap didahulukan. Jika dimatikan, lagu yang tersimpan tetap ada sampai Anda membersihkan cache.
settings-audio-cache-limit = Ruang untuk lagu yang diputar
# How much the songs kept on disk take up, of the most they may. { $used } and { $limit } are sizes, such as 312 MB and 2 GB.
settings-audio-cache-used = { $used } dari { $limit } terpakai
settings-history = Simpan riwayat dengar
settings-history-desc = Mencatat apa yang Anda putar dan seberapa lama Anda mendengarkannya untuk statistik Anda. Tetap di komputer ini kecuali Anda membagikannya ke ponsel lewat Aeri Link. Jika dimatikan, tidak ada yang baru dicatat.
settings-history-data = Riwayat dengar
settings-clear-history = Hapus riwayat
settings-export-history = Ekspor riwayat
settings-history-cleared = Riwayat dengar dihapus
# { $count } is how many plays were written to the file.
settings-history-exported = { $count ->
   *[other] { $count } pemutaran diekspor
    }

## Keyboard shortcuts

settings-play-pause = Putar / jeda
settings-space = Spasi
settings-next-previous-song = Lagu berikutnya / sebelumnya
settings-ctrl = Ctrl
settings-volume-up-down = Volume naik / turun
settings-shortcut-seek = Mundur / maju 5 detik di lagu
settings-shortcut-jump = Lompat ke 0%, 10% … 90% lagu
settings-shortcut-now-playing = Buka / tutup sedang diputar
settings-shortcut-device = Beralih di antara dua perangkat keluaran yang disematkan
settings-shortcut-like = Sukai lagu yang diputar, atau hapus sukanya
settings-shortcut-command-palette = Palet perintah: halaman, pengaturan, playlist, dan aksi
settings-shortcut-open-settings = Buka Pengaturan
settings-shortcut-toggle-window = Tampilkan atau sembunyikan jendela
settings-other-keyboard-shortcuts = Pintasan keyboard lain di aplikasi
settings-search = Cari
settings-shortcut-find-in-list = Cari di daftar lagu
settings-shift = Shift
settings-lyrics-and-now-playing = Lirik dan sedang diputar
settings-shortcut-queue = Tampilkan / sembunyikan antrean
settings-shortcut-full-screen = Layar penuh di sedang diputar: liriknya, atau video
settings-shortcut-video-fill = Video layar penuh: penuhi layar, atau sesuaikan dengan layar
settings-mini-player-on-off = Mini player nyala / mati
settings-back-forward = Mundur / maju
settings-alt = Alt
settings-shortcut-back-forward-mouse = Mundur / maju pakai mouse
settings-side-buttons = Tombol samping
settings-refresh-the-page = Muat ulang halaman
settings-f5-ctrl-r = F5 / Ctrl + R
settings-zoom-in-out = Perbesar / perkecil
settings-shortcut-zoom-reset = Atur ulang zoom ke 100%
settings-shortcut-leave = Keluar dari layar penuh, sedang diputar, atau mode pilih
settings-shortcut-undo = Urungkan apa yang ditawarkan pesan terakhir untuk diurungkan
settings-shortcut-quit = Keluar, bahkan saat Tutup ke tray aktif
settings-esc = Esc

## Updates

settings-updates = Pembaruan
settings-updates-dev-build = Pembaruan hanya berfungsi pada aplikasi yang terpasang atau versi portabel (ini merupakan build pengembangan).
settings-checking-for-updates = Lagi ngecek pembaruan…
settings-up-to-date = Anda sudah menggunakan versi terbaru ({ $version }).
settings-update-downloading = Mengunduh { $version }… { $percent }%
settings-update-ready = Versi { $version } sudah siap. Akan dipasang saat Anda menutup Aeri.
settings-update-available = Versi { $version } telah dirilis. { $step }
settings-update-failed = Gagal memeriksa pembaruan: { $error }
settings-update-rate-limited = GitHub sedang membatasi pemeriksaan pembaruan dari jaringan Anda. Coba lagi dalam { $minutes } menit.
settings-version = Versi { $version }.
settings-automatic-updates-desc-packaged = Periksa versi baru dan beri tahu Anda saat versi tersebut telah dirilis.
settings-automatic-updates-desc = Unduh versi baru di latar belakang dan pasang saat Anda menutup aplikasi.
settings-automatic-updates = Pembaruan otomatis
settings-update-channel = Jalur pembaruan
settings-nightly = Nightly
settings-stable = Stable
settings-status = Status
settings-restart-to-update = Mulai ulang untuk memperbarui
settings-download = Unduh
settings-check-now = Periksa sekarang
settings-another-copy = Salinan lain
settings-another-copy-desc = Aeri juga terpasang melalui { $kind }. Untuk menghapus salinan tersebut, jalankan { $cmd }
# { $kind } above, for the copy from the .deb, the .rpm or the Arch package (install.sh stays as it is).
settings-another-copy-deb = paket .deb
settings-another-copy-arch = paket Arch
settings-another-copy-rpm = paket .rpm
settings-whats-new = Yang baru
settings-whats-new-in = Yang baru di { $version }

## About

settings-about-tagline = Klien YouTube Music native yang cepat dan ringan.
settings-copy = Salin
settings-copy-version-tip = Klik ganda untuk menyalin versi
settings-version-copied = Versi disalin
settings-log-files = Berkas log
settings-log-files-desc = aeri.log sesi ini dan aeri.prev.log sesi sebelumnya, untuk dilampirkan ke laporan bug.
settings-about-lyrics-sources = Better Lyrics API: LRCLIB, QQ, KuGou, dan Better Lyrics TTML
settings-about-themes-credit = Dibuat oleh komunitas, banyak yang diadaptasi dari toko tema Better Lyrics; setiap kartu mencantumkan pembuatnya
settings-background = Latar belakang
settings-about-background-credit = Port dari Kawarp, MIT © Better Lyrics
settings-fonts-and-icons = Font dan ikon
settings-about-fonts-credit = Inter, DM Sans, Google Sans Flex, Figtree, Instrument Sans (SIL OFL 1.1) • Lucide (ISC)
# { $shown } is { $count } written with its thousands separators.
settings-downloads-and-counting = { $count ->
   *[other] { $shown } unduhan dan terus bertambah
}
settings-counting-downloads = Menghitung jumlah unduhan…
settings-sing-desc = Unduhan Nyanyi: { $size }
settings-sing-none = Belum diunduh
settings-sing-remove = Hapus
settings-sing-removed = Unduhan Nyanyi dihapus
settings-sing-remove-failed = Tidak dapat menghapus semua unduhan Nyanyi: { $error }
