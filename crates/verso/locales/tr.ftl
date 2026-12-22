### Verso arayüz çevirisi (Türkçe)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Türkçe
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = İptal
action-done = Tamam
action-ok = Tamam
action-reset-default = Varsayılana sıfırla
action-save = Kaydet
common-cancel = İptal
common-cancelling = İptal ediliyor…
common-close = Kapat
common-details = Ayrıntılar
common-ok = Tamam
common-try-again = Yeniden dene
switch-off = Kapalı
switch-on = Açık

## Shared Formatting: Months & Dates

month-short-1 = Oca
month-short-2 = Şub
month-short-3 = Mar
month-short-4 = Nis
month-short-5 = May
month-short-6 = Haz
month-short-7 = Tem
month-short-8 = Ağu
month-short-9 = Eyl
month-short-10 = Eki
month-short-11 = Kas
month-short-12 = Ara
month-long-1 = Ocak
month-long-2 = Şubat
month-long-3 = Mart
month-long-4 = Nisan
month-long-5 = Mayıs
month-long-6 = Haziran
month-long-7 = Temmuz
month-long-8 = Ağustos
month-long-9 = Eylül
month-long-10 = Ekim
month-long-11 = Kasım
month-long-12 = Aralık
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = Ocak
month-genitive-2 = Şubat
month-genitive-3 = Mart
month-genitive-4 = Nisan
month-genitive-5 = Mayıs
month-genitive-6 = Haziran
month-genitive-7 = Temmuz
month-genitive-8 = Ağustos
month-genitive-9 = Eylül
month-genitive-10 = Ekim
month-genitive-11 = Kasım
month-genitive-12 = Aralık
date-release = { $day } { $month } { $year }
clock-date = { $day } { $month } { $year }
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } ÖÖ
clock-pm = { $time } ÖS
clock-since-today = bugün saat { $time }
clock-since-yesterday = dün saat { $time }
clock-since-month-day = { $day } { $month } tarihinde
clock-since-date = { $day } { $month } { $year } tarihinde
clock-ago-today = bugün
clock-ago-yesterday = dün
clock-ago-days =
    { $count ->
       *[other] { $count } gün önce
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = 1 dk’dan az
duration-min = { $minutes } dk
duration-hours = { $hours } sa
duration-hours-min = { $hours } sa { $minutes } dk
size-gb = { $value } GB
size-mb = { $value } MB
book-series-number = { $series } · Kitap { $number }
browse-folders = Klasörler
browse-all-books = Tüm kitaplar
browse-authors = Yazarlar
browse-series = Seriler
browse-genres = Türler
browse-status = Durum
browse-count-folders =
    { $count ->
       *[other] { $count } klasör
    }
browse-count-books =
    { $count ->
       *[other] { $count } kitap
    }
browse-count-authors =
    { $count ->
       *[other] { $count } yazar
    }
browse-count-series =
    { $count ->
       *[other] { $count } seri
    }
browse-count-genres =
    { $count ->
       *[other] { $count } tür
    }
browse-count-groups =
    { $count ->
       *[other] { $count } grup
    }
status-reading = Okunuyor
status-unread = Okunmadı
status-finished = Bitti
status-did-not-finish = Yarım bırakıldı
library-unknown-author = Bilinmeyen yazar
library-standalones = Seri dışı
library-count-standalones =
    { $count ->
       *[other] { $count } seri dışı
    }
library-language-unknown = Bilinmiyor
library-language-detected = { $language } (algılandı)
library-language-detected-tagged = { $language } (algılandı; etiketi: { $tagged })
language-name-af = Afrikaanca
language-name-ak = Akanca
language-name-sq = Arnavutça
language-name-am = Amharca
language-name-ar = Arapça
language-name-hy = Ermenice
language-name-az = Azerbaycanca
language-name-eu = Baskça
language-name-be = Belarusça
language-name-bn = Bengalce
language-name-bs = Boşnakça
language-name-br = Bretonca
language-name-bg = Bulgarca
language-name-my = Birmanca
language-name-ca = Katalanca
language-name-zh = Çince
language-name-hr = Hırvatça
language-name-cs = Çekçe
language-name-da = Danca
language-name-nl = Hollandaca
language-name-en = İngilizce
language-name-eo = Esperanto
language-name-et = Estonca
language-name-fo = Faroece
language-name-fi = Fince
language-name-fr = Fransızca
language-name-fy = Frizce
language-name-gl = Galiçyaca
language-name-ka = Gürcüce
language-name-de = Almanca
language-name-el = Yunanca
language-name-gu = Gujaratça
language-name-he = İbranice
language-name-hi = Hintçe
language-name-hu = Macarca
language-name-is = İzlandaca
language-name-id = Endonezce
language-name-ga = İrlandaca
language-name-it = İtalyanca
language-name-ja = Japonca
language-name-jv = Cavaca
language-name-kn = Kannadaca
language-name-kk = Kazakça
language-name-km = Kmerce
language-name-ko = Korece
language-name-ky = Kırgızca
language-name-lo = Laoca
language-name-la = Latince
language-name-lv = Letonca
language-name-lt = Litvanca
language-name-lb = Lüksemburgca
language-name-mk = Makedonca
language-name-ms = Malayca
language-name-ml = Malayalamca
language-name-mt = Maltaca
language-name-mr = Marathice
language-name-mn = Moğolca
language-name-ne = Nepalce
language-name-no = Norveççe
language-name-nb = Norveççe (Bokmål)
language-name-nn = Norveççe (Nynorsk)
language-name-oc = Oksitanca
language-name-or = Odiaca
language-name-fa = Farsça
language-name-pl = Lehçe
language-name-pt = Portekizce
language-name-pa = Pencapça
language-name-ro = Romence
language-name-ru = Rusça
language-name-gd = İskoç Gaelcesi
language-name-sr = Sırpça
language-name-sn = Şonaca
language-name-si = Sinhalaca
language-name-sk = Slovakça
language-name-sl = Slovence
language-name-es = İspanyolca
language-name-sw = Svahili
language-name-sv = İsveççe
language-name-tl = Tagalogca
language-name-tg = Tacikçe
language-name-ta = Tamilce
language-name-tt = Tatarca
language-name-te = Teluguca
language-name-th = Tayca
language-name-tr = Türkçe
language-name-tk = Türkmence
language-name-uk = Ukraynaca
language-name-ur = Urduca
language-name-uz = Özbekçe
language-name-vi = Vietnamca
language-name-cy = Galce
language-name-yi = Yidişçe
language-name-zu = Zuluca
sort-title = Başlık
sort-author = Yazar
sort-series = Seri
sort-recently-read = Son okunan
sort-recently-added = Son eklenen
bar-item-chapter-title = Bölüm başlığı
bar-item-chapter-pages-left = Bölüm ve kalan sayfa
bar-item-book-title = Kitap başlığı
bar-item-author = Yazar
bar-item-pages-left = Bölümde kalan sayfa
bar-item-page-in-chapter = Bölümdeki sayfa
bar-item-time-left-chapter = Bölümde kalan süre
bar-item-percent = Yüzde
bar-item-page-total = Sayfa / toplam
bar-item-book-page = Kitap sayfası
bar-item-time-left-book = Kitapta kalan süre
bar-item-clock-24 = Saat (24 sa)
bar-item-clock-12 = Saat (12 sa)
bar-item-battery = Pil
reader-bar-pages-left =
    { $count ->
       *[other] { $count } sayfa kaldı
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
       *[other] { $count } sayfa kaldı
    }
reader-bar-time-left-chapter = Bölümde { $time } kaldı
reader-bar-time-left-book = Kitapta { $time } kaldı
annotation-style-highlight = Vurgu
annotation-style-underline = Altı çizili
annotation-style-strikethrough = Üstü çizili
color-yellow = Sarı
color-orange = Turuncu
color-blue = Mavi
color-pink = Pembe
color-green = Yeşil
auto-rotate-off = Kapalı
auto-rotate-portrait = Dikey
auto-rotate-landscape = Yatay
auto-rotate-all = Tümü

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = Wi-Fi kapalı. Denetlemek için açın.
update-err-not-connected = Wi-Fi henüz bir ağa bağlanmadı.
update-err-no-connection = Wi-Fi’ye bağlanılamadı. Kayıtlı bir ağın erişim alanında olduğunu denetleyin.
update-err-timeout = Güncelleme sunucusu yanıt vermek için çok uzun sürdü.
update-err-unreachable = Güncelleme sunucusuna ulaşılamadı. Ağ çevrimiçi mi?
update-err-tls = Güvenli bağlantı kurulamadı. { $device } cihazının tarih ve saatini denetleyin.
update-err-not-found = Güncelleme sunucusunda sürüm bulunamadı.
update-err-http-status = Güncelleme sunucusunda bir sorun oluştu (hata { $code }).
update-err-too-large = Güncelleme sunucusu beklenmedik ölçüde büyük bir dosya gönderdi.
update-err-insecure = Güncelleme adresi güvenli değil (HTTPS).
update-err-fetch-other = Sürüm bilgileri indirilemedi.
update-err-no-keys = Bu sürümde yayın anahtarı yok, bu yüzden denetlenemiyor.
update-err-needs-newer = Bu sürüm daha yeni bir Verso gerektiriyor. Elle kurun.
update-err-manifest = Sürüm bilgileri bozuk.
update-err-unsigned = Sürüm Verso tarafından imzalanmamış, bu yüzden yok sayıldı.
update-err-stale = Sunucu, daha önce sunulandan daha eski bir sürüm verdi; yok sayıldı.
update-err-unread = Verso’nun güncelleme kayıtları okunamadı. Bir dakika sonra yeniden deneyin.
update-err-unknown = Son denetim başarısız oldu.
update-status-checking = Denetleniyor…
update-status-error-tried = Denendi ({ $tried }): { $error }
update-status-error-checked = { $error } Son denetim: { $checked }.
update-status-error-tried-checked = Denendi ({ $tried }): { $error } Son denetim: { $checked }.
update-status-available = Verso { $version } kullanılabilir, indirme boyutu { $size }.
update-status-available-checked = Verso { $version } kullanılabilir, indirme boyutu { $size }. Denetlendi: { $checked }.
update-status-available-skipped = Verso { $version } kullanılabilir, indirme boyutu { $size }. Bu sürümü atladınız.
update-status-available-skipped-checked = Verso { $version } kullanılabilir, indirme boyutu { $size }. Bu sürümü atladınız. Denetlendi: { $checked }.
update-status-from-file = Verso { $version }, { $device } cihazında bir dosyadan kurulmaya hazır.
update-status-from-file-blocked = Verso { $version } { $device } cihazında, ama kurulması için daha fazla dosya gerekiyor.
update-status-up-to-date = Güncel. Denetlendi: { $checked }.
update-status-never-checked = Henüz denetlenmedi.
update-dl-title-wifi-off = Wi-Fi kapalı
update-dl-title-not-connected = Wi-Fi bağlı değil
update-dl-title-no-connection = Wi-Fi’ye bağlanılamadı
update-dl-title-tls = Güvenli bağlantı kurulamadı
update-dl-title-server = Güncelleme sunucusuna ulaşılamadı
update-dl-title-verification = Güncelleme doğrulanamadı
update-dl-title-refused = Bu güncelleme kurulamıyor
update-dl-title-unread = Güncelleme kayıtları okunamadı
update-dl-title-low-battery = Pil az
update-dl-title-no-space = Yer yetersiz
update-dl-title-up-to-date = Zaten güncel
update-dl-title-newer = Daha yeni bir sürüm çıktı
update-dl-title-update-first = Önce Verso’yu güncelleyin
update-dl-title-already-installed = Zaten kurulu
update-dl-title-unavailable = Kullanılamıyor
update-dl-title-already-removed = Zaten kaldırıldı
update-dl-title-stopped = İndirme durdu
update-dl-title-save = Güncelleme kaydedilemedi
update-dl-title-cancelled = Güncelleme iptal edildi
update-dl-err-wifi-off = Ayarlar → Wi-Fi ve aktarım bölümünden Wi-Fi’yi açıp yeniden deneyin.
update-dl-err-not-connected = Wi-Fi açık ama henüz bir ağa katılmadı. Birazdan yeniden deneyin.
update-dl-err-manifest = Sürüm bilgileri bozuk olduğu için hiçbir şey indirilmedi. Daha sonra yeniden deneyin.
update-dl-err-unsigned = Sürüm Verso tarafından imzalanmadığı için hiçbir şey indirilmedi.
update-dl-err-low-battery = Pil %{ $percent } seviyesinde. Güncellemek için en az %{ $min } seviyesine kadar şarj edin ya da şarj aletine takın.
update-dl-err-no-space = Güncelleme için { $device } cihazında { $size } daha yer gerekiyor. Bazı kitapları silip yeniden deneyin.
update-dl-err-disk-full = İndirme sırasında { $device } cihazının belleği doldu. Bazı kitapları silip yeniden deneyin.
update-dl-err-up-to-date = Verso zaten güncel.
update-dl-err-release-changed = Verso { $version } bu arada yayımlandı. Onu almak için yeniden güncelleyin.
update-dl-err-module-update-first = Bu indirme en yeni Verso sürümünü gerektiriyor. Verso’yu güncelleyip yeniden deneyin.
update-dl-err-module-installed = Bu indirme zaten kurulu.
update-dl-err-module-unknown = Bu indirme artık sunulmuyor.
update-dl-err-not-installed = Bu indirme kurulu değil.
update-dl-err-network = İndirme kesildi. Kaldığı yerden devam etmek için yeniden deneyin.
update-dl-err-damaged = İndirilen güncelleme bozuktu, bu yüzden hiçbir şey değiştirilmedi. Daha sonra yeniden deneyin.
update-dl-err-storage = Güncelleme, { $device } cihazının belleğine kaydedilemedi.
update-dl-err-cancelled = Güncelleme iptal edildi.
update-dl-title-part-damaged = Kopyalanan bir dosya bozuk
update-dl-title-files-changed = Bir dosya değişti
update-dl-title-blocked = Dosyalar eksik
update-dl-err-part-damaged = { $file } bozuk, bu yüzden hiçbir şey değiştirilmedi. Yeniden kopyalayın.
update-dl-err-files-changed = Dosya değişti ya da kaldırıldı. { $device } cihazınıza yeniden kopyalayın.
update-dl-err-blocked = Önce { $files } dosyasını güncellemenin yanına kopyalayın.
dict-dl-err-not-found = Sözlük listesi sunucuda bulunamadı.
dict-dl-err-http-status = Sözlük sunucusunda bir sorun oluştu (hata { $code }).
dict-dl-err-unreachable = Sözlük sunucusuna ulaşılamadı. Ağ çevrimiçi mi?
dict-dl-err-catalog-newer = Sözlük listesi daha yeni bir Verso gerektiriyor.
dict-dl-err-catalog-damaged = Sözlük listesi bozuk.
dict-dl-err-catalog-unsigned = Sözlük listesi Verso tarafından imzalanmamış, bu yüzden yok sayıldı.
dict-dl-err-stale = Sunucu daha eski bir sözlük listesi gönderdi; yok sayıldı.
dict-dl-err-not-offered = Bu sözlük artık sunulmuyor.
dict-dl-err-update-verso = Bu sözlük, Verso { $version } veya daha yeni bir sürüm gerektiriyor.
dict-dl-err-low-battery = Pil %{ $percent } seviyesinde. En az %{ $min } seviyesine kadar şarj edin ya da bir şarj aleti bağlayın.
dict-dl-err-no-space = Bunun için { $needed } boş yer gerekiyor, ama { $free } boş. Önce bazı kitapları ya da sözlükleri silin.
dict-dl-err-disk-full = Bellek doldu. Biraz yer açıp yeniden deneyin.
dict-dl-err-download = İndirme durdu. Kaldığı yerden devam etmek için yeniden deneyin.
dict-dl-err-damaged = İndirme bozuktu, bu yüzden hiçbir şey kurulmadı. Yeniden deneyin.
dict-dl-err-storage = Sözlük kaydedilemedi: { $error }
dict-dl-err-not-installed = Bu sözlük kurulu değil.
dict-dl-err-cancelled = İptal edildi.
sync-err-unauthorized = Kullanıcı adı ya da parola yanlış
sync-err-forbidden = Sunucu erişimi reddetti
sync-err-too-many-requests = Sunucu meşgul
sync-err-status = Sunucu { $code } yanıtı verdi
sync-err-network = Sunucuya ulaşılamadı: { $error }
sync-err-unreadable = Sunucunun yanıtı okunamadı
sync-err-not-sync-server = Adres yanıt verdi, ama eşitleme sunucusu gibi değil: adresi denetleyin
sync-err-conflict = Başka bir cihazda daha yeni bir konum var
sync-err-not-kept = Sunucu konumu saklamadı: adresi ve kullanıcı adını denetleyin
sync-err-off = İlerleme eşitlemesi kapalı
sync-err-no-login = Sunucu girişi ayarlanmamış
sync-err-storage = Kayıtlı eşitleme durumu okunamadı
sync-addr-spaces = Adreste boşluk olamaz
sync-addr-scheme = Adresi https:// ya da http:// ile başlatın
translate-key-too-long = API anahtarı çok uzun.
translate-key-invalid = Bu bir DeepL API anahtarına benzemiyor.
net-err-wifi-off = Wi-Fi kapatılamadı
net-err-wifi-on = Wi-Fi açılamadı
net-err-bluetooth-switch = Bluetooth değiştirilemedi
net-err-bluetooth-on = Bluetooth açılamadı
net-err-bluetooth-off = Bluetooth kapatılamadı
net-err-wifi-ssh = Wi-Fi ya da SSH değiştirilemedi
net-err-ssh-stop-wifi-on = SSH durdurulamadı. Wi-Fi açık bırakıldı.
net-err-ssh-start = SSH başlatılamadı
net-err-ssh-stop = SSH durdurulamadı
ssh-not-installed = Kurulu değil ({ $path } eksik)
ssh-no-keys = SSH anahtarı yok: { $path } dosyasına bir tane ekleyin

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = Verso kapatılsın mı?
exit-button = Çık
exit-message = { $device } cihazının ana ekranına döneceksiniz.
exit-ssh-title = SSH hâlâ çalışıyor
exit-ssh-message = Verso kapandıktan sonra da SSH çalışmaya devam eder. Uzak bağlantıları kapatmak için durdurun ya da çıkıp açık bırakın.
exit-ssh-stopping = SSH durduruluyor…
exit-stop-and-exit = Durdur ve çık
exit-stop-ssh-failed = SSH durdurulamadı. Yeniden deneyin ya da Çık’ı seçin.
exit-dictionary-busy = Sözlük ayarları hâlâ kaydediliyor. Birazdan yeniden deneyin.
usb-title = USB bağlandı
usb-message =
    { $device ->
        [Kindle] Verso, şarj olurken kitaplarınızı kullanılabilir tutar. Bilgisayarınızdan kitap aktarmak için çıkın.
       *[other] Verso, şarj olurken kitaplarınızı kullanılabilir tutar. Bilgisayarınıza bağlanıp kitap aktarmak için { $device } cihazına dönün.
    }
usb-exit-button =
    { $device ->
        [Kindle] Bilgisayara bağlanmak için çık
       *[other] { $device } cihazına dön
    }
usb-keep-reading = Okumaya devam et
sleep-refused-downloading = Güncelleme indirilirken uyku moduna geçilemez
sleep-refused-kept-awake = Uyanık tut açıkken uyku moduna geçilemez
sleep-refused-failed = { $device } uyku moduna geçirilemedi
report-saved = Rapor kaydedildi: { $name }
report-failed = Sorun raporu oluşturulamadı
report-sheet-title = Sorun raporu kaydedildi
report-sheet-saved =
    Kaydedildi:
    { $path }

    Bunu Wi-Fi aktarımı → Dosyalar → Raporlar yoluyla (ya da USB ile) kopyalayıp bir hata raporuna ekleyin. Kitap adları kaldırıldı.
screenshot-countdown =
    { $count ->
       *[other] { $count } saniye içinde ekran görüntüsü — iptal için dokunun
    }
screenshot-still-saving = Son ekran görüntüsü hâlâ kaydediliyor
screenshot-save-failed = Ekran görüntüsü kaydedilemedi
screenshot-saved = Ekran görüntüsü kaydedildi: { $name }
screenshot-no-space = Ekran görüntüsü için yer yetersiz
screenshot-frozen = Verso yeniden başlarken kaydedilemez
toast-save-auto-rotate-failed = Otomatik döndürme kaydedilemedi
toast-save-auto-brightness-failed = Otomatik parlaklık kaydedilemedi
toast-auto-brightness-refused = Kindle otomatik parlaklığı açamadı
toast-save-dark-mode-failed = Karanlık mod kaydedilemedi
toast-save-page-animation-failed = Sayfa çevirme animasyonu kaydedilemedi
toast-save-page-buttons-failed = Sayfa düğmeleri kaydedilemedi
toast-save-orientation-failed = Yön kaydedilemedi
toast-creating-report = Sorun raporu oluşturuluyor…
toast-sync-setup-first = Önce Ayarlar’dan ilerleme eşitlemesini kurun
toast-syncing = Eşitleniyor…
toast-synced = Eşitlendi
untested-title = Bu { $device } henüz test edilmedi
untested-message = Verso, { $model } üzerinde henüz test edilmedi. Bir şey yanlış görünürse Ayarlar → Yardım → Sorun raporu oluştur’u kullanın.
developer-title = Geliştirici
developer-keep-awake = Uyanık tut
developer-keep-awake-note = { $device } yeniden başlatılana kadar boşta uyku olmaz. Bu sürede güç düğmesi ve uyku kapağı çalışmaz.
developer-keep-awake-error = Uyanık tut değiştirilemedi

## Top Drawer & Rotation

tile-dark-mode = Karanlık
tile-orientation = Yön
tile-refresh = Yenile
tile-transfer = Wi-Fi aktarımı
tile-transfer-short = Aktarım
tile-calibre = Calibre
tile-settings = Ayarlar
tile-sleep = Uyku
tile-exit = Çık
tile-report = Rapor
tile-page-animation = Sayfa çevirme animasyonu
tile-swap-page-buttons = Sayfa düğmelerini değiştir
tile-sync = İlerleme eşitlemesi
tile-screenshot = Yakala
tile-about = Hakkında
drawer-turning-on = Açılıyor…
drawer-turning-off = Kapanıyor…
drawer-auto = Otomatik
drawer-on = Açık
drawer-off = Kapalı
drawer-checking = Denetleniyor…
drawer-unknown = Bilinmiyor
drawer-starting = Başlatılıyor…
drawer-stopping = Durduruluyor…
drawer-unavailable = Kullanılamıyor
drawer-locked = Kilitli
drawer-clear-screen = Ekranı temizle
drawer-web-app = Web uygulaması
drawer-books-files = Kitaplar ve dosyalar
drawer-calibre-sub = Kitap al
drawer-all-options = Tüm seçenekler
drawer-now = Şimdi
drawer-to-device = { $device } cihazına
drawer-problem-report = Sorun raporu
drawer-ram-cpu = RAM ve CPU
drawer-tile-animation = Animasyon
drawer-tile-swap-keys = Tuş takası
drawer-tile-sync = Eşitle
drawer-in-seconds = { $seconds } saniye içinde
drawer-wifi-off = Wi-Fi kapalı
drawer-waiting-wifi = Wi-Fi bekleniyor…
drawer-light = Işık
drawer-auto-brightness = Otomatik
drawer-warmth = Sıcaklık
drawer-rotation = Döndürme
drawer-problems = Sorunlar
orientation-portrait = Dikey
orientation-landscape = Yatay
orientation-flipped = Ters
orientation-upside-down = Baş aşağı
orientation-left = Sol
orientation-landscape-left = Yatay, sol
orientation-portrait-flipped = Dikey, baş aşağı
orientation-landscape-flipped = Yatay, baş aşağı
rotation-tap-top = Üst olması gereken kenara dokunun.
rotation-auto-rotate = Otomatik dönüş
keyboard-search = Ara
pager-counter = { $current } / { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = Bu metin düzenlenemedi: { $error }
contents-title = İçindekiler
contents-leave-notes-out = Notları ilerlemenin dışında bırak
contents-loading = İçindekiler yükleniyor…
contents-empty = Bu kitabın içindekiler tablosu yok
contents-count-in = İlerlemede say
contents-leave-out = İlerlemenin dışında bırak
contents-page-position = s. { $label }
footnote-title = Not
footnote-title-numbered = Not { $label }
footnote-go-to = Nota git
footnote-empty = Bu notun metni yok.
page-view-title = Sayfa görünümü
page-view-view = Görünüm
page-view-crop = Kenar boşluklarını kırp
page-view-contrast = Kontrast
page-view-page = Sayfa
page-view-width = Genişlik
page-view-columns = Sütunlar
page-view-grid = Izgara
page-view-panels = Paneller
page-view-direction = Sağdan sola

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = { $device } belleği
folder-add-action = Bu klasörü ekle
folder-use-instead = Bunun yerine bu klasörü kullan
folder-overridden = Kitaplık klasörleri VERSO_BOOKS ile belirlenir.
folder-library-add-note = Bu klasördeki ve alt klasörlerindeki kitaplar kitaplığınızda görünür.
folder-library-narrow-note = Kitaplığınızda { $outer } yerine yalnızca bu klasör görünür.
folder-library-already = Bu klasör zaten kitaplığınızda.
folder-added = { $name } eklendi
folder-library-uses = Kitaplık artık { $name } klasörünü kullanıyor
folder-save-library-error = Kitaplık klasörleri kaydedilemedi
folder-picker-title = Klasör ekle
folder-open-error = Bu klasör açılamadı.
folder-up-to = Üst: { $folder }
folder-no-subfolders = Alt klasör yok
folder-choice-no-books = { $device } cihazında henüz kitap yok. Verso EPUB, PDF, FB2, TXT, çizgi roman ve Markdown açar, ama Amazon’un AZW3, KFX ya da MOBI kitaplarını açmaz. Wi-Fi ile kitap gönderin.
folder-choice-loose-cap = { $device } cihazının en üstünde, hiçbir klasörde olmayan 1.000’den fazla kitap var. Verso buraya bakmaz. Bunları USB ile ya da Wi-Fi aktarımındaki Dosyalar ile bir klasöre taşıyın.
folder-choice-loose =
    { $count ->
       *[other] { $count } kitap, { $device } cihazının en üstünde ve hiçbir klasörde değil. Verso buraya bakmaz. Klasöre taşımak için USB ya da Wi-Fi aktarımındaki Dosyalar’ı kullanın.
    }
folder-choice-zero-books = Kitap yok
folder-choice-cap-books = 1.000’den fazla kitap
folder-choice-books-count =
    { $count ->
       *[other] { $count } kitap
    }
folder-choice-koreader-home = KOReader’ın ana klasörü
folder-choice-looking = Bu { $device } cihazında kitap aranıyor…
folder-choice-inside-chosen = Seçili { $folder } klasörünün içinde
folder-choice-keep-one = En az bir klasör bırakın
dict-folder-verso-always = Bu, Verso’nun sözlük klasörüdür ve her zaman dahildir.
dict-folder-already = “{ $name }” adıyla sözlük klasörlerinizde zaten var.
dict-folder-max = Verso en fazla { $max } klasörde arama yapabilir. Önce birini kaldırın.
dict-folder-search-note = Verso bu klasörü ve alt klasörlerini StarDict sözlükleri için tarayacak.
dict-folder-already-simple = Sözlük klasörlerinizde zaten var.
dict-folder-save-error = Sözlük klasörleri kaydedilemedi
dict-folders-title = Sözlük klasörleri
dict-folders-add-koreader = KOReader klasörü ekle
dict-folders-rescan = Yeniden tara
dict-folders-downloads = İndirilenler
dict-folders-zero = Sözlük yok
dict-folders-count =
    { $count ->
       *[other] { $count } sözlük
    }
dict-folders-not-installed = Kurulu değil
dict-folders-not-found = Bulunamadı
dict-folders-unreadable = Her şey okunamadı · { $count }
dict-folders-limit = Çok fazla dosya · { $count }
dict-folders-always-included = Her zaman dahil · { $status }
dict-folders-limit-detail = Verso burada taramayı durdurdu, bu yüzden bazı sözlükler eksik olabilir.
dict-folders-verso-detail = Verso kendi klasörünü her zaman tarar. StarDict sözlüklerini buraya, herhangi bir alt klasöre kopyalayın.
dict-folders-downloads-detail = Sözlük indir bölümünden alınan sözlükler buraya kurulur. Onları orada kaldırın.
dict-folders-list-heading = Sözlükler:
dict-folders-config-error = Sözlük klasörü ayarları okunamadı, bu yüzden yalnızca Verso’nun klasörü taranıyor. Bir klasör eklemek bunları değiştirir. { $error }
dict-folders-note = Verso bu klasörleri ve alt klasörlerini tarar. Bir klasörü kaldırmak hiçbir şeyi silmez. Ayrıntılar için bir klasöre dokunun.
dict-folder-removed = { $name } kaldırıldı

## Import from KOReader

ko-import-title = KOReader’dan içe aktar
ko-import-action = İçe aktar
ko-import-read-failed = KOReader verileri okunamadı.
ko-import-failed = KOReader’dan içe aktarılamadı.
ko-import-save-failed =
    { $imported }, ardından kaydedilemedi: { $error }.

    Kalanı tamamlamak için içe aktarmayı yeniden çalıştırın.
ko-import-scanning = KOReader verileri okunuyor…
ko-import-scanning-progress = KOReader verileri okunuyor… { $done } / { $total }
ko-import-importing-progress = İlerleme içe aktarılıyor… { $done } / { $total }
ko-import-importing-highlights = Vurgular içe aktarılıyor… { $done } / { $total }
ko-import-done-none = KOReader’dan hiçbir şey içe aktarılmadı
ko-import-done-progress =
    { $count ->
       *[other] { $count } kitabın KOReader ilerlemesi içe aktarıldı
    }
ko-import-done-highlights =
    { $count ->
       *[other] { $count } kitabın KOReader vurguları içe aktarıldı
    }
ko-import-done-both =
    { $progress ->
       *[other] { $progress } kitabın ilerlemesi ve { $highlights } kitabın vurguları içe aktarıldı
    }
ko-import-partial-progress =
    { $total ->
       *[other] { $total } kitaptan { $done } tanesinin ilerlemesi içe aktarıldı
    }
ko-import-partial-highlights =
    { $highlights-total ->
       *[other] { $highlights-total } kitaptan { $highlights-done } tanesinin vurguları içe aktarıldı
    }
ko-import-partial-both = { $total } kitaptan { $done } tanesinin ilerlemesi ve { $highlights-total } kitaptan { $highlights-done } tanesinin vurguları içe aktarıldı
ko-import-empty = KOReader ilerlemesi ya da vurgusu bulunamadı.
ko-import-empty-note = KOReader, her kitabın ilerlemesini ve vurgularını kitabın yanındaki .sdr klasöründe tutar.
ko-import-found-progress =
    { $count ->
       *[other] { $count } kitap için KOReader ilerlemesi:
    }
ko-import-not-started =
    { $count ->
       *[other] { "    " }{ $count } Verso’da başlanmadı
    }
ko-import-newer-ko =
    { $count ->
       *[other] { "    " }{ $count } KOReader’da daha yeni
    }
ko-import-newer-verso =
    { $count ->
       *[other] { "    " }{ $count } Verso’da daha yeni (korundu)
    }
ko-import-up-to-date =
    { $count ->
       *[other] { "    " }{ $count } zaten güncel
    }
ko-import-open-skipped =
    { $count ->
       *[other] { "    " }{ $count } okuyucuda açık (atlandı)
    }
ko-import-finished-only =
    { $count ->
       *[other] { "    " }{ $count } bitti olarak işaretlendi
    }
ko-import-dnf-only =
    { $count ->
       *[other] { "    " }{ $count } yarım bırakıldı olarak işaretlendi
    }
ko-import-finished-and-dnf = { "    " }{ $finished } bitti, { $dnf } yarım bırakıldı
ko-import-hl-count =
    { $count ->
       *[other] { $count } vurgu
    }
ko-import-note-count =
    { $count ->
       *[other] { $count } not
    }
ko-import-bm-count =
    { $count ->
       *[other] { $count } yer imi
    }
ko-import-with-highlights = { $books } kitapta yeni vurgular: { $kinds }
ko-import-unreadable = { $count } kitap okunamadı: { $names }
ko-import-unreadable-more = { $count } kitap okunamadı: { $names } ve { $more } tane daha
ko-import-note-up-to-date = İçe aktarılacak bir şey yok: Verso’da zaten hepsi var.
ko-import-note-one-way = Tek yönlü aktarıldı; KOReader dosyaları değişmedi.

## Updates, Rollback & What's New

update-blocked = Güncellemeleri kurmak için Verso’yu normal şekilde başlatın.
update-action = Güncelle
update-later = Sonra
update-skip = Bu sürümü atla
update-no-notes = Bu sürüm için not yok.
update-meta-line = { $size } indirme · yayımlandı: { $date }
update-meta-two-lines =
    { $size } indirme
    Yayımlandı: { $date }
update-meta-file-line = { $device } cihazındaki bir dosyadan · yayımlandı: { $date }
update-meta-file-two-lines =
    { $device } cihazındaki bir dosyadan
    Yayımlandı: { $date }
update-file-parts = Ayrıca kurar: { $names }
update-file-blocked = Önce { $files } dosyasını zip’in yanına kopyalayın ya da İndirilenler’den o indirmeyi kaldırın.
update-whats-new = Yenilikler
update-title = Güncelleme
downloads-title = İndirilenler
update-installing-module = { $name } kuruluyor
update-removing-module = { $name } kaldırılıyor
update-waiting-check = Güncelleme denetimi bitene kadar bekleniyor…
update-refused-title = Yeniden başlatılamadı
update-refused-body = Verso okuma durumunuzu kaydedemedi, bu yüzden açık kaldı. Güncelleme indirildi ve yeniden denediğinizde kurulur.
update-preparing = Hazırlanıyor…
update-downloading-progress = İndiriliyor… { $done } / { $total }
update-checking-files = İndirilen dosyalar denetleniyor…
update-updating = Güncelleniyor…
update-restarting = Yeniden başlatılıyor…
update-restarts-soon = Verso birazdan yeniden başlayacak.
update-to-version = { $version } sürümüne güncelle
update-note-unchanged = Hiçbir şey değiştirilmedi: Verso { $version } hâlâ kurulu.
update-note-kept = Kitaplarınız, ayarlarınız ve okuma konumlarınız olduğu gibi kalır.
update-note-restarts = İndirme tamamlanınca Verso kendi kendine yeniden başlar. Kitaplarınız, ayarlarınız ve okuma konumlarınız olduğu gibi kalır.
go-back-title = Verso { $version } sürümüne geri dönülsün mü?
go-back-confirm = Geri dön
go-back-message = Verso { $previous } sürümüyle yeniden başlar ve { $current } sürümünü bir daha önermez. Kitaplarınız, ayarlarınız ve okuma konumlarınız olduğu gibi kalır.
go-back-going = Geri dönülüyor…
rollback-reason-exit = Başlarken { $code } hatasıyla durdu.
rollback-reason-abort = Başlarken dahili bir hatayla durdu.
rollback-reason-signal = Başlarken çöktü (sinyal { $signal }).
rollback-reason-hang = İki dakika içinde açılamadı.
rollback-reason-interrupted = Başlarken iki kez kesildi; örneğin yeniden başlatma nedeniyle.
rollback-reason-install = Dosyaları yerine konamadı.
rollback-reason-other = Başlatıcı “{ $reason }” nedenini verdi.
rollback-new-version = yeni sürüm
rollback-previous-version = önceki sürüm
rollback-download-undone = İndirme geri alındı
rollback-module-requested = İndirmelerinizdeki değişiklik istediğiniz gibi geri alındı. { $version } hâlâ kurulu.
rollback-module-failed = İndirmeleriniz değiştikten sonra Verso başlamadı, bu yüzden değişiklik geri alındı. { $version } hâlâ kurulu.
rollback-title-previous = Önceki sürüme dönüldü
rollback-title-version = Verso { $version } sürümüne dönüldü
rollback-summary-requested = Verso, istediğiniz gibi { $version } sürümüne döndü.
rollback-summary-failed = { $from } başlamadı, bu yüzden Verso { $to } sürümüne döndü.
rollback-wont-offer-again = { $version } sürümünü bir daha önermeyecek.
whats-new-from = Verso { $version } sürümünden
whats-new-updated-title = Verso { $version } sürümüne güncellendi
whats-new-title = Verso { $version } sürümündeki yenilikler

## Settings: Top-Level, Pages & Shared

settings-title = Ayarlar
settings-search-placeholder = Ayarlarda ara
settings-no-match = Eşleşen ayar yok
settings-save-failed = { $what } kaydedilemedi
settings-summary-lookup = Çeviri: { $translate }
settings-summary-help = Kurulum, sorun raporları ve Hakkında
settings-summary-about = Model, bellek, depolama ve CPU
settings-page-about = Bu { $device } hakkında
settings-page-reading = Okuma
settings-page-display = Ekran
settings-page-library = Kitaplık
settings-page-lookup = Sözlükler ve çeviri
settings-page-wifi = Wi-Fi ve aktarım
settings-page-updates = Güncellemeler ve indirmeler
settings-page-help = Yardım
settings-page-advanced = Gelişmiş
settings-page-dark-mode = Karanlık mod
settings-page-sleep-screen = Uyku ekranı
settings-page-sleep-options = Resimler
settings-page-sleep-picture = Uyku resmi
settings-page-language = Dil
settings-page-translate = Çeviri
settings-page-library-folders = Kitaplık klasörleri
settings-page-home = Ana sayfa
settings-page-home-card = Okumaya devam et
settings-page-covers = Kapaklar
settings-page-progress-bars = İlerleme çubukları
settings-page-top-drawer = Üst çekmece
settings-page-keyboard-layouts = Klavye düzenleri
settings-page-text = Metin
settings-page-page-layout = Sayfa düzeni
settings-page-pages = Sayfalar
settings-page-tap-zones = Dokunma alanları
settings-page-highlights = Vurgular
settings-page-text-files = Metin dosyaları
settings-page-interface = Arayüz
settings-page-interface-font = Arayüz yazı tipi
settings-page-progress-sync = İlerleme eşitlemesi
settings-page-sync-server = Sunucu
settings-page-sync-options = Eşitleme seçenekleri
settings-page-refresh = Tam yenileme
settings-page-catalogs = Kataloglar
settings-page-catalog-one = Katalog
settings-page-catalog-folder = Kitapları şuraya kaydet
settings-page-calibre = Calibre
settings-page-calibre-folder = Kitapları şuraya gönder
settings-page-catalog-preset = Katalog ön ayarı
settings-short-lookup = Sözlükler
settings-short-updates = Güncellemeler
settings-short-about = Hakkında
settings-short-keyboard-layouts = Klavye düzenleri
settings-short-sync-options = Eşitleme seçenekleri
settings-kw-display = ekran, görüntü, yön
settings-kw-library = kitaplar, konum, klasörler
settings-kw-lookup = arama, tanımlar, sözlükler, çeviri
settings-kw-wifi = kablosuz, ağ, aktarım
settings-kw-updates = sürüm, yükseltme, güncellemeler
settings-kw-help = destek, hata, rapor
settings-kw-dark-mode = gece, ters çevir, karanlık
settings-kw-sleep-screen = ekran koruyucu, duvar kağıdı, kapak, uyku
settings-kw-sleep-options = ekran koruyucu, duvar kağıdı, sıra, sığdırma, arka plan, resimler, karıştır, seçili
settings-kw-sleep-picture = ekran koruyucu, duvar kağıdı, resim, fotoğraf, görüntü, seçili, sabit, tek
settings-kw-language = dil, İngilizce, Rusça, arayüz
settings-kw-translate = deepl, google, çeviri
settings-kw-top-drawer = kutucuklar, hızlı ayarlar, çekmece
settings-kw-home = son okunanlar, istatistik, okuma istatistikleri, okumaya başla
settings-kw-home-card = okumaya devam et, kart, yuva, satır, özet, seri
settings-kw-covers = küçük resimler, rozetler, gerdirme, en boy oranı, kenar boşlukları
settings-kw-progress-bars = okuma, yüzde, noktalar
settings-kw-keyboard-layouts = yazma, dil, klavye, düzen
settings-kw-text = yazı tipi, punto, boyut, kalınlık, kalın, satır aralığı, kelime aralığı, kontrast, hizalama, iki yana yaslama, paragraflar, girinti, tire ile bölme, kitap stilleri, css, tipografi
settings-kw-page-layout = kenar boşlukları, çubuklar, üst çubuk, alt çubuk, üstbilgi, altbilgi, ilerleme çizgisi, bölüm işaretleri, durum çubuğu, iki sayfa, yatay
settings-kw-pages = sayfa numaraları, kitap sayfası, yayıncı, gerçek sayfalar, numaralandırma, dipnotlar, sonnotlar, notlar
settings-kw-tap-zones = dokunma, sayfa çevirme, solak, yarımlar, yer imi, sağdan sola, arapça, ibranice
settings-kw-highlights = altı çizili, üstü çizili, vurgular
settings-kw-text-files = txt, düz metin, readme
settings-kw-interface = görünüm, dil, arayüz
settings-kw-interface-font = yazı tipi, arayüz, menüler, inter
settings-kw-progress-sync = eşitleme, bookorbit, koreader, crosspoint, sunucu, kosync, konum
settings-kw-sync-server = eşitleme, bookorbit, koreader, crosspoint, kosync, adres, giriş, parola, ayrıntılar, başlık, üst veri
settings-kw-sync-options = eşitleme, açık, uyanma, aralık, wi-fi, pil, eşleştir
settings-kw-refresh = hayalet görüntü, parlama, yenile, e-ink
settings-kw-catalogs = opds, calibre, kitap indir
settings-kw-catalog-one = opds kataloğu
settings-kw-catalog-folder = indirmeler, kitapların gittiği yer
settings-kw-calibre = calibre, kablosuz cihaz, cihaza gönder, bilgisayar
settings-kw-calibre-folder = calibre, kitapların gittiği yer
settings-kw-catalog-preset = ön ayar, calibre, kavita, komga
settings-kw-about = cihaz, sistem, model, bellek, ram, depolama, cpu, yazılım, çalışma süresi, izleme, sürüm
settings-what-auto-rotate = otomatik döndürme
settings-what-auto-wifi = Otomatik Wi-Fi
settings-what-corner-tap = köşe dokunuşu
settings-what-reading-mark = okuma işareti
settings-what-dark-mode = karanlık mod
settings-what-deepl-key = DeepL API anahtarı
settings-what-drawer-tiles = Üst çekmece kutucukları
settings-what-exit-confirm = çıkış onayı
settings-what-folder-previews = klasör önizlemeleri
settings-what-hanging = asılı noktalama
settings-what-highlight-colour = vurgu rengi
settings-what-highlight-style = vurgu stili
settings-what-home = Ana sayfa
settings-what-home-card = Okumaya devam et kartı
settings-what-interface-font = arayüz yazı tipi
settings-what-keyboard-layouts = klavye düzenleri
settings-what-kindle-store = Kindle Mağazası ayarı
settings-what-koreader = KOReader ilerlemesi
settings-what-language = dil
settings-what-notes-progress = notlar ilerlemenin dışında
settings-what-orientation = yön
settings-what-page-animation = sayfa çevirme animasyonu
settings-what-page-buttons = sayfa düğmeleri
settings-what-double-tap = çift dokunma
settings-what-page-layout = sayfa düzeni
settings-what-page-chars = sayfa başına karakter
settings-what-page-numbers = sayfa numaraları
settings-what-page-refresh = sayfa yenileme
settings-what-screen-refresh = menü yenileme
settings-what-progress-bars = ilerleme çubukları
settings-what-progress-sync = ilerleme eşitlemesi
settings-what-provider = çeviri sağlayıcısı
settings-what-rtl-turns = sağdan sola sayfa çevirme
settings-what-series-numbers = seri numaraları
settings-what-format-tags = biçim etiketleri
settings-what-settings = ayarlar
settings-what-skip-hidden = gizli bölümleri atlama
settings-what-sleep-screen = uyku ekranı
settings-what-store-books = mağaza kitapları
settings-what-stretch-covers = kapakları gerdirme
settings-what-sync-address = eşitleme adresi
settings-what-sync-options = eşitleme seçenekleri
settings-what-sync-password = eşitleme parolası
settings-what-sync-server = eşitleme sunucusu
settings-what-sync-username = eşitleme kullanıcı adı
settings-what-tap-zones = dokunma alanları
settings-what-transfer-code = aktarım kodu
settings-what-text = metin ayarları
settings-what-text-files = metin dosyaları
settings-what-prelayout = arka plan ön düzeni
settings-what-text-shaping = metin şekillendirme
settings-what-font-hinting = yazı tipi ipuçları (hinting)
settings-what-update-checks = güncelleme denetimleri

## Settings: About

about-note-off = Okumalar sayfa açıldığında alınır.
about-note-3s = Her 3 saniyede bir yeniden okur. Okumalar, bunun maliyetini de içerir.
about-interval-3s = 3 sn
about-model = Model
about-firmware = Yazılım
about-uptime = Çalışma süresi
about-ip-address = IP adresi
about-not-connected = Bağlı değil
about-ram-pair = { $avail } / { $total } MB
about-ram-pair-est = { $avail } / { $total } MB (tahmini)
about-ram-free-total = Boş / toplam RAM
about-verso-ram = Verso’nun kullandığı RAM
about-storage-free-total = Boş / toplam depolama
about-system-cpu = Sistem CPU’su
about-verso-cpu = Verso CPU’su
about-load = Yük
about-mib = { $value } MB
about-with-share = { $value } · %{ $percent }
about-uptime-under-min = <1 dk
about-uptime-min = { $minutes } dk
about-uptime-hours-min = { $hours } sa { $minutes } dk
about-uptime-days-hours = { $days } g { $hours } sa
about-storage-gb = { $free } / { $total } GB
about-storage-mb = { $free } / { $total } MB
about-device = Cihaz
about-resources = Kaynaklar
about-auto-refresh = Otomatik yenileme
about-refresh = Yenile
about-refresh-search = Sistem bilgisini yenile
about-kw-device = model, yazılım, sürüm, çalışma süresi, ip, adres, ağ
about-kw-resources = bellek, ram, depolama, cpu, yük
about-kw-interval = canlı, aralık, tik
about-kw-refresh = güncelle, yeniden oku

## Settings: Advanced

advanced-shaping-full = Tam
advanced-shaping-light = Hafif
advanced-shaping-full-note = Ligatürlü HarfBuzz; “fi” ve “Th” gibi ligatürler ve Arapça ya da Hintçe gibi yazılar için tam destek. Bir kitabı yerleştirmesi en yavaş olan seçenek.
advanced-shaping-light-note = Kerninglı HarfBuzz, ama ligatür yok; kitaplar %10–30 daha hızlı yerleşir. Arapça, İbranice ve diğer karmaşık yazılar otomatik olarak Tam’ı kullanır. Varsayılan.
advanced-shaping-freetype-note = En basit şekillendirme. Kitaplar yaklaşık üç kat hızlı yerleşir, ama ligatür yoktur ve aralık ile heceleme daha kaba görünebilir.
advanced-summary-shaping = { $shaping } metin şekillendirme
advanced-summary-hanging = asılı noktalama
advanced-summary-confirm-exit = çıkış onayı
advanced-summary-kindle-store-kept = Kindle Mağazası açık tutuldu
advanced-summary-developer = geliştirici modu
advanced-shaping = Metin şekillendirme
advanced-hanging = Asılı noktalama
advanced-hanging-note = Satır sonundaki noktalama işaretleri kenar boşluğuna sarkar.
advanced-next-book = İkisi de açtığınız bir sonraki kitaptan itibaren geçerli olur.
advanced-prelayout = Arka plan ön düzeni
advanced-prelayout-auto = Otomatik
advanced-prelayout-charging = Yalnızca şarj olurken
advanced-prelayout-note = Kitapları boşta iken hazırlar, böylece daha hızlı açılırlar.
advanced-kw-prelayout = pil, şarj, kitapları hazırla, önbellek, performans
advanced-confirm-exit = Çıkmadan önce onayla
advanced-confirm-exit-note = Verso kapatılmadan önce sorar; SSH çalışıyorsa onu durdurup durdurmayacağını da sorar.
advanced-kindle-store = Kindle Mağazası’nı durdur
advanced-kindle-store-note = Verso çalışırken yaklaşık 10 MB yer açar. Bir sonraki Verso açılışında geçerli olur.
advanced-developer = Geliştirici
advanced-kw-shaping = ligatür, yazılar, yazı tipleri
advanced-kw-hanging = tipografi, kenar boşluğu
advanced-kw-confirm-exit = kapat, çık, ssh
advanced-kw-kindle-store = bellek, ram, amazon, depolanan, hizmetler
advanced-kw-developer = hata ayıklama

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Az parlama
dark-preset-fewer-flashes-note = Karanlık mod hiç parlamaz. Sayfalarda ve resimlerde hayalet görüntü birikir.
dark-preset-balanced = Dengeli
dark-preset-balanced-note = Açık moddaki kadar sık parlar ve resimlerde yalnızca değişen kısımlar. Varsayılan.
dark-preset-less-ghosting = Az hayalet
dark-preset-less-ghosting-note = Her 12 sayfada, bölüm başlarında ve resimlerde parlar. En az hayalet görüntü.
dark-preset-custom = Özel
dark-preset-custom-note = Kendi karışımınız. Bir ön ayara dokunarak ondan başlayın.
dark-use = Karanlık modu kullan
dark-preset = Ön ayar
dark-preset-search = Karanlık mod ön ayarı
dark-full-refresh = Tam yenileme
dark-refresh-as-light = Açık mod
dark-refresh-every-6 = Her 6
dark-refresh-every-12 = Her 12
dark-refresh-every-24 = Her 24
dark-refresh-never = Hiçbir zaman
dark-full-refresh-search = Karanlık modda tam yenileme
dark-chapter-flash = Bölüm başlarında parla
dark-chapter-flash-search = Karanlık modda bölüm başlarında parla
dark-pictures = Resimler ve kapaklar
dark-pictures-no-flash = Parlama yok
dark-pictures-changed = Değişen alan
dark-pictures-full = Tam parlama
dark-pictures-search = Karanlık modda resimler ve kapaklar
dark-kw-use = gece
dark-kw-refresh = hayalet görüntü, parlama
dark-kw-pictures = parlama, görseller
display-auto-rotate-portrait = Dikeyde otomatik döndür
display-auto-rotate-landscape = Yatayda otomatik döndür
display-summary-no-refresh = yenileme yok
display-summary-refresh-every-page = her sayfada tam yenileme
display-summary-refresh-every-pages =
    { $count ->
       *[other] { $count } sayfada bir tam yenileme
    }
display-summary-dark = karanlık mod
display-orientation = Yön
display-auto-rotate-note = Dikey ve Yatay bu biçimi korur ve yalnızca baş aşağı döner.
display-refresh-every-page = Her sayfa
display-full-refresh-note = Hayalet görüntüyü temizler. Bölümler ve resimler her zaman parlar.
refresh-pages = Kitap sayfaları
refresh-pages-search = Kitap sayfalarının tam yenilemesi
refresh-screens = Menüler ve kitaplık
refresh-screens-search = Menü ve kitaplığın tam yenilemesi
refresh-screens-note = Açtığınız ya da kapattığınız her ekranı ve bir listenin her sayfasını sayar. Kitaplık kapakları zaten parlar.
refresh-every-screen = Her ekran
refresh-every-3 = Her 3
refresh-summary-screens =
    { $count ->
       *[other] her { $count } ekranda bir menü
    }
display-page-animation = Sayfa çevirme animasyonu
display-page-animation-note = Sayfa çevrilirken üzerinden kayan bir geçiş.
display-hinting = Yazı tipinin kendi ipuçları
display-hinting-note = Harfleri, yazı tipi tasarımcısının eklediği ipuçlarıyla çizer.
display-kw-hinting = keskin, net, piksel, ızgara, glif
display-kw-orientation = döndür, yatay, dikey
display-kw-auto-rotate = sensör, yön, dikey, yatay, kilitle
display-kw-flash = hayalet görüntü, parlama
display-kw-animation = animasyon, kaydırma, sayfa çevirme
interface-font-not-found = { $font } bulunamadı, Inter kullanılıyor
interface-page-sub = Yazı tipi, karanlık mod, üst çekmece, klavye düzenleri ve dil
interface-kw-keyboard = dil, yazma, rusça, danca
keyboard-kw-layout = klavye, düzen, dil
keyboard-layouts-note = Birden fazla düzen açıkken klavyedeki küre tuşu bunlar arasında geçiş yapar.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Wi-Fi’yi açın ya da kapatın
drawer-tile-bluetooth-note = Bluetooth’u açın ya da kapatın
drawer-tile-ssh-note = Wi-Fi üzerinden geliştirici erişimi
drawer-tile-dark-note = Karanlık modu açın ya da kapatın
drawer-tile-orientation-note = Ekranı döndürün
drawer-tile-refresh-note = Hayalet görüntüyü temizleyin
drawer-tile-transfer-note = Tarayıcıdan kitaplar ve dosyalar
drawer-tile-calibre-note = Bilgisayarınızdaki calibre’dan kitaplar
drawer-tile-settings-note = Tüm seçenekler
drawer-tile-sleep-note = Güç düğmesi gibi
drawer-tile-exit-note = { $device } ana ekranına dön
drawer-tile-report-note = Bir sorun raporu kaydedin
drawer-tile-page-animation-note = Animasyonu açın ya da kapatın
drawer-tile-swap-buttons-note = Her düğme ters yönde çalışır
drawer-tile-sync-note = Okuma konumunuzu şimdi eşitleyin
drawer-tile-screenshot-note =
    { $count ->
       *[other] { $count } saniye sonra yakalamak için dokunun
    }
drawer-tile-about-note = Cihaz, bellek, depolama ve CPU
drawer-tiles-count =
    { $count ->
       *[other] { $count } kutucuk
    }
drawer-shown-count = { $shown } / { $max }
drawer-shown = Gösterilen
drawer-more-tiles = Daha fazla kutucuk
drawer-always-last = Her zaman sonda
drawer-full = En fazla 12 kutucuk. Önce birini kapatın.
help-create-report = Sorun raporu oluştur
help-creating-report = Rapor oluşturuluyor…
help-open-guide = Kullanım kılavuzu
help-open-guide-note = Bu sürüm için Verso’nun kılavuzu: kurulum, okuma, kitaplık, sözlükler ve ayarlar. Kılavuz İngilizcedir.
help-kw-guide = kılavuz, el kitabı, talimatlar
help-run-setup = Kurulumu yeniden çalıştır
help-run-setup-note = İlk kurulum sayfaları yeniden açılır: kitaplık klasörleri, sayfa çevirme, sayfa düzeniniz ve KOReader.
help-create-report-note = Hata raporu için sürümü, ayarları ve son günlüğü içeren bir metin dosyası. Kitap adları dışarıda bırakılır.
help-kw-setup = ilk kurulum, hoş geldiniz
help-kw-report = hata, günlük, geri bildirim, destek
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Yığın
library-preview-latest = Son
library-preview-icon = Simge
library-preview-covers-note = Bir ızgarada dört kapak, en son okunan önce.
library-preview-stack-note = Üst üste üç kapak, en son okunan en önde.
library-preview-latest-note = En son okunan kitabın kapağı.
library-preview-icon-note = Klasör simgesi ve kitap sayısı.
library-folders-note = Verso, burada açık olan klasörlerdeki ve alt klasörlerindeki EPUB, PDF, FB2, çizgi roman, Markdown ve metin kitaplarını gösterir. Birini kapatmak, kitaplarını ve okuma ilerlemesini { $device } cihazında tutar.
library-folders-count =
    { $count ->
       *[other] { $count } klasör
    }
library-store-books = Mağaza kitapları
library-store-books-folder = Mağaza kitapları
library-store-books-note =
    { $count ->
       *[other] { $count } DRM korumalı kitap gizli.
    }
library-covers-grids = Kapak ızgaraları
library-covers-stacked = Üst üste kapaklar
library-covers-latest = Son kapaklar
library-covers-icons = Klasör simgeleri
library-summary-grids = kapak ızgaraları
library-summary-stacked = üst üste kapaklar
library-summary-latest = son kapaklar
library-summary-icons = klasör simgeleri
library-covers-stretched = gerdirilmiş
library-covers-series = seri numaraları
library-covers-formats = biçimler
library-koreader-import = KOReader içe aktarma
library-kw-folders = kitaplar, konum, klasör ekle
library-kw-text-files = txt, düz metin
library-kw-store-books = kobo, kepub, drm, korumalı, gizli
library-kw-home = son okunanlar, istatistik, okuma istatistikleri
library-kw-covers = küçük resimler, rozetler, gerdirme, en boy oranı, kenar boşlukları
library-kw-koreader = ilerleme, konumlar, koreader
library-kw-calibre = calibre, kablosuz cihaz, cihaza gönder
library-reset-stats = Okuma istatistiklerini sıfırla
library-reset-stats-note = Her kitabın okuma süresini, sayfalarını ve oturumlarını siler. Bitirme tarihleri kalır.
library-reset-stats-title = Tüm okuma istatistikleri sıfırlansın mı?
library-reset-stats-message = Her kitabın okuma süresi, sayfaları ve oturumları; serileriniz ve takviminizle birlikte silinecek. Bitirme tarihleriniz ve günlük hedefiniz kalır. Bu geri alınamaz.
library-kw-reset-stats = istatistik, okuma süresi, seriler, temizle, sil, baştan başla
catalog-none = Yok
catalog-count-one = 1 katalog
catalog-count =
    { $count ->
       *[other] { $count } katalog
    }
catalog-add = Katalog ekle
catalog-empty-note = Bu cihazda, Wi-Fi üzerinden kitap indirmek için bir katalog ekleyin.
catalog-save-to = Kitapları şuraya kaydet
catalog-folder-default = En çok kitap olan klasör
catalog-folder-default-row = En çok kitabı olan klasör
catalog-folder-auto = Yerleşik varsayılan
catalog-preset = Ön ayar
catalog-preset-other = Diğer
catalog-name = Ad
catalog-address = Adres
catalog-username = Kullanıcı adı
catalog-password = Parola
catalog-login = Giriş
catalog-test-connection = Bağlantıyı sına
catalog-test-idle = Adresi ve girişi, kitap indirmeden denetler.
catalog-testing = Bağlantı sınanıyor…
catalog-test-ok = Bağlandı: adres ve giriş çalışıyor.
catalog-test-error = { $error }.
catalog-test-login = Kullanıcı adı ya da parola yanlış
catalog-test-forbidden = Sunucu bu kataloğu reddetti
catalog-test-not-a-catalog = Bu adres bir OPDS kataloğu değil
catalog-test-unreachable = Bu adresteki sunucuya ulaşılamadı.
catalog-connected-toast = Bağlandı: adres ve giriş çalışıyor.
catalog-enter-password = Bir parola girin
catalog-not-set = Ayarlanmadı
catalog-remove = Kaldır
catalog-remove-title = Katalog kaldırılsın mı?
catalog-remove-message = “{ $name }” kaldırılsın mı? İndirilen kitaplar kitaplıkta kalır. Bu geri alınamaz.
catalog-removed-elsewhere = Bu katalog başka yerden kaldırıldı.
catalog-save-failed = Katalog kaydedilemedi
catalog-http-warning = Bu katalog şifrelenmemiş: giriş bilginiz ağda okunabilir.
catalog-kw-open = opds, calibre, çevrimiçi kitaplar, kitap indir
catalog-kw-add = yeni katalog, opds
catalog-kw-save-to = indirmeler klasörü, kitapların gittiği yer
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = katalog adı
catalog-kw-address = opds url, sunucu adresi
catalog-kw-login = kullanıcı adı, parola
catalog-kw-test = bağlantıyı denetle
catalog-kw-remove = kataloğu sil
catalog-kw-folder = indirmeler klasörü
catalog-kw-folder-default = otomatik klasör
settings-what-catalog-folder = indirilen kitapların gittiği yer
settings-what-calibre-address = calibre adresi
settings-what-calibre-password = calibre parolası
settings-what-calibre-folder = calibre’ın kitapları gönderdiği yer
catalog-prev = Önceki
catalog-next = Sonraki
catalog-loading = Yükleniyor…
catalog-truncated = İlk { $limit } kayıt gösteriliyor; liste sunucuda devam ediyor
catalog-search-failed = Bu katalogda arama yapılamadı
catalog-search-placeholder = Bu katalogda ara
catalog-download = İndir
catalog-download-format = { $format } indir
catalog-sample = Örnek
catalog-not-available = Verso’da kullanılamıyor
catalog-in-library = Kitaplıkta
catalog-book-gone = Bu kitap artık kitaplıkta değil
catalog-state-waiting = Bekleniyor
catalog-state-preparing = Hazırlanıyor…
catalog-state-downloading = İndiriliyor %{ $percent }
catalog-state-finishing = Tamamlanıyor…
catalog-state-downloaded = İndirildi
catalog-sheet-error = { $error }
catalog-err-login = Kullanıcı adı ya da parola yanlış
catalog-err-wifi-off = Bu kitabı indirmek için Wi-Fi’yi açın
catalog-err-not-connected = Wi-Fi’ye bağlanılıyor…
catalog-err-no-connection = Wi-Fi’ye bağlanılamadı
catalog-err-unreachable = Kataloğa ulaşılamadı
catalog-err-timeout = Katalog yanıt vermek için çok uzun sürdü
catalog-err-busy = Katalog meşgul. Daha sonra yeniden deneyin
catalog-err-status = Sunucu { $code } yanıtı verdi
catalog-err-forbidden = Sunucu bu indirmeyi reddetti
catalog-err-not-found = Bu kitap artık katalogda yok
catalog-err-too-large = Bu kitap indirilemeyecek kadar büyük
catalog-err-space = { $device } cihazında yer yetersiz
catalog-err-unreadable = İndirilen kitap okunamadı
catalog-err-live-edited = Canlı veriler değişti. Yeniden indirmeyi deneyin
catalog-err-unsupported = Verso bu biçimi okuyamaz
catalog-err-unknown-catalog = Bu katalog artık kayıtlı değil
catalog-err-disk = Kitap kaydedilemedi
catalog-web-invalid = Adı, adresi ve girişi denetleyip yeniden deneyin.
catalog-web-not-found = Bu katalog artık kayıtlı değil
catalog-web-save-failed = Katalog kaydedilemedi.
home-recent-books-summary = son kitaplar
home-reading-stats-summary = okuma istatistikleri
home-continue-only = Yalnızca okumaya devam et
home-card-hint = Neyin gösterileceğini seçmek için bir yere dokunun. Bazı ayrıntılar, kitap bir kez açıldıktan sonra görünür.
home-item-series = Seri
home-item-synopsis = Özet
home-card-sample-title = Denizde Bir Yaz
home-card-sample-author = Ada Lovelace
home-card-sample-series = Deniz Üçlemesi
home-card-sample-chapter = Kışın Liman
home-card-sample-synopsis = Suyun kenarında geçen sessiz bir yaz hikâyesi ve her yıl oraya geri dönen insanlar.
home-recent-books = Son kitaplar
home-recent-books-note = Son açılan kitapları gösterir; hiçbir kitap okunmuyorsa açılmamış kitapları.
home-reading-stats = Okuma istatistikleri
home-reading-stats-note = Ana sayfanın altındaki Okuma istatistikleri kartını gösterir. Okuma süresi yine de kaydedilir.
home-kw-recent = okumaya başla, raf, kapaklar
home-kw-stats = istatistik, süre, seri, kart
covers-folder-previews = Klasör önizlemeleri
covers-stretch = Kapakları doldurmak için gerdir
covers-stretch-note = Kapak çerçevesini kenar boşluğu bırakmadan doldurur.
covers-series-badges = Kapaklardaki seri numaraları
covers-series-badges-note = Her kitabın seri üst verisinden alınır.
covers-kw-previews = küçük resimler
covers-kw-stretch = en boy oranı, kenar boşlukları, kenarlıklar, sığdırma
covers-kw-series = rozetler
covers-format-tags = Kitaplardaki biçimler
covers-format-tags-note = PDF, CBZ, FB2 ve diğer biçimleri kapaklarda ve Listede gösterir. En yaygını olan EPUB gösterilmez.
covers-kw-formats = pdf, epub, cbz, fb2, dosya türü, uzantı, rozetler
progress-style-solid = Düz
progress-style-dotted = Noktalı
progress-by-length = uzunluğa göre
progress-style = Stil
progress-style-search = İlerleme çubuğu stili
progress-length = Çubuk uzunluğu kitap uzunluğunu izler
progress-length-note = Daha uzun kitapların çubukları daha uzun olur.
progress-kw-style = okuma, yüzde, noktalar
progress-kw-length = boyut, sayfalar
folders-add = Klasör ekle
lookup-dictionaries = Sözlükler
lookup-page-sub = Sözlükler, Sözlük indir ve Çeviri
lookup-dictionaries-sub = StarDict kümeleri, sıralama ve klasörler
lookup-get-dictionaries = Sözlük indir
lookup-get-dictionaries-sub = İndirilebilir ücretsiz sözlükler
lookup-kw-dictionaries = stardict, arama, tanımlar, kelimeler, diller, metin boyutu, yazı boyutu
lookup-kw-get-dictionaries = indir, kur, wiktionary, eş anlamlılar sözlüğü
text-files-any-size = Her boyut
text-files-over-kb = { $kb } KB üzeri
text-files-min-heading = En küçük boyut (KB)
text-files-min-placeholder = KB cinsinden boyut
text-files-range-error = 0 ile 100.000 arasında bir değer girin
text-files-show = Metin dosyalarını göster
text-files-kb = { $kb } KB
text-files-min-size = En küçük boyut
text-files-note = Verso, en az bu boyutta olan .txt dosyalarını listeler. README, LICENSE ve benzeri adlı dosyalar her zaman gizlenir. 0 her boyutu gösterir.
text-files-kw-show = txt, düz metin
text-files-kw-min = txt, kb, küçük, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Üst ve alt çubuklar
page-layout-top = Üst çubuk
page-layout-bottom = Alt çubuk
page-layout-progress-only = Yalnızca ilerleme çizgisi
page-layout-none = Çubuk yok
zones-standard = Standart
zones-left-handed = Solak
zones-halves = Yarılar
zones-standard-note = Sol tarafa dokunarak geri, geri kalan her yere dokunarak ileri gidin.
zones-left-handed-note = Sağ tarafa dokunarak geri, geri kalan her yere dokunarak ileri gidin.
zones-halves-note = Sol yarıya dokunarak geri, sağ yarıya dokunarak ileri gidin.
zones-swipe-tail = Sola ya da sağa kaydırmak da sayfayı çevirir. Okuyucu menüsü için ortaya dokunun.
zones-rtl-turned-off = Sağdan sola sayfa çevirme kapalı
zones-summary-corner = köşe dokunuşuyla yer imi kapalı
zones-summary-mark = okuma işareti kapalı
zones-label = Dokunma alanları
zones-corner = Yer imi eklemek için sağ üst köşeye dokunun
zones-reading-mark = Bir satırı işaretlemek için bir kenar boşluğuna uzun basın
zones-rtl = Sağdan sola kitaplarda sayfa çevirmeyi ters çevir
zones-rtl-note = Arapça, İbranice ve diğer sağdan sola yazılan kitaplarda dokunma, kaydırma, sayfa animasyonu, ilerleme çubuğu ve menü kaydırıcısı sağdan sola çalışır.
zones-kw-label = dokunma, sayfa çevirme, solak
zones-kw-corner = yer imini kaldır
zones-kw-reading-mark = okuma işareti, nokta, nerede durduğum
zones-kw-rtl = rtl, arapça, ibranice, sağdan sola, yön
tap-zone-back = Geri
tap-zone-next = İleri
tap-zone-menu = Menü
pages-screen = Ekran sayfaları
pages-book = Kitap sayfaları
pages-summary-notes-out = notlar ilerlemenin dışında
pages-summary-notes-skipped = notlar atlandı
pages-numbers = Sayfa numaraları
pages-numbers-note = İçindekiler’de, Okuyucu menüsünde ve vurgu ile arama sonuçlarının listelerinde kullanılır. Kitapta varsa kitap sayfaları yayıncının sayfalarıdır.
pages-hide-notes = Notları ilerlemenin dışında bırak
pages-hide-notes-note = Notları işaretlenmiş kitaplar için; İçindekiler bunu tek bir kitap için ayarlar.
pages-skip-hidden = Sayfa çevirirken gizli bölümleri atla
pages-skip-hidden-note = Ana metinden yapılan çevirmeler, ilerlemenin dışında bırakılan notların üzerinden atlar.
pages-chars = Sayfa başına karakter
pages-chars-note = Yayıncı sayfa numarası olmayan bir kitapta, oluşturulan her sayfayı kaç karakterin oluşturduğunu belirler.
pages-kw-chars = oluşturulan, karakterler, kitap sayfası, kararlı sayfalar
pages-kw-numbers = kitap sayfası, yayıncı, gerçek sayfalar, numaralandırma
pages-kw-hide-notes = dipnotlar, sonnotlar, gizli, doğrusal olmayan, yüzde
pages-kw-skip-hidden = dipnotlar, sonnotlar, notlar, doğrusal olmayan, sayfa çevirme
reading-summary-zones = { $zone } dokunma alanları
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = KOReader denetimi
reading-summary-sync = ilerleme eşitlemesi
reading-swap-buttons = Sayfa düğmelerini değiştir
reading-swap-buttons-note = Her düğme ters yönde çalışır.
reading-double-tap = Sayfa çevirmek için çift dokunun
reading-double-tap-note = Cihazın arkasına ya da kenarına çift dokunarak sonraki sayfaya geçin.
reading-koreader = KOReader ilerlemesini denetle
reading-koreader-note = Bir kitabı açtığınızda KOReader’daki daha yeni konumu sunar.
reading-kw-sync = bookorbit, sunucu, konum
reading-kw-swap = ters, tuşlar
reading-kw-double-tap = dokunma, geri, çerçeve, hareket, sonraki sayfa
reading-kw-koreader = eşitleme, konum, koreader
highlights-style = Stil
highlights-colour = Renk
highlights-note-colour = Vurgu, yeni vurguları bu stil ve renkle kaydeder. Bir vurgunun ayrıntılarında stil ya da renk seçerek ya da Vurgu’ya uzun basarak buradaki ayarı da değiştirirsiniz.
highlights-note-mono = Vurgu, yeni vurguları bu stilde kaydeder. Bir vurgunun ayrıntılarında stil seçerek ya da Vurgu’ya uzun basarak buradaki ayarı da değiştirirsiniz.
highlights-kw-style = altı çizili, üstü çizili
highlights-kw-colour = renk
text-summary = { $font } · { $size } pt
text-applies-all-books = Tüm kitaplarda geçerli
text-sample-1 = Deniz erken ışığın altında düz ve solgun uzanıyordu; liman duvarının üstünde tek sıra halinde martılar yavaşça dönüyordu.
text-sample-2 = Mektubu iki kez katlayıp sayfaların arasına koydu ve sis dağılmadan uçurum yolunda yürümeye başladı.

## Settings: Sleep Screen

sleep-show-book-cover = Kitap kapağı
sleep-show-pictures = Resimler
sleep-show-cover-while-reading = Okurken kapak
sleep-order-shuffle = Karışık
sleep-order-in-order = Sırayla
sleep-order-selected = Seçili
sleep-fit-fill = Doldur
sleep-fit-fit = Sığdır
sleep-bg-transparent = Saydam
sleep-bg-white = Beyaz
sleep-bg-black = Siyah
sleep-cover-note = Okuduğunuz ya da en son okuduğunuz kitabın kapağı. Kendi resimleriniz için Resimler’i seçin.
sleep-summary-cover-fill = kapak dolu
sleep-summary-cover-on-white = arkada beyaz
sleep-folder-note = PNG ya da JPEG resimlerini USB ile ya da Wi-Fi aktarımı → Dosyalar → Uyku resimleri yoluyla verso/sleep klasörüne koyun.
sleep-subfolders-note = verso/sleep klasörünün alt klasörlerindeki resimler kullanılmaz.
sleep-show = Göster
sleep-show-search = Uyku ekranında gösterilenler
sleep-cover-fill = Ekranı kapakla doldur
sleep-cover-fill-search = Uyku kapağı ekranı doldursun
sleep-cover-background = Kapak arka planı
sleep-cover-background-search = Uyku kapağı arka planı
sleep-order = Sıra
sleep-order-search = Uyku resmi sırası
sleep-picture = Resim
sleep-none = Yok
# $folder is sleep-folder-note.
sleep-picture-empty = Henüz hazır resim yok. { $folder }
sleep-fit = Sığdırma
sleep-fit-search = Uyku resmi sığdırma
sleep-background = Arka plan
sleep-background-search = Uyku resmi arka planı
sleep-background-note = Resimlerin saydam kısımlarında ve Sığdır’ın kenar çubuklarında görünür. Saydam, bıraktığınız ekranı gösterir.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] Hazır resim yok: bunun yerine kitap kapağı gösterilir
       *[other] { $ready } resim hazır
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] Hazır resim yok: bunun yerine kitap kapağı gösterilir
       *[other] { $ready } resim hazır
    }, { $skipped } atlandı. { $folder }
