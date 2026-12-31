### Dialog titles, buttons and explanatory text.

dialog-clear-cache-title = Önbellek temizlensin mi?
dialog-cache-freed-size = { $size } alan boşalacak.
dialog-clear-history-title = Dinleme geçmişi silinsin mi?
dialog-clear-history-body = Bu bilgisayarda kaydedilen her çalma, tüm hesaplar için silinir. Bu işlem geri alınamaz.
dialog-clear-recognized-title = Tanınan şarkılar temizlensin mi?
dialog-clear-recognized-body = Tanınan şarkıların listesi bu bilgisayardan silinecek. Bu işlem geri alınamaz.
dialog-clear-recognized = Tanınan şarkıları temizle
dialog-cache-frees-space = Bu, alanı boşaltır.
dialog-delete-playlist-title = Çalma listesi silinsin mi?
dialog-delete-playlist = Çalma listesini sil
dialog-delete-upload-title = Yükleme silinsin mi?
dialog-delete-upload = Yüklemeyi sil
# Before each of the listener's own audio sources is added.
dialog-add-source-title = Bu kaynak eklensin mi?
dialog-add-source = Kaynak ekle
# Before a theme that came by a link is downloaded. { $id }: the theme's ID in the link.
dialog-theme-link-title = Bu tema yüklensin mi?
dialog-theme-link-body = Aeri, tema galerisinden { $id } temasını indirip ona geçecek.
# { $name }: the installed theme's name.
dialog-theme-link-replace = Yeni tema, aynı ID’ye sahip yüklü { $name } temasının yerini alacak.
dialog-theme-link-install = Temayı yükle
# A link to one of the themes Aeri comes with. { $name }: its name.
dialog-theme-switch-title = Tema değiştirilsin mi?
dialog-theme-switch-body = Yerleşik tema { $name } temasına geçilsin mi?
dialog-theme-switch = Değiştir
dialog-theme-update-title = { $name } güncellensin mi?
dialog-theme-update-body = Bu temanın yeni bir sürümü çıktı. Ayarlarınız olduğu gibi kalır.
dialog-theme-update-changelog = Yenilikler: { $text }
dialog-theme-updates-title = Tema güncellemeleri
dialog-theme-update = Güncelle
dialog-theme-update-all = Tümünü güncelle
dialog-theme-updates-later = Şimdi değil
dialog-theme-updating = Güncelleniyor…
dialog-theme-updated = Güncellendi
# { $name }: what the source calls itself. { $host }: the host name in its address.
dialog-add-source-body = { $name } ({ $host }) kaynağına çaldığınız şarkıların ve sıradakilerin, Kaynaklardan indir açıksa indirdiklerinizin de başlığı ve sanatçısı gönderilir; IP adresinizi veya kullanıyorsanız vekilinizin adresini görebilir. Aeri kaynak sağlamaz veya denetlemez. Yalnızca güvendiğiniz ve kullanma hakkınız olan kaynakları ekleyin.
dialog-name = Ad
dialog-my-playlist = Çalma listem
dialog-search-playlists = Çalma listelerinizde arayın
dialog-private-desc = Özel · yalnızca siz görebilirsiniz
dialog-playlist-name = Çalma listesi adı
dialog-description = Açıklama
dialog-optional-description = İsteğe bağlı bir açıklama ekleyin
dialog-visibility = Görünürlük
dialog-private = Özel
dialog-unlisted = Listelenmemiş
dialog-public = Herkese açık
dialog-visibility-prompt = Değişmedi. Kimin görebileceğini değiştirmek için birini seçin.
dialog-turn-off = Kapat
dialog-stop-collaboration = İşbirliği kapatılsın mı?
dialog-stop-collaboration-desc = Ortak çalışanlar çalma listesinden kaldırılacak. Ekledikleri şarkılar kalıyor.
dialog-collaboration-allow = Ortak çalışanlar şarkı ekleyebilir.
dialog-collaboration-allow-private = Ortak çalışanlar şarkı ekleyebilir. Bu özel çalma listesini liste dışı yapar.
dialog-new-collaborators = Yeni ortak çalışanlara izin ver
dialog-new-collaborators-desc = Yeni kişilerin bağlantıyla katılmasını engellemek için kapatın.
dialog-copy-invite = Davet bağlantısını kopyala
dialog-invite-copied = Davet bağlantısı kopyalandı. Kim açarsa şarkı ekleyebilir.
dialog-invite-instructions = Bağlantıyı eklemek istediğiniz kişilere gönderin. YouTube Music'den katılıyorlar.
dialog-invites-off = Yeni ortak çalışanlar katılamaz. Davet bağlantısı için Yeni ortak çalışanlara izin ver seçeneğini açın.
dialog-collaborators = Ortak Çalışanlar
dialog-no-collaborators = Henüz kimse katılmadı.
dialog-no-credits = YouTube Music’te katkıda bulunanların bilgileri bu içerik için mevcut değil. Bu bilgiler yalnızca şarkılarda bulunur.
dialog-credits-failed = Katkıda bulunanların bilgileri yüklenemedi.
dialog-delete-playlist-body = “{ $title }”, YouTube Music kitaplığınızdan kaldırılacak. Bu geri alınamaz.
dialog-delete-upload-body = “{ $title }”, YouTube Music’e yüklediğiniz dosyalardan silinecek. Bu işlem geri alınamaz.
dialog-download-count = İndir ({ $count })
dialog-edit-playlist = Çalma listesini düzenle
dialog-picture = Resim
dialog-change-picture = Resmi değiştir
dialog-remove-picture = Kaldır
dialog-download-body = İndirilecek parçalar kaldı: { $count }. İndirmeler arka planda çalışır ve geçerli parçayla başlar.
dialog-download-collection-body = “{ $title }”den indirilebilecek parçalar kaldı: { $count }. İndirmeler arka planda çalışır ve geçerli parçayla başlar.
dialog-add-duplicates-title = Zaten çalma listesinde
dialog-add-duplicates-some = Bu şarkıların bazıları zaten "{ $title }" içinde. Yine de eklensin mi?
dialog-add-duplicates-body =
    { $count ->
        [one] "{ $songs }" zaten "{ $title }" içinde. Yine de eklensin mi?
       *[other] { $more ->
            [0] Bu { $count } şarkı zaten "{ $title }" içinde: { $songs }. Yine de eklensin mi?
           *[other] Bu { $count } şarkı zaten "{ $title }" içinde: { $songs } ve { $more } tane daha. Yine de eklensin mi?
        }
    }
