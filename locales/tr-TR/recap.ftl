### App interface.

## Recap: listening stats from the history kept on this computer, a story of four
## slides and share cards saved as pictures.

nav-recap = Özet

## The page.

recap-7-days = 7 gün
recap-30-days = 30 gün
recap-this-year = Bu yıl
recap-all-time = Tüm zamanlar
recap-this-account = Bu hesap
recap-this-computer = Bu bilgisayardaki herkes
recap-play-story = Hikâyeyi oynat
recap-share-card = Paylaşım kartı
recap-error = Dinleme geçmişi okunamadı
recap-history-updating = Dinleme geçmişi güncelleniyor. Birazdan tekrar deneyin.
recap-empty = Bu dönemde henüz bir şey çalınmadı
recap-empty-all = Henüz bir şey çalınmadı
recap-empty-desc = Bu bilgisayarda müzik dinledikçe Özetiniz dolar. 30 saniye veya daha uzun bir şarkı, yarısını ya da 4 dakikasını dinlediğinizde bir çalma sayılır.
recap-empty-go = Çalacak bir şey bul

# The page opens with the time heard in large type ("135 hours"); this reads on from it.
recap-minutes = { $n ->
        [one] 1 dakika
       *[other] { $n } dakika
    }
recap-led-by = müzik dinlediniz, en çok da { $artist }.
recap-of-music = müzik dinlediniz.
# The song played more than any other. $plays is 2 or more; $shown is it as written: "1,204".
recap-most-played = { $song } şarkısına { $plays ->
        [one] bir
       *[other] { $shown }
    } kez döndünüz.
recap-a-day = Günde { $time }
# After "4 h 30 m a day, ". $share: "12%"; $period: "week", "month" or "year".
recap-more-than = { $period ->
        [week] önceki 7 günden
        [month] önceki 30 günden
       *[year] geçen yılın aynı döneminden
    } { $share } fazla
recap-less-than = { $period ->
        [week] önceki 7 günden
        [month] önceki 30 günden
       *[year] geçen yılın aynı döneminden
    } { $share } az
# $times: 2, 3 or 4.
recap-times-as-much = { $period ->
        [week] önceki 7 günün
        [month] önceki 30 günün
       *[year] geçen yılın aynı döneminin
    } yaklaşık { $times ->
        [2] iki
       *[other] { $times }
    } katı
recap-same-as = { $period ->
        [week] önceki 7 günle
        [month] önceki 30 günle
       *[year] geçen yılın aynı dönemiyle
    } hemen hemen aynı
recap-active-days = { $days } günün { $active } gününde müzik
# $plays: "1,204 plays".
recap-album-by = { $artist } · { $plays }
recap-by-day = Gün gün
recap-by-week = Hafta hafta
recap-by-month = Ay ay
# $name: the album (or song) heard most on a day, and its artist.
recap-mostly = En çok { $name }
recap-nothing = Hiçbir şey çalınmadı
recap-heard-through = Hiç atlanmayanlar
recap-heard-through-note = En az { $plays } kez çalınan ve her seferinde sonuna kadar dinlenen şarkılar
recap-when = Ne zaman dinliyorsunuz
recap-peak-hours = En yoğun saatler
recap-biggest-day = En çok dinlenen gün
recap-longest-streak = En uzun seri
recap-longest-streak-tip = Art arda müzik çalınan günler. Şu an: { $n ->
        [one] 1 gün
       *[other] { $n } gün
    }
recap-finish-rate = Sonuna kadar çalınan
recap-finish-rate-tip = Şarkının sonuna ulaşan çalmalar
recap-skip-rate = Atlanan
recap-skip-rate-tip = İlk 30 saniyede geçtiğiniz çalmalar
recap-started-from = En çok nereden başlatıldı
recap-monday = Pazartesi
recap-tuesday = Salı
recap-wednesday = Çarşamba
recap-thursday = Perşembe
recap-friday = Cuma
recap-saturday = Cumartesi
recap-sunday = Pazar
recap-mon = Pzt
recap-tue = Sal
recap-wed = Çar
recap-thu = Per
recap-fri = Cum
recap-sat = Cmt
recap-sun = Paz
# $day: "Monday"; $from and $to: "9 PM".
recap-heat-tip = { $day }, { $from } – { $to }
# $shown in these: the count as written, "1,204".
recap-songs = { $n ->
        [one] 1 şarkı
       *[other] { $shown } şarkı
    }

## Numbers, dates and times, on the page and the pictures.

recap-minutes-short = { $m } dk
recap-hours-minutes-short = { $h } sa { $m } dk
recap-percent = %{ $n }
recap-plays = { $n ->
        [one] 1 çalma
       *[other] { $shown } çalma
    }
recap-days = { $n ->
        [one] 1 gün
       *[other] { $n } gün
    }