sleep-kw-show = ekran koruyucu, duvar kağıdı, kapak, resimler
sleep-kw-cover-fill = ekran koruyucu, kırp, yakınlaştır, ölçek, çubuklar, sığdır
sleep-kw-cover-background = ekran koruyucu, beyaz, siyah, çubuklar
sleep-kw-order = ekran koruyucu, karıştır, rastgele, tek, sabit, bir
sleep-kw-fit = ekran koruyucu, kırp, ölçek
sleep-kw-background = ekran koruyucu, saydam, kaplama, beyaz, siyah

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (anahtar yok)
translate-note-google = Google Çeviri, kurulum gerekmeden hazır çalışır.
translate-note-google-with-key = Google Çeviri etkin. Kayıtlı DeepL { $tier } anahtarınız, geri dönerseniz saklanır.
translate-note-deepl-with-key = Kayıtlı DeepL { $tier } API anahtarınız kullanılıyor. DeepL’in desteklemediği diller Google Çeviri’ye döner.
translate-note-deepl-no-key = Kayıtlı bir DeepL API anahtarı yok. Bir tane ekleyene kadar Google Çeviri kullanılıyor. Wi-Fi aktarımı → Çeviri bölümünden yapıştırın.
translate-enter-key = DeepL API anahtarını girin
translate-deepl-key = DeepL API anahtarı
translate-type-key = Anahtarı yazın
translate-key-saved = DeepL API anahtarı kaydedildi
translate-enter-api-key = Bir API anahtarı girin
translate-provider = Sağlayıcı
translate-provider-search = Çeviri sağlayıcısı
translate-remove-key = Anahtarı kaldır
translate-remove-key-search = DeepL anahtarını kaldır
translate-wifi-transfer = Wi-Fi aktarımı
translate-key-removed = DeepL API anahtarı kaldırıldı
translate-kw-provider = deepl, google
translate-kw-key = belirteç
translate-kw-transfer = yapıştır, anahtar
updates-summary-available = Verso { $version } kullanılabilir
updates-summary-auto = kendiliğinden denetler
updates-summary-manual = siz istediğinizde denetler
updates-button = Güncelle
updates-card-download = { $size } indirme
updates-card-download-skipped = { $size } indirme · Atlandı
updates-card-download-checked = { $size } indirme · Denetlendi: { $when }
updates-card-from-file = { $device } cihazınızdaki bir dosyadan kurulmaya hazır
updates-card-from-file-blocked = { $device } cihazınızda, daha fazla dosya bekleniyor
updates-refused-older = { $name } eski bir Verso için.
updates-refused-not-release = { $name }, 0.6.0 ya da daha yeni bir Verso sürüm zip’i değil.
updates-refused-needs-newer = { $name } daha yeni bir Verso gerektiriyor.
updates-refused-not-signed = { $name } Verso tarafından imzalanmadığı için yok sayıldı.
updates-refused-damaged = { $name } bozuk.
updates-dev-on = Geliştirici modu açık
updates-dev-off = Geliştirici modu kapalı
updates-dev-off-restart = Geliştirici modu kapalı. Uyumasına izin vermek için { $device } cihazını yeniden başlatın.
updates-install-search = Güncellemeyi kur
updates-version = Sürüm
updates-check = Güncellemeleri denetle
updates-whats-new = Yenilikler
updates-auto-off = Kapalı. Verso yalnızca siz istediğinizde denetler.
updates-auto-dev = Geliştirme kurulumlarında kapalı.
updates-auto-every = Her { $hours } saatte bir; Wi-Fi açıkken başlangıçta ya da uyanınca.
updates-auto-check = Güncellemeleri otomatik denetle
updates-auto-check-search = Güncellemeleri otomatik denetle
updates-go-back = { $version } sürümüne dön
updates-downloads = İndirilenler
updates-installed-version = Kurulu: Verso { $version }
updates-kw-version = hakkında, derleme
updates-kw-check = yükseltme, yeni sürüm
updates-kw-whats-new = sürüm notları, değişiklikler
updates-kw-go-back = sürüm düşürme, geri alma, önceki sürüm
wifi-summary-on = açık
wifi-summary-off = kapalı
wifi-summary-auto = otomatik
wifi-note-turning-on = Açılıyor…
wifi-note-turning-off = Kapanıyor…
wifi-note-checking = Wi-Fi denetleniyor…
wifi-note-manual-until-sleep = { $device } uyuyana kadar açık, sonra Otomatik.
wifi-note-auto-on = Otomatik. Bir şey ihtiyaç duyduğu sürece açık.
wifi-note-auto-off = Otomatik. Bir şey ihtiyaç duyana kadar kapalı.
wifi-note-on-ssh = Açık. Wi-Fi’yi kapatmak SSH’yi de durdurur.
wifi-note-on-saved = Açık. { $device } ayarlarında kayıtlı ağları kullanır.
wifi-note-off = Kapalı. Kayıtlı bir Wi-Fi ağını kullanmak için açın.
wifi-note-unknown = Wi-Fi durumu okunamadı. Yeniden denemek için Ayarlar’ı yeniden açın.
wifi-auto-note-90s = Bir şey ihtiyaç duyduğunda Wi-Fi’yi açar, 90 saniye sonra kapatır.
wifi-auto-note-later = Bir sonraki Verso açılışınızda başlar.
wifi-auto-label = Otomatik Wi-Fi
wifi-transfer = Wi-Fi aktarımı
wifi-transfer-code-label = Kod iste
wifi-transfer-code-note = Kapalıyken aynı Wi-Fi’deki herkes Wi-Fi aktarımını açabilir. Yalnızca güvendiğiniz bir ağda kapatın.
wifi-section-developers = Geliştiriciler için
wifi-ssh-label = SSH sunucusu
wifi-kw-wifi = kablosuz, ağ, internet
wifi-kw-auto = kablosuz, ağ
wifi-kw-transfer = yükleme, gönderme, bilgisayar, tarayıcı
wifi-kw-code = kod, pin, parola, eşleştirme, oturum açma
wifi-kw-ssh = terminal, uzak, geliştiriciler
ssh-note-starting = Başlatılıyor…
ssh-note-stopping = Durduruluyor…
ssh-note-port-keys = Bağlantı noktası { $port }, yalnızca anahtarla giriş
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    ya da root@{ $ip }. Verso kapandıktan sonra da çalışmaya devam eder. Pilden tasarruf için kapatın.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Verso kapandıktan sonra da çalışmaya devam eder. Pilden tasarruf için kapatın.
ssh-note-waiting-wifi = Açık. Wi-Fi’nin bağlanması bekleniyor…
ssh-note-no-wifi-connection = Açık, ama Wi-Fi bağlanmadı. { $device } ayarlarında ağı denetleyin.
ssh-note-no-network = Açık, ama ağ yok. Bağlanmak için Wi-Fi’yi açın.
sync-dir-auto = Otomatik
sync-dir-manual = Elle
sync-preset-other = Diğer
sync-summary-check-only = { $server } · yalnızca denetle
sync-summary-send-only = { $server } · yalnızca gönder
sync-summary-manual = { $server } · Elle
sync-ago-just-now = az önce
sync-ago-minutes =
    { $count ->
       *[other] { $count } dk önce
    }
