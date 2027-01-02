### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Rekap

## The page.

recap-7-days = 7 hari
recap-30-days = 30 hari
recap-this-year = Tahun ini
recap-all-time = Sepanjang waktu
recap-this-account = Akun ini
recap-this-computer = Semua orang di PC ini
recap-play-story = Putar cerita
recap-share-card = Kartu untuk dibagikan
recap-error = Riwayat mendengarkan tidak dapat dibaca
recap-history-updating = Riwayat mendengarkan sedang diperbarui. Coba lagi sebentar lagi.
recap-empty = Belum ada yang diputar pada rentang ini
recap-empty-all = Belum ada yang diputar
recap-empty-desc = Rekap Anda terisi saat Anda mendengarkan di komputer ini. Lagu 30 detik atau lebih dihitung sebagai pemutaran setelah Anda mendengar setengahnya, atau 4 menit.
recap-empty-go = Cari sesuatu untuk diputar

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
       *[other] { $n } menit
    }
recap-led-by = musik, dipimpin oleh { $artist }.
recap-of-music = musik.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = Anda kembali ke { $song } { $plays ->
       *[other] { $shown } kali
    }.
recap-a-day = { $time } sehari
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $share } lebih dari { $period ->
        [week] 7 hari sebelumnya
        [month] 30 hari sebelumnya
       *[year] waktu yang sama tahun lalu
    }
recap-less-than = { $share } kurang dari { $period ->
        [week] 7 hari sebelumnya
        [month] 30 hari sebelumnya
       *[year] waktu yang sama tahun lalu
    }
# $times: 2, 3 or 4.
recap-times-as-much = sekitar { $times ->
        [2] dua kali
       *[other] { $times } kali
    } lebih banyak dari { $period ->
        [week] 7 hari sebelumnya
        [month] 30 hari sebelumnya
       *[year] waktu yang sama tahun lalu
    }
recap-same-as = sekitar sama dengan { $period ->
        [week] 7 hari sebelumnya
        [month] 30 hari sebelumnya
       *[year] waktu yang sama tahun lalu
    }
recap-active-days = musik pada { $active } dari { $days ->
       *[other] { $days } hari
    }
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Hari demi hari
recap-by-week = Minggu demi minggu
recap-by-month = Bulan demi bulan
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = Paling banyak { $name }
recap-nothing = Tidak ada yang diputar
recap-heard-through = Tidak pernah dilewati
recap-heard-through-note = Diputar { $plays } kali atau lebih, hingga selesai setiap kali
recap-when = Kapan Anda mendengarkan
recap-peak-hours = Jam puncak
recap-biggest-day = Hari tersibuk
recap-longest-streak = Rangkaian terpanjang
recap-longest-streak-tip = Hari berurutan dengan sesuatu yang diputar. Sekarang: { $n ->
       *[other] { $n } hari
    }
recap-finish-rate = Diputar hingga selesai
recap-finish-rate-tip = Pemutaran yang mencapai akhir lagu
recap-skip-rate = Dilewati
recap-skip-rate-tip = Pemutaran yang Anda tinggalkan dalam 30 detik
recap-started-from = Paling sering dimulai dari
recap-monday = Senin
recap-tuesday = Selasa
recap-wednesday = Rabu
recap-thursday = Kamis
recap-friday = Jumat
recap-saturday = Sabtu
recap-sunday = Minggu
recap-mon = Sen
recap-tue = Sel
recap-wed = Rab
recap-thu = Kam
recap-fri = Jum
recap-sat = Sab
recap-sun = Min
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $n ->
       *[other] { $shown } lagu
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } mnt
recap-hours-minutes-short = { $h } j { $m } mnt
recap-percent = { $n }%
recap-plays = { $n ->
       *[other] { $shown } pemutaran
    }
recap-days = { $n ->
       *[other] { $n } hari
    }
recap-month-1 = Jan
recap-month-2 = Feb
recap-month-3 = Mar
recap-month-4 = Apr
recap-month-5 = Mei
recap-month-6 = Jun
recap-month-7 = Jul
recap-month-8 = Agu
recap-month-9 = Sep
recap-month-10 = Okt
recap-month-11 = Nov
recap-month-12 = Des
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
recap-hour-am = { $h ->
            [12] 00:00
            [10] 10:00
            [11] 11:00
           *[other] 0{ $h }:00
        }