dialog-add-anyway = Yine de ekle
dialog-skip-duplicates = Yinelenenleri atla
dialog-lyrics-title = Şarkı sözü ara
dialog-lyrics-field-title = Başlık
dialog-lyrics-hint-title = Şarkı başlığı
dialog-lyrics-field-artist = Sanatçı
dialog-lyrics-hint-artist = Sanatçı adı
dialog-lyrics-field-album = Albüm
dialog-lyrics-hint-album = İsteğe bağlı
dialog-lyrics-field-duration = Süre
dialog-lyrics-hint-duration = ör. 3:45
dialog-lyrics-search = Ara
dialog-lyrics-import = Dosya içe aktar…
dialog-lyrics-searching = Aranıyor…
dialog-lyrics-no-results = Şarkı sözü bulunamadı. Başlığı veya sanatçıyı değiştirmeyi deneyin ya da bir dosya içe aktarın.
dialog-lyrics-import-empty = Bu dosyada kullanılabilir şarkı sözü yok.
dialog-lyrics-import-failed = Dosya okunamadı: { $error }
dialog-lyrics-import-too-large = Bu dosya şarkı sözleri için çok büyük ({ $limit } MB üzeri).
dialog-lyrics-import-not-utf8 = Bu dosya UTF-8 veya UTF-16 metin değil, bu yüzden şarkı sözü olarak okunamaz.
dialog-lyrics-search-failed = Şarkı sözü hizmetlerine ulaşılamadı. Bağlantınızı denetleyip yeniden deneyin.
dialog-lyrics-file-filter = Şarkı sözleri
lyrics-source-local-file = Yerel dosya
dialog-lyrics-lines =
    { $count ->
        [one] { $count } satır
       *[other] { $count } satır
    }
dialog-export-playlist = Çalma listesini dışa aktar
dialog-export-csv = CSV olarak kaydet…
dialog-export-json = JSON olarak kaydet…
dialog-export-extension = Bu biçim için .{ $extension } dosya uzantısını kullanın.

dialog-move-downloads-title = ytm-rs artık Aeri
dialog-move-downloads-body = İndirdiğiniz müzikler eski klasörde. Yeni klasöre taşınsın mı?
dialog-move-downloads-from = Eski klasör
dialog-move-downloads-to = Yeni klasör
dialog-move-downloads = Aeri klasörüne taşı
dialog-move-downloads-keep = Eski klasörü koru
dialog-move-downloads-moving = Müzikleriniz taşınıyor…
dialog-pair-phone-title = Telefon eşleştir
dialog-pair-phone-body = Telefonunuzda Ayarlar › Bilgisayar bölümünü açın ve bu kodu yazın. Kod iki dakika boyunca geçerlidir.
dialog-pair-phone-left = { $time } kaldı
dialog-pair-phone-out = Bu kodun süresi doldu.
dialog-pair-phone-new = Yeni kod
dialog-pair-phone-address =
    { $count ->
        [one] Telefonunuz bu bilgisayarı listelemiyorsa oraya şu adresi yazın: { $address }
       *[other] Telefonunuz bu bilgisayarı listelemiyorsa oraya şu adreslerden birini yazın: { $address }
    }
dialog-pair-phone-firewall = Telefonunuz bağlanamıyorsa bilgisayarınızın güvenlik duvarı bağlantıyı engelliyor olabilir. Yerel ağınızdan { $port } numaralı TCP bağlantı noktasına erişime izin verin.