sync-ago-hours =
    { $count ->
       *[other] { $count } saat önce
    }
sync-ago-earlier = daha önce
sync-note-wrong-login = Kullanıcı adı ya da parola yanlış. Kullanıcı girişini değiştirene kadar otomatik eşitleme beklenir.
sync-note-synced = { $when } eşitlendi.
sync-note-unreachable = Sunucuya ulaşılamadı. { $when } denendi.
sync-note-error = { $error }. { $when } denendi.
sync-note-idle = Henüz gönderilmemiş konumları gönderir ve açık kitabı denetler.
sync-now = Şimdi eşitle
sync-label = Eşitle
sync-search = İlerleme eşitlemesi
sync-off-note = BookOrbit ya da KOReader eşitleme sunucusu üzerinden; bir telefonda, web okuyucuda ya da başka bir e-okuyucuda kaldığınız yerden devam edin.
sync-check-server = Sunucuyu denetle
sync-send-position = Konumumu gönder
sync-options-row = Seçenekler
sync-kw-sync = eşitleme, konum, bookorbit, koreader, crosspoint, readest, sunucu
sync-kw-check = eşitleme, otomatik, elle, çek
sync-kw-send = eşitleme, otomatik, elle, it
sync-kw-actions = denetle, gönder
sync-http-warning = Bu sunucu şifrelenmemiş: giriş bilginiz ve konumlar ağda okunabilir.
sync-http-warning-highlights = Bu sunucu şifrelenmemiş: giriş bilginiz, konumlar ve vurgular ağda okunabilir.
sync-koreader-note = KOReader’ın herkese açık sunucusu. Önce KOReader’da hesap oluşturun.
sync-crosspoint-library-note = Önce CrossPoint Sync uygulamasında ya da web sitesinde bir hesap oluşturun. Uygulama, varsayılan olarak başlığı ya da dosya adı olmayan kitapları gizler.
sync-server-login-missing = { $server } · giriş ayarlanmadı
sync-username = Kullanıcı adı
sync-password = Parola
sync-test-connection = Bağlantıyı sına
sync-server-address-heading = Sunucu adresi
sync-enter-password = Bir parola girin
sync-server-search = Eşitleme sunucusu
sync-not-set = Ayarlanmadı
sync-address = Adres
sync-address-search = Eşitleme sunucusu adresi
sync-login = Kullanıcı adı ve parola
sync-testing = Bağlantı sınanıyor…
sync-test-ok = Bağlandı: adres ve giriş çalışıyor.
sync-test-unreachable = Sunucuya ulaşılamadı.
sync-test-error = { $error }.
sync-test-bookorbit-login = Kullanıcı adı ya da parola yanlış. BookOrbit’teki Ayarlar → KOReader bölümündeki girişi kullanın, BookOrbit oturum açma bilginizi değil.
sync-test-idle = Eşitlemeden adresi ve girişi denetler.
sync-connected-toast = Bağlandı
sync-server-kw-preset = bookorbit, koreader, crosspoint, readest, kosync
sync-server-kw-address = sunucu, url
sync-server-kw-login = giriş, hesap, kullanıcı adı, oturum aç, oturumu kapat
sync-server-kw-test = denetle, giriş
sync-readest-note = Yalnızca EPUB okuma konumları. Readest, kitap bir sonraki açıldığında bunları uygular.
sync-readest-sign-in = Readest ile oturum açın
sync-readest-sign-in-again = Yeniden oturum açın
sync-readest-account = { $username } olarak oturum açıldı
sync-readest-test-idle = Eşitlemeden oturum açmayı denetler.
sync-readest-getting-code = Kod alınıyor…
# { $link } is a short web address, such as web.readest.com/link. The code is shown below in large letters.
sync-readest-open = QR kodunu tarayın ya da { $link } adresini açıp bu kodu girin:
sync-readest-waiting = Onay bekleniyor…
sync-readest-sign-out = Oturumu kapat
sync-readest-signing-out = Oturum kapatılıyor…
sync-readest-sign-out-anyway = Yine de oturumu kapat
sync-readest-signed-out = Readest, bu { $device } cihazının oturumunu kapattı
sync-readest-note-signed-out = Readest, bu { $device } cihazının oturumunu kapattı. Otomatik eşitleme, yeniden oturum açana kadar beklenir.
sync-readest-err-expired = Oturum açma kodunun süresi doldu
sync-readest-err-refused = Readest oturum açmayı reddetti
sync-readest-err-network = Readest’e ulaşılamadı: { $error }
sync-readest-err-status = Readest { $code } yanıtı verdi
sync-readest-err-unreadable = Readest’in yanıtı okunamadı
sync-readest-err-storage = Readest girişi kaydedilemedi
sync-readest-err-key-id = Kayıtlı Readest anahtar kimliği geçersiz
sync-send-details = Kitap ayrıntılarını gönder
sync-send-details-note = Her kitabın başlığını, yazarını, dilini ve dosya adını konumuyla birlikte gönderir; böylece sunucu onu adlandırabilir.
sync-server-kw-details = eşitleme, üst veri, başlık, yazar, dosya adı
sync-send-highlights = Vurguları gönder
sync-send-highlights-note = Vurgularınızı ve notlarınızı sunucuya gönderir. Sunucudan hiçbir şey geri gelmez; sunucu bunları oraya bağlı hizmetlere iletebilir.
sync-send-highlights-readest-note = Notlar, renkler ve düzenlemeler aktarılmaz.
sync-send-highlights-unsupported = Sunucu vurguları kabul etmez.
sync-server-kw-highlights = eşitleme, vurgular, notlar, alıntılar
sync-opt-minutes =
    { $count ->
       *[other] { $count } dk
    }
