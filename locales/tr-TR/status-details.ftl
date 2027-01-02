### App interface.

status-upload-complete = Yükleme tamamlandı ({ $count }). YouTube Music'nin parçaları işlemesi bir dakika sürebilir.
status-upload-failed = Yükleme başarısız oldu: { $details }
status-upload-partial = Yüklendi: { $count }. Başarısız: { $details }
status-upload-duplicate = { $name } (zaten yüklemelerinizde var)
status-waiting-transfer = Aktarımın Beğenilen Müzik'e eklenmesinin tamamlanması bekleniyor…
status-liking-progress = Beğeniler ekleniyor: { $done } / { $total }…
status-unliking-progress = Beğeniler kaldırılıyor: { $done } / { $total }…
status-playlist-created = Çalma listesi oluşturuldu
status-new-playlist-tracks = Yeni çalma listesine eklenen parçalar: { $count }
status-playlist-added = Çalma listesine eklendi
status-added-playlists =
    { $count ->
        [one] Çalma listesine eklendi
       *[other] { $count } çalma listesine eklendi
    }
status-removed-playlists =
    { $count ->
        [one] Çalma listesinden kaldırıldı
       *[other] { $count } çalma listesinden kaldırıldı
    }
status-saved-to = { $playlist } listesine kaydedildi
status-playlist-updated = Çalma listesi güncellendi
status-playlists-updated = Çalma listeleri güncellendi
status-picture-unreadable = Bu resim okunamadı. JPEG, PNG veya WebP deneyin.
status-playlist-sorted = Çalma listesi sıralandı
status-playlist-sort-failed = Çalma listesi sıralanamadı
status-playlist-move-failed = YouTube Music bu hamleyi yapmadı
status-library-saved = Kitaplığa kaydedildi
status-library-removed = Kitaplıktan kaldırıldı
status-speed-dial-pinned = Tekrar dinle'ye sabitlendi
status-speed-dial-unpinned = Tekrar dinle sabitlemesi kaldırıldı
status-not-interested = Ana sayfadan kaldırıldı
status-artist-hidden = { $name } gizlendi. Ayarlar › İçerik ve derecelendirmeler bölümünden geri getirebilirsiniz.
status-hidden-from-sidebar = Kenar çubuğundan gizlendi. Kitaplık › Çalma listeleri içindeki menüsünden yeniden gösterin.
status-unsubscribed = Abonelikten çıkıldı
status-subscribe-failed = Abone olunamadı
status-unsubscribe-failed = Abonelikten çıkılamadı
status-like-success = Beğeniler eklendi: { $count }
status-like-refused = YouTube Music değişikliği kabul etmedi. Bir süre sonra tekrar deneyin.
status-refused-count = YouTube Music’in reddettiği işlem sayısı: { $count }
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
status-play-sign-in = “{ $title }” parçasını çalmak için oturum açın
status-age-restricted = yaş sınırlaması var
status-upload-premium = yüklenen şarkılar bu uygulamada şimdilik YouTube Music Premium gerektiriyor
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
status-monthly-audience = { $count ->
    [one] { $shown } aylık dinleyici
   *[other] { $shown } aylık dinleyici
    }
status-download-quoted-title = “{ $title }”
discord-view-artist = Sanatçıyı görüntüle
discord-view-album = Albümü görüntüle
status-kept-downloaded = İndirilmiş tut: bu çalma listesine eklenen şarkılar da indirilir
status-not-kept-downloaded = Bu liste için “İndirilmiş tut” kapatıldı. Daha önce indirilen şarkılar korunacak.
status-kept-cleaned-up = { $count ->
    [one] Tutulan bir çalma listesinden çıkan 1 şarkı silindi
   *[other] Tutulan çalma listelerinden çıkan { $count } şarkı silindi
    }
status-resumed-at = Kaldığınız yerden, { $time } konumundan
status-settings-exported = Ayarlar dışa aktarıldı
status-settings-export-failed = Ayarlar dışa aktarılamadı: { $error }
status-settings-imported = Ayarlar içe aktarıldı. Yeniden başlatılıyor…
status-settings-not-a-settings-file = Bu, bu uygulamadan bir ayar dosyası değil veya bozulmuş. Hiçbir şey değiştirilmedi.
status-settings-from-newer-app = Bu ayarlar uygulamanın daha yeni bir sürümünden. Önce güncelleyin. Hiçbir şey değiştirilmedi.
status-settings-file-empty = Bu ayar dosyasında ayar yok. Hiçbir şey değiştirilmedi.
status-settings-file-unreadable = Bu dosya okunamadı. Hiçbir şey değiştirilmedi.
status-settings-bad-value = Bu ayar dosyasında uygulamanın “{ $setting }” için kullanamayacağı bir değer var. Hiçbir şey değiştirilmedi.

status-downloads-moved = Müzikleriniz artık Aeri klasöründe
status-downloads-moved-but = { $count ->
    [one] { $count } dosya taşınamadı ve hâlâ eski klasörde
   *[other] { $count } dosya taşınamadı ve hâlâ eski klasörde
}
status-downloads-not-moved = Müzikleriniz taşınamadı. Hâlâ eski klasörde.
