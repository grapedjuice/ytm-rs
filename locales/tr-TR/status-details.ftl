### App interface.

status-upload-complete = Yükleme tamamlandı ({ $count }). YouTube Music'nin parçaları işlemesi bir dakika sürebilir.
status-upload-failed = Yükleme başarısız oldu: { $details }
status-upload-partial = Yüklendi: { $count }. Başarısız: { $details }
status-upload-duplicate = { $name } (zaten yüklemelerinizde var)
status-waiting-transfer = Aktarımın Beğenilen Müzik'e eklenmesinin tamamlanması bekleniyor…
status-liking-progress = Beğeniler ekleniyor: { $done } / { $total }…
status-unliking-progress = Beğeniler kaldırılıyor: { $done } / { $total }…
status-playlist-created = Oynatma listesi oluşturuldu
status-new-playlist-tracks = Yeni çalma listesine eklenen parçalar: { $count }
status-playlist-added = Çalma listesine eklendi
status-playlist-updated = Oynatma listesi güncellendi
status-picture-unreadable = Bu resim okunamadı. JPEG, PNG veya WebP deneyin.
status-playlist-sorted = Oynatma listesi sıralandı
status-playlist-sort-failed = Çalma listesi sıralanamadı
status-playlist-move-failed = YouTube Music bu hamleyi yapmadı
status-library-saved = Kitaplığa kaydedildi
status-library-removed = Kitaplıktan kaldırıldı
status-unsubscribed = Abonelikten çıkıldı
status-subscribe-failed = Abone olunamadı
status-unsubscribe-failed = Abonelikten çıkılamadı
status-like-success = Beğeniler eklendi: { $count }
status-like-refused = YouTube Music değişikliği kabul etmedi. Bir süre sonra tekrar deneyin.
status-refused-count = YouTube Music reddedildi: { $count }
status-removed-liked = Beğenilen şarkılardan kaldırıldı
status-download-batch = Parçalar indiriliyor: { $count }
status-download-collection = “{ $title }”den indiriliyor: { $count }
status-download-stopped = İndirme durduruldu{ $name }: { $songs } kaydedildi
status-download-already = Zaten indirildi
status-download-name-already = “{ $title }” zaten indirildi
status-download-done = İndirildi{ $name }: { $songs }
status-download-already-count = { $count } zaten orada
status-download-fail-count = { $count } indirilemedi ({ $details })
status-play-premium = “{ $title }” için YouTube Music Premium gerekiyor
status-play-sign-in = “{ $title }” oynamak için oturum açın
status-age-restricted = yaş sınırlaması var
status-songs = { $count } şarkı
status-episodes = { $count } bölüm
# { $shown } is { $count } written short: "1.2M".
status-plays = { $count ->
    [one] { $shown } çalma
   *[other] { $shown } çalma
}
status-subscribers = { $count ->
    [one] { $shown } abone
   *[other] { $shown } abone
}
status-download-quoted-title = “{ $title }”
discord-view-artist = Sanatçıyı görüntüle
discord-view-album = Albümü görüntüle
status-kept-downloaded = İndirilmiş tut: bu çalma listesine eklenen şarkılar da indirilir
status-not-kept-downloaded = Artık indirilmiş tutulmuyor. İndirilmiş şarkılar durur
status-resumed-at = Kaldığınız yerden, { $time } konumundan
status-downloads-moved = Müzikleriniz artık Aeri klasöründe
status-downloads-moved-but = { $count ->
    [one] { $count } dosya taşınamadı ve hâlâ eski klasörde
   *[other] { $count } dosya taşınamadı ve hâlâ eski klasörde
}
status-downloads-not-moved = Müzikleriniz taşınamadı. Hâlâ eski klasörde.