sync-opt-never = Asla
sync-opt-always = Daima
sync-opt-open-only = yalnızca açılışta
sync-opt-wake-only = yalnızca uyanınca
sync-opt-checks-off = denetimler kapalı
sync-opt-no-reading-send = okurken gönderme yok
sync-opt-every-min =
    { $count ->
       *[other] her { $count } dk
    }
sync-opt-wifi-never = Wi-Fi hiçbir zaman
sync-opt-wifi-always = Wi-Fi her zaman
sync-opt-default = Varsayılan
sync-opt-check-open = Bir kitap açıldığında denetle
sync-opt-check-wake = { $device } uyandığında denetle
sync-opt-check-manual-note = Yalnızca Sunucuyu denetle Otomatik iken kullanılır.
sync-opt-both-checks-off-note = İkisi de kapalıyken denetleme Elle gibi çalışır (yalnızca Şimdi eşitle denetler).
sync-opt-send-reading = Okurken gönder
sync-opt-send-every-note = Bu süreden sonra sayfa çevrildiğinde gönderir. Kapatınca ve uyuyunca her zaman gönderir.
sync-opt-send-manual-note = Yalnızca Konumumu gönder Otomatik iken kullanılır.
sync-opt-turn-wifi = Eşitlemek için Wi-Fi’yi açın
sync-opt-wifi-auto-note = Bir kitabı açarken, uyandırırken ya da kapatırken; bu pil seviyesinde ya da şarj olurken. Şimdi eşitle her zaman Wi-Fi’yi açar.
sync-opt-wifi-manual-note = Yalnızca Otomatik Wi-Fi ile kullanılır (Ayarlar → Wi-Fi ve aktarım).
sync-opt-kw-check-open = eşitleme, denetle, aç, kitap
sync-opt-kw-check-wake = eşitleme, denetle, uyandır, uyku
sync-opt-kw-send-every = eşitleme, gönder, aralık, okuma, dakika
sync-opt-kw-wifi = eşitleme, kablosuz, pil
sync-opt-match = Kitapları şuna göre eşleştir
sync-opt-match-contents = Dosya içeriği
sync-opt-match-filename = Dosya adı
sync-opt-match-note = Diğer cihazlarınızdakiyle aynı seçeneği kullanın.
sync-opt-by-filename = dosya adına göre
sync-opt-kw-match = eşitleme, eşleştir, belge, ikili, dosya adı, calibre

