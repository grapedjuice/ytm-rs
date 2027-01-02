### The short notices at the bottom of the window.

# After unliking several songs at once; Undo sits beside it.
likes-removed = { $count ->
   *[other] Suka dihapus dari { $count } lagu
}

# An AirPlay or Chromecast speaker picked as the output device wouldn't play; the music
# stays on this computer. { $reason } is one of the airplay- or cast- lines below,
# starting in lower case.
airplay-couldnt-play = Tidak dapat diputar di { $name }: { $reason }
airplay-unreachable = tidak bisa dihubungi
airplay-busy = sedang sibuk memutar dari perangkat lain
airplay-needs-pairing = memerlukan kata sandi atau penautan yang saat ini belum didukung
airplay-pairing-refused = penautan ditolak (pada Apple TV, Pengaturan › AirPlay dan HomeKit › Izinkan Akses harus disetel ke siapa saja di jaringan yang sama)
airplay-no-clock = tidak mengirim sinyal pewaktu (firewall mungkin memblokir port UDP 319 dan 320)
airplay-clock-ports = sinyal pewaktu menggunakan port UDP 319 dan 320 yang sedang digunakan aplikasi lain (aplikasi AirPlay lain atau layanan PTP)
# "sysctl …" and "CAP_NET_BIND_SERVICE" are a command and a Linux name: keep them as they are.
airplay-clock-ports-linux = sinyal pewaktu menggunakan port UDP 319 dan 320 yang dialokasikan Linux untuk root (izinkan dengan "sudo sysctl net.ipv4.ip_unprivileged_port_start=319", atau beri aplikasi CAP_NET_BIND_SERVICE), atau aplikasi lain sedang menggunakannya
airplay-failed = terjadi kesalahan
# The AirPlay speaker playing hung up (turned off, or another device took it over).
airplay-lost = Speaker AirPlay terputus
# Why a Chromecast (Google Cast) speaker wouldn't play, as the airplay- lines above.
cast-refused = tidak mau mulai memutar (jika berada dalam pasangan stereo atau grup, pilih itu saja)
cast-unreachable = tidak dapat menjangkau komputer ini (mungkin diblokir oleh firewall)
# The Chromecast speaker playing hung up (turned off, or another device took it over).
cast-lost = Koneksi ke speaker Chromecast terputus
dlna-refused = tidak mau memutar dari komputer ini (jika muncul permintaan di layarnya, izinkan di sana)
dlna-lost = Speaker DLNA berhenti memutar

## Recognize song: the card by the player bar while it listens to what the computer
## plays, and with what Shazam heard.

# The card's window title. Experimental: it uses an unofficial Shazam service.
recognize-overline = Kenali lagu · Eksperimental
# The command: in the tray menu, the shortcuts, the palette, and on the search box.
recognize-song = Kenali lagu
recognize-experimental = Eksperimental
recognize-waiting = Menunggu suara…
recognize-waiting-line = Putar lagu di aplikasi lain
recognize-listening = Mendengarkan…
recognize-listening-line = Suara terdeteksi, tetap putar lagunya
recognize-identifying = Mengenali…
recognize-identifying-line = Mencari di Shazam
recognize-no-match = Tidak cocok
recognize-no-match-line = Shazam tidak mengenali lagu ini
recognize-failed = Tidak dapat dikenali
recognize-unsupported = Komputer ini tidak dapat merekam audio yang sedang diputar
recognize-headset-output = Headset tidak dapat didengarkan. Alihkan keluaran suara ke speaker, lalu coba lagi.
recognize-no-device = Tidak ada keluaran suara untuk didengarkan
recognize-nothing-playing = Tidak ada yang diputar
recognize-device-changed = Keluaran suara berubah. Coba lagi.
recognize-offline = Tidak dapat menghubungi Shazam. Periksa koneksi internet Anda.
recognize-no-answer = Shazam tidak menjawab. Coba lagi sebentar lagi.
recognize-rate-limited = Batas permintaan Shazam tercapai. Coba lagi dalam { $secs } detik.
# Buttons on the card.
recognize-playing = Sedang diputar
recognize-play = Putar
recognize-playlist = Tambah ke playlist
recognize-cancel = Batal
recognize-dismiss = Tutup
toast-lyrics-saved = Lirik disimpan
toast-lyrics-reset-failed = Tidak dapat mengatur ulang lirik
