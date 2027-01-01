### Options and descriptions used in Settings.

extra-renderer-desc = Gunakan { $api } (wgpu) alih-alih OpenGL. Opsi ini memakan memori sekitar tiga kali lipat dan berguna jika tampilan OpenGL bermasalah. Otomatis kembali ke OpenGL jika { $api } tidak dapat dimulai.
extra-channel-release-desc = Rilis Stable siap digunakan sehari-hari. Build Nightly bersifat eksperimental dan dapat terjadi kendala.
extra-theme-accessible-name = Tema: { $name }
extra-built-in = Bawaan
extra-theme-author = oleh { $name }
extra-theme-source = Dari { $source }
extra-system-shortcuts = Pintasan seluruh sistem
extra-system-shortcuts-desc = Pintasan ini tetap berfungsi saat aplikasi lain berada di depan, atau saat jendela diminimalkan maupun berada di tray.
extra-shortcut-failed = Pintasan itu gagal disimpan
extra-shortcut-missing = Tidak ada tombol yang terdeteksi. Pintasan tersebut mungkin digunakan oleh aplikasi lain, silakan coba pintasan yang berbeda.
extra-shortcut-hold = Tahan juga { $keys } agar pengetikan di aplikasi lain tidak terganggu.
extra-shortcut-occupied = Sudah digunakan untuk “{ $command }”.
extra-shortcut-press = Tekan pintasan baru.
extra-shortcut-wait = Menunggu tombol ditekan
extra-shortcuts-wayland = Wayland tidak mengizinkan aplikasi memantau tombol di latar belakang. Gunakan pintasan media dari desktop Anda untuk mengontrol Aeri.
extra-shortcuts-blocked = Sistem tidak mengizinkan Aeri memasang pintasan.
extra-unavailable-here = Tidak tersedia di sini
extra-shortcut-app-conflict = Mungkin digunakan oleh aplikasi lain
extra-reset = Atur ulang
extra-shortcut-clear = Hapus
extra-shortcuts-on = Gunakan pintasan seluruh sistem
extra-shortcuts-focused = Hanya saat jendela ini di depan
extra-shortcuts-focused-desc = Saat aplikasi lain di depan, aplikasi itu yang menerima tombol ini. Tampilkan atau sembunyikan jendela tetap berfungsi.
themes-installed = Terpasang
themes-remove = Hapus
themes-update-available = Pembaruan tersedia
themes-import = Impor file tema
themes-community = Tema dari komunitas
# The two lists of them: the most downloaded and the newest.
themes-popular = Populer
themes-new = Terbaru
themes-show-more = Tampilkan lebih banyak
themes-all-installed = Anda sudah memiliki semua tema ini.
themes-browse = Jelajahi semua tema
themes-downloads =
    { $count ->
       *[other] { $count } unduhan
    }
themes-by-and-downloads = oleh { $name } · { $downloads }
# { $age }: how long a theme has been out, one of the themes-age- messages.
themes-by-and-age = oleh { $name } · { $age }
themes-age-today = hari ini
themes-age-yesterday = kemarin
themes-age-days =
    { $count ->
       *[other] { $count } hari lalu
    }
themes-age-weeks =
    { $count ->
       *[other] { $count } minggu lalu
    }
themes-age-months =
    { $count ->
       *[other] { $count } bulan lalu
    }
themes-age-years =
    { $count ->
       *[other] { $count } tahun lalu
    }
themes-link-install = Pasang tema ini
themes-applied = Tema { $name } diterapkan
themes-installed-toast = { $name } terpasang
themes-updated = { $name } sudah terbaru
themes-updated-several =
    { $count ->
       *[other] { $count } tema sudah terbaru
    }
themes-update-failed = Tidak dapat memperbarui { $name }. { $reason }
themes-update-failed-several =
    { $count ->
       *[other] Tidak dapat memperbarui { $count } tema. { $reason }
    }
themes-removed = { $name } dihapus
themes-remove-failed = Tidak dapat menghapus { $name }
themes-already-included = { $name } sudah disertakan
themes-failed-unreachable = Tidak dapat menghubungi situs tema. Periksa koneksi Anda dan coba lagi.
themes-failed-no-site = Memasang tema dari situs belum tersedia.
themes-failed-not-found = Tema itu tidak ditemukan. Mungkin sudah dihapus.
themes-failed-newer = Tema ini memerlukan versi Aeri yang lebih baru.
themes-failed-invalid = Itu bukan file tema yang valid.
themes-failed-save = Tidak dapat menyimpan tema.