## Dictionaries & Lookup (#19)

dicts-warn-folder-settings = Sözlük klasörü ayarları okunamadı, bu yüzden yalnızca Verso’nun klasörü taranıyor. { $error }
dicts-warn-folder-absent = { $folder } kullanılamıyor.
dicts-warn-folder-limit = { $folder } çok fazla dosya içeriyor; bazı sözlükler eksik olabilir.
dicts-warn-sets-not-added = Yeni sözlükler kümelere eklenemedi. { $error }
dicts-warn-prefs-unreadable = Sözlük tercihleri okunamadı, bu yüzden her sözlük açık ve bulunduğu sırada. Bir sözlüğü değiştirmek kayıtlı tercihlerin yerini alır. { $error }
dicts-err-forget-present = Yalnızca eksik bir sözlük unutulabilir. Önce Yeniden tara’yı kullanın.
dicts-err-delete-failed = Sözlük silinemedi. { $error }
dicts-err-delete-missing = Bu sözlük artık kurulu değil.
dicts-err-delete-not-native = Buradan yalnızca Verso’nun klasöründeki bir sözlük silinebilir.
dicts-err-delete-read-detail = Kurulu sözlükler okunamadı.
dicts-err-delete-stopped = Sözlük hizmeti durdu. Yeniden deneyin.
dicts-err-prefs-reread = Sözlük tercihleri yeniden okunabildi, bu yüzden hiçbir şey değiştirilmedi. Değişikliği yeniden yapın.
dicts-err-prefs-too-big = Sözlük tercihleri 1 MiB sınırını aşıyor. Önce kullanılmayan kümeleri kaldırın ya da eksik sözlükleri unutun.
dicts-assigned-to = { $name } kümesine atandı
dicts-built-in = Yerleşik
dicts-card-always-bottom = Her zaman altta
dicts-card-away-from-word = Kelimeden uzakta açılır
dicts-card-away-sub = Kapalı: küçük kart kelimeden uzağa açılır
dicts-card-text-size = Metin boyutu
dicts-card-text-size-hint = Otomatik, kitabın yazı boyutunu izler: 9 ile 14 pt arası. Kartta Aa ile de değiştirebilirsiniz.
dicts-delete = Sil
dicts-delete-dictionary = Sil…
dicts-delete-dictionary-message = “{ $name }” silinsin mi? Dosyaları Verso’nun sözlükler klasöründen kaldırılır ve her kümeden unutulur. Bu geri alınamaz.
dicts-delete-dictionary-title = Sözlüğü sil
dicts-delete-set-message = “{ $name }” silinsin mi? Sözlük sırası, açık/kapalı seçimleri ve diller kaldırılır. Bunu kullanan kitaplar, dillerine ait kümeye ya da Varsayılan’a geçer.
dicts-delete-set-title = Kümeyi sil
dicts-deleting = Siliniyor…
dicts-detail-from-pack = Sözlük indir bölümünden: { $name }.
dicts-detail-read-error = Okuma hatası:
dicts-detail-source = Kaynak:
dicts-detail-source-path = Kaynak yolu:
dicts-details = Ayrıntılar
dicts-details-title = Sözlük ayrıntıları
dicts-disable = Kapat
dicts-edit-language-codes = Dil kodlarını düzenle
dicts-editor-languages-placeholder = Dil kodları
dicts-editor-set-placeholder = Küme adı
dicts-enable = Aç
dicts-enter-set-name = Bir küme adı girin
dicts-folders = Klasörler
dicts-forget = Sözlüğü unut
dicts-forget-sub = Tercihlerini her kümeden kaldır
dicts-get-dictionaries = Sözlük indir
dicts-hint-languages = Dil kodları, virgülle ayrılmış: en, ru, fr. Boş bırakırsanız temizlenir. Bir dili atamak, onu önceki kümesinden çıkarır.
dicts-hint-new = Yeni kümeler, her sözlüğü kapalı olarak başlar. Denemek istediğiniz sırayla açın.
dicts-hint-rename = Bu sözlük kümesi için bir ad seçin.
dicts-invalid-language-tag = Geçersiz dil etiketi
dicts-languages = Diller
dicts-loc-needs-preparation = Hazırlık gerekiyor · { $location }
dicts-loc-read-error = Okuma hatası · { $location }
dicts-lookup-card = Arama kartı
dicts-missing = Eksik
dicts-missing-details = Bu sözlük artık diskte değil. Sıra ve açık/kapalı seçimleri, siz unutana kadar her kümede tutulur.
dicts-missing-title = Eksik sözlük
dicts-move-error = Bu sözlük taşınamadı. Yeniden tara’ya dokunup yeniden deneyin.
dicts-new-set = Yeni küme
dicts-no-read-error = Okuma hatası yok.
dicts-not-installed = Kurulu değil
dicts-note-card = Kart, en son bıraktığınız boyutta açılır: × yanındaki genişletme düğmesi boyutu değiştirir. Yatay modda alt taraf sağ tarafı ifade eder.
dicts-note-checking = Sözlükler denetleniyor…
dicts-note-dictionary-other = Bu sözlük başka bir klasörde, bu yüzden yalnızca burada kapatılabilir.
dicts-note-dictionary-pack = Bu sözlük Sözlük indir bölümünden geldi. Onu orada kaldırın.
dicts-remove-in-get-dictionaries = Sözlük indir bölümünden kaldır
dicts-note-empty-set = Sözlük bulunamadı. Bir klasör ekleyin ya da StarDict dosyalarını Verso’nun sözlükler klasörüne kopyalayın.
dicts-note-set = Aramalar, sözlükleri numaralarına göre sırayla dener. Birini açmak ya da kapatmak için daireye dokunun.
dicts-note-sets = Değişiklikler hemen kaydedilir. Yönetmek için bir satıra dokunun.
dicts-note-warnings = Bazı klasörlerde ya da tercihlerde sorunlar var. Ayrıntılar için buraya dokunun.
dicts-note-wordforms = Bir sözlükte kelimenin girdisi yoksa temel biçimlerini bulmak için kullanılır. Ayrıntılar için bir satıra dokunun.
dicts-problems-title = Sözlük sorunları
dicts-rename = Adını değiştir
dicts-rescan = Yeniden tara
dicts-retry-reading = Okumayı yeniden dene
dicts-save-prefs-error = Sözlük tercihleri kaydedilemedi: { $error }
dicts-save-setting-error = Ayar kaydedilemedi
dicts-section-options = Seçenekler
dicts-set-default = Varsayılan
dicts-set-fallback-sub = Kümesi atanmamış kitaplar için yedek
dicts-set-languages-sub = Diller: { $languages }
dicts-set-no-languages = Dil atanmadı
dicts-title = Sözlükler
dicts-title-dictionary = Sözlük
dicts-title-new-set = Yeni küme
dicts-title-rename-set = Kümeyi yeniden adlandır
dicts-title-set = Sözlük kümesi
dicts-title-set-languages = Küme dilleri
dicts-unassigned = Atanmamış
dicts-unavailable = Bu sözlük artık kullanılamıyor
dicts-unreadable-tap = Okunamadı · Ayrıntılar için dokunun
dicts-wordforms = Kelime biçimleri
dicts-wordforms-builtin-detail = Verso’ya yerleşik.
dicts-wordforms-details-title = { $language } kelime biçimleri
dicts-wordforms-error-detail = Okunamadığı için { $language } kelimelerine temel biçim verilmiyor. Yeniden tara ile tekrar denenir.
dicts-wordforms-files = hunspell klasöründeki dosyalar: { $files }
dicts-wordforms-footer = Seçili bir { $language } kelimesinin sözlükte girdisi yoksa, bunun yerine temel biçimleri aranır.
dicts-wordforms-hunspell-detail = Kaynak: Hunspell sözlüğü { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
       *[other] { $count } dikkat gerektiriyor
    }
dicts-wordforms-none = Kurulu değil
dicts-wordforms-not-installed-detail = Kurulu değil. Bir sürüm bunu sunduğunda { $language } kelime biçimleri Ayarlar → Güncellemeler ve indirmeler → İndirilenler bölümündedir.
dicts-wordforms-not-used = Kullanılmıyor ({ $why }): { $files }
dicts-wordforms-offer-sub = Kurulu değil · { $size } indirme
dicts-wordforms-pack-detail = Kaynak: { $source }
dicts-wordforms-row-title = { $language } kelime biçimleri
dicts-wordforms-russian-available = Rusça kullanılabilir
dicts-wordforms-unsupported-detail = { $dictionary } Hunspell sözlüğü, Verso’nun okuyamadığı { $encoding } kodlamasını kullanıyor; bu yüzden { $language } kelimelerine temel biçim verilmiyor. Bunun UTF-8 kopyasını kurup Yeniden tara’ya dokunun.
dicts-wordforms-unsupported-sub = Desteklenmeyen kodlama { $encoding } · UTF-8 kopyasını kullanın
dicts-wordforms-unused-first = yalnızca ada göre ilki kullanılır
dicts-wordforms-unused-own = { $language } kendi kelime biçimlerini kullanır
lookup-action-extend = Genişlet
lookup-action-highlight = Vurgu
lookup-action-note = Not
lookup-action-search = Ara
lookup-bar-dict = Sözlük
lookup-bar-extend = Genişlet
lookup-bar-highlight = Vurgu
lookup-bar-note = Not
lookup-bar-search = Ara
lookup-bar-translate = Çevir
lookup-bar-wiki = Vikipedi
lookup-base-forms-of =
    { $count ->
        [one] “{ $query }” kelimesinin temel biçimi
       *[other] “{ $query }” kelimesinin temel biçimleri
    }
lookup-char-count =
    { $count ->
       *[other] { $count } karakter
    }
lookup-choice-chosen = Seçildi
lookup-choice-this-book = Bu kitap
lookup-choose-language = Dil seç
lookup-connecting-wifi = Wi-Fi’ye bağlanılıyor…
lookup-dict-current = Geçerli
lookup-download = İndir
lookup-download-size = İndir ({ $size })
lookup-empty-query = Bir kelime arayın
lookup-entry-count =
    { $count ->
       *[other] { $count } madde
    }
lookup-forms-hint = Rusça kelime biçimleri, читала için читать gibi temel biçimleri bulur.
lookup-found-count = { $count } bulundu
lookup-layout-error = Bu metin düzenlenemedi: { $error }
lookup-looking-up = Aranıyor…
lookup-entry-no-text = Bu maddenin desteklenen bir metin tanımı yok.
lookup-entries-omitted = [Diğer maddeler atlandı]
lookup-manage = Sözlükleri yönet
lookup-match-base-form = { $headwords } (temel biçim)
lookup-match-current = Geçerli
lookup-match-parts = { $headwords } (parçalar)
lookup-msg-disabled = Tüm sözlükler kapalı. Birini açmak için Sözlükler’i açın.
lookup-msg-incomplete = Arama eksik: bazı sözlükler okunamadı. Ayrıntılar için Sözlükleri yönet’i açın.
lookup-msg-missing = Sözlük bulunamadı. Verso’nun dictionaries/ klasörüne bir StarDict sözlüğü ekleyin, sonra Sözlükler’i açıp Yeniden tara’ya dokunun.
lookup-msg-no-result = Tanım bulunamadı. Yukarıdaki kelimeyi düzenleyin ya da sözlük kümesini değiştirin.
lookup-msg-no-result-long = Tanım bulunamadı. Başka bir sözlük kümesi deneyin.
lookup-msg-read-error = Bu madde okunamadı. Ayrıntılar için Sözlükleri yönet’i açın ya da başka bir sonuç seçin.
lookup-parts-of = “{ $query }” parçaları
lookup-picker-back = Geri
lookup-picker-choose-set = Bu kitap için bir küme seçin
lookup-picker-no-languages = Atanmış dil yok
lookup-picker-set-change = Küme: { $set } · Değiştir
lookup-preparing = Hazırlanıyor…
lookup-provider-deepl-api-key = Kendi API anahtarınızla
lookup-provider-deepl-no-from = { $language } dilinden çeviri yapmaz, bu yüzden Google yanıtlar
lookup-provider-deepl-no-into = { $language } diline çeviri yapmaz, bu yüzden Google yanıtlar
lookup-provider-google = Google Çeviri
lookup-provider-google-sub = Kurulum gerekmez
lookup-retry = Yeniden dene
lookup-save-prefs-error = Sözlük tercihleri kaydedilemedi
lookup-searching = Aranıyor…
lookup-size-automatic = Otomatik
lookup-submit = Ara
lookup-tab-dictionary = Sözlük
lookup-tab-translate = Çeviri
lookup-tab-wikipedia = Vikipedi
lookup-title-dictionary = Kelime ara
lookup-title-translate = Metni çevir
lookup-title-wikipedia = Vikipedi’de ara
lookup-translate-already-in = Bu zaten { $language } dilinde
lookup-translate-already-in-body = Çevireceğiniz dil bu. Başka bir dil seçin.
lookup-translate-auto = Otomatik
lookup-translate-auto-detected = Otomatik ({ $language })
lookup-translate-detect-auto = Otomatik algıla
lookup-translate-fallback-from = { $service } · DeepL { $language } dilinden çeviri yapmaz
lookup-translate-fallback-into = { $service } · DeepL { $language } diline çeviri yapmaz
lookup-translate-fallback-no-key = { $service } · Kayıtlı DeepL anahtarı yok
lookup-translate-into-which = Hangi dile çevrilsin?
lookup-translate-unasked = Çevirmek için yukarıdaki kelimeleri düzenleyin.
lookup-translate-waiting = Çevriliyor…
lookup-wiki-empty-article = Bu makalede gösterilecek metin yok.
lookup-wiki-no-article-edit = Yukarıdaki kelimeleri düzenleyin ya da başka bir dil seçin.
lookup-wiki-no-exact = Tam eşleşme yok · { $count }
lookup-wiki-opening = “{ $title }” açılıyor…
lookup-wiki-other-matches = Diğer eşleşmeler
lookup-wiki-redirected = “{ $from }” adresinden yönlendirildi
lookup-wiki-result-count =
    { $count ->
       *[other] { $count } sonuç
    }