recap-month-1 = Oca
recap-month-2 = Şub
recap-month-3 = Mar
recap-month-4 = Nis
recap-month-5 = May
recap-month-6 = Haz
recap-month-7 = Tem
recap-month-8 = Ağu
recap-month-9 = Eyl
recap-month-10 = Eki
recap-month-11 = Kas
recap-month-12 = Ara
recap-date = { $day } { $month }
recap-date-year = { $day } { $month } { $year }
recap-date-range = { $from } – { $to }
# Turkish writes the hour by the 24-hour clock. $h: 1 to 12, 12 being midnight here...
recap-hour-am = { $h ->
        [12] 00:00
        [10] 10:00
        [11] 11:00
       *[other] 0{ $h }:00
    }
# ...and noon here.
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
       *[other] { $h }:00
    }
recap-period-week = Son 7 gün
recap-period-month = Son 30 gün
recap-period-all = Tüm zamanlar
recap-source-album = Albümler
recap-source-playlist = Çalma listeleri
recap-source-artist = Sanatçılar
recap-source-queue = Sıra
recap-source-history = Geçmiş
recap-source-downloads = İndirilenler
recap-source-uploads = Yüklemeler
recap-source-other = Diğer

## Share cards. $period in these is "Last 30 days", "2026" or "All time"; in the ones
## with a $period select it is "week", "month", "year" or "all", with $year for "year".

recap-look = Görünüm
recap-format-discord = Discord
recap-format-cassette = Kaset
recap-format-poster = Festival
recap-format-mosaic = Kapak haritası
recap-format-fingerprint = Plak
recap-look-cover = Kapaktan
recap-look-paper = Sıcak kâğıt
recap-look-obsidian = Obsidyen siyahı
recap-look-emerald = Koyu zümrüt
recap-card-hours = { $hours ->
        [one] 1 saat
       *[other] { $shown } saat
    }
recap-card-hours-short = { $hours } sa
recap-card-side-a = A yüzü
recap-card-side-b = B yüzü
recap-card-heard-in = { $time } dinlendi · { $period }
recap-card-blank-tape = Bu kasette henüz bir şey yok
recap-top-artists = En çok dinlenen sanatçılar
recap-top-songs = En çok dinlenen şarkılar
recap-card-led-by = En çok { $artist }
recap-card-record = Her güne bir oluk, çok dinlenen saatlerde daha kalın
recap-card-loudest = En yoğun saat { $hour }
recap-hours-unit = saat
recap-minutes-unit = dakika
recap-card-heard-to-end = sonuna kadar dinlendi

## The story.

recap-slide-time = Süreniz
recap-slide-artist = 1 numaralı sanatçınız
recap-slide-rhythm = Ritminiz
recap-slide-top = İlk beşiniz
recap-story-time-kicker = { $period ->
        [week] Son 7 günde dinlediğiniz müzik
        [month] Son 30 günde dinlediğiniz müzik
        [year] { $year } yılında dinlediğiniz müzik
       *[all] Bugüne kadar dinlediğiniz müzik
    }
recap-story-hours-and-minutes = saat { $m } dakika
recap-story-time-line = Günde { $daily }, { $days } günün { $active } gününde müzik.
recap-story-no-artist = Henüz öne çıkan bir sanatçı yok. Dinlemeye devam edin.
recap-story-artist-share = { $period ->
        [week] Son 7 günde
        [month] Son 30 günde
        [year] { $year } yılında
       *[all] Bugüne kadar
    } dinlediğiniz her şeyin { $share } kadarı.
recap-story-top-song = En çok { $title }: { $plays } çalma
recap-story-stride = En çok dinlediğiniz saat
recap-story-no-rhythm = Biraz daha dinlediğinizde ritminiz burada görünür.
recap-story-late = gece, 22:00–04:00
recap-story-daytime = gündüz, 08:00–18:00
recap-story-in-full = { $period ->
        [week] Son 7 gününüz
        [month] Son 30 gününüz
        [year] { $year } yılınız
       *[all] Tüm dinledikleriniz
    }
recap-story-with-2 = En çok { $a } ve { $b }.
recap-story-with-3 = En çok { $a }, { $b } ve { $c }.
# $time: "142 h 18 m"; $songs: "1,204 songs"; $plays: "2,596 plays".
recap-story-total = { $time } · { $songs } · { $plays }
recap-story-back = Önceki slayt
recap-story-next = Sonraki slayt
recap-story-close = Kapat
recap-save-slide = Slaytı PNG olarak kaydet

## Saving pictures.

recap-copy-png = PNG'yi kopyala
recap-save-png = Kaydet
recap-save-as = Yer seç…
recap-save-note = Kaydet, resmi Resimler klasörünüze kaydeder.
recap-saving = Kaydediliyor…
recap-making = Resim hazırlanıyor…
recap-copied = Resim kopyalandı
recap-saved = { $name } kaydedildi
recap-save-failed = Resim kaydedilemedi: { $error }
recap-no-pictures-folder = Resimler klasörü yok
