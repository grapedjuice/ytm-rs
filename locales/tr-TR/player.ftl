### The player: the bar along the bottom, now playing and the mini player.

# For screen readers, on the time beside the progress line ("0:36 / 1:27"), which a
# click switches to the time left ("-0:51 / 1:27") and back. { $time } is the time as shown.
player-time-show-left = { $time }. Kalan süreyi göster
player-time-show-length = { $time }. Şarkı süresini göster
# For screen readers, a song marked E: { $title } is its title.
player-song-explicit = { $title }, Müstehcen
player-live = CANLI

# From the interface-wide catalog (#228).
player-full-screen = Tam ekran
player-exit-full-screen = Tam ekrandan çık
player-pip = Resim içinde resim
player-with-shortcut = { $action } ({ $key })
player-fit-video = Ekrana sığdır
player-fill-video = Ekranı doldur
player-comments = Yorumlar
player-likes = Beğeniler · { $shown }
# YouTube's graph of the parts of a song people play again, shown over the progress line.
player-most-replayed = En çok yeniden çalınan
# The time tip over the progress line, at that graph's highest part. { $time } is like 0:58.
player-most-replayed-at = En çok yeniden çalınan · { $time }
player-related = İlgili
player-loading-related = İlgili içerik yükleniyor…
player-no-related = Bu şarkı için ilgili içerik yok
player-related-load-failed = İlgili müzik yüklenemedi
player-no-lyrics = Bu şarkının sözleri yok
player-video-lyrics = Sözler şarkıya göre zamanlanmıştır: Şarkıya geç
player-loading-lyrics = Şarkı sözleri yükleniyor…
player-resume-autoscroll = Otomatik kaydırmayı sürdür
player-lyrics-unsynced = Bu şarkı sözleri senkronize edilmiyor
# A lyric line's right-click menu, and the notices after.
player-copy-lyric-line = Satırı kopyala
player-copy-lyrics = Şarkı sözlerini kopyala
player-lyric-line-copied = Satır kopyalandı
player-lyrics-copied = Şarkı sözleri kopyalandı
player-sync-syllable = Hece senkronize edildi
player-sync-word = Kelime senkronize edildi
player-sync-line = Hat senkronize edildi
player-sync-none = Senkronize edilmedi
player-lyrics-source = Şarkı sözü kaynağı
player-only-lyrics-source = Şarkı sözü kaynağı · yalnızca bir tane bulundu
player-lyrics-source-name = Şarkı sözü kaynağı: { $name }
player-lyrics-original-retimed = Orijinalinden yeniden zamanlandı
player-lyrics-from-unison = Unison şarkı sözleri
player-lyrics-submitted-by = { $name } tarafından gönderildi
# Under the lyrics, who wrote the song.
player-lyrics-written-by = Söz yazarı: { $name }
# { $names } is all but the last of them, between commas.
player-lyrics-written-by-several = Söz yazarları: { $names } ve { $last }
player-timing = Zamanlama
player-lyrics-later = Şarkı sözleri daha sonra (+0,1 sn)
player-lyrics-earlier = Şarkı sözleri daha erken (−0,1 sn)
player-timing-reset = Bu şarkının sözlerinin zamanlaması. Sıfırlamak için çift tıklayın.
player-translation-language = Çeviri · { $language }
player-nothing-playing = Hiçbir şey oynatılmıyor
player-full-window = Tam pencere
player-more = Daha Fazla
player-less = Daha az
player-volume-level = Hacim { $percent }%
player-speed-pitch-details = { $name } · { $details }
player-pitch-semitones = { $pitch } yarım ton
player-reverb-amount = Yankı { $percent }%
player-bass-amount = Bas +%{ $percent }
player-vibe-slowed = Slowed
player-vibe-daycore = Daycore
player-vibe-nightcore = Nightcore
player-vibe-sped-up = Hızlandırılmış
player-sound-saved = Bu şarkı için kaydedildi
player-remember-song = Bu şarkı için hatırla
player-playing-playlist = Şarkı listesinden oynatılıyor
player-playing-album = Albümden çalınıyor
player-playing-artist = Sanatçıdan çalınıyor
player-playing-podcast = Podcast'ten oynatılıyor
player-playing-library = Kitaplıktan çalınıyor
player-playing-search = Aramadan çalınıyor
player-playing-radio = Radyodan çalınıyor
player-playing-from = Çalınan kaynak
player-reshuffle = Yeniden karıştır
player-shuffle-on = Karışık çal
player-shuffle-off = Karışık çalmayı kapat
player-repeat-off = Tekrarlama kapalı
player-repeat-all = Tümünü tekrarla
player-repeat-one = Bu şarkıyı tekrarla
player-hide-queue = Sırayı gizle
player-show-queue = Sırayı göster
player-play-item = { $title }'yi oynat
player-pause-item = Duraklat { $title }
player-next-song = Sonraki şarkı
player-previous-song = Önceki şarkı
player-added-by = { $name } tarafından eklendi
player-play-next = Sıradakini oynat
player-start-radio = Radyoyu başlat
player-go-to-album = Albüme git
player-go-to-artist = Sanatçıya git
player-sleep-timer = Uyku zamanlayıcısı
player-sleep-off = Kapalı
player-sleep-minutes = { $minutes } dk
player-sleep-song-end = Şarkının sonu
player-search-lyrics = Şarkı sözü ara…
player-reset-lyrics = Otomatik şarkı sözlerine dön
np-look-theme = Kapak
np-look-record = Plak
np-look-poster = Poster
np-look-words = Yalnızca sözler
np-look-previous = Önceki görünüm
np-look-next = Sonraki görünüm
# Sing: turns the singer down so you can sing along
sing = Birlikte söyle
sing-tip = Birlikte söyleyin: şarkıcının sesini kısın
sing-unavailable = Birlikte söyle; podcast'ler, canlı yayınlar veya süresi bilinmeyen parçalar için kullanılamaz
sing-intro = Birlikte söyle, herhangi bir şarkıda birlikte söyleyebilmeniz için şarkıcının sesini kısar.
sing-download = Bir kez { $size } indirme gerekir.
sing-local = Bu bilgisayarda çalışır: hiçbir yere bir şey gönderilmez.
sing-off-idle = Kapalıyken hiçbir şey çalışmaz.
sing-install = İndir
sing-downloading = { $total } içinden { $done } indiriliyor
sing-cancel = İptal
sing-install-failed = İndirme bitmedi: { $error }
sing-damaged = Birlikte söyle dosyalarının bir kısmı bozuldu. Onarmak için yeniden indirin.
sing-turn-on = Aç
sing-turn-off = Kapat
sing-reset = Sıfırla
sing-vocals = Vokal
sing-preparing = Vokaller hazırlanıyor…
sing-full = Tam vokal: hiçbir şey çalışmıyor.
sing-failed = Birlikte söyle durdu: { $error }
sing-out-of-step = Vokaller bu şarkıyla örtüşmedi, bu yüzden şarkı olduğu gibi çalıyor.
sing-jam = Bunu yalnızca siz duyarsınız, Jam'deki diğerleri değil.
sing-model = Hangi vokaller
sing-model-all = Tüm vokaller
sing-model-lead = Yalnızca ana vokal
sing-model-all-desc = Arka vokaller dahil her sesi çıkarır.
sing-model-lead-desc = Arka vokalleri ve armonileri korur. Çiftlenmiş veya katmanlı ana ses kalabilir.