lookup-wiki-searching = { $language } Vikipedi’de aranıyor…
lookup-wiki-unasked = Aramak için yukarıdaki kelimeleri düzenleyin.
lookup-word-placeholder = Kelime
online-err-busy = Bu ağdan çok fazla istek geliyor. Bir dakika bekleyip yeniden deneyin.
online-err-choose-another-language = Başka bir dil seçin.
online-err-connecting = Birazdan yeniden deneyin.
online-err-no-article = Taşınmış ya da silinmiş olabilir.
online-err-no-connection = Kayıtlı bir ağın erişim alanında olduğunu denetleyip yeniden deneyin.
online-err-query-too-long = Birkaç kelimeyi bir seferde arayın.
online-err-quota = Aylık karakter sınırınıza ulaştınız. Ayarlar’dan Google’a geçin ya da daha sonra yeniden deneyin.
online-err-refused = “{ $code }” yanıtı verdi. Daha sonra yeniden deneyin.
online-err-status = { $code } hatasıyla yanıt verdi. Daha sonra yeniden deneyin.
online-err-text-too-long = Bir seferde en fazla 4.000 karakter seçin.
online-err-timeout = Bağlantı yavaş olabilir.
online-err-title-busy = { $service } meşgul
online-err-title-connecting = Wi-Fi hâlâ bağlanıyor
online-err-title-language = { $service } bu dili desteklemiyor
online-err-title-no-article = Makale bulunamadı
online-err-title-no-connection = Wi-Fi’ye bağlanılamadı
online-err-title-problem = { $service } bir sorunla karşılaştı
online-err-title-query-too-long = Aramak için çok uzun
online-err-title-quota = { $service } kotası aşıldı
online-err-title-same-language = İki dil aynı
online-err-title-text-too-long = Çevirmek için çok uzun
online-err-title-timeout = { $service } yanıt vermek için çok uzun sürdü
online-err-title-tls = Güvenli bağlantı kurulamadı
online-err-title-unauthorized = { $service } API anahtarını reddetti
online-err-title-unreachable = { $service } hizmetine ulaşılamadı
online-err-title-wifi-off = Wi-Fi kapalı
online-err-tls = { $device } cihazının tarih ve saatinin doğru olduğunu denetleyip yeniden deneyin.
online-err-too-large = Yanıt göstermek için çok büyük.
online-err-unauthorized = Ayarlar → Sözlükler ve çeviri → Çeviri bölümünden DeepL API anahtarınızı denetleyin ya da Wi-Fi aktarımından yapıştırın.
online-err-unreachable = Bu ağın internet erişimi olmayabilir.
online-err-unreadable = Yanıt okunamadı.
online-err-wifi-off = Üst çekmeceden ya da { $device } ayarlarından açıp yeniden deneyin.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Hoş geldiniz
setup-page-library = Kitaplık
setup-page-turning = Sayfa çevirme
setup-page-layout = Sayfanız
setup-page-koreader = KOReader’dan
setup-page-ready = Hazır
setup-skip = Atla
setup-back = Geri
setup-next = İleri
setup-finish = Okumaya başla
setup-skip-setup = Kurulumu atla
setup-start = Başla
setup-add-folder = Başka bir klasör ekle…
setup-welcome-subtitle = Başlamadan önce birkaç seçim. Her birini daha sonra Ayarlar’dan değiştirebilirsiniz.
setup-library-intro = Verso, burada açık olan klasörlerdeki ve alt klasörlerindeki EPUB, PDF, FB2, çizgi roman, Markdown ve metin kitaplarını gösterir.
setup-turning-hint-portrait = Denemek için yukarıdaki sayfaya dokunun. Sola ya da sağa kaydırmak da sayfayı çevirir.
setup-turning-hint-landscape = Denemek için soldaki sayfaya dokunun. Sola ya da sağa kaydırmak da sayfayı çevirir.
setup-zone-back = Geri: önceki sayfa.
setup-zone-next = İleri: sonraki sayfa.
setup-zone-menu = Menü: içindekiler, notlar, metin boyutu ve daha fazlası.
setup-zone-bookmark = Yer imi: sayfayı işaretler ya da işaretini kaldırır.
setup-corner-note = Yer imini kaldırmak için yeniden dokunun.
setup-gesture-menu = Menü için sayfanın ortasına dokunun.
setup-gesture-drawer = Işık, Wi-Fi ve Ayarlar için üstten aşağı kaydırın.
setup-gesture-lookup = Sözlükte aramak için bir kelimeye uzun basın.
setup-gesture-bookmark = Sayfaya yer imi eklemek için sağ üst köşeye dokunun.
setup-updates-every = Her { $hours } saatte bir, yalnızca Wi-Fi zaten açıkken.
setup-ready-rerun = Kurulumu yeniden çalıştırın: Ayarlar → Yardım.
setup-koreader-intro = Kitaplığınızdaki her kitap için okuma ilerlemesini, vurguları, notları ve yer imlerini KOReader’dan aktarın.
setup-waiting-library = Kitaplık taraması bekleniyor…
setup-page-count = { $current } / { $total }
transfer-stop-title = Wi-Fi aktarımı durdurulsun mu?
transfer-stop-message = Bir dosya hâlâ alınıyor. Şimdi durdurursanız iptal edilir.
transfer-keep-waiting = Beklemeye devam et
transfer-stop-button = Durdur
transfer-restart-title = Değişiklikleri uygulamak için Verso’yu yeniden başlatın
transfer-restart-button = Yeniden başlat
transfer-exit-button = Çık
transfer-restart-message = Verso verilerinizi Wi-Fi üzerinden değiştirdiniz. Verso bunları başlarken okur; o zamana kadar değişikliklerinizin üzerine yazabilir. Şimdi yeniden başlatarak uygulayın.
transfer-exit-message = Verso verilerinizi Wi-Fi üzerinden değiştirdiniz. Değişikliklerinizi uygulamak için Verso’dan çıkıp yeniden açın; o zamana kadar değişikliklerinizin üzerine yazabilir. Çık kaydetmez.
transfer-later-toast = Verso, yeniden başlayana kadar değişikliklerinizin üzerine yazabilir.
transfer-restarting = Yeniden başlatılıyor…
transfer-stopping = Durduruluyor…
transfer-start-again = Yeniden başlat
transfer-saved-networks = Verso, { $device } ayarlarında kayıtlı ağları kullanır.
transfer-starting-title = Wi-Fi açılıyor…
transfer-waiting-title = Wi-Fi’nin bağlanması bekleniyor…
transfer-no-network-title = Wi-Fi bağlanmadı
transfer-no-network-note = { $device } ayarlarında ağı denetleyip yeniden deneyin.
transfer-stopped-title = Wi-Fi aktarımı durdu
transfer-stopped-idle-note = Pil tasarrufu için 10 dakika etkinlik olmazsa durur.
transfer-stopped-slept-note = { $device } uyuduğunda durur.
transfer-failed-wifi-title = Wi-Fi açılamadı
transfer-failed-wifi-note = Yeniden deneyin ya da { $device } ayarlarından Wi-Fi’yi açın.
transfer-failed-port-title = 80 numaralı bağlantı noktası kullanımda
transfer-failed-port-note = { $device } üzerindeki başka bir program bunu kullanıyor.
transfer-failed-server-title = Wi-Fi aktarımı başlatılamadı
transfer-failed-server-note = Yeniden deneyin. Ayrıntılar için verso.log dosyasına bakın.
transfer-open-prompt = Telefonunuzda ya da bilgisayarınızda şunu açın:
transfer-or-ip = ya da { $ip }
transfer-code-label = Kod
transfer-code-note = Yalnızca aynı Wi-Fi ağında. QR kodu, kodu da içerir.
transfer-locked-label = Oturum açma kilitlendi
transfer-locked-note = Çok fazla yanlış kod girildi. Tamam’a dokunun, ardından yeni bir kod için Wi-Fi aktarımını yeniden açın.
transfer-no-code-label = Kod gerekmiyor
transfer-no-code-note = Bu Wi-Fi ağındaki herkes açabilir. Kodu Ayarlar → Wi-Fi ve aktarım bölümünden yeniden açın.
transfer-received-label = Alınanlar
transfer-received-empty = Gönderdiğiniz kitaplar ve sözlükler burada görünür.
transfer-activity-receiving = alınıyor…
transfer-activity-deleted = Silindi: { $name }
transfer-activity-dictionary = Sözlük: { $name }
transfer-setting-catalogs-saved = Web sayfasından kaydedilen kataloglar
transfer-setting-sync-saved = Eşitleme girişi kaydedildi
transfer-setting-translate = Çeviri: { $provider }
calibre-title = Calibre
calibre-disconnect = Bağlantıyı kes
calibre-slept-title = Bağlantı kesildi
calibre-slept-note = { $device } uyuduğunda bağlantı durur.
calibre-searching-title = Calibre aranıyor…
calibre-start-note = Calibre’da Bağlan/paylaş’a, ardından Kablosuz cihaz bağlantısını başlat’a tıklayın.
calibre-connecting-title = { $host } adresine bağlanılıyor…
calibre-connected-title = “{ $library }” kitaplığına bağlanıldı
calibre-connected-note = { $host } üzerinde. Calibre’dan kitap gönderin; kitaplığınızda görünürler.
calibre-not-found-title = Calibre bulunamadı
calibre-not-found-note = Calibre’da Bağlan/paylaş’a, ardından Kablosuz cihaz bağlantısını başlat’a tıklayın. Bilgisayarınız aynı Wi-Fi ağında olmalı. Hâlâ bulunamıyorsa Ayarlar → Kitaplık → Calibre bölümüne calibre’ın adresini yazın.
calibre-failed-address-title = Calibre’ın adresi geçersiz
calibre-failed-address-note = Ayarlar → Kitaplık → Calibre bölümünden denetleyin. 192.168.1.20:9090 gibi görünmeli.
calibre-failed-connect-title = { $host } adresine bağlanılamadı
calibre-failed-connect-note = Calibre’ın kablosuz cihaz bağlantısının hâlâ açık olduğunu denetleyip yeniden deneyin.
calibre-failed-connect-typed-note = Ayarlar → Kitaplık → Calibre bölümünden calibre’ın adresini ve kablosuz cihaz bağlantısının açık olduğunu denetleyin.
calibre-failed-library-title = Kitap alınamıyor
calibre-failed-lost-title = Bağlantı koptu
calibre-failed-lost-note = Calibre ya da Wi-Fi ağı yanıt vermeyi kesti.
calibre-ended-title = Calibre bağlantıyı kesti
calibre-ended-note = Calibre bağlantıyı sonlandırdı.
calibre-wrong-password-title = Parola yanlış
calibre-wrong-password-note = Calibre bir parola istiyor. Ayarlar → Kitaplık → Calibre bölümünden denetleyin.
calibre-busy-title = Calibre meşgul
calibre-busy-note = Calibre, { $device } cihazına bağlı. Orada bağlantıyı kesip yeniden deneyin.
calibre-busy-another = başka bir cihaz
calibre-received-label = Alınanlar
calibre-received-empty = Calibre’dan gönderdiğiniz kitaplar burada görünür.
calibre-receiving = “{ $title }” alınıyor
calibre-receiving-count = { $this } / { $total }
calibre-received =
    { $count ->
       *[other] { $count } kitap alındı
    }
calibre-deleted =
    { $count ->
       *[other] { $count } kitap silindi
    }
calibre-not-received = alınmadı
calibre-connect = Calibre’a bağlan
calibre-connect-note = Önce calibre’da Bağlan/paylaş’a, ardından Kablosuz cihaz bağlantısını başlat’a tıklayın.
calibre-kw-connect = calibre, kablosuz, cihaza gönder
calibre-address = Calibre adresi
calibre-address-automatic = Otomatik
calibre-address-note = Otomatik, Wi-Fi ağınızdaki calibre’yı bulur. Bulamazsa calibre’ın gösterdiği adresi yazın, örneğin 192.168.1.20:9090.
calibre-kw-address = ip, ana bilgisayar, bağlantı noktası, sunucu
calibre-address-invalid = 192.168.1.20:9090 gibi bir adres yazın.
calibre-address-is-catalog = Katalog adresleri, Kitaplık → Kataloglar bölümüne girilir.
calibre-password = Parola
calibre-password-none = Yok
calibre-kw-password = parola
calibre-folder-default = İlk kitaplık klasöründe
calibre-folder-default-sub = { $folder } içinde
calibre-err-no-library-folder = Önce bir kitaplık klasörü ekleyin.
calibre-err-records-read = Calibre’ın gönderdiği kitap listesi okunamadı.
calibre-err-records-save = Calibre’ın gönderdiği kitap listesi kaydedilemedi: { $error }
calibre-err-file-name = Dosya adı seçilemedi: { $error }
calibre-err-make-folder = { $folder } klasörü oluşturulamadı.
calibre-err-folder = Kitaplar { $folder } klasörüne gönderilemiyor: { $error }.
calibre-err-restart-first = Önce { $device } üzerinde Verso’yu yeniden başlatın.
calibre-err-name-taken = Calibre’dan başka bir kitap bu adla { $device } cihazında zaten var.
calibre-err-format = Verso bu tür kitabı okuyamaz.
calibre-err-write = Kitap yazılamadı: { $error }
calibre-err-save-book = Kitap kaydedilemedi: { $error }
calibre-err-delete = { $name } silinemedi: { $error }
downloads-install = Kur
downloads-remove = Kaldır
downloads-row-installed = Kurulu · { $size }
downloads-row-available = { $size } indirme
downloads-row-from-file = { $device } cihazındaki bir dosyadan · { $size }
downloads-row-update-first = { $size } indirme · Önce Verso’yu güncelleyin
downloads-checking = İndirmeler denetleniyor…
downloads-note = Yazı tiplerini ya da kelime biçimlerini kurmak ya da kaldırmak Verso’yu yeniden başlatır. Kitaplarınız, ayarlarınız ve okuma konumlarınız olduğu gibi kalır.
downloads-empty-title = Henüz indirme yok
downloads-empty-note = Bir sürüm sunduğunda isteğe bağlı yazı tipleri ve kelime biçimleri burada görünür.
downloads-update-first = Önce Verso’yu güncelleyin
downloads-update-first-note = İndirmeler en yeni sürümden gelir: Verso { $version }. Ayarlar → Güncellemeler ve indirmeler bölümünden güncelleyin.
module-remove-title = { $name } kaldırılsın mı?
module-remove-message = Verso, kaldırmak için ana ekrana yeniden başlar. Dosyaları ({ $size }) bir sonraki güncelleme ya da indirmede silinir.
module-install-message = { $about }{ $download } indirme, kurulunca { $unpacked }. Kurmak için Verso ana ekrana yeniden başlar.
module-install-from-file-message = { $about }{ $device } cihazınızdaki { $size } dosyadan kurulur, indirme gerekmez. Kurulunca { $unpacked }. Kurmak için Verso ana ekrana yeniden başlar.
module-fonts-reopen-note = Verso kitapları yeniden yerleştirmek zorunda. İlk açılışta daha uzun sürebilir.
module-blocked-remove = İndirmeleri kaldırmak için Verso’yu normal şekilde başlatın.
module-blocked-install = İndirmeleri kurmak için Verso’yu normal şekilde başlatın.
get-dicts-heading-books = Kitaplarınızın dillerinde
get-dicts-heading-others = Diğer diller
get-dicts-state-installed = Kurulu
get-dicts-state-update = Güncelle
get-dicts-state-waiting = Bekleniyor
get-dicts-state-preparing = Hazırlanıyor…
get-dicts-state-downloading = İndiriliyor %{ $percent }
get-dicts-state-unpacking = Açılıyor…
get-dicts-state-installing = Kuruluyor…
get-dicts-state-removing = Kaldırılıyor…
get-dicts-thesaurus = { $language } eş anlamlılar sözlüğü
get-dicts-licence = Lisans: { $licence }.
get-dicts-source = Kaynak: { $url }
get-dicts-search-placeholder = Dil ya da sözlük
get-dicts-needs-newer = Verso’yu güncelleyin
get-dicts-failed = Başarısız
get-dicts-note-fetching = Sözlük listesi alınıyor…
get-dicts-note-stale = { $date } tarihli liste gösteriliyor. { $error }
get-dicts-note-checking = Yeni sözlükler denetleniyor…
get-dicts-note-ready = Sözlükler arka planda kurulur ve hemen hazır olur. Ayrıntılar için birine dokunun.
get-dicts-toast-removed = { $name } kaldırıldı
get-dicts-toast-ready = { $name } hazır
get-dicts-empty-search = Eşleşen sözlük yok
get-dicts-empty = Gösterilecek sözlük yok
pack-sheet-installed = Kuruldu: { $unpacked }.
pack-sheet-removing = { $unpacked } kaldırılıyor.
pack-sheet-large = Büyük bir indirme: { $download }, kurulunca { $unpacked }. Önce şarj aletini takın.
pack-sheet-update = Güncelleme: { $download } indirme, kurulunca { $unpacked }.
pack-sheet-available = { $download } indirme, kurulunca { $unpacked }.
pack-sheet-needs-newer = Verso { $version } ya da daha yeni bir sürüm gerektiriyor. Ayarlar → Güncellemeler ve indirmeler bölümünden Verso’yu güncelleyin.
get-dicts-action-update = Güncelle
get-dicts-action-stop = Durdur

## Weekdays & Reading Stats (#25)

weekday-short-1 = Pzt
weekday-short-2 = Sal
weekday-short-3 = Çar
weekday-short-4 = Per
weekday-short-5 = Cum
weekday-short-6 = Cmt
weekday-short-7 = Paz
weekday-initial-1 = P
weekday-initial-2 = S
weekday-initial-3 = Ç
weekday-initial-4 = P
weekday-initial-5 = C
weekday-initial-6 = C
weekday-initial-7 = P
stats-books-count =
    { $count ->
       *[other] { $count } kitap
    }
stats-books-empty-all = Henüz kitap okunmadı.
stats-books-empty-finished = Henüz kitap bitirilmedi.
stats-books-finished-count =
    { $count ->
       *[other] { $count } bitti
    }
stats-calendar-landscape-note = { $duration } · { $days } g
stats-calendar-tap-hint = Oturumları görmek için bir güne dokunun
stats-cell-hours-min = { $hours }sa{ $minutes }
stats-chart-daily = Günlük okuma
stats-chart-days-read = { $days } okundu
stats-chart-days-read-goal = { $days } okundu · { $goal } hedef
stats-chart-monthly = Aylık okuma
stats-chart-weekly = Haftalık okuma
stats-chart-yearly = Yıllık okuma
stats-chart-pages-goal = { $days } okundu · { $goal } sayfa hedefi
stats-compact-min = { $minutes } dk
stats-compact-pages = { $pages }s
stats-daily-goal-heading = Günlük okuma hedefi
stats-daily-goal-label = Günlük hedef
stats-day-empty = Bu günde okuma kaydedilmedi.
stats-day-summary = { $duration } · { $pages } · { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
       *[other] { $count } gün
    }
stats-days-compact = { $days } g
stats-empty-note = Bir kitap açın ve birkaç sayfa okuyun. Okuma süreniz, serileriniz ve geçmişiniz burada görünür.
stats-empty-title = Henüz okuma istatistiği yok
stats-filter-all = Tümü
stats-filter-finished = Bitenler
stats-finished-date = Bitti: { $date }
stats-finished-on = { $date } tarihinde bitti
stats-first-read = İlk okunma: { $date }
stats-goal-kind-pages = Sayfa
stats-goal-kind-time = Süre
stats-goal-left = { $duration } kaldı
stats-goal-met = Hedef tamamlandı
stats-goal-pages-label =
    { $count ->
       *[other] { $formatted } sayfa
    }
stats-goal-pages-left =
    { $count ->
       *[other] { $formatted } sayfa kaldı
    }
stats-goal-pages-pill =
    { $count ->
       *[other] Hedef { $goal } sayfa
    }
stats-goal-pages-today-progress =
    { $count ->
       *[other] Bugün { $done }/{ $goal } sayfa
    }
stats-goal-pill = Hedef: { $goal }
stats-goal-today-progress = Bugün { $done }/{ $goal }
stats-group-by-book = Kitaba göre grupla
stats-kpi-avg-day = Günlük ort.
stats-kpi-books-finished = Bitirilen kitap
stats-kpi-days-read = Okunan gün
stats-kpi-pages-read = Okunan sayfa
stats-kpi-reading-pace = Okuma hızı
stats-kpi-time-read = Okunan süre
stats-legend-less = Az
stats-legend-more = Çok
stats-longest-label = En uzun
stats-month-finished =
    { $count ->
       *[other] { $count } bitti
    }
stats-no-sessions = Oturum yok
stats-no-time-logged = Süre kaydedilmedi
stats-pace-wpm = { $wpm } kelime/dk
stats-pages =
    { $count ->
       *[other] { $formatted } sayfa
    }