recap-hour-pm = { $h ->
            [1] 13:00
            [2] 14:00
            [3] 15:00
            [4] 16:00
            [5] 17:00
            [6] 18:00
            [7] 19:00
            [8] 20:00
            [9] 21:00
            [10] 22:00
            [11] 23:00
           *[other] 12:00
        }
recap-period-week = 7 hari terakhir
recap-period-month = 30 hari terakhir
recap-period-all = Sepanjang waktu
recap-source-album = Album
recap-source-playlist = Playlist
recap-source-artist = Artis
recap-source-queue = Antrean
recap-source-history = Riwayat
recap-source-downloads = Unduhan
recap-source-uploads = Unggahan
recap-source-other = Lainnya

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Tampilan
recap-format-discord = Discord
recap-format-cassette = Kaset
recap-format-poster = Festival
recap-format-mosaic = Peta sampul
recap-format-fingerprint = Piringan hitam
recap-look-cover = Dari sampul
recap-look-paper = Kertas hangat
recap-look-obsidian = Obsidian mono
recap-look-emerald = Zamrud pekat
recap-card-hours = { $hours ->
       *[other] { $shown } jam
    }
recap-card-hours-short = { $hours } jam
recap-card-side-a = Sisi A
recap-card-side-b = Sisi B
recap-card-heard-in = { $time } didengar · { $period }
recap-card-blank-tape = Tidak ada di kaset ini
recap-top-artists = Artis teratas
recap-top-songs = Lagu teratas
recap-card-led-by = dipimpin oleh { $artist }
recap-card-record = Satu alur untuk tiap hari, lebih tebal saat Anda mendengarkan
recap-card-loudest = Paling keras pada { $hour }
recap-hours-unit = { $n ->
       *[other] jam
    }
recap-minutes-unit = { $n ->
       *[other] menit
    }
recap-card-heard-to-end = dari pemutaran yang didengar hingga selesai

## The story.

recap-slide-time = Waktu Anda
recap-slide-artist = Artis #1 Anda
recap-slide-rhythm = Ritme Anda
recap-slide-top = Lima besar Anda
recap-story-time-kicker = { $period ->
        [week] Dalam 7 hari terakhir, Anda mendengar
        [month] Dalam 30 hari terakhir, Anda mendengar
        [year] Pada { $year }, Anda mendengarkan selama
       *[all] Sejauh ini, Anda telah mendengarkan selama
    }
recap-story-hours-and-minutes = { $h ->
       *[other] jam
    } dan { $m ->
       *[other] { $m } menit
    }
recap-story-time-line = Itu { $daily } sehari, dengan musik pada { $active } dari { $days ->
       *[other] { $days } hari
    }.
recap-story-no-artist = Belum ada artis yang menonjol. Terus dengarkan.
recap-story-artist-share = Itu { $share } dari semua yang Anda dengar { $period ->
        [week] dalam 7 hari terakhir
        [month] dalam 30 hari terakhir
        [year] pada { $year }
       *[all] sejauh ini
    }.
recap-story-top-song = Paling banyak { $title }: { $plays ->
       *[other] { $plays } pemutaran
    }
recap-story-stride = Anda paling keras pada
recap-story-no-rhythm = Ritme Anda muncul setelah Anda mendengarkan sedikit lebih banyak.
recap-story-late = malam hari, pukul 22:00 sampai 04:00
recap-story-daytime = siang hari, pukul 08:00 sampai 18:00
recap-story-in-full = { $period ->
        [week] 7 hari terakhir Anda, selengkapnya
        [month] 30 hari terakhir Anda, selengkapnya
        [year] { $year } Anda, selengkapnya
       *[all] Mendengarkan Anda, selengkapnya
    }
recap-story-with-2 = Dipimpin oleh { $a } dan { $b }.
recap-story-with-3 = Dipimpin oleh { $a }, { $b }, dan { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Slide sebelumnya
recap-story-next = Slide berikutnya
recap-story-close = Tutup
recap-save-slide = Simpan slide sebagai PNG

## Saving pictures.

recap-copy-png = Salin PNG
recap-save-png = Simpan PNG
recap-save-as = Simpan sebagai…
recap-save-note = Simpan PNG menempatkan gambar di folder Gambar Anda.
recap-saving = Menyimpan…
recap-making = Membuat gambar…
recap-copied = Gambar disalin
recap-saved = Disimpan { $name }
recap-save-failed = Gambar tidak dapat disimpan: { $error }
recap-no-pictures-folder = tidak ada folder Gambar
