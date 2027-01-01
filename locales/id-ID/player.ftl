### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Tampilkan sisa waktu
player-time-show-length = { $time }. Tampilkan durasi lagu
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Eksplisit
player-live = LANGSUNG

# From the interface-wide catalog (#228).
player-full-screen = Layar penuh
player-exit-full-screen = Keluar dari layar penuh
player-pip = Gambar dalam gambar
player-with-shortcut = { $action } ({ $key })
player-fit-video = Sesuaikan dengan layar
player-fill-video = Penuhi layar
player-comments = Komentar
player-likes = Suka · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = Paling sering diputar ulang
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = Paling sering diputar ulang · { $time }
player-related = Terkait
player-loading-related = Memuat yang terkait…
player-no-related = Tidak ada yang terkait untuk lagu ini
player-related-load-failed = Tidak dapat memuat musik terkait
player-no-lyrics = Lagu ini tidak memiliki lirik
player-video-lyrics = Lirik disinkronkan dengan lagunya: pindah ke Lagu
player-loading-lyrics = Memuat lirik…
player-resume-autoscroll = Lanjutkan gulir otomatis
player-lyrics-unsynced = Lirik ini tidak disinkronkan
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Salin baris
player-copy-lyrics = Salin lirik
player-lyric-line-copied = Baris disalin
player-lyrics-copied = Lirik disalin
player-sync-syllable = Sinkron per suku kata
player-sync-word = Sinkron per kata
player-sync-line = Sinkron per baris
player-sync-none = Tidak disinkronkan
player-lyrics-source = Sumber lirik
player-only-lyrics-source = Sumber lirik · hanya ditemukan satu
player-lyrics-source-name = Sumber lirik: { $name }
player-lyrics-original-retimed = Disinkronkan dari versi asli
player-lyrics-from-unison = Lirik dari Unison
player-lyrics-submitted-by = dikirim oleh { $name }
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Ditulis oleh { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Ditulis oleh { $names } & { $last }
player-timing = Waktu
player-lyrics-later = Lirik lebih lambat (+0,1 detik)
player-lyrics-earlier = Lirik lebih cepat (−0,1 detik)
player-timing-reset = Pewaktuan lirik untuk lagu ini. Klik dua kali untuk mengatur ulang.
player-translation-language = Terjemahan · { $language }
player-nothing-playing = Tidak ada yang diputar
player-full-window = Jendela penuh
player-more = Selengkapnya
player-less = Lebih sedikit
player-volume-level = Volume { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones =
    { $count ->
       *[other] { $pitch } seminada
    }
player-reverb-amount = Reverb { $percent }%
player-bass-amount = Bass +{ $percent }%
# Ready-made sounds in the speed button's card, named as such versions of songs are online.
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Sped up
player-sound-saved = Tersimpan untuk lagu ini
player-remember-song = Ingat untuk lagu ini
player-playing-playlist = Diputar dari playlist
player-playing-album = Diputar dari album
player-playing-artist = Diputar dari artis
player-playing-podcast = Diputar dari podcast
player-playing-library = Diputar dari koleksi
player-playing-search = Diputar dari pencarian
player-playing-radio = Memutar dari radio
player-playing-from = Memutar dari
player-reshuffle = Acak ulang
player-shuffle-on = Acak aktif
player-shuffle-off = Acak nonaktif
player-repeat-off = Pengulangan nonaktif
player-repeat-all = Ulangi semua
player-repeat-one = Ulangi lagu ini
player-hide-queue = Sembunyikan antrean
player-show-queue = Tampilkan antrean
player-play-item = Putar { $title }
player-pause-item = Jeda { $title }
player-next-song = Lagu berikutnya
player-previous-song = Lagu sebelumnya
player-added-by = Ditambahkan oleh { $name }
player-play-next = Putar berikutnya
player-start-radio = Mulai radio
player-go-to-album = Buka album
player-go-to-artist = Buka artis
player-sleep-timer = Pengatur waktu tidur
player-sleep-off = Mati
player-sleep-minutes = { $minutes } mnt
player-sleep-song-end = Akhir lagu
player-search-lyrics = Cari lirik…
player-reset-lyrics = Kembalikan ke lirik otomatis
np-look-theme = Sampul
np-look-record = Piringan
np-look-poster = Poster
np-look-words = Hanya lirik
np-look-previous = Tampilan sebelumnya
np-look-next = Tampilan berikutnya
# Sing: turns the singer down so you can sing along
sing = Nyanyi
sing-tip = Ikut bernyanyi: kecilkan suara penyanyi
sing-unavailable = Nyanyi tidak tersedia untuk podcast, siaran langsung, atau lagu tanpa durasi yang diketahui
sing-intro = Nyanyi mengecilkan suara penyanyi agar Anda dapat ikut bernyanyi, untuk lagu apa pun.
sing-download = Perlu unduhan sekali sebesar { $size }.
sing-local = Berjalan di komputer ini: tidak ada yang dikirim ke mana pun.
sing-off-idle = Tidak ada yang berjalan saat fitur ini mati.
sing-install = Unduh
sing-downloading = Mengunduh { $done } dari { $total }
sing-cancel = Batal
sing-install-failed = Unduhan tidak selesai: { $error }
sing-damaged = Sebagian file Nyanyi rusak. Unduh lagi untuk memperbaikinya.
sing-turn-on = Nyalakan
sing-turn-off = Matikan
sing-reset = Atur ulang
sing-vocals = Vokal
sing-preparing = Menyiapkan vokal…
sing-full = Vokal penuh: tidak ada yang berjalan.
sing-failed = Nyanyi berhenti: { $error }
sing-out-of-step = Vokal tidak selaras dengan lagu ini, jadi lagu diputar apa adanya.
sing-jam = Hanya Anda yang mendengar ini, bukan peserta lain di sesi Jam.
sing-model = Vokal mana
sing-model-all = Semua vokal
sing-model-lead = Hanya vokal utama
sing-model-all-desc = Menghilangkan setiap suara, termasuk vokal latar.
sing-model-lead-desc = Mempertahankan vokal latar dan harmoni. Suara utama yang digandakan atau berlapis dapat tetap terdengar.