stats-period-month = { $month } { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Okuma oturumları ({ $count })
stats-removed-from-library = Kitaplıktan kaldırıldı
stats-removed-tag = Kaldırıldı
stats-reset = Sıfırla
stats-reset-book = Sıfırla
stats-reset-book-title = Okuma istatistikleri sıfırlansın mı?
stats-reset-book-message = { $title } kitabının okuma süresi, sayfaları ve oturumları silinecek. Bitirme tarihleri kalır. Bu geri alınamaz.
stats-reset-done = Okuma istatistikleri sıfırlandı
stats-reset-error = Okuma istatistikleri sıfırlanamadı
stats-save-goal-error = Hedef kaydedilemedi
stats-save-setting-error = Ayar kaydedilemedi
stats-sessions-count =
    { $count ->
       *[other] { $count } oturum
    }
stats-set-goal = Hedef belirle
stats-short-hours = { $hours }sa
stats-short-hours-min = { $hours }sa { $minutes }dk
stats-short-kpages = { $thousands }B
stats-span-all-time = Tüm zamanlar
stats-span-month = Ay
stats-span-week = Hafta
stats-span-year = Yıl
stats-status-finished = Bitti
stats-status-rereading = Yeniden okunuyor
stats-streak-label = Seri
stats-tab-books = Kitaplar
stats-tab-calendar = Takvim
stats-tab-overview = Genel bakış
stats-thousands-sep = .
stats-title = Okuma istatistikleri
stats-under-min-short = <1dk
stats-untimed-finished = Bitti olarak işaretlendi. Verso’da okuma süresi kaydedilmedi (içe aktarıldı ya da daha önce bitirildi).
stats-untimed-finished-on = { $date } tarihinde bitti olarak işaretlendi. Okuma süresi kaydedilmedi (içe aktarıldı ya da önceden bitirildi).
stats-untitled = Adsız
stats-zero-mins = 0 dk

## Wi-Fi Transfer Web App (#27)

web-book-added = “{ $title }” eklendi.
web-book-added-as = “{ $title }” eklendi (şu adla kaydedildi: { $filename }).
web-book-dnf = yarım bırakıldı
web-book-dnf-progress = yarım bırakıldı · %{ $percent }
web-book-done = bitti
web-book-done-rereading = bitti · yeniden okunuyor %{ $percent }
web-book-download-title = { $name } indir
web-book-finished-title = { $date } tarihinde bitti
web-book-invalid-header = { $name }: Bu dosya geçerli bir { $format } dosyası değil. Diğer dosyalar için Dosyalar sekmesini kullanın.
web-book-new = yeni
web-book-unsupported = { $name }: Buraya yalnızca EPUB, PDF, FB2, çizgi roman (CBZ, CBT), Markdown ve metin (TXT) kitapları eklenebilir. Diğer dosyalar için Dosyalar sekmesini kullanın.
web-book-word = kitap
web-books-drop = Kitapları buraya bırakın ya da
web-books-empty = Kitaplıkta henüz kitap yok.
web-books-formats = .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown ve .txt dosyalarını kabul eder.
web-books-group-loose = Klasörsüz kitaplar
web-books-group-root-loose = { $root } (klasörsüz)
web-books-group-store-books = Mağaza kitapları
web-books-readonly = Dosyalarda verilerinizi değiştirdiğiniz için Verso yeniden başlayana kadar kitaplar salt okunur. { $device } üzerinde Tamam’a dokunun, sonra Yeniden başlat’a basın.
web-books-search-empty = “{ $query }” ile eşleşen kitap yok.
web-cancel = İptal
web-catalog-add = Katalog ekle
web-catalog-address = Adres
web-catalog-confirm-delete = Bu, kataloğu Verso’dan kaldırır. İndirilen kitaplar kitaplıkta kalır.
web-catalog-delete-failed = Katalog kaldırılamadı.
web-catalog-edit = { $name } düzenle
web-catalog-empty = Henüz katalog yok. Bu { $device } cihazında, Wi-Fi üzerinden kitap indirmek için bir katalog ekleyin.
web-catalog-http-hint = Bu katalog şifrelenmemiş: giriş bilginiz ağda okunabilir.
web-catalog-name = Ad
web-catalog-password = Parola
web-catalog-password-hint = Parola bir daha gösterilmez: kayıtlı parolayı korumak için boş bırakın. Bu sayfa şifrelenmiyor; ağdaki başkaları girişi okuyabilir, bu yüzden yalnızca güvendiğiniz bir ağda girin.
web-catalog-password-placeholder = Kayıtlı (korumak için boş bırakın)
web-catalog-preset = Ön ayar
web-catalog-readonly = Dosyalarda verilerinizi değiştirdiğiniz için Verso yeniden başlayana kadar kataloglar salt okunur. { $device } üzerinde Tamam’a dokunun, sonra Yeniden başlat’a basın.
web-catalog-remove = Kaldır
web-catalog-save = Katalog ekle
web-catalog-save-edited = Katalog kaydedildi.
web-catalog-save-failed = Katalog kaydedilemedi.
web-catalog-saved = “{ $name }” eklendi.
web-catalog-username = Kullanıcı adı
web-choose-dest-first = Önce bir hedef klasör seçin.
web-choose-files = Dosya seç
web-close = Kapat
web-confirm-delete-all-title = “{ $name }” klasörünün tamamı silinsin mi?
web-confirm-delete-book = Bu, kitap dosyasını ve okuma ilerlemenizi { $device } cihazından kaldırır.
web-confirm-delete-dict = Bu, sözlüğü ve dizin önbelleğini Verso’nun klasöründen kaldırır.
web-confirm-delete-file = Bu, dosyayı { $device } cihazından kaldırır.
web-confirm-delete-folder-fallback = Bu, klasörü ve içindeki her şeyi kaldırır.
web-confirm-delete-koreader = KOReader ve tüm ayarları, okuma ilerlemesi ve vurguları silinecek. Bu geri alınamaz.
web-confirm-delete-library = Bu bir kitaplık klasörü ya da bir kitaplık klasörünü içeriyor: içindeki her kitap, okuma ilerlemesiyle birlikte silinir. Bu geri alınamaz.
web-confirm-delete-link = Bu, bağlantıyı { $device } cihazından kaldırır (hedef silinmez).
web-confirm-delete-shot = Bu, ekran görüntüsünü { $device } cihazından kaldırır.
web-confirm-delete-title = “{ $name }” silinsin mi?
web-create = Oluştur
web-deepl-key-hint = Ücretsiz anahtarlar (deepl.com’da ayda 500.000 karaktere kadar) :fx ile biter; Pro anahtarları otomatik algılanır. DeepL’in desteklemediği diller Google Çeviri’ye döner. Anahtarınız yalnızca bu { $device } cihazında saklanır ve sorun raporlarından çıkarılır. Bu sayfa şifrelenmiyor; ağdaki başkaları anahtarı okuyabilir, bu yüzden yalnızca güvendiğiniz bir ağda yapıştırın.
web-deepl-key-label = DeepL API anahtarı
web-deepl-key-placeholder = DeepL API anahtarını yapıştırın (ücretsiz anahtarlar :fx ile biter)
web-deepl-key-removed = DeepL API anahtarı kaldırıldı.
web-deepl-key-saved = DeepL API anahtarı kaydedildi ve DeepL’e geçildi.
web-deepl-paste-first = Önce bir DeepL API anahtarı yapıştırın.
web-deepl-remove = Anahtarı kaldır
web-deepl-save = Anahtarı kaydet
web-deepl-saved-badge = ✓ Kaydedildi
web-delete = Sil
web-delete-book-failed = Kitap silinemedi.
web-delete-dict-failed = Sözlük silinemedi.
web-delete-everything = Her şeyi sil
web-delete-failed = Silinemedi.
web-delete-label = { $name } sil
web-delete-shot-failed = Ekran görüntüsü silinemedi.
web-deleted-item = “{ $name }” silindi.
web-dict-fallback-name = sözlük
web-dict-incomplete = Sözlük dosyaları eksik.
web-dict-installed = { $name } kuruldu.
web-dict-start-failed = Sözlük yüklemesi başlatılamadı.
web-dict-unpacking = açılıyor…
web-dict-unsupported-archive = { $name }: desteklenmeyen arşiv biçimi. Önce açın ya da .zip, .tar.gz veya .tar.bz2 olarak yeniden paketleyin.
web-dict-unsupported-file = { $name }: bir .zip, .tar.gz ya da .tar.bz2 arşivi ya da tek tek StarDict dosyaları gönderin. Diğer dosyalar için Dosyalar sekmesini kullanın.
web-dict-upload-cancelled = Sözlük yüklemesi iptal edildi.
web-dict-upload-incomplete = Sözlük yüklemesi tamamlanmadı. Yeniden deneyin.
web-dict-words =
    { $count ->
       *[other] { $formatted } kelime
    }
web-dicts-drop = Bir StarDict arşivini ya da tek tek dosyaları buraya bırakın ya da
web-dicts-empty = Henüz kurulu sözlük yok.
web-dicts-formats = .zip, .tar.gz, .tar.bz2 arşivlerini ya da tek tek .ifo/.idx/.dict/.syn dosyalarını kabul eder.
web-dicts-installed =
    { $count ->
       *[other] { $count } sözlük kuruldu
    }
web-dismiss = Kapat
web-download = İndir
web-download-all-zip = Tümünü indir (.zip)
web-download-label = { $name } indir
web-enter-name = Bir ad girin.
web-files-drop = Dosyaları buraya bırakın ya da
web-files-files-count =
    { $count ->
       *[other] { $count } dosya
    }
web-files-folders-count =
    { $count ->
       *[other] { $count } klasör
    }
web-files-locked = Salt okunur: Verso ya da jailbreak bunun olduğu gibi kalmasını gerektiriyor. Değiştirmek için geliştirici modunu açın: { $device } cihazında Ayarlar → Güncellemeler ve indirmeler bölümündeki sürüm satırına beş kez dokunun.
web-files-locked-system = Geliştirici modunda bile salt okunur: { $device } sisteminin bunun olduğu gibi kalması gerekiyor.
web-files-live-note = Verso, buradaki değişiklikleri yeniden başladıktan sonra kullanır: { $device } cihazında Tamam’a dokunun, sonra Yeniden başlat’a basın. O zamana kadar Kitaplar sekmesi salt okunur.
web-restart-first = Düzenlemelerinizi uygulamak için önce Verso’yu yeniden başlatın: { $device } cihazında Tamam’a dokunun.
web-files-protected = Bu klasörü açabilir ve dosya ekleyebilirsiniz, ama yeniden adlandıramaz, taşıyamaz ya da silemezsiniz: Verso ya da { $device } onu bulunduğu yerde istiyor.
web-files-show-hidden = Gizli dosyaları göster
web-files-shortcut-books = Kitaplar
web-files-shortcut-fonts = Yazı tipleri
web-files-shortcut-dictionaries = Sözlükler
web-files-shortcut-exports = Dışa aktarmalar
web-files-shortcut-screenshots = Ekran görüntüleri
web-files-shortcut-sleep = Uyku resimleri
web-files-shortcut-reports = Raporlar
web-files-shortcut-everything = Her şey
web-folder-create-failed = Klasör oluşturulamadı.
web-folder-created = “{ $name }” klasörü oluşturuldu.
web-folder-empty = Bu klasör boş.
web-folder-holds = Bu klasörde { $files } ve { $folders } var ({ $size }). İçindeki her şey silinir.
web-folder-holds-more = Bu klasörde { $files } ve { $folders } dışında da öğeler var ({ $size }). İçindeki her şey silinir.
web-folder-name-placeholder = Klasör adı
web-folder-open-failed = Bu klasör açılamadı.
web-folder-readonly = Bu klasör salt okunur.
web-footer-source = Kaynak kodu (AGPLv3)
web-gone-body = Bu { $device } cihazında Wi-Fi aktarımını yeniden açın, sonra bu sayfayı yenileyin.
web-gone-title = Wi-Fi aktarımı durdu
web-hl-all = Tüm vurgular
web-hl-all-error = Vurgular yüklenemedi.
web-hl-all-filter-empty = Bu filtrelerle eşleşen vurgu yok.
web-hl-all-results =
    { $count ->
       *[other] { $count } sonuç
    }
web-hl-all-search-label = Tüm vurgularda ara
web-hl-all-search-placeholder = Tüm vurgularda ara…
web-hl-books-count =
    { $count ->
       *[other] { $count } vurgulu kitap
    }
web-hl-bookmarks-count =
    { $count ->
       *[other] { $count } yer imi
    }
web-hl-by-book = Kitaba göre
web-hl-chip-bookmarks = Yer imleri
web-hl-chip-notes = Notlar
web-hl-color-blue = Mavi
web-hl-color-green = Yeşil
web-hl-color-orange = Turuncu
web-hl-color-pink = Pembe
web-hl-color-yellow = Sarı
web-hl-count =
    { $count ->
       *[other] { $count } vurgu
    }
web-hl-copy = Kopyala
web-hl-copied = Kopyalandı
web-hl-download-label = { $name } için vurguları indir
web-hl-download-title = Markdown vurgularını indir
web-hl-empty = Henüz vurgu yok.
web-hl-filter-label = Vurguları filtrele
web-hl-notes-count =
    { $count ->
       *[other] { $count } not
    }
web-hl-preview-bookmark = Yer imi
web-hl-preview-error = Bu kitabın vurguları yüklenemedi.
web-hl-preview-label = { $name } için vurguları önizle
web-hl-preview-loading = Vurgular yükleniyor…
web-hl-preview-note = Not
web-hl-preview-search-empty = “{ $query }” ile eşleşen vurgu yok.
web-hl-preview-search-label = Bu kitabın vurgularında ara
web-hl-preview-search-placeholder = Vurgularda ara…
web-hl-preview-title = Vurguları önizle
web-hl-preview-untitled = Adsız
web-hl-preview-untitled-chapter = Adsız bölüm
web-hl-search-empty = “{ $query }” ile eşleşen vurgulu kitap yok.
web-hl-show-more = Daha fazla göster ({ $count } kaldı)
web-hl-style-highlight = Vurgu
web-hl-style-strikethrough = Üstü çizili
web-hl-style-underline = Altı çizili
web-hl-view-label = Vurgular görünümü
web-kept-existing = Zaten orada olan dosya korundu: { $name }.
web-loading = Yükleniyor…
web-login-busy = Bir an bekleyip yeniden deneyin.
web-login-locked = Çok fazla yanlış kod girildi. Oturum açma kilitlendi: { $device } cihazında Tamam’a dokunun, sonra yeni bir kod için Wi-Fi aktarımını yeniden açın.
web-login-new-code = Çok fazla deneme yapıldı. { $device } cihazı şimdi yeni bir kod gösteriyor.
web-login-wrong = Bu kod işe yaramadı. { $device } cihazındaki kodu denetleyin.
web-more-queued =
    { $count ->
       *[other] { $count } tane daha sırada
    }
web-move = Taşı
web-move-confirm-title = “{ $name }” taşınsın mı?
web-move-dialog-title = “{ $name }” taşı
web-move-failed = Taşınamadı.
web-move-here = Buraya taşı
web-move-label = { $name } taşı
web-needs-documents-move = { $device } kitaplarını “documents” klasöründe tutar: taşınırsa { $device } ana ekranı onları bulamaz.
web-needs-documents-rename = { $device } kitaplarını “documents” klasöründe tutar: adı değiştirilirse { $device } ana ekranı onları bulamaz.
web-needs-koreader-move = KOReader bu klasöre ihtiyaç duyar: taşınırsa KOReader açılmaz.
web-needs-koreader-rename = KOReader bu klasöre ihtiyaç duyar: adı değiştirilirse KOReader açılmaz.
web-needs-library-move = Bu, Verso’nun bir kitaplık klasörü ya da bir kitaplık klasörünü içeriyor: taşınırsa Verso, Ayarlar → Kitaplık bölümünde yeni yeri ekleyene kadar kitaplarını göstermez.
web-needs-library-rename = Bu, Verso’nun bir kitaplık klasörü ya da bir kitaplık klasörünü içeriyor: adı değiştirilirse Verso, Ayarlar → Kitaplık bölümünde yeni yeri ekleyene kadar kitaplarını göstermez.
web-new-folder-btn = + Yeni klasör
web-new-folder-label = Yeni klasör adı
web-new-name-label = Yeni ad
web-no-folders-here = Burada klasör yok.
web-ok = Tamam
web-provider-google = Google Çeviri
web-rename = Yeniden adlandır
web-rename-confirm-title = “{ $name }” yeniden adlandırılsın mı?
web-rename-dialog-title = “{ $name }” yeniden adlandır
web-rename-failed = Yeniden adlandırılamadı.
web-rename-label = { $name } yeniden adlandır
web-replace = Değiştir
web-replace-body = Bu klasörde bu adla bir dosya zaten var.
web-replace-title = “{ $name }” değiştirilsin mi?
web-save = Kaydet
web-save-to = Şuraya kaydet:
web-search-books-label = Kitaplarda ara
web-search-books-placeholder = Kitaplarda ara…
web-search-highlighted-label = Vurgulu kitaplarda ara
web-settings-catalogs = Kataloglar
web-settings-sync = Eşitleme
web-settings-translation = Çeviri
web-shot-close = Önizlemeyi kapat
web-shot-next = Sonraki ekran görüntüsü
web-shot-prev = Önceki ekran görüntüsü
web-shot-view = { $name } görüntüle
web-shot-viewer-label = Ekran görüntüsü önizlemesi — gezinmek için sol ve sağ oklar, kapatmak için Escape
web-shots-count =
    { $count ->
       *[other] { $count } ekran görüntüsü
    }
web-shots-empty = Henüz ekran görüntüsü yok. { $device } cihazında, 3 saniye sonra yakalamak için üst çekmecedeki Yakala kutucuğuna dokunun.
web-shots-newest = En yeni
web-shots-oldest = En eski
web-shots-sort-label = Ekran görüntülerini sırala
web-signin-code-label = Kod
web-signin-connect = Bağlan
web-signin-prompt = { $device } cihazınızda görünen kodu girin.
web-signin-warning = Bu sayfa şifrelenmiyor: Wi-Fi aktarımını yalnızca güvendiğiniz bir ağda kullanın.
web-size-b = { $value } B
web-size-gb = { $value } GB
web-size-kb = { $value } KB
web-size-mb = { $value } MB
web-status-battery = %{ $percent } pil
web-status-battery-charging = %{ $percent } pil, şarj oluyor
web-status-free = { $size } boş
web-sync-address = Sunucu adresi
web-sync-address-needs-password = Yeni sunucu için parolayı yeniden girin.
web-sync-enter-password = Önce parolayı girin.
web-sync-http-hint = Bu sunucu şifrelenmemiş: giriş bilginiz ve konumlar ağda okunabilir.
web-sync-koreader-hint = KOReader’ın herkese açık sunucusu { $device } cihazında seçilir, bu yüzden adres kullanılmaz.
web-sync-crosspoint-hint = CrossPoint Sync’in barındırılan sunucusu { $device } cihazında seçilir, bu yüzden adres kullanılmaz.
web-sync-readest-hint = Readest, { $device } cihazında oturum açar: Ayarlar → Okuma → İlerleme eşitlemesi.
web-sync-readest-signed-in-hint = Readest’e oturum açıldı. Readest, { $device } cihazında oturum açar: Ayarlar → Okuma → İlerleme eşitlemesi; orada da oturumu kapatın.
web-sync-login = İlerleme eşitlemesi girişi
web-sync-mode-off = İlerleme eşitlemesi kapalı. Açın ve sunucuyu { $device } cihazında seçin: Ayarlar → Okuma → İlerleme eşitlemesi.
web-sync-mode-on = Eşitlemeyi açıp kapatın ve sunucuyu { $device } cihazında seçin: Ayarlar → Okuma → İlerleme eşitlemesi.
web-sync-password = Parola
web-sync-password-hint = Parolanın yalnızca özeti bu { $device } cihazında saklanır ve bir daha gösterilmez: kayıtlı parolayı korumak için boş bırakın. Bu sayfa şifrelenmiyor; ağdaki başkaları girişi okuyabilir, bu yüzden yalnızca güvendiğiniz bir ağda girin.
web-sync-password-placeholder = Kayıtlı (korumak için boş bırakın)
web-sync-readonly = Dosyalarda verilerinizi değiştirdiğiniz için Verso yeniden başlayana kadar eşitleme ayarları salt okunur. { $device } üzerinde Tamam’a dokunun, sonra Yeniden başlat’a basın.
web-sync-save-failed = Eşitleme ayarları kaydedilemedi.
sync-web-address-too-long = Adres çok uzun.
sync-web-address-spaces = Adreste boşluk olamaz.
sync-web-address-scheme = Adresi https:// ya da http:// ile başlatın.
sync-web-address-needs-password = Yeni sunucu için parolayı yeniden girin.
sync-web-invalid-username = Geçersiz kullanıcı adı.
sync-web-password-empty = Bir parola girin.
sync-web-password-too-long = Parola çok uzun.
web-sync-saved = Eşitleme girişi kaydedildi. Denetlemek için { $device } cihazında Bağlantıyı sına’ya dokunun.
web-sync-username = Kullanıcı adı
web-tab-books = Kitaplar
web-tab-dictionaries = Sözlükler
web-tab-files = Dosyalar
web-tab-highlights = Vurgular
web-tab-screenshots = Ekran görüntüleri
web-tab-settings = Ayarlar
web-translate-hint-deepl = DeepL ({ $tier }) desteklenen diller için etkin; diğer diller Google Çeviri’ye döner.
web-translate-hint-deepl-no-key = DeepL seçili, ama henüz API anahtarı kaydedilmedi. Aşağıya bir tane yapıştırana kadar Google Çeviri kullanılıyor.
web-translate-hint-google = Google Çeviri etkin. API anahtarı gerektirmeden hazır çalışır.
web-translate-readonly = Dosyalarda verilerinizi değiştirdiğiniz için Verso yeniden başlayana kadar çeviri ayarları salt okunur. { $device } üzerinde Tamam’a dokunun, sonra Yeniden başlat’a basın.
web-translate-save-failed = Çeviri ayarları kaydedilemedi.
web-translate-switched-deepl = DeepL’e geçildi.
web-translate-switched-google = Google Çeviri’ye geçildi.
web-translation-provider = Çeviri sağlayıcısı
web-upload-cancelled = { $name } iptal edildi.
web-upload-failed-status = Yükleme başarısız ({ $status }).
web-upload-incomplete = { $name }: yükleme tamamlanmadı. Yeniden deneyin.
web-uploaded-file = { $name } yüklendi.
web-uploading = Yükleniyor

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Metin
text-sheet-tab-format = Biçim
text-sheet-font = Yazı tipi
text-sheet-font-cap = YAZI TİPİ
text-sheet-size-cap = BOYUT
text-sheet-weight-cap = KALINLIK
text-sheet-line-spacing-cap = SATIR ARALIĞI
text-sheet-contrast-cap = KONTRAST
text-sheet-word-spacing-cap = KELİME ARALIĞI
text-sheet-word-spacing = Kelime aralığı
text-sheet-alignment-cap = HİZALAMA
text-sheet-paragraphs-cap = PARAGRAFLAR
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Aralık
text-sheet-paragraph-spacing-cap = PARAGRAF ARALIĞI
text-sheet-hyphenation = Heceleme
text-sheet-book-styles = Kitabın stilleri
text-sheet-book-margins = Kitabın kenar boşlukları
# A switch: whether the book's own line heights count.
text-sheet-book-line-spacing = Kitabın satır aralığı
text-sheet-align-book = Kitap
text-sheet-align-left = Sola
text-sheet-align-justify = İki yana
text-sheet-para-book = Kitap
text-sheet-para-indent = Girinti
text-sheet-para-spaced = Aralıklı
text-sheet-para-both = Her ikisi
text-sheet-pt = { $value } pt
font-publisher = Yayıncının yazı tipi
font-inter-default = Inter (varsayılan)
font-loading = Yazı tipleri yükleniyor…
font-more = Daha fazla yazı tipi…
font-more-faces = { $faces } · { $size } indirme
font-more-size = { $size } indirme
reader-menu-contents = İçindekiler
reader-menu-notes = Notlar
reader-menu-view = Sayfa
reader-menu-layout = Düzen
layout-title = Sayfa düzeni
layout-bar-top = Üst çubuk
layout-bar-bottom = Alt çubuk
layout-margin-side = Yan
layout-margin-top = Üst
layout-margin-bottom = Alt
layout-progress-off = Kapalı
layout-progress-top = Üst
layout-progress-bottom = Alt
layout-margin-mm = { $value } mm
layout-picker-nothing = Yok
layout-bars-cap = ÇUBUKLAR
layout-progress-line-cap = İLERLEME ÇİZGİSİ
layout-chapter-marks = Bölüm işaretleri
layout-margins-cap = KENARLAR
layout-margins-mm-cap = KENARLAR (MM)
layout-reset = Sıfırla
layout-two-pages = Yatayda iki sayfa
layout-text-to-footer = Metni alt bilgiye uzat
layout-tap-slot-hint = Neyin gösterileceğini değiştirmek için bir alana dokunun
reader-opening-book = Kitap açılıyor
reader-laying-out = Sayfalar düzenleniyor…
reader-book-fallback = Kitap
reader-save-place-error = Yeriniz kaydedilemedi
reader-save-text-error = Metin ayarları kaydedilemedi
reader-open-picture-error = Bu resim açılamadı
reader-no-panels-found = Bu sayfada kare bulunamadı
reader-select-text-error = Metin seçilemedi
reader-highlight-style-error = Vurgu stili kaydedilemedi
reader-save-dict-set-error = Bu kitap için sözlük seti kaydedilemedi
reader-save-wiki-lang-error = Bu kitap için Vikipedi dili kaydedilemedi
reader-save-translate-lang-error = Çeviri dili kaydedilemedi
reader-save-translate-service-error = Çeviri hizmeti kaydedilemedi
reader-save-card-size-error = Kart boyutu kaydedilemedi
reader-save-lookup-text-size-error = Metin boyutu kaydedilemedi
reader-back-previous = Kaldığınız yere dönün
reader-back-page = { $page }. sayfaya dönün
end-read-in = { $time } içinde okundu
end-read-in-days = { $time } içinde, { $days } günde okundu
end-undo = Geri al
end-home = Ana sayfa
end-next-book = Sonraki: { $title }
end-finished = Bitti
offer-lost = KOReader konumunuz bulunamadı. Başlangıçta açıldı.
offer-another-device = Başka bir cihaz
offer-card-title = { $device }: s. { $page } · %{ $percent }
offer-ahead = Bu sayfanın ilerisinde
offer-behind = Bu sayfanın gerisinde
offer-ahead-at = { $age } · bu sayfanın ilerisinde
offer-behind-at = { $age } · bu sayfanın gerisinde
offer-go-there = Oraya git
offer-stay-here = Burada kal
sync-pill-go-there = { $device }: s. { $page } · Oraya git
image-fit = Sığdır
bookmark-remove-title = Yer imi ve notu kaldırılsın mı?
bookmark-remove-several-message = Bu sayfada birkaç yer imi var ve birinde not var. Kaldırırsanız not da silinir.
bookmark-remove-one-message = Bu yer iminin bir notu var. Yer imini kaldırırsanız not da silinir.
bookmark-remove-action = Kaldır
search-title = Kitapta ara
search-placeholder = Kelime ya da ifade
search-submit = Ara
search-return = Dön
search-return-page = { $page }. sayfaya dön
search-result-page = { $chapter } · s. { $page }
search-results = Sonuç
search-show-bar = Çubuğu göster
search-counter = { $current } / { $total }
search-prompt = Bir kelime ya da ifade yazın
search-error = Bu kitapta aranamadı: { $error }
search-searching = Aranıyor… %{ $percent }
search-searching-matches =
    { $count ->
       *[other] { $count } eşleşme
    } şimdiye kadar · %{ $percent }
search-no-matches = “{ $query }” için eşleşme yok
search-matches =
    { $count ->
       *[other] { $count } eşleşme
    }
search-first-matches =
    { $count ->
       *[other] İlk { $count } eşleşme
    }
notes-title = Notlar
notes-note-title = Not
notes-bookmark-label = Yer imi
notes-not-ready = Vurgular henüz kaydedilemiyor. Birazdan yeniden deneyin.
notes-highlight-missing = Bu vurgu artık burada değil.
notes-filter-all = Tümü
notes-filter-highlights = Vurgular
notes-filter-bookmarks = Yer imleri
notes-import-button = KOReader’dan içe aktar
notes-export = Dışa aktar
notes-exporting = Dışa aktarılıyor…
notes-exported-to = { $path } konumuna aktarıldı
notes-export-error = Dışa aktarılamadı: { $error }
notes-jump-passage = Pasaja git
notes-jump-page = Sayfaya git
notes-remove = Kaldır
notes-add-note = Not ekle
notes-edit-note = Notu düzenle
notes-delete-note = Notu sil
notes-adjust = Ayarla
notes-retry-saving = Kaydetmeyi yeniden dene
notes-koreader-path-placeholder = KOReader meta veri yolu
notes-write-placeholder = Bir not yazın
notes-locating = Konum bulunuyor…
notes-unresolved = Çözülmemiş
notes-row-note = Not: { $note }
notes-blank-page = Metni olmayan bir sayfa
notes-page-short = s. { $page }
notes-page-with-book = s. { $screen } (kitap { $book })
notes-no-color-highlights = { $color } vurgu yok
notes-empty-highlights = Henüz vurgu yok
notes-empty-bookmarks = Henüz yer imi yok
notes-empty-all = Henüz vurgu ya da yer imi yok
notes-loading = Notlar yükleniyor…
notes-load-error = Vurgular yüklenemedi: { $error }
notes-saved = Kaydedildi
notes-saved-after-retry = Yeniden denemeden sonra kaydedildi
notes-save-error = Vurgular ve notlar kaydedilemedi: { $error }
notes-bookmark-error = Sayfaya yer imi eklenemedi: { $error }
notes-limit-note = Bir not en fazla { $limit } karakter tutabilir.
notes-import-validating = Okunuyor ve doğrulanıyor…
notes-import-error =
    Bu içe aktarma önizlenemedi: { $error }

    Devam etmek için yeniden önizleyin.
notes-import-path-changed = Yol değişti. İçeriğini görmek için yeni dosyayı önizleyin.
notes-import-choose-file = Bir metadata.epub.lua dosyası seçin ve içe aktarmayı önizleyin.
notes-import-confirm = İçe aktarmayı onayla
notes-import-preview = İçe aktarmayı önizle
notes-import-text-changed = Metin düzeni değişti. İçe aktarmayı yeniden önizleyin.
notes-import-highlights-changed = Vurgular değişti. İçe aktarmayı yeniden önizleyin.
notes-import-summary =
    Yeni: { $highlights ->
       *[other] { $highlights } vurgu
    }, { $bookmarks ->
       *[other] { $bookmarks } yer imi
    } · { $duplicates } zaten içe aktarılmış · { $unresolved } çözülmemiş · { $unsupported } desteklenmiyor
notes-import-unresolved-highlights = Çözülmemiş vurgular sayfasız içe aktarılır.
notes-import-unresolved-bookmarks = Çözülmemiş yer imleri dışarıda bırakılır.
notes-import-one-way = Tek yönlü içe aktarma. KOReader dosyaları değişmeden kalır.
extend-previous = Önceki
extend-next = Sonraki
extend-done = Tamam
extend-save = Kaydet
extend-cancel = İptal

## Home, Books, Library & Book Details (#31)

common-delete = Sil
book-author-unknown = Yazar bilinmiyor
book-details-author = Yazar: { $author }
book-details-file = Dosya: { $path }
book-details-format = Biçim: { $format }
book-details-language = Dil: { $language }
book-details-metadata-error = Meta veri hatası: { $error }
book-details-series = Seri: { $series }
book-details-status = Durum: { $status }
book-details-status-pinned = Durum: { $status } (Ana sayfaya sabitlendi)
book-details-status-removed = Durum: { $status } (Ana sayfadan kaldırıldı)
book-details-title = Ayrıntılar
book-stats-days-read = Okunan gün: { $days }
book-stats-first-read = İlk okunma: { $date }
book-stats-heading = Okuma istatistikleri
book-stats-pace = Okuma hızı: dakikada { $pace } kelime
book-stats-pages-read = Okunan sayfa: { $pages }
book-stats-time-read = Okuma süresi: { $duration }
book-status-did-not-finish = Yarım bırakıldı
book-status-finished = Bitti
book-status-new = Yeni
book-status-rereading = yeniden okunuyor %{ $percent }
home-card-library = Kitaplık
home-card-stats = Okuma istatistikleri
home-card-stats-short = İstatistik
home-choose-folders = Klasörleri seç
home-continue-reading = Okumaya devam et
home-crash-details = Ayrıntılar
home-crash-help = Wi-Fi aktarımı → Dosyalar → Raporlar yolundan (ya da USB üzerinden) kopyalayıp bir hata raporuna ekleyin. Cihazın tüm ayrıntıları için Ayarlar → Yardım → Sorun raporu oluştur’u kullanın.
home-crash-notice = Verso beklenmedik şekilde kapandı. Bir rapor kaydedildi.
home-crash-saved-to = Sorun raporu şuraya kaydedildi:
home-crash-title = Verso beklenmedik şekilde kapandı
home-finding-books = Kitaplarınız bulunuyor
home-finding-books-ellipsis = Kitaplarınız bulunuyor…
home-folder-missing = Verso kitaplık klasörünüzü bulamıyor. Adı değiştirilmiş, taşınmış ya da silinmiş olabilir.
home-no-books = Henüz kitap yok. Verso; EPUB, PDF, FB2, çizgi roman, Markdown ve metin dosyalarını okur.
home-open-library-prompt = Okumaya başlamak için Kitaplık’tan bir kitap açın
home-recent-heading = Son kitaplar
home-send-books = Wi-Fi üzerinden kitap gönder
home-start-reading = Okumaya başla
home-stats-goal-met = Hedef tamam · { $amount }
home-stats-goal-met-short = Bugün hedef tamam
home-stats-goal-min = Bugün { $done }/{ $goal }
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
       *[other] { $done }/{ $goal } sayfa
    }
home-stats-goal-pages-today =
    { $count ->
       *[other] Bugün { $done } / { $goal } sayfa
    }
home-stats-none-week = Bu hafta yok
home-stats-none-yet = Henüz okuma yok
home-stats-pages-week = Bu hafta { $amount }
home-stats-today = Bugün { $duration }
home-stats-week = Bu hafta { $duration }
home-title = Ana sayfa
home-update-action = Güncelle
home-update-available = Verso { $version } kullanılabilir
home-update-from-file = Dosyadan Verso { $version }
library-action-delete = Sil
library-action-delete-dots = Sil…
library-action-details = Ayrıntılar
library-action-folder-details = Ayrıntılar
library-action-mark-all-finished = Tümünü bitti olarak işaretle
library-action-mark-all-unfinished = Tümünü bitmemiş olarak işaretle
library-action-mark-dnf = Yarım bırakıldı olarak işaretle
library-action-mark-finished = Bitti olarak işaretle
library-action-mark-unfinished = Bitmemiş olarak işaretle
library-action-move = Taşı
library-action-new-folder = Yeni klasör…
library-action-open = Aç
library-action-paste = Yapıştır
library-action-pin = Ana sayfaya sabitle
library-action-remove-home = Ana sayfadan kaldır
library-action-rename = Yeniden adlandır…
library-action-search-folder = Bu klasörde ara
library-action-search-group = Bu grupta ara
library-action-select = Seç
library-action-select-all = Tümü
library-action-synopsis = Özet
library-action-unpin = Ana sayfadan sabitlemeyi kaldır
library-add-books-hint = Kitap ekleyin, sonra Yenile’ye dokunun.
library-clash-apply-all = Kalanlara uygula
library-clash-book = “{ $name }” ya da onun KOReader verisi burada zaten var.
library-clash-file = “{ $name }” burada zaten var.
library-clash-folder = Burada “{ $name }” adlı bir klasör zaten var.
library-clash-keep-both = İkisini de tut
library-clash-skip = Atla
library-clash-title = Bu ad zaten kullanılıyor
library-count-items =
    { $count ->
       *[other] { $count } öğe
    }
library-count-other-files =
    { $count ->
       *[other] { $count } başka dosya
    }
library-count-results =
    { $count ->
       *[other] { $count } sonuç
    }
library-counting-folder = Klasör içeriği sayılıyor…
library-counting-selection = Seçilen öğeler sayılıyor…
library-create-button = Oluştur
library-delete-book-body = “{ $title }” ve okuma ilerlemesi bu cihazdan kaldırılacak.
library-delete-book-error = Kitap silinemedi: { $error }
library-delete-book-title = Kitap silinsin mi?
library-delete-books-with-progress =
    { $count ->
       *[other] { $count } kitap ve okuma ilerlemeleri
    }
library-delete-folder-body = “{ $name }” ve içindeki her şey bu cihazdan kaldırılacak: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] Boş “{ $name }” klasörü bu cihazdan kaldırılacak.
        [1] “{ $name }” ve içindeki boş klasör bu cihazdan kaldırılacak.
       *[other] “{ $name }” ve içindeki { $count } boş klasör bu cihazdan kaldırılacak.
    }
library-delete-folder-partial = { $error }. Durmadan önce { $books } kitap kaldırıldı.
library-delete-folder-title = Klasör silinsin mi?
library-delete-selection-body = { $items } bu cihazdan kaldırılacak.
library-delete-selection-title = Seçim silinsin mi?
library-delete-selection-with-folders = Seçim ve klasörlerindeki her şey bu cihazdan kaldırılacak: { $items }.
library-deleted-book-keep-sidecar = “{ $name }” silindi, ama KOReader verisi kaldırılamadı
library-deleted-items = { $items } silindi
library-deleted-items-sidecars = { $items } silindi ({ $books } KOReader verisi korundu)
library-deleted-name = “{ $name }” silindi
library-deleted-partial-header = { $total } öğeden { $deleted } tanesi silindi:
library-deleted-sidecars-stayed = Silindi, ama KOReader verileri yerinde kaldı:
library-deleting = Siliniyor…
library-deleting-items = { $items } siliniyor…
library-deletion-incomplete-title = Silme tamamlanmadı
library-empty = Boş
library-empty-books = Henüz kitap yok
library-empty-folder = Bu klasör boş
library-empty-genres = Tür yok. Türler kitapların kendi etiketlerinden gelir: EPUB konuları, calibre etiketleri, Markdown etiketleri.
library-empty-group = Bu grup boş
library-empty-series = Seri yok. Seriler EPUB, FB2 ve calibre meta verilerinden gelir.
library-finding-books = Kitaplar bulunuyor
library-finding-books-ellipsis = Kitaplar bulunuyor…
library-folder-books-including-subfolders = { $books }, alt klasörler dahil
library-folder-created = Klasör oluşturuldu
library-folder-details-title = Klasör ayrıntıları
library-folder-name-placeholder = Klasör adı
library-folder-path = Klasör yolu
library-folder-renamed = Klasörün adı değiştirildi
library-go-to-page = Sayfaya git
library-loading-states = Okuma durumları yükleniyor…
library-mark-confirm-finished = Bitti olarak işaretle
library-mark-confirm-unfinished = Bitmemiş olarak işaretle
library-mark-folder-finished-body =
    { $count ->
       *[other] “{ $name }” ve alt klasörlerindeki { $count } kitap bitti olarak işaretlensin mi? Okuma konumları korunur.
    }
library-mark-folder-finished-title = Klasör bitti olarak işaretlensin mi?
library-mark-folder-finished-unknown-body = “{ $name }” ve alt klasörlerindeki kitaplar bitti olarak işaretlensin mi? Okuma konumları korunur.
library-mark-folder-unfinished-body =
    { $count ->
       *[other] “{ $name }” ve alt klasörlerindeki { $count } kitap bitmemiş olarak işaretlensin mi? Kaldıkları yere döner.
    }
library-mark-folder-unfinished-title = Klasör bitmemiş olarak işaretlensin mi?
library-mark-folder-unfinished-unknown-body = “{ $name }” ve alt klasörlerindeki kitaplar bitmemiş olarak işaretlensin mi? Kaldıkları yere döner.
library-mark-group-finished-body =
    { $count ->
       *[other] “{ $name }” içindeki { $count } kitap bitti olarak işaretlensin mi? Okuma konumları korunur.
    }
library-mark-group-finished-title = Tümü bitti olarak işaretlensin mi?
library-mark-group-finished-unknown-body = “{ $name }” içindeki kitaplar bitti olarak işaretlensin mi? Okuma konumları korunur.
library-mark-group-unfinished-body =
    { $count ->
       *[other] “{ $name }” içindeki { $count } kitap bitmemiş olarak işaretlensin mi? Kaldıkları yere döner.
    }
library-mark-group-unfinished-title = Tümü bitmemiş olarak işaretlensin mi?
library-mark-group-unfinished-unknown-body = “{ $name }” içindeki kitaplar bitmemiş olarak işaretlensin mi? Kaldıkları yere döner.
library-marked-dnf = Yarım bırakıldı olarak işaretlendi
library-marked-finished = Bitti olarak işaretlendi
library-marked-group-finished = “{ $name }” içindeki { $books } bitti olarak işaretlendi
library-marked-group-partial = Kitap durumu kaydedilemedi: { $error }. { $books } işaretlendi.
library-marked-group-unfinished = “{ $name }” içindeki { $books } bitmemiş olarak işaretlendi
library-marked-unfinished = Bitmemiş olarak işaretlendi
library-marking-progress = “{ $name }” işaretleniyor…
library-missing-folders-line1 =
    { $count ->
        [1] Verso “{ $paths }” kitaplık klasörünü bulamıyor. Adı değiştirilmiş, taşınmış ya da silinmiş olabilir.
       *[other] Verso “{ $paths }” kitaplık klasörlerini bulamıyor. Adları değiştirilmiş, taşınmış ya da silinmiş olabilir.
    }
library-missing-folders-line2 =
    { $count ->
        [1] Klasörü yeniden seçin, ya da geri geldiyse Yenile’ye dokunun.
       *[other] Klasörleri yeniden seçin, ya da geri geldilerse Yenile’ye dokunun.
    }
library-move-cancelled =
    { $skipped ->
        [0] { $total } öğeden { $moved } tanesi taşındı · geri kalanı yerinde bırakıldı
       *[other] { $total } öğeden { $moved } tanesi taşındı · { $skipped } atlandı · geri kalanı yerinde bırakıldı
    }
library-move-failed-header =
    { $skipped ->
        [0] Durmadan önce { $total } öğeden { $moved } tanesi taşındı.
       *[other] Durmadan önce { $total } öğeden { $moved } tanesi taşındı ({ $skipped } atlandı).
    }
library-move-incomplete-title = Taşıma tamamlanmadı
library-move-partial-toast = Durmadan önce { $total } öğeden { $moved } tanesi taşındı
library-moved-items =
    { $skipped ->
        [0] { $items } taşındı
       *[other] { $items } taşındı · { $skipped } atlandı
    }
library-new-folder-title = Yeni klasör
library-no-books-found-in = { $paths } içinde kitap bulunamadı.
library-no-books-short = Kitap yok
library-open-book-removed = Kitap kaldırıldı
library-open-state-unreadable = Bu kitabın kayıtlı konumu okunamadı. Birazdan yeniden deneyin.
library-page-of = Sayfa { $page } / { $pages }
library-paste-choose-dest = Bir hedef klasör seçin
library-paste-choose-other = Başka bir klasör seçin
library-paste-inside-moving = Taşınan bir klasörün içine yapıştırılamaz
library-paste-or-cancel-first = Önce yapıştırın ya da iptal edin
library-pin-limit = En fazla { $max } kitap sabitlenebilir. Önce birinin sabitlemesini kaldırın.
library-pinned = Ana sayfaya sabitlendi
library-removed-from-home = Ana sayfadan kaldırıldı
library-rename-button = Yeniden adlandır
library-rename-folder-title = Klasörü yeniden adlandır
library-row-dnf = Yarım
library-save-choices-error = Sıralama ve görünüm kaydedilemedi: { $error }
library-save-nav-error = Kitaplık gezinmesi kaydedilemedi: { $error }
library-save-status-error = Kitap durumu kaydedilemedi: { $error }
library-scanning = Taranıyor…
library-scope-author = Bu yazar
library-scope-folder = Bu klasör
library-scope-genre = Bu tür
library-scope-group = Bu grup
library-scope-series = Bu seri
library-search-empty-scope = Bu kapsamda kitap yok.
library-search-no-match = Eşleşen kitap yok. Başka bir başlık, yazar ya da dosya adı deneyin.
library-search-placeholder = Başlık, yazar, seri ya da tür
library-search-title = Ara
library-selection-changed = Seçim değişti; yeniden seçin
library-selection-count =
    { $count ->
       *[other] { $count } seçili
    }
library-selection-moving = { $items } taşınıyor
library-selection-word = seçili
library-starts-with = { $start } ile başlıyor
library-synopsis-empty = Bu kitabın özeti yok
library-synopsis-empty-sheet = Bu kitabın özeti yok.
library-synopsis-error = Özet okunamadı: { $error }
library-synopsis-title = Özet
library-title = Kitaplık
library-unpinned = Ana sayfadan sabitlemesi kaldırıldı
library-updated = Kitaplık güncellendi
library-view-label = Görünüm
library-view-list = Liste
library-view-tiles = Kutucuklar
