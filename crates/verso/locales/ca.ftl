### Verso UI Localization (Catalan)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Català
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = Cancel·la
action-done = Fet
action-ok = D’acord
action-reset-default = Restableix els valors per defecte
action-save = Desa
common-cancel = Cancel·la
common-cancelling = S’està cancel·lant…
common-close = Tanca
common-details = Detalls
common-ok = D’acord
common-try-again = Torna-ho a provar
switch-off = Desactivat
switch-on = Activat

## Shared Formatting: Months & Dates

month-short-1 = gen.
month-short-2 = febr.
month-short-3 = març
month-short-4 = abr.
month-short-5 = maig
month-short-6 = juny
month-short-7 = jul.
month-short-8 = ag.
month-short-9 = set.
month-short-10 = oct.
month-short-11 = nov.
month-short-12 = des.
month-long-1 = gener
month-long-2 = febrer
month-long-3 = març
month-long-4 = abril
month-long-5 = maig
month-long-6 = juny
month-long-7 = juliol
month-long-8 = agost
month-long-9 = setembre
month-long-10 = octubre
month-long-11 = novembre
month-long-12 = desembre
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = de gener
month-genitive-2 = de febrer
month-genitive-3 = de març
month-genitive-4 = d’abril
month-genitive-5 = de maig
month-genitive-6 = de juny
month-genitive-7 = de juliol
month-genitive-8 = d’agost
month-genitive-9 = de setembre
month-genitive-10 = d’octubre
month-genitive-11 = de novembre
month-genitive-12 = de desembre
date-release = { $day } { $month } de { $year }
clock-date = { $day } { $month } de { $year }
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } a. m.
clock-pm = { $time } p. m.
clock-since-today = avui a les { $time }
clock-since-yesterday = ahir a les { $time }
clock-since-month-day = el { $day } { $month }
clock-since-date = el { $day } { $month } de { $year }
clock-ago-today = avui
clock-ago-yesterday = ahir
clock-ago-days =
    { $count ->
        [one] fa { $count } dia
       *[other] fa { $count } dies
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = < 1 min
duration-min = { $minutes } min
duration-hours = { $hours } h
duration-hours-min = { $hours } h { $minutes } min
size-gb = { $value } GB
size-mb = { $value } MB
book-series-number = { $series } · Llibre { $number }
browse-folders = Carpetes
browse-all-books = Tots els llibres
browse-authors = Autors
browse-series = Sèries
browse-genres = Gèneres
browse-status = Estat
browse-count-folders =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetes
    }
browse-count-books =
    { $count ->
        [one] { $count } llibre
       *[other] { $count } llibres
    }
browse-count-authors =
    { $count ->
        [one] { $count } autor
       *[other] { $count } autors
    }
browse-count-series =
    { $count ->
        [one] { $count } sèrie
       *[other] { $count } sèries
    }
browse-count-genres =
    { $count ->
        [one] { $count } gènere
       *[other] { $count } gèneres
    }
browse-count-groups =
    { $count ->
        [one] { $count } grup
       *[other] { $count } grups
    }
status-reading = Llegint
status-unread = No llegit
status-finished = Acabat
status-did-not-finish = Abandonat
library-unknown-author = Autor desconegut
library-standalones = Llibres sense sèrie
library-count-standalones =
    { $count ->
        [one] { $count } llibre sense sèrie
       *[other] { $count } llibres sense sèrie
    }
library-language-unknown = Desconegut
library-language-detected = { $language } (detecció automàtica)
library-language-detected-tagged = { $language } (detecció automàtica; a les metadades: { $tagged })
language-name-af = afrikaans
language-name-ak = àkan
language-name-sq = albanès
language-name-am = amhàric
language-name-ar = àrab
language-name-hy = armeni
language-name-az = àzeri
language-name-eu = basc
language-name-be = belarús
language-name-bn = bengalí
language-name-bs = bosnià
language-name-br = bretó
language-name-bg = búlgar
language-name-my = birmà
language-name-ca = català
language-name-zh = xinès
language-name-hr = croat
language-name-cs = txec
language-name-da = danès
language-name-nl = neerlandès
language-name-en = anglès
language-name-eo = esperanto
language-name-et = estonià
language-name-fo = feroès
language-name-fi = finès
language-name-fr = francès
language-name-fy = frisó
language-name-gl = gallec
language-name-ka = georgià
language-name-de = alemany
language-name-el = grec
language-name-gu = gujarati
language-name-he = hebreu
language-name-hi = hindi
language-name-hu = hongarès
language-name-is = islandès
language-name-id = indonesi
language-name-ga = irlandès
language-name-it = italià
language-name-ja = japonès
language-name-jv = javanès
language-name-kn = kannada
language-name-kk = kazakh
language-name-km = khmer
language-name-ko = coreà
language-name-ky = kirguís
language-name-lo = lao
language-name-la = llatí
language-name-lv = letó
language-name-lt = lituà
language-name-lb = luxemburguès
language-name-mk = macedoni
language-name-ms = malai
language-name-ml = malaiàlam
language-name-mt = maltès
language-name-mr = marathi
language-name-mn = mongol
language-name-ne = nepalès
language-name-no = noruec
language-name-nb = noruec bokmål
language-name-nn = noruec nynorsk
language-name-oc = occità
language-name-or = odia
language-name-fa = persa
language-name-pl = polonès
language-name-pt = portuguès
language-name-pa = panjabi
language-name-ro = romanès
language-name-ru = rus
language-name-gd = gaèlic escocès
language-name-sr = serbi
language-name-sn = xona
language-name-si = singalès
language-name-sk = eslovac
language-name-sl = eslovè
language-name-es = castellà
language-name-sw = suahili
language-name-sv = suec
language-name-tl = tagal
language-name-tg = tadjik
language-name-ta = tàmil
language-name-tt = tàtar
language-name-te = telugu
language-name-th = tailandès
language-name-tr = turc
language-name-tk = turcman
language-name-uk = ucraïnès
language-name-ur = urdú
language-name-uz = uzbek
language-name-vi = vietnamita
language-name-cy = gal·lès
language-name-yi = ídix
language-name-zu = zulu
sort-title = Títol
sort-author = Autor
sort-series = Sèrie
sort-recently-read = Llegit recentment
sort-recently-added = Afegit recentment
bar-item-chapter-title = Títol del capítol
bar-item-chapter-pages-left = Capítol i pàg. restants
bar-item-book-title = Títol del llibre
bar-item-author = Autor
bar-item-pages-left = Pàg. restants (capítol)
bar-item-page-in-chapter = Pàgina del capítol
bar-item-time-left-chapter = Temps restant capítol
bar-item-percent = Percentatge
bar-item-page-total = Pàgina / total
bar-item-book-page = Pàgina del llibre
bar-item-time-left-book = Temps restant llibre
bar-item-clock-24 = Rellotge (24 h)
bar-item-clock-12 = Rellotge (12 h)
bar-item-battery = Bateria
reader-bar-pages-left =
    { $count ->
        [one] falta { $count } pàg.
       *[other] falten { $count } pàg.
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
        [one] falta { $count } pàg.
       *[other] falten { $count } pàg.
    }
reader-bar-time-left-chapter = { $time } restants del capítol
reader-bar-time-left-book = { $time } restants del llibre
annotation-style-highlight = Ressaltat
annotation-style-underline = Subratllat
annotation-style-strikethrough = Ratllat
color-yellow = Groc
color-orange = Taronja
color-blue = Blau
color-pink = Rosa
color-green = Verd
auto-rotate-off = Desactivat
auto-rotate-portrait = Vertical
auto-rotate-landscape = Horitzontal
auto-rotate-all = Qualsevol

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = La Wi-Fi està desactivada. Activa-la per comprovar si hi ha actualitzacions.
update-err-not-connected = La Wi-Fi encara no s’ha connectat a cap xarxa.
update-err-no-connection = No s’ha pogut establir la connexió Wi-Fi. Comprova que tinguis una xarxa desada a l’abast.
update-err-timeout = El servidor d’actualitzacions ha trigat massa a respondre.
update-err-unreachable = No s’ha pogut contactar amb el servidor d’actualitzacions. La xarxa està connectada?
update-err-tls = No s’ha pogut establir una connexió segura. Comprova la data i l’hora del { $device }.
update-err-not-found = No s’ha trobat cap actualització al servidor.
update-err-http-status = Hi ha hagut un problema amb el servidor d’actualitzacions (error { $code }).
update-err-too-large = El servidor d’actualitzacions ha enviat un fitxer més gran del que s’esperava.
update-err-insecure = L’adreça d’actualització no és segura (HTTPS).
update-err-fetch-other = No s’ha pogut baixar la informació de la versió.
update-err-no-keys = Aquesta compilació no té claus de verificació i no pot comprovar si hi ha actualitzacions.
update-err-needs-newer = Aquesta versió requereix un Verso més recent. Instal·la’l manualment.
update-err-manifest = La informació de la versió està malmesa.
update-err-unsigned = La versió no està signada per Verso i s’ha ignorat.
update-err-stale = El servidor ha ofert una versió més antiga que l’anterior i s’ha ignorat.
update-err-unread = No s’ha pogut llegir el registre d’actualitzacions de Verso. Torna-ho a provar d’aquí a un minut.
update-err-unknown = L’última comprovació ha fallat.
update-status-checking = S’està comprovant…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = S’ha intentat { $tried }: { $error }
update-status-error-checked = { $error } S’ha comprovat per última vegada { $checked }.
update-status-error-tried-checked = S’ha intentat { $tried }: { $error } S’ha comprovat per última vegada { $checked }.
update-status-available = Ja està disponible Verso { $version } (baixada de { $size }).
update-status-available-checked = Ja està disponible Verso { $version } (baixada de { $size }). Comprovat { $checked }.
update-status-available-skipped = Ja està disponible Verso { $version } (baixada de { $size }). T’has saltat aquesta versió.
update-status-available-skipped-checked = Ja està disponible Verso { $version } (baixada de { $size }). T’has saltat aquesta versió. Comprovat { $checked }.
update-status-from-file = Ja pots instal·lar Verso { $version } des d’un fitxer del { $device }.
update-status-from-file-blocked = Verso { $version } és al { $device }, però falten fitxers per instal·lar-lo.
update-status-up-to-date = Al dia. Comprovat { $checked }.
update-status-never-checked = Encara no s’ha comprovat.
update-dl-title-wifi-off = La Wi-Fi està desactivada
update-dl-title-not-connected = La Wi-Fi no està connectada
update-dl-title-no-connection = No s’ha pogut establir la connexió Wi-Fi
update-dl-title-tls = No s’ha pogut establir una connexió segura
update-dl-title-server = No s’ha pogut contactar amb el servidor d’actualitzacions
update-dl-title-verification = L’actualització no ha superat la verificació
update-dl-title-refused = No es pot instal·lar aquesta actualització
update-dl-title-unread = No s’ha pogut llegir el registre d’actualitzacions
update-dl-title-low-battery = Queda poca bateria
update-dl-title-no-space = No hi ha prou espai
update-dl-title-up-to-date = Ja està al dia
update-dl-title-newer = Ha sortit una versió més recent
update-dl-title-update-first = Actualitza Verso primer
update-dl-title-already-installed = Ja està instal·lat
update-dl-title-unavailable = No disponible
update-dl-title-already-removed = Ja s’ha suprimit
update-dl-title-stopped = La baixada s’ha interromput
update-dl-title-save = No s’ha pogut desar l’actualització
update-dl-title-cancelled = Actualització cancel·lada
update-dl-err-wifi-off = Activa la Wi-Fi a Configuració → Wi-Fi i transferència i torna-ho a provar.
update-dl-err-not-connected = La Wi-Fi està activada, però encara no s’ha connectat a cap xarxa. Torna-ho a provar d’aquí a un moment.
update-dl-err-manifest = La informació de la versió estava malmesa i no s’ha baixat res. Torna-ho a provar més endavant.
update-dl-err-unsigned = La versió no està signada per Verso i no s’ha baixat res.
update-dl-err-low-battery = La bateria és al { $percent } %. Carrega-la fins al { $min } % o connecta un carregador per actualitzar.
update-dl-err-no-space = L’actualització necessita { $size } més d’espai al { $device }. Suprimeix alguns llibres i torna-ho a provar.
update-dl-err-disk-full = L’emmagatzematge del { $device } s’ha omplert durant la baixada. Suprimeix alguns llibres i torna-ho a provar.
update-dl-err-up-to-date = Verso ja està al dia.
update-dl-err-release-changed = Mentrestant ha sortit Verso { $version }. Torna a actualitzar per obtenir-lo.
update-dl-err-module-update-first = Aquesta baixada requereix la versió més recent de Verso. Actualitza Verso i torna-ho a provar.
update-dl-err-module-installed = Aquesta baixada ja està instal·lada.
update-dl-err-module-unknown = Aquesta baixada ja no està disponible.
update-dl-err-not-installed = Aquesta baixada no està instal·lada.
update-dl-err-network = La baixada s’ha interromput. Torna-ho a provar per reprendre-la.
update-dl-err-damaged = L’actualització baixada estava malmesa i no s’ha canviat res. Torna-ho a provar més endavant.
update-dl-err-storage = No s’ha pogut desar l’actualització al { $device }.
update-dl-err-cancelled = Actualització cancel·lada.
update-dl-title-part-damaged = Un fitxer copiat està malmès
update-dl-title-files-changed = Un fitxer ha canviat
update-dl-title-blocked = Falten fitxers
update-dl-err-part-damaged = El fitxer { $file } està malmès i no s’ha canviat res. Torna’l a copiar.
update-dl-err-files-changed = El fitxer ha canviat o s’ha suprimit. Torna’l a copiar al { $device }.
update-dl-err-blocked = Primer copia { $files } a la mateixa carpeta que l’actualització.
dict-dl-err-not-found = No s’ha trobat la llista de diccionaris al servidor.
dict-dl-err-http-status = Hi ha hagut un problema amb el servidor de diccionaris (error { $code }).
dict-dl-err-unreachable = No s’ha pogut contactar amb el servidor de diccionaris. La xarxa està connectada?
dict-dl-err-catalog-newer = La llista de diccionaris requereix una versió més recent de Verso.
dict-dl-err-catalog-damaged = La llista de diccionaris està malmesa.
dict-dl-err-catalog-unsigned = La llista de diccionaris no està signada per Verso i s’ha ignorat.
dict-dl-err-stale = El servidor ha enviat una llista de diccionaris més antiga i s’ha ignorat.
dict-dl-err-not-offered = Aquest diccionari ja no està disponible.
dict-dl-err-update-verso = Aquest diccionari requereix Verso { $version } o posterior.
dict-dl-err-low-battery = La bateria és al { $percent } %. Carrega-la fins al { $min } % o connecta un carregador.
dict-dl-err-no-space = Calen { $needed } lliures i n’hi ha { $free }. Suprimeix primer alguns llibres o diccionaris.
dict-dl-err-disk-full = S’ha esgotat l’espai d’emmagatzematge. Allibera’n una mica i torna-ho a provar.
dict-dl-err-download = La baixada s’ha interromput. Torna-ho a provar per reprendre-la.
dict-dl-err-damaged = La baixada estava malmesa i no s’ha instal·lat res. Torna-ho a provar.
dict-dl-err-storage = No s’ha pogut desar el diccionari: { $error }
dict-dl-err-not-installed = Aquest diccionari no està instal·lat.
dict-dl-err-cancelled = S’ha cancel·lat.
sync-err-unauthorized = El nom d’usuari o la contrasenya no són correctes
sync-err-forbidden = El servidor ha denegat l’accés
sync-err-too-many-requests = El servidor està ocupat
sync-err-status = El servidor ha respost amb el codi { $code }
sync-err-network = No s’ha pogut contactar amb el servidor: { $error }
sync-err-unreadable = No s’ha pogut llegir la resposta del servidor
sync-err-not-sync-server = L’adreça ha respost, però no com a servidor de sincronització: comprova l’adreça
sync-err-conflict = Un altre dispositiu té una posició més recent
sync-err-not-kept = El servidor no ha desat la posició: comprova l’adreça i el nom d’usuari
sync-err-off = La sincronització del progrés està desactivada
sync-err-no-login = No s’han configurat les credencials del servidor
sync-err-storage = No s’ha pogut llegir l’estat de sincronització desat
sync-addr-spaces = L’adreça no pot contenir espais
sync-addr-scheme = Comença l’adreça amb https:// o http://
translate-key-too-long = La clau de l’API és massa llarga.
translate-key-invalid = No sembla una clau de l’API de DeepL.
net-err-wifi-off = No s’ha pogut desactivar la Wi-Fi
net-err-wifi-on = No s’ha pogut activar la Wi-Fi
net-err-bluetooth-switch = No s’ha pogut canviar l’estat del Bluetooth
net-err-bluetooth-on = No s’ha pogut activar el Bluetooth
net-err-bluetooth-off = No s’ha pogut desactivar el Bluetooth
net-err-wifi-ssh = No s’ha pogut canviar l’estat de la Wi-Fi o de l’SSH
net-err-ssh-stop-wifi-on = No s’ha pogut aturar l’SSH. La Wi-Fi continua activada.
net-err-ssh-start = No s’ha pogut iniciar l’SSH
net-err-ssh-stop = No s’ha pogut aturar l’SSH
ssh-not-installed = No està instal·lat (falta { $path })
ssh-no-keys = No hi ha claus SSH: afegeix-ne una a { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = Vols sortir de Verso?
exit-button = Surt
exit-message = Tornaràs a la pantalla d’inici del { $device }.
exit-ssh-title = L’SSH encara està actiu
exit-ssh-message = L’SSH continuarà actiu quan es tanqui Verso. Atura’l per tancar les connexions remotes o surt i deixa’l actiu.
exit-ssh-stopping = S’està aturant l’SSH…
exit-stop-and-exit = Atura i surt
exit-stop-ssh-failed = No s’ha pogut aturar l’SSH. Torna-ho a provar o tria «Surt».
exit-dictionary-busy = Encara s’està desant la configuració dels diccionaris. Torna-ho a provar d’aquí a un moment.
usb-title = USB connectat
usb-message =
    { $device ->
        [Kindle] Pots continuar llegint mentre es carrega el dispositiu. Surt de Verso per transferir llibres des de l’ordinador.
       *[other] Pots continuar llegint mentre es carrega el dispositiu. Torna al { $device } per connectar-te a l’ordinador i transferir llibres.
    }
usb-exit-button =
    { $device ->
        [Kindle] Surt per connectar-te a l’ordinador
       *[other] Torna al { $device }
    }
usb-keep-reading = Continua llegint
sleep-refused-downloading = No pot entrar en repòs mentre es baixa una actualització
sleep-refused-kept-awake = No pot entrar en repòs amb «Mantén el dispositiu actiu» activat
sleep-refused-failed = No s’ha pogut posar el { $device } en repòs
report-saved = Informe desat: { $name }
report-failed = No s’ha pogut crear l’informe de problemes
report-sheet-title = Informe del problema desat
report-sheet-saved =
    S’ha desat a:
    { $path }

    Copia’l des de Transferència per Wi-Fi → Fitxers → Informes (o per USB) i adjunta’l a un informe d’error. S’han eliminat els títols dels llibres.
screenshot-countdown =
    { $count ->
        [one] Captura d’aquí a { $count } segon: toca per cancel·lar
       *[other] Captura d’aquí a { $count } segons: toca per cancel·lar
    }
screenshot-still-saving = Encara s’està desant l’última captura
screenshot-save-failed = No s’ha pogut desar la captura
screenshot-saved = Captura desada: { $name }
screenshot-no-space = No hi ha prou espai per fer una captura
screenshot-frozen = No es pot desar mentre Verso es reinicia
toast-save-auto-rotate-failed = No s’ha pogut desar la rotació automàtica
toast-save-auto-brightness-failed = No s’ha pogut desar la brillantor automàtica
toast-auto-brightness-refused = El Kindle no ha activat la brillantor automàtica
toast-save-dark-mode-failed = No s’ha pogut desar el mode fosc
toast-save-page-animation-failed = No s’ha pogut desar l’animació del pas de pàgina
toast-save-page-buttons-failed = No s’ha pogut desar la configuració dels botons de pàgina
toast-save-orientation-failed = No s’ha pogut desar l’orientació
toast-creating-report = S’està creant l’informe de problemes…
toast-sync-setup-first = Configura primer la sincronització del progrés a Configuració
toast-syncing = S’està sincronitzant…
toast-synced = Sincronització completada
untested-title = Encara no s’ha provat en aquest { $device }
untested-message = Verso encara no s’ha provat al { $model }. Si detectes cap problema, ves a Configuració → Ajuda → Crea un informe de problemes.
developer-title = Desenvolupament
developer-keep-awake = Mantén el dispositiu actiu
developer-keep-awake-note = El { $device } no entrarà en repòs per inactivitat fins que es reiniciï. Mentrestant, el botó d’encesa i la funda amb funció de repòs no funcionaran.
developer-keep-awake-error = No s’ha pogut canviar l’opció «Mantén el dispositiu actiu»

## Top Drawer & Rotation

tile-dark-mode = Mode fosc
tile-orientation = Orientació
tile-refresh = Refresca
tile-transfer = Transferència per Wi-Fi
tile-transfer-short = Transferir
tile-calibre = Calibre
tile-settings = Paràmetres
tile-sleep = Suspèn
tile-exit = Surt
tile-report = Informe
tile-page-animation = Animació del pas de pàgina
tile-swap-page-buttons = Intercanvia els botons de pàgina
tile-sync = Sincronització del progrés
tile-screenshot = Captura
tile-about = Quant a
drawer-turning-on = S’està activant…
drawer-turning-off = S’està desactivant…
drawer-auto = Auto
drawer-on = Activat
drawer-off = Desactivat
drawer-checking = S’està comprovant…
drawer-unknown = Desconegut
drawer-starting = S’està iniciant…
drawer-stopping = S’està aturant…
drawer-unavailable = No disponible
drawer-locked = Bloquejat
drawer-clear-screen = Refresca la pantalla
drawer-web-app = Aplicació web
drawer-books-files = Llibres i fitxers
drawer-calibre-sub = Rep llibres
drawer-all-options = Totes les opcions
drawer-now = Ara
drawer-to-device = Al { $device }
drawer-problem-report = Informe del problema
drawer-ram-cpu = RAM i CPU
drawer-tile-animation = Animació
drawer-tile-swap-keys = Inverteix
drawer-tile-sync = Sincronitza
drawer-in-seconds = D’aquí a { $seconds } segons
drawer-wifi-off = La Wi-Fi està desactivada
drawer-waiting-wifi = S’està esperant la Wi-Fi…
drawer-light = Llum
drawer-auto-brightness = Auto
drawer-warmth = Calidesa
drawer-rotation = Rotació
drawer-problems = Problemes
orientation-portrait = Vertical
orientation-landscape = Horitzontal
orientation-flipped = Capgirada
orientation-upside-down = Capgirada
orientation-left = Esquerra
orientation-landscape-left = Horitzontal cap a l’esquerra
orientation-portrait-flipped = Vertical capgirada
orientation-landscape-flipped = Horitzontal capgirada
rotation-tap-top = Toca el costat que ha de quedar a dalt.
rotation-auto-rotate = Gir automàtic
keyboard-search = Cerca
pager-counter = { $current } de { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = No s’ha pogut compondre aquest text: { $error }
contents-title = Índex
contents-leave-notes-out = Exclou les notes del progrés
contents-loading = S’està carregant l’índex…
contents-empty = Aquest llibre no té índex
contents-count-in = Inclou en el progrés
contents-leave-out = Exclou del progrés
contents-page-position = p. { $label }
footnote-title = Nota
footnote-title-numbered = Nota { $label }
footnote-go-to = Ves a la nota
footnote-empty = Aquesta nota no té text.
page-view-title = Visualització de pàgina
page-view-view = Vista
page-view-crop = Retalla els marges
page-view-contrast = Contrast
page-view-page = Pàgina
page-view-width = Amplada
page-view-columns = Columnes
page-view-grid = Quadrícula
page-view-panels = Vinyetes
page-view-direction = De dreta a esquerra

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = Emmagatzematge del { $device }
folder-add-action = Afegeix aquesta carpeta
folder-use-instead = Fes servir aquesta carpeta
folder-overridden = Les carpetes de la biblioteca es defineixen amb VERSO_BOOKS.
folder-library-add-note = Els llibres d’aquesta carpeta i de les seves subcarpetes apareixeran a la biblioteca.
folder-library-narrow-note = La biblioteca mostrarà només aquesta carpeta en lloc de { $outer }.
folder-library-already = Aquesta carpeta ja és a la biblioteca.
folder-added = S’ha afegit { $name }
folder-library-uses = Ara la biblioteca fa servir { $name }
folder-save-library-error = No s’han pogut desar les carpetes de la biblioteca
folder-picker-title = Afegeix una carpeta
folder-open-error = No s’ha pogut obrir aquesta carpeta.
folder-up-to = Puja a { $folder }
folder-no-subfolders = No hi ha subcarpetes
folder-choice-no-books = Encara no hi ha llibres en aquest { $device }. Verso obre EPUB, PDF, FB2, TXT, còmics i Markdown, però no AZW3, KFX ni MOBI d’Amazon. Envia’n per Wi-Fi des d’un ordinador o un mòbil.
folder-choice-loose-cap = Hi ha més de 1.000 llibres a l’arrel del { $device }, fora de qualsevol carpeta. Verso no els hi cerca. Mou-los a una carpeta per USB o des de «Fitxers» a «Transferència per Wi-Fi».
folder-choice-loose =
    { $count ->
        [one] Hi ha { $count } llibre a l’arrel del { $device }, fora de qualsevol carpeta. Verso no l’hi cerca. Mou-lo a una carpeta per USB o des de «Fitxers» a «Transferència per Wi-Fi».
       *[other] Hi ha { $count } llibres a l’arrel del { $device }, fora de qualsevol carpeta. Verso no els hi cerca. Mou-los a una carpeta per USB o des de «Fitxers» a «Transferència per Wi-Fi».
    }
folder-choice-zero-books = No hi ha llibres
folder-choice-cap-books = Més de 1.000 llibres
folder-choice-books-count =
    { $count ->
        [one] { $count } llibre
       *[other] { $count } llibres
    }
folder-choice-koreader-home = Carpeta d’inici de KOReader
folder-choice-looking = S’estan cercant llibres al { $device }…
folder-choice-inside-chosen = És dins de { $folder }, que ja està seleccionada
folder-choice-keep-one = Conserva almenys una carpeta
dict-folder-verso-always = Aquesta és la carpeta de diccionaris de Verso, que sempre s’inclou.
dict-folder-already = Ja és a les carpetes de diccionaris amb el nom «{ $name }».
dict-folder-max = Verso pot cercar en { $max } carpetes com a màxim. Treu-ne una primer.
dict-folder-search-note = Verso cercarà diccionaris StarDict en aquesta carpeta i en les seves subcarpetes.
dict-folder-already-simple = Ja és a les carpetes de diccionaris.
dict-folder-save-error = No s’han pogut desar les carpetes de diccionaris
dict-folders-title = Carpetes de diccionaris
dict-folders-add-koreader = Afegeix la carpeta de KOReader
dict-folders-rescan = Torna a escanejar
dict-folders-downloads = Baixades
dict-folders-zero = No hi ha diccionaris
dict-folders-count =
    { $count ->
        [one] { $count } diccionari
       *[other] { $count } diccionaris
    }
dict-folders-not-installed = No instal·lat
dict-folders-not-found = No trobat
dict-folders-unreadable = No s’ha pogut llegir tot · { $count }
dict-folders-limit = Massa fitxers · { $count }
dict-folders-always-included = Sempre inclosa · { $status }
dict-folders-limit-detail = Verso ha deixat d’escanejar la carpeta. Pot ser que hi faltin alguns diccionaris.
dict-folders-verso-detail = Verso sempre cerca a la seva carpeta. Copia-hi els diccionaris StarDict, en qualsevol subcarpeta.
dict-folders-downloads-detail = Els diccionaris obtinguts a «Obtén diccionaris» s’instal·len aquí. Suprimeix-los des d’allà.
dict-folders-list-heading = Diccionaris:
dict-folders-config-error = No s’ha pogut llegir la configuració de les carpetes de diccionaris. Només se cerca a la carpeta de Verso. Si afegeixes una carpeta, substituiràs la configuració anterior. { $error }
dict-folders-note = Verso cerca en aquestes carpetes i les seves subcarpetes. Treure una carpeta de la llista no suprimeix cap fitxer. Toca una carpeta per veure’n els detalls.
dict-folder-removed = S’ha tret { $name }
ko-import-title = Importació des de KOReader
ko-import-action = Importa
ko-import-read-failed = No s’han pogut llegir les dades de KOReader.
ko-import-failed = No s’ha pogut importar des de KOReader.
ko-import-save-failed =
    { $imported }, però no s’ha pogut desar: { $error }.

    Torna a executar la importació per acabar la resta.
ko-import-scanning = S’estan llegint les dades de KOReader…
ko-import-scanning-progress = S’estan llegint les dades de KOReader… { $done } de { $total }
ko-import-importing-progress = S’està important el progrés… { $done } de { $total }
ko-import-importing-highlights = S’estan important els ressaltats… { $done } de { $total }
ko-import-done-none = No s’ha importat res de KOReader
ko-import-done-progress =
    { $count ->
        [one] S’ha importat el progrés de KOReader d’{ $count } llibre
       *[other] S’ha importat el progrés de KOReader de { $count } llibres
    }
ko-import-done-highlights =
    { $count ->
        [one] S’han importat els ressaltats de KOReader d’{ $count } llibre
       *[other] S’han importat els ressaltats de KOReader de { $count } llibres
    }
ko-import-done-both =
    { $progress ->
        [one] S’ha importat el progrés de KOReader d’{ $progress } llibre i els ressaltats de { $highlights }
       *[other] S’ha importat el progrés de KOReader de { $progress } llibres i els ressaltats de { $highlights }
    }
ko-import-partial-progress =
    { $total ->
        [one] S’ha importat el progrés de { $done } de { $total } llibre
       *[other] S’ha importat el progrés de { $done } de { $total } llibres
    }
ko-import-partial-highlights =
    { $highlights-total ->
        [one] S’han importat els ressaltats de { $highlights-done } de { $highlights-total } llibre
       *[other] S’han importat els ressaltats de { $highlights-done } de { $highlights-total } llibres
    }
ko-import-partial-both =
    { $total ->
        [one] S’ha importat el progrés de { $done } de { $total } llibre
       *[other] S’ha importat el progrés de { $done } de { $total } llibres
    } i { $highlights-total ->
        [one] els ressaltats de { $highlights-done } de { $highlights-total } llibre
       *[other] els ressaltats de { $highlights-done } de { $highlights-total } llibres
    }
ko-import-empty = No s’ha trobat cap dada de progrés ni cap ressaltat de KOReader.
ko-import-empty-note = KOReader desa el progrés i els ressaltats de cada llibre en una carpeta .sdr al costat del fitxer del llibre.
ko-import-found-progress =
    { $count ->
        [one] Progrés de KOReader: { $count } llibre
       *[other] Progrés de KOReader: { $count } llibres
    }
ko-import-not-started =
    { $count ->
        [one] { "    " }{ $count } no començat a Verso
       *[other] { "    " }{ $count } no començats a Verso
    }
ko-import-newer-ko =
    { $count ->
        [one] { "    " }{ $count } més recent a KOReader
       *[other] { "    " }{ $count } més recents a KOReader
    }
ko-import-newer-verso =
    { $count ->
        [one] { "    " }{ $count } més recent a Verso (es conserva)
       *[other] { "    " }{ $count } més recents a Verso (conservats)
    }
ko-import-up-to-date =
    { $count ->
        [one] { "    " }{ $count } al dia
       *[other] { "    " }{ $count } al dia
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } obert al lector (omès)
       *[other] { "    " }{ $count } oberts al lector (omesos)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } acabat
       *[other] { "    " }{ $count } acabats
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } abandonat
       *[other] { "    " }{ $count } abandonats
    }
ko-import-finished-and-dnf = { "    " }{ $finished } acabats, { $dnf } abandonats
ko-import-hl-count =
    { $count ->
        [one] { $count } ressaltat
       *[other] { $count } ressaltats
    }
ko-import-note-count =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notes
    }
ko-import-bm-count =
    { $count ->
        [one] { $count } punt de llibre
       *[other] { $count } punts de llibre
    }
ko-import-with-highlights =
    { $books ->
        [one] { $books } llibre amb ressaltats nous: { $kinds }
       *[other] { $books } llibres amb ressaltats nous: { $kinds }
    }
ko-import-unreadable =
    { $count ->
        [one] Llibre il·legible: { $names }
       *[other] { $count } llibres il·legibles: { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] Llibre il·legible: { $names } i { $more } més
       *[other] { $count } llibres il·legibles: { $names } i { $more } més
    }
ko-import-note-up-to-date = Res per importar: Verso ja ho té tot.
ko-import-note-one-way = Només s’importa: els fitxers de KOReader no canvien.

## Updates, Rollback & What's New

update-blocked = Inicia Verso de la manera habitual per instal·lar actualitzacions.
update-action = Actualitza
update-later = Més tard
update-skip = Omet aquesta versió
update-no-notes = No hi ha notes per a aquesta versió.
update-meta-line = Baixada de { $size } · publicada el { $date }
update-meta-two-lines =
    Baixada de { $size }
    Publicada { $date }
update-meta-file-line = Des d’un fitxer del { $device } · publicat el { $date }
update-meta-file-two-lines =
    Des d’un fitxer del { $device }
    Publicat el { $date }
update-file-parts = També s’instal·larà: { $names }
update-file-blocked = Primer copia { $files } a la mateixa carpeta que el ZIP o elimina la baixada a Baixades.
update-whats-new = Novetats
update-title = Actualització
downloads-title = Baixades
update-installing-module = S’està instal·lant { $name }
update-removing-module = S’està suprimint { $name }
update-waiting-check = S’està esperant que acabi la comprovació d’actualitzacions…
update-refused-title = No s’ha pogut reiniciar
update-refused-body = Verso no s’ha pogut tancar perquè no ha pogut desar l’estat de lectura. L’actualització ja s’ha baixat i s’instal·larà quan ho tornis a provar.
update-preparing = S’està preparant…
update-downloading-progress = S’està baixant… { $done } de { $total }
update-checking-files = S’estan comprovant els fitxers baixats…
update-updating = S’està actualitzant…
update-restarting = S’està reiniciant…
update-restarts-soon = Verso es reiniciarà d’aquí a un moment.
update-to-version = Actualitza a la versió { $version }
update-note-unchanged = No s’ha canviat res: Verso { $version } continua instal·lat.
update-note-kept = Es conserven els llibres, la configuració i les posicions de lectura.
update-note-restarts = Verso es reinicia automàticament quan acaba la baixada. Es conserven els llibres, la configuració i les posicions de lectura.
go-back-title = Vols tornar a Verso { $version }?
go-back-confirm = Torna a la versió anterior
go-back-message = Verso es reiniciarà amb la versió { $previous } i no tornarà a oferir la { $current }. Es conserven els llibres, la configuració i les posicions de lectura.
go-back-going = S’està restaurant la versió anterior…
rollback-reason-exit = S’ha aturat amb l’error { $code } durant l’inici.
rollback-reason-abort = S’ha aturat per un error intern durant l’inici.
rollback-reason-signal = Ha fallat durant l’inici (senyal { $signal }).
rollback-reason-hang = No s’ha obert en dos minuts.
rollback-reason-interrupted = L’inici s’ha interromput dos cops, per exemple a causa d’un reinici.
rollback-reason-install = No s’han pogut instal·lar els fitxers.
rollback-reason-other = El programa d’inici ha indicat aquest motiu: «{ $reason }».
rollback-new-version = la versió nova
rollback-previous-version = la versió anterior
rollback-download-undone = Baixada desfeta
rollback-module-requested = S’ha desfet el canvi a les baixades, tal com has demanat. { $version } continua instal·lat.
rollback-module-failed = Verso no s’ha iniciat després del canvi a les baixades i s’ha desfet el canvi. { $version } continua instal·lat.
rollback-title-previous = S’ha tornat a la versió anterior
rollback-title-version = S’ha tornat a Verso { $version }
rollback-summary-requested = Verso ha tornat a { $version }, tal com has demanat.
rollback-summary-failed = No s’ha pogut iniciar { $from } i Verso ha tornat a { $to }.
rollback-wont-offer-again = No es tornarà a oferir { $version }.
whats-new-from = A partir de Verso { $version }
whats-new-updated-title = S’ha actualitzat a Verso { $version }
whats-new-title = Novetats de Verso { $version }

## Settings: Top-Level, Pages & Shared

settings-title = Configuració
settings-search-placeholder = Cerca a la configuració
settings-no-match = Cap opció coincideix amb la cerca
settings-save-failed = No s’ha pogut desar: { $what }
settings-summary-lookup = Traducció: { $translate }
settings-summary-help = Configuració inicial, informes de problemes i Quant a
settings-summary-about = Model, memòria, emmagatzematge i CPU
settings-page-about = Quant a aquest { $device }
settings-page-reading = Lectura
settings-page-display = Pantalla
settings-page-library = Biblioteca
settings-page-lookup = Diccionaris i traducció
settings-page-wifi = Wi-Fi i transferència
settings-page-updates = Actualitzacions i baixades
settings-page-help = Ajuda
settings-page-advanced = Opcions avançades
settings-page-dark-mode = Mode fosc
settings-page-sleep-screen = Pantalla de repòs
settings-page-sleep-options = Imatges
settings-page-sleep-picture = Imatge de repòs
settings-page-language = Llengua
settings-page-translate = Traducció
settings-page-library-folders = Carpetes
settings-page-home = Inici
settings-page-home-card = Continua llegint
settings-page-covers = Cobertes
settings-page-progress-bars = Barres de progrés
settings-page-top-drawer = Tauler superior
settings-page-keyboard-layouts = Disposicions de teclat
settings-page-text = Text
settings-page-page-layout = Disposició
settings-page-pages = Pàgines
settings-page-tap-zones = Zones tàctils
settings-page-highlights = Ressaltats
settings-page-text-files = Fitxers de text
settings-page-interface = Interfície
settings-page-interface-font = Lletra de la interfície
settings-page-progress-sync = Sincronització
settings-page-sync-server = Servidor
settings-page-sync-options = Opcions de sincronització
settings-page-refresh = Refresc complet
settings-page-catalogs = Catàlegs
settings-page-catalog-one = Catàleg
settings-page-catalog-folder = Desa els llibres a
settings-page-calibre = Calibre
settings-page-calibre-folder = Envia els llibres a
settings-page-catalog-preset = Perfil del catàleg
settings-short-lookup = Diccionaris
settings-short-updates = Actualitzacions
settings-short-about = Quant a
settings-short-keyboard-layouts = Disposicions de teclat
settings-short-sync-options = Opcions de sincronització
settings-kw-display = pantalla, visualització, orientació
settings-kw-library = llibres, ubicació, carpetes
settings-kw-lookup = consulta, definicions, diccionaris, traducció
settings-kw-wifi = sense fil, xarxa, transferència
settings-kw-updates = versió, actualització, actualitzacions
settings-kw-help = assistència, error, informe
settings-kw-dark-mode = nit, inverteix, fosc
settings-kw-sleep-screen = estalvi de pantalla, fons de pantalla, coberta, repòs
settings-kw-sleep-options = estalvi de pantalla, fons de pantalla, ordre, ajust, fons, imatges, aleatori, selecció
settings-kw-sleep-picture = estalvi de pantalla, fons de pantalla, imatge, foto, selecció, fixa, única
settings-kw-language = llengua, idioma, anglès, rus, català, interfície
settings-kw-translate = deepl, google, traducció
settings-kw-top-drawer = botons, configuració ràpida, tauler
settings-kw-home = recents, estadístiques, estadístiques de lectura, comença a llegir
settings-kw-home-card = continua llegint, targeta, espais, línies, sinopsi, sèrie
settings-kw-covers = miniatures, distintius, estira, proporció, marges
settings-kw-progress-bars = lectura, percentatge, punts
settings-kw-keyboard-layouts = escriptura, llengua, teclat, disposició
settings-kw-text = lletra, tipus de lletra, mida, gruix, negreta, interlineat, espai entre paraules, contrast, alineació, justificació, paràgrafs, sagnat, partició de paraules, estils del llibre, css, tipografia
settings-kw-page-layout = marges, barres, barra superior, barra inferior, capçalera, peu, línia de progrés, marques de capítol, barra d’estat
settings-kw-pages = números de pàgina, pàgina del llibre, editorial, pàgines reals, numeració, notes a peu de pàgina, notes finals, notes
settings-kw-tap-zones = tacte, passar pàgina, esquerrans, meitats, punt de llibre, rtl, àrab, hebreu, de dreta a esquerra
settings-kw-highlights = subratllat, ratllat, ressaltats
settings-kw-text-files = txt, text sense format, readme
settings-kw-interface = aparença, llengua, interfície
settings-kw-interface-font = tipografia, interfície, menús, inter
settings-kw-progress-sync = sincronització, bookorbit, koreader, crosspoint, servidor, kosync, posició
settings-kw-sync-server = sincronització, bookorbit, koreader, crosspoint, kosync, adreça, inici de sessió, contrasenya, detalls, títol, metadades
settings-kw-sync-options = sincronització, obrir, despertar, interval, wi-fi, bateria, coincidència
settings-kw-refresh = imatge residual, flaix, refresc, tinta electrònica
settings-kw-catalogs = opds, calibre, baixar llibres
settings-kw-catalog-one = catàleg opds
settings-kw-catalog-folder = baixades, on van els llibres
settings-kw-calibre = calibre, dispositiu sense fil, envia al dispositiu, ordinador
settings-kw-calibre-folder = calibre, destinació dels llibres
settings-kw-catalog-preset = perfil, calibre, kavita, komga
settings-kw-about = dispositiu, sistema, model, memòria, ram, emmagatzematge, cpu, microprogramari, temps d’activitat, monitor, versió
settings-what-auto-rotate = la rotació automàtica
settings-what-auto-wifi = la Wi-Fi automàtica
settings-what-corner-tap = el toc a la cantonada
settings-what-reading-mark = la marca de lectura
settings-what-dark-mode = el mode fosc
settings-what-deepl-key = la clau de l’API de DeepL
settings-what-drawer-tiles = els botons del tauler superior
settings-what-exit-confirm = la confirmació de sortida
settings-what-folder-previews = les previsualitzacions de carpetes
settings-what-hanging = la puntuació penjant
settings-what-highlight-colour = el color del ressaltat
settings-what-highlight-style = l’estil del ressaltat
settings-what-home = la configuració d’inici
settings-what-home-card = la targeta «Continua llegint»
settings-what-interface-font = el tipus de lletra de la interfície
settings-what-keyboard-layouts = les disposicions de teclat
settings-what-kindle-store = l’opció de la botiga Kindle
settings-what-koreader = el progrés de KOReader
settings-what-language = la llengua
settings-what-notes-progress = l’exclusió de les notes del progrés
settings-what-orientation = l’orientació
settings-what-page-animation = l’animació del pas de pàgina
settings-what-page-buttons = els botons de pàgina
settings-what-double-tap = el doble toc
settings-what-page-layout = la disposició de pàgina
settings-what-page-chars = els caràcters per pàgina
settings-what-page-numbers = els números de pàgina
settings-what-page-refresh = el refresc de pàgina
settings-what-screen-refresh = el refresc dels menús
settings-what-progress-bars = les barres de progrés
settings-what-progress-sync = la sincronització del progrés
settings-what-provider = el proveïdor de traducció
settings-what-rtl-turns = el pas de pàgina de dreta a esquerra
settings-what-series-numbers = els números de la sèrie
settings-what-format-tags = les etiquetes de format
settings-what-settings = la configuració
settings-what-skip-hidden = l’omissió de seccions ocultes
settings-what-sleep-screen = la pantalla de repòs
settings-what-store-books = els llibres de la botiga
settings-what-stretch-covers = l’estirament de les cobertes
settings-what-sync-address = l’adreça de sincronització
settings-what-sync-options = les opcions de sincronització
settings-what-sync-password = la contrasenya de sincronització
settings-what-sync-server = el servidor de sincronització
settings-what-sync-username = el nom d’usuari de sincronització
settings-what-tap-zones = les zones tàctils
settings-what-transfer-code = el codi de transferència
settings-what-text = la configuració del text
settings-what-text-files = els fitxers de text
settings-what-prelayout = la composició anticipada en segon pla
settings-what-text-shaping = els ajustos tipogràfics
settings-what-font-hinting = l’optimització de la font per a la pantalla
settings-what-update-checks = les comprovacions d’actualitzacions

## Settings: About

about-note-off = Les dades es llegeixen quan s’obre la pàgina.
about-note-3s = Les dades es tornen a llegir cada 3 segons. Els valors inclouen el cost de llegir-les.
about-interval-3s = 3 s
about-model = Model
about-firmware = Microprogramari
about-uptime = Temps d’activitat
about-ip-address = Adreça IP
about-not-connected = Sense connexió
about-ram-pair = { $avail } / { $total } MB
about-ram-pair-est = { $avail } / { $total } MB (estimació)
about-ram-free-total = RAM lliure / total
about-verso-ram = RAM que utilitza Verso
about-storage-free-total = Emmagatzematge lliure / total
about-system-cpu = CPU del sistema
about-verso-cpu = CPU de Verso
about-load = Càrrega
about-mib = { $value } MB
about-with-share = { $value } · { $percent }%
about-uptime-under-min = < 1 min
about-uptime-min = { $minutes } min
about-uptime-hours-min = { $hours } h { $minutes } min
about-uptime-days-hours = { $days } d { $hours } h
about-storage-gb = { $free } / { $total } GB
about-storage-mb = { $free } / { $total } MB
about-device = Dispositiu
about-resources = Recursos
about-auto-refresh = Refresc automàtic
about-refresh = Refresca
about-refresh-search = Refresca la informació del sistema
about-kw-device = model, microprogramari, versió, temps d’activitat
about-kw-resources = memòria, ram, emmagatzematge, cpu, càrrega
about-kw-interval = en directe, interval, freqüència
about-kw-refresh = actualitza, torna a llegir

## Settings: Advanced

advanced-shaping-full = Complert
advanced-shaping-light = Lleuger
advanced-shaping-full-note = HarfBuzz amb lligadures com «fi» i «Th» i compatibilitat completa amb escriptures com l’àrab i l’hindi. És l’opció més lenta per compondre un llibre.
advanced-shaping-light-note = HarfBuzz amb ajust de l’espai entre lletres, però sense lligadures. Els llibres es componen entre un 10 % i un 30 % més de pressa. Per a l’àrab, l’hebreu i altres escriptures complexes es fa servir automàticament l’opció «Completa». És l’opció per defecte.
advanced-shaping-freetype-note = És l’opció més senzilla. Els llibres es componen unes tres vegades més de pressa, però sense lligadures i amb un espaiat i una partició de paraules menys acurats.
advanced-summary-shaping = Ajust tipogràfic: { $shaping }
advanced-summary-hanging = puntuació penjant
advanced-summary-confirm-exit = confirmació de sortida
advanced-summary-kindle-store-kept = botiga Kindle activa
advanced-summary-developer = mode de desenvolupament
advanced-shaping = Ajust tipogràfic
advanced-hanging = Puntuació penjant
advanced-hanging-note = La puntuació de final de línia surt al marge.
advanced-next-book = S’apliquen a partir del proper llibre.
advanced-prelayout = Composició anticipada en segon pla
advanced-prelayout-auto = Automàtica
advanced-prelayout-charging = En càrrega
advanced-prelayout-note = Prepara els llibres en segon pla perquè s’obrin abans.
advanced-kw-prelayout = bateria, càrrega, prepara llibres, memòria cau, rendiment
advanced-confirm-exit = Confirma abans de sortir
advanced-confirm-exit-note = Pregunta abans de tancar Verso i si cal aturar l’SSH.
advanced-kindle-store = Atura la botiga Kindle
advanced-kindle-store-note = Allibera uns 10 MB mentre Verso s’executa. S’aplica en tornar a iniciar Verso.
advanced-developer = Desenvolupament
advanced-kw-shaping = lligadures, escriptures, tipus de lletra
advanced-kw-hanging = tipografia, marge
advanced-kw-confirm-exit = surt, tanca, ssh
advanced-kw-kindle-store = memòria, ram, amazon, botiga, serveis
advanced-kw-developer = depuració

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Menys flaixos
dark-preset-fewer-flashes-note = En mode fosc, la pantalla no fa mai flaixos. Les imatges residuals s’acumulen a mesura que es mostren pàgines i imatges.
dark-preset-balanced = Equilibrat
dark-preset-balanced-note = Fa flaixos amb la mateixa freqüència que en mode clar i només a les zones de les imatges que canvien. És l’opció per defecte.
dark-preset-less-ghosting = Menys residus
dark-preset-less-ghosting-note = Fa un flaix cada 12 pàgines, a l’inici de cada capítol i quan mostra imatges. És l’opció que deixa menys imatges residuals.
dark-preset-custom = Personalitzat
dark-preset-custom-note = Combina les opcions com vulguis. Toca un perfil per tornar a partir dels seus valors.
dark-use = Fes servir el mode fosc
dark-preset = Perfil
dark-preset-search = Perfil del mode fosc
dark-full-refresh = Refresc complet
dark-refresh-as-light = Igual
dark-refresh-every-6 = Cada 6
dark-refresh-every-12 = Cada 12
dark-refresh-every-24 = Cada 24
dark-refresh-never = Mai
dark-full-refresh-search = Refresc complet en mode fosc
dark-chapter-flash = Fes un flaix a l’inici dels capítols
dark-chapter-flash-search = Fes un flaix a l’inici dels capítols en mode fosc
dark-pictures = Imatges i cobertes
dark-pictures-no-flash = Sense flaix
dark-pictures-changed = Zona modificada
dark-pictures-full = Flaix complet
dark-pictures-search = Imatges i cobertes en mode fosc
dark-kw-use = nit
dark-kw-refresh = imatge residual, flaix
dark-kw-pictures = flaix, imatges
display-auto-rotate-portrait = Rotació automàtica en vertical
display-auto-rotate-landscape = Rotació automàtica en horitzontal
display-summary-no-refresh = sense refresc complet
display-summary-refresh-every-page = refresc complet a cada pàgina
display-summary-refresh-every-pages =
    { $count ->
        [one] refresc complet cada { $count } pàgina
       *[other] refresc complet cada { $count } pàgines
    }
display-summary-dark = mode fosc
display-orientation = Orientació
display-auto-rotate-note = Els modes vertical i horitzontal mantenen l’orientació i només es poden invertir.
display-refresh-every-page = Cada pàgina
display-full-refresh-note = Elimina les imatges residuals. Sempre es fa un flaix a l’inici dels capítols i quan es mostren imatges.
refresh-pages = Pàgines dels llibres
refresh-pages-search = Refresc complet de les pàgines dels llibres
refresh-screens = Menús i biblioteca
refresh-screens-search = Refresc complet dels menús i la biblioteca
refresh-screens-note = Compta cada pantalla que obres o tanques i cada pàgina d’una llista. Les cobertes de la biblioteca ja es mostren amb flaix.
refresh-every-screen = Cada pantalla
refresh-every-3 = Cada 3
refresh-summary-screens =
    { $count ->
        [one] menús: cada pantalla
       *[other] menús: cada { $count } pantalles
    }
display-page-animation = Animació del pas de pàgina
display-page-animation-note = En passar pàgina es mostra una animació de lliscament.
display-hinting = Ajust propi de la lletra
display-hinting-note = Dibuixa les lletres amb els ajustos de píxels del dissenyador.
display-kw-hinting = definit, nítid, píxels, quadrícula, glifs
display-kw-orientation = gira, horitzontal, vertical
display-kw-auto-rotate = sensor, orientació, vertical, horitzontal, bloqueig
display-kw-flash = imatge residual, flaix
display-kw-animation = animació, lliscament, pas de pàgina
interface-font-not-found = No s’ha trobat { $font }. Es farà servir Inter.
interface-page-sub = Tipus de lletra, mode fosc, tauler superior, disposicions de teclat i llengua
interface-kw-keyboard = llengua, escriptura, rus, danès
keyboard-kw-layout = teclat, disposició, llengua
keyboard-layouts-note = Si n’actives més d’una, pots canviar de disposició amb la tecla del globus del teclat.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Activa o desactiva la Wi-Fi
drawer-tile-bluetooth-note = Activa o desactiva el Bluetooth
drawer-tile-ssh-note = Accés de desenvolupament per Wi-Fi
drawer-tile-dark-note = Activa o desactiva el mode fosc
drawer-tile-orientation-note = Gira la pantalla
drawer-tile-refresh-note = Elimina les imatges residuals
drawer-tile-transfer-note = Llibres i fitxers des d’un navegador
drawer-tile-calibre-note = Llibres del calibre de l’ordinador
drawer-tile-settings-note = Totes les opcions
drawer-tile-sleep-note = Com el botó d’encesa
drawer-tile-exit-note = Torna a la pantalla d’inici del { $device }
drawer-tile-report-note = Desa un informe de problemes
drawer-tile-page-animation-note = Activa o desactiva l’animació
drawer-tile-swap-buttons-note = Cada botó passa pàgina en el sentit contrari
drawer-tile-sync-note = Sincronitza ara la posició de lectura
drawer-tile-screenshot-note =
    { $count ->
        [one] Toca per fer una captura d’aquí a { $count } segon
       *[other] Toca per fer una captura d’aquí a { $count } segons
    }
drawer-tile-about-note = Dispositiu, memòria, emmagatzematge i CPU
drawer-tiles-count =
    { $count ->
        [one] { $count } botó
       *[other] { $count } botons
    }
drawer-shown-count = { $shown } de { $max }
drawer-shown = Visibles
drawer-more-tiles = Més botons
drawer-always-last = Sempre al final
drawer-full = Fins a 12 botons. Desactiva’n un abans.
help-create-report = Crea un informe de problemes
help-creating-report = S’està creant l’informe…
help-open-guide = Guia d’usuari
help-open-guide-note = Manual d’aquesta versió de Verso: instal·lació, lectura, biblioteca, diccionaris i configuració. És en anglès.
help-kw-guide = manual, guia, instruccions
help-run-setup = Torna a fer la configuració inicial
help-run-setup-note = Torna a mostrar les pantalles inicials: carpetes de la biblioteca, pas de pàgina, posició de lectura i KOReader.
help-create-report-note = Fitxer de text amb la versió, la configuració i el registre recent, per adjuntar a un informe d’error. No inclou els títols dels llibres.
help-kw-setup = primer ús, benvinguda
help-kw-report = error, registre, comentaris, assistència
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Pila
library-preview-latest = Més recent
library-preview-icon = Icona
library-preview-covers-note = Quatre cobertes en una quadrícula, amb la del llibre llegit més recentment en primer lloc.
library-preview-stack-note = Tres cobertes apilades, amb la del llibre llegit més recentment al davant.
library-preview-latest-note = Coberta del llibre llegit més recentment.
library-preview-icon-note = Icona de carpeta i nombre de llibres.
library-folders-note = Verso mostra els llibres en format EPUB, PDF, FB2, còmic, Markdown i text de les carpetes activades aquí i de les seves subcarpetes. Si desactives una carpeta, els seus llibres i el progrés de lectura es conserven al { $device }.
library-folders-count =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetes
    }
library-store-books = Llibres de la botiga
library-store-books-folder = Llibres de la botiga
library-store-books-note =
    { $count ->
        [one] S’amaga { $count } llibre protegit amb DRM.
       *[other] S’amaguen { $count } llibres protegits amb DRM.
    }
library-covers-grids = Quadrícules de cobertes
library-covers-stacked = Cobertes apilades
library-covers-latest = Cobertes més recents
library-covers-icons = Icones de carpeta
library-summary-grids = quadrícules de cobertes
library-summary-stacked = cobertes apilades
library-summary-latest = cobertes més recents
library-summary-icons = icones de carpeta
library-covers-stretched = estirades
library-covers-series = números de la sèrie
library-covers-formats = formats
library-koreader-import = importació de KOReader
library-kw-folders = llibres, ubicació, afegeix una carpeta
library-kw-text-files = txt, text sense format
library-kw-store-books = kobo, kepub, drm, protegits, ocults
library-kw-home = recents, estadístiques, estadístiques de lectura
library-kw-covers = miniatures, distintius, estira, proporció, marges
library-kw-koreader = progrés, posicions, koreader
library-kw-calibre = calibre, dispositiu sense fil, envia al dispositiu
library-reset-stats = Restableix les estadístiques de lectura
library-reset-stats-note = Suprimeix el temps de lectura, les pàgines i les sessions de tots els llibres. Les dates en què els vas acabar es conserven.
library-reset-stats-title = Vols restablir totes les estadístiques de lectura?
library-reset-stats-message = Se suprimiran el temps de lectura, les pàgines i les sessions de tots els llibres, juntament amb les ratxes i el calendari. Les dates en què els vas acabar i l’objectiu diari es conserven. No es pot desfer.
library-kw-reset-stats = estadístiques, temps de lectura, ratxes, esborrar, suprimir, començar de nou
catalog-none = Cap
catalog-count-one = 1 catàleg
catalog-count =
    { $count ->
        [one] { $count } catàleg
       *[other] { $count } catàlegs
    }
catalog-add = Afegeix un catàleg
catalog-empty-note = Afegeix un catàleg per baixar-ne llibres en aquest dispositiu per Wi-Fi.
catalog-save-to = Desa els llibres a
catalog-folder-default = Carpeta amb més llibres
catalog-folder-default-row = Carpeta amb més llibres
catalog-folder-auto = Per defecte
catalog-preset = Perfil
catalog-preset-other = Altres
catalog-name = Nom
catalog-address = Adreça
catalog-username = Nom d’usuari
catalog-password = Contrasenya
catalog-login = Credencials
catalog-test-connection = Prova la connexió
catalog-test-idle = Comprova l’adreça i les credencials sense baixar res.
catalog-testing = S’està provant la connexió…
catalog-test-ok = Connectat: l’adreça i les credencials funcionen.
catalog-test-error = { $error }.
catalog-test-login = El nom d’usuari o la contrasenya no són correctes
catalog-test-forbidden = El servidor ha rebutjat aquest catàleg
catalog-test-not-a-catalog = Aquesta adreça no és un catàleg OPDS
catalog-test-unreachable = No s’ha pogut connectar amb el servidor en aquesta adreça.
catalog-connected-toast = Connectat: l’adreça i les credencials funcionen.
catalog-enter-password = Introdueix una contrasenya
catalog-not-set = Sense configurar
catalog-remove = Treu
catalog-remove-title = Vols treure el catàleg?
catalog-remove-message = Vols treure «{ $name }»? Els llibres baixats es queden a la biblioteca. No es pot desfer.
catalog-removed-elsewhere = Aquest catàleg s’ha tret des d’un altre lloc.
catalog-save-failed = No s’ha pogut desar el catàleg
catalog-http-warning = Aquest catàleg no està xifrat: altres persones de la xarxa podrien llegir les credencials.
catalog-kw-open = opds, calibre, llibres en línia, baixar llibres
catalog-kw-add = catàleg nou, opds
catalog-kw-save-to = carpeta de baixades, on van els llibres
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = nom del catàleg
catalog-kw-address = url opds, adreça del servidor
catalog-kw-login = nom d’usuari, contrasenya, credencials
catalog-kw-test = comprova la connexió
catalog-kw-remove = suprimir el catàleg, treure el catàleg
catalog-kw-folder = carpeta de baixades
catalog-kw-folder-default = carpeta automàtica
settings-what-catalog-folder = on van els llibres baixats
settings-what-calibre-address = l’adreça del calibre
settings-what-calibre-password = la contrasenya del calibre
settings-what-calibre-folder = la carpeta on el calibre envia els llibres
catalog-prev = Anterior
catalog-next = Següent
catalog-loading = S’està carregant…
catalog-truncated = Es mostren les primeres { $limit } entrades; la llista continua al servidor
catalog-search-failed = No s’ha pogut obtenir la cerca d’aquest catàleg
catalog-search-placeholder = Cerca en aquest catàleg
catalog-download = Baixa
catalog-download-format = Baixa { $format }
catalog-sample = Mostra
catalog-not-available = No disponible a Verso
catalog-in-library = A la biblioteca
catalog-book-gone = Aquest llibre ja no és a la biblioteca
catalog-state-waiting = En espera
catalog-state-preparing = S’està preparant…
catalog-state-downloading = S’està baixant: { $percent } %
catalog-state-finishing = S’està acabant…
catalog-state-downloaded = Baixat
catalog-sheet-error = { $error }
catalog-err-login = El nom d’usuari o la contrasenya no són correctes
catalog-err-wifi-off = Activa la Wi-Fi per baixar aquest llibre
catalog-err-not-connected = S’està connectant a la Wi-Fi…
catalog-err-no-connection = No s’ha pogut connectar a la Wi-Fi
catalog-err-unreachable = No s’ha pogut contactar amb el catàleg
catalog-err-timeout = El catàleg ha trigat massa a respondre
catalog-err-busy = El catàleg està ocupat. Torna-ho a provar més tard
catalog-err-status = El servidor ha respost amb el codi { $code }
catalog-err-forbidden = El servidor ha rebutjat aquesta baixada
catalog-err-not-found = Aquest llibre ja no és al catàleg
catalog-err-too-large = Aquest llibre és massa gran per baixar-lo
catalog-err-space = No hi ha prou espai al { $device }
catalog-err-unreadable = No s’ha pogut llegir el llibre baixat
catalog-err-live-edited = Les dades en directe han canviat. Torna a provar de baixar-lo
catalog-err-unsupported = Verso no pot llegir aquest format
catalog-err-unknown-catalog = Aquest catàleg ja no està desat
catalog-err-disk = No s’ha pogut desar el llibre
catalog-web-invalid = Comprova el nom, l’adreça i les credencials i torna-ho a provar.
catalog-web-not-found = Aquest catàleg ja no està desat
catalog-web-save-failed = No s’ha pogut desar el catàleg.
home-recent-books-summary = llibres recents
home-reading-stats-summary = estadístiques de lectura
home-continue-only = Només «Continua llegint»
home-card-hint = Toca un espai per triar què hi vols veure. Algunes dades només apareixen un cop has obert el llibre per primera vegada.
home-item-series = Sèrie
home-item-synopsis = Sinopsi
home-card-sample-title = Un estiu vora el mar
home-card-sample-author = Ada Lovelace
home-card-sample-series = La trilogia del mar
home-card-sample-chapter = El port a l’hivern
home-card-sample-synopsis = Un relat tranquil sobre un estiu vora el mar i la gent que hi torna cada any.
home-recent-books = Llibres recents
home-recent-books-note = Mostra els últims llibres oberts o, si no n’hi ha cap de començat, llibres que encara no has obert.
home-reading-stats = Estadístiques de lectura
home-reading-stats-note = Mostra la targeta «Estadístiques de lectura» al final de la pantalla d’inici. El temps de lectura es continua registrant.
home-kw-recent = comença a llegir, prestatgeria, cobertes
home-kw-stats = estadístiques, temps, ratxa, targeta
covers-folder-previews = Previsualització de carpetes
covers-stretch = Estira les cobertes
covers-stretch-note = Omple el marc de la coberta sense deixar marges.
covers-series-badges = Número de la sèrie a les cobertes
covers-series-badges-note = De les metadades de sèrie de cada llibre.
covers-kw-previews = miniatures
covers-kw-stretch = proporció, marges, vores, ajust
covers-kw-series = distintius
covers-format-tags = Format dels llibres
covers-format-tags-note = Mostra PDF, CBZ, FB2 i altres formats a les cobertes i a la llista. EPUB no es mostra.
covers-kw-formats = pdf, epub, cbz, fb2, tipus de fitxer, extensió, etiquetes
progress-style-solid = Contínua
progress-style-dotted = De punts
progress-by-length = segons la llargada
progress-style = Estil
progress-style-search = Estil de la barra de progrés
progress-length = Longitud de la barra segons la del llibre
progress-length-note = Els llibres més llargs tenen barres més llargues.
progress-kw-style = lectura, percentatge, punts
progress-kw-length = mida, pàgines
folders-add = Afegeix una carpeta
lookup-dictionaries = Diccionaris
lookup-page-sub = Diccionaris, Obtén diccionaris i Traducció
lookup-dictionaries-sub = Conjunts StarDict, ordre i carpetes
lookup-get-dictionaries = Obtén diccionaris
lookup-get-dictionaries-sub = Diccionaris gratuïts per baixar
lookup-kw-dictionaries = stardict, consulta, definicions, paraules, llengües
lookup-kw-get-dictionaries = baixa, instal·la, viccionari, tesaurus
text-files-any-size = Qualsevol mida
text-files-over-kb = Més de { $kb } KB
text-files-min-heading = Mida mínima en KB
text-files-min-placeholder = Mida en KB
text-files-range-error = Introdueix un valor de 0 a 100.000
text-files-show = Mostra els fitxers de text
text-files-kb = { $kb } KB
text-files-min-size = Mida mínima
text-files-note = Verso mostra els fitxers .txt que tenen com a mínim aquesta mida. Els fitxers README, LICENSE i similars sempre s’amaguen. Amb 0 es mostren totes les mides.
text-files-kw-show = txt, text sense format
text-files-kw-min = txt, kb, petits, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Barres superior i inferior
page-layout-top = Barra superior
page-layout-bottom = Barra inferior
page-layout-progress-only = Només la línia de progrés
page-layout-none = Sense barres
zones-standard = Estàndard
zones-left-handed = Per a esquerrans
zones-halves = Per meitats
zones-standard-note = Toca el costat esquerre per retrocedir i qualsevol altre punt per avançar.
zones-left-handed-note = Toca el costat dret per retrocedir i qualsevol altre punt per avançar.
zones-halves-note = Toca la meitat esquerra per retrocedir i la dreta per avançar.
zones-swipe-tail = També pots passar pàgina amb un lliscament cap a l’esquerra o la dreta. Toca el centre per obrir el menú de lectura.
zones-rtl-turned-off = pas de pàgina de dreta a esquerra desactivat
zones-summary-corner = punt de llibre amb toc a la cantonada desactivat
zones-summary-mark = marca de lectura desactivada
zones-label = Zones tàctils
zones-corner = Toca la cantonada superior dreta per afegir un punt de llibre
zones-reading-mark = Mantén premut un marge lateral per marcar una línia
zones-rtl = Inverteix el pas de pàgina en llibres de dreta a esquerra
zones-rtl-note = En llibres en àrab, hebreu i altres escriptures de dreta a esquerra, els tocs, els lliscaments, l’animació de pàgina, la barra de progrés i el control lliscant del menú van de dreta a esquerra.
zones-kw-label = tacte, passa pàgina, esquerrans
zones-kw-corner = treu el punt de llibre
zones-kw-reading-mark = marca de lectura, punt, on he deixat la lectura
zones-kw-rtl = rtl, àrab, hebreu, de dreta a esquerra, sentit
tap-zone-back = Enrere
tap-zone-next = Següent
tap-zone-menu = Menú
pages-screen = Pàgines en pantalla
pages-book = Pàgines del llibre
pages-summary-notes-out = notes excloses del progrés
pages-summary-notes-skipped = notes omeses
pages-numbers = Números de pàgina
pages-numbers-note = Es fan servir a l’índex, al menú de lectura i a les llistes de ressaltats i de resultats de cerca. Si el llibre té numeració editorial, es fa servir per a les pàgines del llibre.
pages-hide-notes = Exclou les notes del progrés
pages-hide-notes-note = Per als llibres que tenen les notes identificades. A l’índex ho pots ajustar per a cada llibre.
pages-skip-hidden = Salta les seccions ocultes en passar pàgina
pages-skip-hidden-note = En passar pàgina des del text principal, se salten les notes excloses del progrés.
pages-chars = Caràcters per pàgina
pages-chars-note = Nombre de caràcters que formen una pàgina generada quan un llibre no té numeració editorial.
pages-kw-chars = generades, caràcters, pàgina del llibre, pàgines estables
pages-kw-numbers = pàgina del llibre, editorial, pàgines reals, numeració
pages-kw-hide-notes = notes a peu de pàgina, notes finals, ocultes, no lineal, percentatge
pages-kw-skip-hidden = notes a peu de pàgina, notes finals, notes, no lineal, pas de pàgina
reading-summary-zones = Zones tàctils: { $zone }
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = comprovació de KOReader
reading-summary-sync = sincronització del progrés
reading-swap-buttons = Intercanvia els botons de pàgina
reading-swap-buttons-note = Cada botó passa pàgina en el sentit contrari.
reading-double-tap = Fes un doble toc per passar pàgina
reading-double-tap-note = Toca dos cops la part posterior o el lateral del Kindle per anar a la pàgina següent.
reading-koreader = Comprova el progrés de KOReader
reading-koreader-note = En obrir un llibre, ofereix la posició de KOReader si és més recent.
reading-kw-sync = bookorbit, servidor, posició
reading-kw-swap = inverteix, botons
reading-kw-double-tap = toc, darrere, marc, gest, pàgina següent
reading-kw-koreader = sincronització, posició, koreader
highlights-style = Estil
highlights-colour = Color
highlights-note-colour = L’acció «Ressalta» desa els ressaltats nous amb aquest estil i color. Si tries un estil o un color als detalls d’un ressaltat o mantenint premut «Ressalta», també canvien aquí.
highlights-note-mono = L’acció «Ressalta» desa els ressaltats nous amb aquest estil. Si tries un estil als detalls d’un ressaltat o mantenint premut «Ressalta», també canvia aquí.
highlights-kw-style = subratllat, ratllat
highlights-kw-colour = color
text-summary = { $font } · { $size } pt
text-applies-all-books = S’aplica a tots els llibres
text-sample-1 = El mar era pla i pàl·lid sota la llum de l’alba, i una filera de gavines girava lentament sobre el dic del port.
text-sample-2 = Va plegar la carta dues vegades, la va ficar entre les pàgines i va agafar el camí del penya-segat abans que s’aixequés la boira.

## Settings: Sleep Screen

sleep-show-book-cover = Coberta del llibre
sleep-show-pictures = Imatges
sleep-show-cover-while-reading = Llibre actual
sleep-order-shuffle = Ordre aleatori
sleep-order-in-order = En ordre
sleep-order-selected = Imatge seleccionada
sleep-fit-fill = Omple
sleep-fit-fit = Ajusta
sleep-bg-transparent = Transparent
sleep-bg-white = Blanc
sleep-bg-black = Negre
sleep-cover-note = La coberta del llibre que llegeixes ara o de l’últim que has llegit. Per fer servir imatges pròpies, tria «Imatges».
sleep-summary-cover-fill = coberta a pantalla completa
sleep-summary-cover-on-white = fons blanc
sleep-folder-note = Posa imatges PNG o JPEG a verso/sleep per USB o des de Transferència per Wi-Fi → Fitxers → Imatges de repòs.
sleep-subfolders-note = No es fan servir les imatges de les subcarpetes de verso/sleep.
sleep-show = Mostra
sleep-show-search = La pantalla de repòs mostra
sleep-cover-fill = Omple la pantalla amb la coberta
sleep-cover-fill-search = La coberta de repòs omple la pantalla
sleep-cover-background = Fons de la coberta
sleep-cover-background-search = Fons de la coberta de repòs
sleep-order = Ordre
sleep-order-search = Ordre de les imatges de repòs
sleep-picture = Imatge
sleep-none = Cap
# $folder is sleep-folder-note.
sleep-picture-empty = Encara no hi ha imatges preparades. { $folder }
sleep-fit = Ajust
sleep-fit-search = Ajust de la imatge de repòs
sleep-background = Fons
sleep-background-search = Fons de les imatges de repòs
sleep-background-note = Es veu a les zones transparents i a les franges de l’opció «Ajusta». Amb l’opció «Transparent», es veu la pantalla que has deixat.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] No hi ha imatges preparades: es mostra la coberta del llibre
        [one] { $ready } imatge preparada
       *[other] { $ready } imatges preparades
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] No hi ha imatges preparades: es mostra la coberta del llibre
        [one] { $ready } imatge preparada
       *[other] { $ready } imatges preparades
    }, omeses: { $skipped }. { $folder }
sleep-kw-show = estalvi de pantalla, fons de pantalla, coberta, imatges
sleep-kw-cover-fill = estalvi de pantalla, retall, zoom, escala, franges, ajust
sleep-kw-cover-background = estalvi de pantalla, blanc, negre, franges
sleep-kw-order = estalvi de pantalla, barreja, aleatori, única, fixa, una
sleep-kw-fit = estalvi de pantalla, retall, escala
sleep-kw-background = estalvi de pantalla, transparent, superposició, blanc, negre

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (sense clau)
translate-note-google = El Traductor de Google funciona sense configuració prèvia.
translate-note-google-with-key = El Traductor de Google està actiu. La clau de DeepL { $tier } es conserva per si hi tornes.
translate-note-deepl-with-key = Es fa servir la clau desada de l’API de DeepL { $tier }. Per a les llengües que DeepL no admet, es fa servir el Traductor de Google.
translate-note-deepl-no-key = No hi ha cap clau de l’API de DeepL desada. Es farà servir el Traductor de Google fins que n’afegeixis una. Enganxa-la a Transferència per Wi-Fi → Traducció.
translate-enter-key = Introdueix la clau de l’API de DeepL
translate-deepl-key = Clau de l’API de DeepL
translate-type-key = Escriu la clau
translate-key-saved = S’ha desat la clau de l’API de DeepL
translate-enter-api-key = Introdueix una clau de l’API
translate-provider = Proveïdor
translate-provider-search = Proveïdor de traducció
translate-remove-key = Suprimeix la clau
translate-remove-key-search = Suprimeix la clau de DeepL
translate-wifi-transfer = Transferència per Wi-Fi
translate-key-removed = S’ha suprimit la clau de l’API de DeepL
translate-kw-provider = deepl, google
translate-kw-key = testimoni, token
translate-kw-transfer = enganxa, clau
updates-summary-available = Verso { $version } està disponible
updates-summary-auto = comprovacions automàtiques
updates-summary-manual = comprovacions manuals
updates-button = Actualitza
updates-card-download = Baixada de { $size }
updates-card-download-skipped = Baixada de { $size } · Versió omesa
updates-card-download-checked = Baixada de { $size } · Comprovat { $when }
updates-card-from-file = A punt per instal·lar des d’un fitxer del { $device }
updates-card-from-file-blocked = Al { $device }, a l’espera de més fitxers
updates-refused-older = { $name } és per a una versió anterior de Verso.
updates-refused-not-release = { $name } no és un ZIP de cap versió de Verso a partir de la 0.6.0.
updates-refused-needs-newer = { $name } requereix una versió més recent de Verso.
updates-refused-not-signed = Verso no ha signat { $name } i per això s’ha ignorat.
updates-refused-damaged = { $name } està malmès.
updates-dev-on = Mode de desenvolupament activat
updates-dev-off = Mode de desenvolupament desactivat
updates-dev-off-restart = S’ha desactivat el mode de desenvolupament. Reinicia el { $device } perquè pugui entrar en repòs.
updates-install-search = Instal·la l’actualització
updates-version = Versió
updates-check = Comprova si hi ha actualitzacions
updates-whats-new = Novetats
updates-auto-off = Desactivat. Verso només ho comprova quan l’hi demanes.
updates-auto-dev = Desactivat en instal·lacions de desenvolupament.
updates-auto-every = Cada { $hours } hores, en iniciar-se o sortir del repòs amb la Wi-Fi activada.
updates-auto-check = Comprovació automàtica
updates-auto-check-search = Comprova automàticament si hi ha actualitzacions
updates-go-back = Torna a la versió { $version }
updates-downloads = Baixades
updates-installed-version = Instal·lat: Verso { $version }
updates-kw-version = informació, compilació
updates-kw-check = actualització, versió nova
updates-kw-whats-new = notes de versió, canvis
updates-kw-go-back = retrocés, restauració, versió anterior
wifi-summary-on = activada
wifi-summary-off = desactivada
wifi-summary-auto = automàtica
wifi-note-turning-on = S’està activant…
wifi-note-turning-off = S’està desactivant…
wifi-note-checking = S’està comprovant la Wi-Fi…
wifi-note-manual-until-sleep = Activada fins que el { $device } entri en repòs; després, automàtica.
wifi-note-auto-on = Automàtica. Activada mentre alguna funció la necessita.
wifi-note-auto-off = Automàtica. Desactivada fins que alguna funció la necessiti.
wifi-note-on-ssh = Activada. Si desactives la Wi-Fi, també s’atura l’SSH.
wifi-note-on-saved = Activada. Fa servir les xarxes desades a la configuració del { $device }.
wifi-note-off = Desactivada. Activa-la per fer servir una xarxa desada.
wifi-note-unknown = No s’ha pogut llegir l’estat de la Wi-Fi. Torna a obrir la configuració per reintentar-ho.
wifi-auto-note-90s = Activa la Wi-Fi quan cal i la desactiva 90 segons després.
wifi-auto-note-later = S’inicia la propera vegada que obris Verso.
wifi-auto-label = Wi-Fi automàtica
wifi-transfer = Transferència per Wi-Fi
wifi-transfer-code-label = Demana un codi
wifi-transfer-code-note = Si ho desactives, qualsevol persona connectada a la mateixa Wi-Fi pot accedir a la transferència. Desactiva-ho només en una xarxa de confiança.
wifi-section-developers = Per a desenvolupadors
wifi-ssh-label = Servidor SSH
wifi-kw-wifi = sense fil, xarxa, internet
wifi-kw-auto = sense fil, xarxa
wifi-kw-transfer = puja, envia, ordinador, navegador
wifi-kw-code = codi, pin, contrasenya, vinculació, inici de sessió
wifi-kw-ssh = terminal, remot, desenvolupadors
ssh-note-starting = S’està iniciant…
ssh-note-stopping = S’està aturant…
ssh-note-port-keys = Port { $port }, accés només amb clau
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    o root@{ $ip }. Continua actiu quan es tanca Verso. Desactiva’l per estalviar bateria.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Continua actiu quan es tanca Verso. Desactiva’l per estalviar bateria.
ssh-note-waiting-wifi = Activat. S’està esperant que es connecti la Wi-Fi…
ssh-note-no-wifi-connection = Activat, però la Wi-Fi no s’ha connectat. Comprova la xarxa a la configuració del { $device }.
ssh-note-no-network = Activat, però no hi ha xarxa. Activa la Wi-Fi per connectar-t’hi.
sync-dir-auto = Automàtic
sync-dir-manual = Manual
sync-preset-other = Altres
sync-summary-check-only = { $server } · només comprova
sync-summary-send-only = { $server } · només envia
sync-summary-manual = { $server } · Manual
sync-ago-just-now = ara mateix
sync-ago-minutes =
    { $count ->
        [one] fa { $count } min
       *[other] fa { $count } min
    }
sync-ago-hours =
    { $count ->
        [one] fa { $count } hora
       *[other] fa { $count } hores
    }
sync-ago-earlier = fa estona
sync-note-wrong-login = El nom d’usuari o la contrasenya no són correctes. La sincronització automàtica esperarà que canviïs les credencials.
sync-note-synced = Sincronitzat { $when }.
sync-note-unreachable = No s’ha pogut contactar amb el servidor. S’ha intentat { $when }.
sync-note-error = { $error }. S’ha intentat { $when }.
sync-note-idle = Envia les posicions pendents i comprova el llibre obert.
sync-now = Sincronitza ara
sync-label = Sincronització
sync-search = Sincronització del progrés
sync-off-note = Reprèn la lectura on la vas deixar en un mòbil, un lector web o un altre lector electrònic, mitjançant un servidor de sincronització BookOrbit o KOReader.
sync-check-server = Comprova el servidor
sync-send-position = Envia la meva posició
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Opcions de sincronització
sync-kw-sync = sincronització, posició, bookorbit, koreader, crosspoint, servidor
sync-kw-check = sincronització, automàtica, manual, recepció
sync-kw-send = sincronització, automàtica, manual, enviament
sync-kw-actions = comprova, envia
sync-http-warning = Aquest servidor no fa servir xifratge: algú podria llegir les teves credencials i posicions de lectura a la xarxa.
sync-http-warning-highlights = Aquest servidor no xifra la connexió. Altres usuaris de la xarxa poden llegir les teves credencials, posicions i ressaltats.
sync-koreader-note = Servidor públic de KOReader. Crea el compte a KOReader abans de continuar.
sync-crosspoint-library-note = Crea primer un compte a l’aplicació CrossPoint Sync o al seu web. Per defecte, l’aplicació amaga els llibres sense títol o nom de fitxer.
sync-server-login-missing = { $server } · credencials sense configurar
sync-username = Nom d’usuari
sync-password = Contrasenya
sync-test-connection = Prova la connexió
sync-server-address-heading = Adreça del servidor
sync-enter-password = Introdueix una contrasenya
sync-server-search = Servidor de sincronització
sync-not-set = Sense configurar
sync-address = Adreça
sync-address-search = Adreça del servidor de sincronització
sync-login = Nom d’usuari i contrasenya
sync-testing = S’està provant la connexió…
sync-test-ok = Connexió correcta: l’adreça i les credencials funcionen.
sync-test-unreachable = No s’ha pogut contactar amb el servidor.
sync-test-error = { $error }.
sync-test-bookorbit-login = El nom d’usuari o la contrasenya no són correctes. Fes servir les credencials de Configuració → KOReader de BookOrbit, no les del compte de BookOrbit.
sync-test-idle = Comprova l’adreça i les credencials sense sincronitzar.
sync-connected-toast = Connectat
sync-server-kw-preset = bookorbit, koreader, crosspoint, kosync
sync-server-kw-address = servidor, url
sync-server-kw-login = inici de sessió, compte, nom d’usuari
sync-server-kw-test = comprova, inicia sessió
sync-readest-note = Només se sincronitzen les posicions de lectura dels EPUB. Readest les aplica quan tornes a obrir el llibre.
sync-readest-sign-in = Inicia la sessió amb Readest
sync-readest-sign-in-again = Torna a iniciar la sessió
sync-readest-account = Sessió iniciada com a { $username }
sync-readest-test-idle = Comprova l’accés sense sincronitzar.
sync-readest-getting-code = S’està obtenint un codi…
sync-readest-open = Escaneja el codi QR o obre { $link } i introdueix aquest codi:
sync-readest-waiting = S’està esperant l’aprovació…
sync-readest-sign-out = Tanca la sessió
sync-readest-signing-out = S’està tancant la sessió…
sync-readest-sign-out-anyway = Tanca la sessió igualment
sync-readest-signed-out = Readest ha tancat la sessió en aquest { $device }
sync-readest-note-signed-out = Readest ha tancat la sessió en aquest { $device }. La sincronització automàtica es reprendrà quan tornis a iniciar la sessió.
sync-readest-err-expired = El codi d’accés ha caducat
sync-readest-err-refused = Readest ha rebutjat l’inici de sessió
sync-readest-err-network = No s’ha pogut contactar amb Readest: { $error }
sync-readest-err-status = Readest ha respost amb el codi { $code }
sync-readest-err-unreadable = No s’ha pogut llegir la resposta de Readest
sync-readest-err-storage = No s’han pogut desar les credencials de Readest
sync-readest-err-key-id = L’identificador de la clau desada de Readest no és vàlid
sync-send-details = Envia les dades del llibre
sync-send-details-note = Envia el títol, l’autor, la llengua i el nom de fitxer de cada llibre amb la posició, perquè el servidor el pugui identificar.
sync-server-kw-details = sincronització, metadades, títol, autor, nom de fitxer
sync-send-highlights = Envia els ressaltats
sync-send-highlights-note = Envia els ressaltats i les notes associades al servidor. No en rep res. El servidor els pot reenviar als serveis que hi tinguis connectats.
sync-send-highlights-readest-note = No es transfereixen les notes, els colors ni les modificacions.
sync-send-highlights-unsupported = El servidor no accepta ressaltats.
sync-server-kw-highlights = sincronització, ressaltats, notes, retalls
sync-opt-minutes =
    { $count ->
        [one] { $count } min
       *[other] { $count } min
    }
sync-opt-never = Mai
sync-opt-always = Sempre
sync-opt-open-only = només en obrir
sync-opt-wake-only = només en sortir del repòs
sync-opt-checks-off = comprovacions desactivades
sync-opt-no-reading-send = sense enviaments durant la lectura
sync-opt-every-min =
    { $count ->
        [one] cada { $count } min
       *[other] cada { $count } min
    }
sync-opt-wifi-never = Wi-Fi: mai
sync-opt-wifi-always = Wi-Fi: sempre
sync-opt-default = Per defecte
sync-opt-check-open = Comprova en obrir un llibre
sync-opt-check-wake = Comprova quan el { $device } surti del repòs
sync-opt-check-manual-note = Només s’aplica si «Comprova el servidor» està en mode automàtic.
sync-opt-both-checks-off-note = Si totes dues opcions estan desactivades, la comprovació és manual: només es fa amb «Sincronitza ara».
sync-opt-send-reading = Envia durant la lectura
sync-opt-send-every-note = Envia la posició en passar pàgina un cop transcorregut aquest temps. També l’envia sempre en tancar el llibre o entrar en repòs.
sync-opt-send-manual-note = Només s’aplica si «Envia la meva posició» està en mode automàtic.
sync-opt-turn-wifi = Activa la Wi-Fi per sincronitzar
sync-opt-wifi-auto-note = En obrir o tancar un llibre o sortir del repòs, si la bateria arriba a aquest nivell o s’està carregant. «Sincronitza ara» sempre activa la Wi-Fi.
sync-opt-wifi-manual-note = Només s’aplica amb la Wi-Fi automàtica (Configuració → Wi-Fi i transferència).
sync-opt-kw-check-open = sincronització, comprova, obre, llibre
sync-opt-kw-check-wake = sincronització, comprova, despertar, repòs
sync-opt-kw-send-every = sincronització, enviament, interval, lectura, minuts
sync-opt-kw-wifi = sincronització, sense fil, bateria
sync-opt-match = Identifica els llibres per
sync-opt-match-contents = Contingut del fitxer
sync-opt-match-filename = Nom del fitxer
sync-opt-match-note = Fes servir el mateix criteri que als altres dispositius.
sync-opt-by-filename = per nom de fitxer
sync-opt-kw-match = sincronització, coincidència, document, binari, nom de fitxer, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = No s’ha pogut llegir la configuració de les carpetes de diccionaris. Només se cerca a la carpeta de Verso. { $error }
dicts-warn-folder-absent = { $folder } no està disponible.
dicts-warn-folder-limit = { $folder } conté massa fitxers. Pot ser que hi faltin alguns diccionaris.
dicts-warn-sets-not-added = No s’han pogut afegir els diccionaris nous als conjunts. { $error }
dicts-warn-prefs-unreadable = No s’han pogut llegir les preferències dels diccionaris. Tots els diccionaris estan activats en l’ordre en què s’han trobat. Si canvies un diccionari, se substituiran les preferències desades. { $error }
dicts-err-forget-present = Només pots oblidar els diccionaris que falten. Torna a escanejar abans de continuar.
dicts-err-delete-failed = No s’ha pogut suprimir el diccionari. { $error }
dicts-err-delete-missing = Aquest diccionari ja no està instal·lat.
dicts-err-delete-not-native = Aquí només es poden suprimir els diccionaris de la carpeta de Verso.
dicts-err-delete-read-detail = No s’han pogut llegir els diccionaris instal·lats.
dicts-err-delete-stopped = El servei de diccionaris s’ha aturat. Torna-ho a provar.
dicts-err-prefs-reread = S’han tornat a poder llegir les preferències dels diccionaris i no s’ha canviat res. Torna a aplicar el canvi.
dicts-err-prefs-too-big = Les preferències dels diccionaris superen el límit d’1 MiB. Suprimeix els conjunts que no fas servir o oblida els diccionaris que falten abans de continuar.
dicts-assigned-to = Assignat a { $name }
dicts-built-in = Integrat
dicts-card-always-bottom = Sempre a baix
dicts-card-away-from-word = S’obre lluny de la paraula
dicts-card-away-sub = Desactivat: la targeta petita s’obre lluny de la paraula
dicts-card-text-size = Mida del text
dicts-card-text-size-hint = L’opció automàtica segueix la mida de la lletra del llibre, de 9 a 14 pt. També la pots canviar a la targeta, amb Aa.
dicts-delete = Suprimeix
dicts-delete-dictionary = Suprimeix…
dicts-delete-dictionary-message = Vols suprimir «{ $name }»? Se suprimiran els fitxers de la carpeta de diccionaris de Verso i s’oblidarà el diccionari de tots els conjunts. No es pot desfer.
dicts-delete-dictionary-title = Suprimeix el diccionari
dicts-delete-set-message = Vols suprimir «{ $name }»? Se’n suprimiran l’ordre dels diccionaris, les opcions d’activació i les llengües. Els llibres que el feien servir passaran al conjunt de la seva llengua o al conjunt per defecte.
dicts-delete-set-title = Suprimeix el conjunt
dicts-deleting = S’està suprimint…
dicts-detail-from-pack = D’«Obtén diccionaris»: { $name }.
dicts-detail-read-error = Error de lectura:
dicts-detail-source = Font:
dicts-detail-source-path = Camí de la font:
dicts-details = Detalls
dicts-details-title = Detalls del diccionari
dicts-disable = Desactiva
dicts-edit-language-codes = Edita els codis de llengua
dicts-editor-languages-placeholder = Codis de llengua
dicts-editor-set-placeholder = Nom del conjunt
dicts-enable = Activa
dicts-enter-set-name = Introdueix un nom per al conjunt
dicts-folders = Carpetes
dicts-forget = Oblida el diccionari
dicts-forget-sub = Treu-ne les preferències de tots els conjunts
dicts-get-dictionaries = Obtén diccionaris
dicts-hint-languages = Codis de llengua separats per comes: en, ru, fr. Deixa el camp buit per esborrar-los. En assignar una llengua, es treu del conjunt anterior.
dicts-hint-new = Els conjunts nous tenen tots els diccionaris desactivats. Activa’ls en l’ordre en què vols que es consultin.
dicts-hint-rename = Tria un nom per a aquest conjunt de diccionaris.
dicts-invalid-language-tag = L’etiqueta de llengua no és vàlida
dicts-languages = Llengües
dicts-loc-needs-preparation = Cal preparar-lo · { $location }
dicts-loc-read-error = Error de lectura · { $location }
dicts-lookup-card = Targeta de consulta
dicts-missing = Falta
dicts-missing-details = Aquest diccionari ja no és al disc. Se’n conserven l’ordre i les opcions d’activació a cada conjunt fins que l’oblidis.
dicts-missing-title = Falta el diccionari
dicts-move-error = No s’ha pogut moure aquest diccionari. Toca «Torna a escanejar» i torna-ho a provar.
dicts-new-set = Conjunt nou
dicts-no-read-error = Cap error de lectura.
dicts-not-installed = No instal·lat
dicts-note-card = La targeta s’obre amb l’última mida que vas fer servir. Pots canviar-la amb el botó d’ampliació del costat de la ×. En horitzontal, «a baix» correspon al costat dret.
dicts-note-checking = S’estan comprovant els diccionaris…
dicts-note-dictionary-other = Aquest diccionari és en una altra carpeta i aquí només es pot desactivar.
dicts-note-dictionary-pack = Aquest diccionari prové d’«Obtén diccionaris». Suprimeix-lo des d’allà.
dicts-remove-in-get-dictionaries = Suprimeix a «Obtén diccionaris»
dicts-note-empty-set = No s’ha trobat cap diccionari. Afegeix una carpeta o copia els fitxers StarDict a la carpeta de diccionaris de Verso.
dicts-note-set = Les consultes proven els diccionaris numerats per ordre. Toca un cercle per activar o desactivar el diccionari corresponent.
dicts-note-sets = Els canvis es desen de seguida. Toca una fila per gestionar-la.
dicts-note-warnings = Hi ha problemes amb algunes carpetes o preferències. Toca aquí per veure’n els detalls.
dicts-note-wordforms = Permet trobar les formes bàsiques quan un diccionari no té cap entrada per a una paraula. Toca una fila per veure’n els detalls.
dicts-problems-title = Problemes dels diccionaris
dicts-rename = Canvia el nom
dicts-rescan = Torna a escanejar
dicts-retry-reading = Torna a provar la lectura
dicts-save-prefs-error = No s’han pogut desar les preferències dels diccionaris: { $error }
dicts-save-setting-error = No s’ha pogut desar l’opció
dicts-section-options = Opcions
dicts-set-default = Per defecte
dicts-set-fallback-sub = Conjunt per als llibres que no en tenen cap d’assignat
dicts-set-languages-sub = Llengües: { $languages }
dicts-set-no-languages = Cap llengua assignada
dicts-title = Diccionaris
dicts-title-dictionary = Diccionari
dicts-title-new-set = Conjunt nou
dicts-title-rename-set = Canvia el nom del conjunt
dicts-title-set = Conjunt de diccionaris
dicts-title-set-languages = Llengües del conjunt
dicts-unassigned = Sense assignar
dicts-unavailable = Aquest diccionari ja no està disponible
dicts-unreadable-tap = No s’ha pogut llegir · Toca per veure’n els detalls
dicts-wordforms = Formes de paraules
dicts-wordforms-builtin-detail = Integrat a Verso.
dicts-wordforms-details-title = Formes de paraules: { $language }
dicts-wordforms-error-detail = No s’ha pogut llegir. No es poden obtenir les formes bàsiques per a { $language }. Toca «Torna a escanejar» per reintentar-ho.
dicts-wordforms-files = Fitxers de la carpeta hunspell: { $files }
dicts-wordforms-footer = Quan un diccionari no té cap entrada per a la paraula seleccionada en { $language }, Verso en cerca les formes bàsiques.
dicts-wordforms-hunspell-detail = Font: diccionari Hunspell { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } necessita atenció
       *[other] { $count } necessiten atenció
    }
dicts-wordforms-none = No n’hi ha cap d’instal·lat
dicts-wordforms-not-installed-detail = No instal·lat. Si hi ha una versió que ofereix formes de paraules per a { $language }, les trobaràs a Configuració → Actualitzacions i baixades → Baixades.
dicts-wordforms-not-used = No s’utilitza ({ $why }): { $files }
dicts-wordforms-offer-sub = No instal·lat · Baixada de { $size }
dicts-wordforms-pack-detail = Font: { $source }
dicts-wordforms-row-title = Formes de paraules: { $language }
dicts-wordforms-russian-available = Rus disponible
dicts-wordforms-unsupported-detail = El diccionari Hunspell { $dictionary } fa servir la codificació { $encoding }, que Verso no pot llegir. No es poden obtenir les formes bàsiques per a { $language }. Instal·la’n una còpia en UTF-8 i toca «Torna a escanejar».
dicts-wordforms-unsupported-sub = Codificació no compatible: { $encoding } · fes servir una còpia en UTF-8
dicts-wordforms-unused-first = només es fa servir el primer per ordre de nom
dicts-wordforms-unused-own = { $language } fa servir les seves pròpies formes de paraules
lookup-action-extend = Amplia
lookup-action-highlight = Ressalta
lookup-action-note = Nota
lookup-action-search = Cerca
lookup-bar-dict = Dicc.
lookup-bar-extend = Amplia
lookup-bar-highlight = Ressalta
lookup-bar-note = Nota
lookup-bar-search = Cerca
lookup-bar-translate = Tradueix
lookup-bar-wiki = Viqui
lookup-base-forms-of =
    { $count ->
        [one] Forma bàsica de «{ $query }»
       *[other] Formes bàsiques de «{ $query }»
    }
lookup-char-count =
    { $count ->
        [one] { $count } caràcter
       *[other] { $count } caràcters
    }
lookup-choice-chosen = Seleccionada
lookup-choice-this-book = Aquest llibre
lookup-choose-language = Tria una llengua
lookup-connecting-wifi = S’està connectant a la Wi-Fi…
lookup-dict-current = Actual
lookup-download = Baixa
lookup-download-size = Baixa ({ $size })
lookup-empty-query = Consulta una paraula
lookup-entry-count =
    { $count ->
        [one] { $count } entrada
       *[other] { $count } entrades
    }
lookup-forms-hint = Les formes de paraules en rus permeten trobar formes bàsiques com читать a partir de читала.
lookup-found-count =
    { $count ->
        [one] { $count } coincidència
       *[other] { $count } coincidències
    }
lookup-layout-error = No s’ha pogut compondre aquest text: { $error }
lookup-looking-up = S’està consultant…
lookup-entry-no-text = Aquesta entrada no conté cap definició en un format de text compatible.
lookup-entries-omitted = [S’han omès les altres entrades]
lookup-manage = Gestiona els diccionaris
lookup-match-base-form = { $headwords } (forma bàsica)
lookup-match-current = Actual
lookup-match-parts = { $headwords } (parts)
lookup-msg-disabled = Tots els diccionaris estan desactivats. Obre «Diccionaris» per activar-ne un.
lookup-msg-incomplete = Cerca incompleta: no s’han pogut llegir alguns diccionaris. Obre «Gestiona els diccionaris» per veure’n els detalls.
lookup-msg-missing = No s’ha trobat cap diccionari. Afegeix un diccionari StarDict a la carpeta dictionaries/ de Verso, obre «Diccionaris» i toca «Torna a escanejar».
lookup-msg-no-result = No s’ha trobat cap definició. Edita la paraula de dalt o canvia de conjunt de diccionaris.
lookup-msg-no-result-long = No s’ha trobat cap definició. Prova un altre conjunt de diccionaris.
lookup-msg-read-error = No s’ha pogut llegir aquesta entrada. Obre «Gestiona els diccionaris» per veure’n els detalls o tria un altre resultat.
lookup-parts-of = Parts de «{ $query }»
lookup-picker-back = Enrere
lookup-picker-choose-set = Tria un conjunt per a aquest llibre
lookup-picker-no-languages = Cap llengua assignada
lookup-picker-set-change = Conjunt: { $set } · Canvia
lookup-preparing = S’està preparant…
lookup-provider-deepl-api-key = Amb la teva clau de l’API
lookup-provider-deepl-no-from = DeepL no tradueix des d’aquesta llengua ({ $language }); respon el Traductor de Google
lookup-provider-deepl-no-into = DeepL no tradueix a aquesta llengua ({ $language }); respon el Traductor de Google
lookup-provider-google = Traductor de Google
lookup-provider-google-sub = No cal configurar-lo
lookup-retry = Torna-ho a provar
lookup-save-prefs-error = No s’han pogut desar les preferències dels diccionaris
lookup-searching = S’està cercant…
lookup-size-automatic = Automàtic
lookup-submit = Consulta
lookup-tab-dictionary = Diccionari
lookup-tab-translate = Tradueix
lookup-tab-wikipedia = Viquipèdia
lookup-title-dictionary = Consulta la paraula
lookup-title-translate = Tradueix el text
lookup-title-wikipedia = Cerca a la Viquipèdia
lookup-translate-already-in = El text ja és en { $language }
lookup-translate-already-in-body = El text ja és en la llengua de destinació. Tria’n una altra.
lookup-translate-auto = Automàtic
lookup-translate-auto-detected = Automàtic ({ $language })
lookup-translate-detect-auto = Detecta automàticament
lookup-translate-fallback-from = { $service } · DeepL no tradueix des d’aquesta llengua ({ $language })
lookup-translate-fallback-into = { $service } · DeepL no tradueix a aquesta llengua ({ $language })
lookup-translate-fallback-no-key = { $service } · No hi ha cap clau de DeepL desada
lookup-translate-into-which = A quina llengua vols traduir?
lookup-translate-unasked = Edita les paraules de dalt per traduir-les.
lookup-translate-waiting = S’està traduint…
lookup-wiki-empty-article = Aquest article no conté text per mostrar.
lookup-wiki-no-article-edit = Edita les paraules de dalt o tria una altra llengua.
lookup-wiki-no-exact = Cap coincidència exacta · { $count }
lookup-wiki-opening = S’està obrint «{ $title }»…
lookup-wiki-other-matches = Altres coincidències
lookup-wiki-redirected = Redirigit des de «{ $from }»
lookup-wiki-result-count =
    { $count ->
        [one] { $count } resultat
       *[other] { $count } resultats
    }
lookup-wiki-searching = S’està cercant a la Viquipèdia en { $language }…
lookup-wiki-unasked = Edita les paraules de dalt per consultar-les.
lookup-word-placeholder = Paraula
online-err-busy = Massa sol·licituds des d’aquesta xarxa. Espera un minut i torna-ho a provar.
online-err-choose-another-language = Tria una altra llengua.
online-err-connecting = Torna-ho a provar d’aquí a un moment.
online-err-no-article = Pot ser que s’hagi mogut o suprimit.
online-err-no-connection = Comprova que tinguis una xarxa desada a l’abast i torna-ho a provar.
online-err-query-too-long = Consulta poques paraules alhora.
online-err-quota = Has arribat al límit mensual de caràcters. Canvia al Traductor de Google a Configuració o torna-ho a provar més endavant.
online-err-refused = Ha respost «{ $code }». Torna-ho a provar més endavant.
online-err-status = Ha respost amb l’error { $code }. Torna-ho a provar més endavant.
online-err-text-too-long = Selecciona com a màxim 4.000 caràcters alhora.
online-err-timeout = Pot ser que la connexió sigui lenta.
online-err-title-busy = El servei { $service } està ocupat
online-err-title-connecting = La Wi-Fi encara s’està connectant
online-err-title-language = { $service } no admet aquesta llengua
online-err-title-no-article = No s’ha trobat cap article
online-err-title-no-connection = No s’ha pogut establir la connexió Wi-Fi
online-err-title-problem = Hi ha hagut un problema amb { $service }
online-err-title-query-too-long = El text és massa llarg per consultar-lo
online-err-title-quota = S’ha superat la quota de { $service }
online-err-title-same-language = Les dues llengües coincideixen
online-err-title-text-too-long = El text és massa llarg per traduir-lo
online-err-title-timeout = { $service } ha trigat massa a respondre
online-err-title-tls = No s’ha pogut establir una connexió segura
online-err-title-unauthorized = { $service } ha rebutjat la clau de l’API
online-err-title-unreachable = No s’ha pogut contactar amb { $service }
online-err-title-wifi-off = La Wi-Fi està desactivada
online-err-tls = Comprova que la data i l’hora del { $device } siguin correctes i torna-ho a provar.
online-err-too-large = La resposta és massa gran per mostrar-la.
online-err-unauthorized = Comprova la clau de l’API de DeepL a Configuració → Diccionaris i traducció → Traducció o enganxa-la a «Transferència per Wi-Fi».
online-err-unreachable = Pot ser que aquesta xarxa no tingui accés a internet.
online-err-unreadable = No s’ha pogut llegir la resposta.
online-err-wifi-off = Activa-la des del tauler superior o des de la configuració del { $device } i torna-ho a provar.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Et donem la benvinguda
setup-page-library = Biblioteca
setup-page-turning = Pas de pàgina
setup-page-layout = La teva pàgina
setup-page-koreader = Des de KOReader
setup-page-ready = Tot a punt
setup-skip = Omet
setup-back = Enrere
setup-next = Següent
setup-finish = Comença a llegir
setup-skip-setup = Omet la configuració inicial
setup-start = Comença
setup-add-folder = Afegeix una altra carpeta…
setup-welcome-subtitle = Tria unes quantes opcions abans de començar. Les pots canviar més endavant a Configuració.
setup-library-intro = Verso mostra els llibres en format EPUB, PDF, FB2, còmic, Markdown i text de les carpetes activades aquí i de les seves subcarpetes.
setup-turning-hint-portrait = Toca la pàgina de dalt per provar-ho. També pots passar pàgina amb un lliscament cap a l’esquerra o la dreta.
setup-turning-hint-landscape = Toca la pàgina de l’esquerra per provar-ho. També pots passar pàgina amb un lliscament cap a l’esquerra o la dreta.
setup-zone-back = Enrere: la pàgina anterior.
setup-zone-next = Següent: la pàgina següent.
setup-zone-menu = Menú: índex, notes, mida del text i més opcions.
setup-zone-bookmark = Punt de llibre: marca la pàgina o en treu la marca.
setup-corner-note = Torna a tocar la cantonada per treure el punt de llibre.
setup-gesture-menu = Toca el centre de la pàgina per obrir el menú.
setup-gesture-drawer = Llisca cap avall des de la part superior per accedir a la llum, la Wi-Fi i la Configuració.
setup-gesture-lookup = Mantén premuda una paraula per consultar-la al diccionari.
setup-gesture-bookmark = Toca la cantonada superior dreta per afegir un punt de llibre.
setup-updates-every = Cada { $hours } hores, només si la Wi-Fi ja està activada.
setup-ready-rerun = Torna a fer la configuració inicial des de Configuració → Ajuda.
setup-koreader-intro = Importa de KOReader el progrés, els ressaltats, les notes i els punts de llibre.
setup-waiting-library = S’està esperant que s’acabi d’escanejar la biblioteca…
setup-page-count = { $current } de { $total }
transfer-stop-title = Vols aturar la transferència per Wi-Fi?
transfer-stop-message = Encara s’està rebent un fitxer. Si atures la transferència ara, es cancel·larà.
transfer-keep-waiting = Continua esperant
transfer-stop-button = Atura
transfer-restart-title = Reinicia Verso per aplicar els canvis
transfer-restart-button = Reinicia
transfer-exit-button = Surt
transfer-restart-message = Has modificat les dades de Verso per Wi-Fi. Verso les llegeix en iniciar-se i, fins aleshores, pot sobreescriure els canvis. Reinicia’l ara per aplicar-los.
transfer-exit-message = Has modificat les dades de Verso per Wi-Fi. Surt de Verso i torna’l a obrir per aplicar els canvis. Fins aleshores, Verso els pot sobreescriure. En sortir, no es desen les dades.
transfer-later-toast = Verso pot sobreescriure els canvis fins que es torni a iniciar.
transfer-restarting = S’està reiniciant…
transfer-stopping = S’està aturant…
transfer-start-again = Torna a iniciar
transfer-saved-networks = Verso fa servir les xarxes desades a la configuració del { $device }.
transfer-starting-title = S’està activant la Wi-Fi…
transfer-waiting-title = S’està esperant que es connecti la Wi-Fi…
transfer-no-network-title = La Wi-Fi no s’ha connectat
transfer-no-network-note = Comprova la xarxa a la configuració del { $device } i torna-ho a provar.
transfer-stopped-title = S’ha aturat la transferència per Wi-Fi
transfer-stopped-idle-note = S’atura després de 10 minuts d’inactivitat per estalviar bateria.
transfer-stopped-slept-note = S’atura mentre el { $device } està en repòs.
transfer-failed-wifi-title = No s’ha pogut activar la Wi-Fi
transfer-failed-wifi-note = Torna-ho a provar o activa la Wi-Fi a la configuració del { $device }.
transfer-failed-port-title = El port 80 està ocupat
transfer-failed-port-note = Un altre programa del { $device } està fent servir aquest port.
transfer-failed-server-title = No s’ha pogut iniciar la transferència per Wi-Fi
transfer-failed-server-note = Torna-ho a provar. Trobaràs els detalls a verso.log.
transfer-open-prompt = Al mòbil o a l’ordinador, obre
transfer-or-ip = o { $ip }
transfer-code-label = Codi
transfer-code-note = Només des de la mateixa xarxa Wi-Fi. El codi QR inclou el codi d’accés.
transfer-locked-label = Accés blocat
transfer-locked-note = Has introduït massa codis incorrectes. Toca Fet i torna a obrir Transferència per Wi-Fi per obtenir un codi nou.
transfer-no-code-label = No cal cap codi
transfer-no-code-note = Qualsevol persona connectada a aquesta Wi-Fi hi pot accedir. Torna a activar el codi a Configuració → Wi-Fi i transferència.
transfer-received-label = Rebuts
transfer-received-empty = Els llibres i els diccionaris que enviïs apareixeran aquí.
transfer-activity-receiving = s’està rebent…
transfer-activity-deleted = S’ha suprimit: { $name }
transfer-activity-dictionary = Diccionari: { $name }
transfer-setting-catalogs-saved = Catàlegs desats des de la pàgina web
transfer-setting-sync-saved = S’han desat les credencials de sincronització
transfer-setting-translate = Traducció: { $provider }
calibre-title = Calibre
calibre-disconnect = Desconnecta
calibre-slept-title = Sense connexió
calibre-slept-note = La connexió s’interromp mentre el { $device } està en repòs.
calibre-searching-title = S’està cercant el calibre…
calibre-start-note = Al calibre, obre el menú de connexió i compartició i inicia la connexió amb un dispositiu sense fil.
calibre-connecting-title = S’està connectant a { $host }…
calibre-connected-title = Connexió establerta amb «{ $library }»
calibre-connected-note = A { $host }. Envia llibres des del calibre i apareixeran a la biblioteca.
calibre-not-found-title = No s’ha trobat el calibre
calibre-not-found-note = Al calibre, obre el menú de connexió i compartició i inicia la connexió amb un dispositiu sense fil. L’ordinador ha de ser a la mateixa xarxa Wi-Fi. Si encara no es troba el calibre, escriu-ne l’adreça a Configuració → Biblioteca → Calibre.
calibre-failed-address-title = L’adreça del calibre no és vàlida
calibre-failed-address-note = Comprova-la a Configuració → Biblioteca → Calibre. Ha de tenir un format com ara 192.168.1.20:9090.
calibre-failed-connect-title = No s’ha pogut connectar a { $host }
calibre-failed-connect-note = Comprova que la connexió amb dispositius sense fil del calibre continuï activa i torna-ho a provar.
calibre-failed-connect-typed-note = Comprova l’adreça del calibre a Configuració → Biblioteca → Calibre i assegura’t que la connexió amb dispositius sense fil estigui activa.
calibre-failed-library-title = No es poden rebre llibres
calibre-failed-lost-title = S’ha perdut la connexió
calibre-failed-lost-note = El calibre o la xarxa Wi-Fi ha deixat de respondre.
calibre-ended-title = El calibre s’ha desconnectat
calibre-ended-note = El calibre ha tancat la connexió.
calibre-wrong-password-title = Contrasenya incorrecta
calibre-wrong-password-note = El calibre demana una contrasenya. Comprova-la a Configuració → Biblioteca → Calibre.
calibre-busy-title = El calibre està ocupat
calibre-busy-note = El calibre està connectat a { $device }. Desconnecta’l des d’allà i torna-ho a provar.
calibre-busy-another = un altre dispositiu
calibre-received-label = Rebuts
calibre-received-empty = Aquí apareixeran els llibres que enviïs des del calibre.
calibre-receiving = S’està rebent «{ $title }»
calibre-receiving-count = { $this } de { $total }
calibre-received =
    { $count ->
        [one] { $count } llibre rebut
       *[other] { $count } llibres rebuts
    }
calibre-deleted =
    { $count ->
        [one] { $count } llibre suprimit
       *[other] { $count } llibres suprimits
    }
calibre-not-received = no rebut
calibre-connect = Connecta’t al calibre
calibre-connect-note = Primer, al calibre, obre el menú de connexió i compartició i inicia la connexió amb un dispositiu sense fil.
calibre-kw-connect = calibre, sense fil, envia al dispositiu
calibre-address = Adreça del calibre
calibre-address-automatic = Automàtica
calibre-address-note = L’opció automàtica cerca el calibre a la xarxa Wi-Fi. Si no el troba, escriu l’adreça que mostra el calibre, com ara 192.168.1.20:9090.
calibre-kw-address = ip, amfitrió, port, servidor
calibre-address-invalid = Escriu una adreça com ara 192.168.1.20:9090.
calibre-address-is-catalog = Les adreces de catàleg van a Biblioteca → Catàlegs.
calibre-password = Contrasenya
calibre-password-none = Cap
calibre-kw-password = contrasenya
calibre-folder-default = A la primera carpeta de la biblioteca
calibre-folder-default-sub = A { $folder }
calibre-err-no-library-folder = Primer afegeix una carpeta a la biblioteca.
calibre-err-records-read = No s’ha pogut llegir la llista de llibres enviats pel calibre.
calibre-err-records-save = No s’ha pogut desar la llista de llibres enviats pel calibre: { $error }
calibre-err-file-name = No s’ha pogut triar un nom de fitxer: { $error }
calibre-err-make-folder = No s’ha pogut crear la carpeta { $folder }.
calibre-err-folder = No es poden enviar llibres a { $folder }: { $error }.
calibre-err-restart-first = Primer reinicia Verso al { $device }.
calibre-err-name-taken = Ja hi ha un altre llibre del calibre amb aquest nom al { $device }.
calibre-err-format = Verso no pot llegir aquest tipus de llibre.
calibre-err-write = No s’ha pogut escriure el llibre: { $error }
calibre-err-save-book = No s’ha pogut desar el llibre: { $error }
calibre-err-delete = No s’ha pogut suprimir { $name }: { $error }
downloads-install = Instal·la
downloads-remove = Suprimeix
downloads-row-installed = Instal·lat · { $size }
downloads-row-available = Baixada de { $size }
downloads-row-from-file = Des d’un fitxer del { $device } · { $size }
downloads-row-update-first = Baixada de { $size } · Actualitza Verso primer
downloads-checking = S’està comprovant si hi ha baixades…
downloads-note = Si instal·les o suprimeixes tipus de lletra o formes de paraules, Verso es reiniciarà. Es conserven els llibres, la configuració i les posicions de lectura.
downloads-empty-title = Encara no hi ha baixades
downloads-empty-note = Si una versió ofereix tipus de lletra o formes de paraules opcionals, apareixeran aquí.
downloads-update-first = Actualitza Verso primer
downloads-update-first-note = Les baixades provenen de la versió més recent, Verso { $version }. Actualitza des de Configuració → Actualitzacions i baixades.
module-remove-title = Vols suprimir { $name }?
module-remove-message = Verso es reiniciarà i tornarà a la pantalla d’inici per suprimir-lo. Els seus fitxers ({ $size }) se suprimiran amb l’actualització o baixada següent.
module-install-message = { $about }Baixada de { $download }, { $unpacked } un cop instal·lat. Verso es reiniciarà i tornarà a la pantalla d’inici per instal·lar-lo.
module-install-from-file-message = { $about }S’instal·la del fitxer de { $size } del { $device }, sense baixar res. { $unpacked } un cop instal·lat. Verso es reiniciarà a l’inici per instal·lar-lo.
module-fonts-reopen-note = Verso ha de tornar a compondre els llibres. Poden trigar més a obrir-se la primera vegada.
module-blocked-remove = Inicia Verso de la manera habitual per suprimir baixades.
module-blocked-install = Inicia Verso de la manera habitual per instal·lar baixades.
get-dicts-heading-books = En les llengües dels teus llibres
get-dicts-heading-others = Altres llengües
get-dicts-state-installed = Instal·lat
get-dicts-state-update = Actualització disponible
get-dicts-state-waiting = En espera
get-dicts-state-preparing = S’està preparant…
get-dicts-state-downloading = S’està baixant: { $percent } %
get-dicts-state-unpacking = S’està descomprimint…
get-dicts-state-installing = S’està instal·lant…
get-dicts-state-removing = S’està suprimint…
get-dicts-thesaurus = Tesaurus: { $language }
get-dicts-licence = Llicència: { $licence }.
get-dicts-source = Font: { $url }
get-dicts-search-placeholder = Llengua o diccionari
get-dicts-needs-newer = Actualitza Verso
get-dicts-failed = Ha fallat
get-dicts-note-fetching = S’està obtenint la llista de diccionaris…
get-dicts-note-stale = Es mostra la llista de { $date }. { $error }
get-dicts-note-checking = S’està comprovant si hi ha diccionaris nous…
get-dicts-note-ready = Els diccionaris s’instal·len en segon pla i estan disponibles de seguida. Toca’n un per veure’n els detalls.
get-dicts-toast-removed = S’ha suprimit { $name }
get-dicts-toast-ready = { $name } ja està a punt
get-dicts-empty-search = Cap diccionari coincideix amb la cerca
get-dicts-empty = No hi ha cap diccionari per mostrar
pack-sheet-installed = Instal·lat: { $unpacked }.
pack-sheet-removing = S’estan suprimint els seus fitxers ({ $unpacked }).
pack-sheet-large = Baixada gran: { $download }, i { $unpacked } un cop instal·lat. Connecta el carregador abans de continuar.
pack-sheet-update = Actualització: baixada de { $download }, { $unpacked } instal·lat.
pack-sheet-available = Baixada de { $download }, { $unpacked } un cop instal·lat.
pack-sheet-needs-newer = Cal Verso { $version } o posterior. Actualitza Verso a Configuració → Actualitzacions i baixades.
get-dicts-action-update = Actualitza
get-dicts-action-stop = Atura

## Weekdays & Reading Stats (#25)

weekday-short-1 = dl.
weekday-short-2 = dt.
weekday-short-3 = dc.
weekday-short-4 = dj.
weekday-short-5 = dv.
weekday-short-6 = ds.
weekday-short-7 = dg.
weekday-initial-1 = Dl
weekday-initial-2 = Dt
weekday-initial-3 = Dc
weekday-initial-4 = Dj
weekday-initial-5 = Dv
weekday-initial-6 = Ds
weekday-initial-7 = Dg
stats-books-count =
    { $count ->
        [one] { $count } llibre
       *[other] { $count } llibres
    }
stats-books-empty-all = Encara no hi ha cap llibre llegit.
stats-books-empty-finished = Encara no hi ha cap llibre acabat.
stats-books-finished-count =
    { $count ->
        [one] { $count } acabat
       *[other] { $count } acabats
    }
stats-calendar-landscape-note = { $duration } · { $days } d
stats-calendar-tap-hint = Toca un dia per veure’n les sessions
stats-cell-hours-min = { $hours } h { $minutes }
stats-chart-daily = Lectura diària
stats-chart-days-read = { $days } de lectura
stats-chart-days-read-goal = { $days } de lectura · { $goal }/dia
stats-chart-monthly = Lectura mensual
stats-chart-weekly = Lectura setmanal
stats-chart-yearly = Lectura anual
stats-chart-pages-goal = { $days } de lectura · { $goal } p./dia
stats-compact-min = { $minutes } min
stats-compact-pages = { $pages } p
stats-daily-goal-heading = Objectiu diari de lectura
stats-daily-goal-label = Objectiu diari
stats-day-empty = No hi ha cap lectura registrada aquest dia.
stats-day-summary = { $duration }, { $pages }, { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
        [one] { $count } dia
       *[other] { $count } dies
    }
stats-days-compact = { $days } d
stats-empty-note = Obre un llibre i llegeix unes quantes pàgines. Aquí apareixeran el temps de lectura, les ratxes i l’historial.
stats-empty-title = Encara no hi ha estadístiques de lectura
stats-filter-all = Tots
stats-filter-finished = Acabats
stats-finished-date = Acabat: { $date }
stats-finished-on = Acabat { $date }
stats-first-read = Primera lectura: { $date }
stats-goal-kind-pages = Pàgines
stats-goal-kind-time = Temps
stats-goal-left = Temps restant: { $duration }
stats-goal-met = Objectiu assolit
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } pàgina
       *[other] { $formatted } pàgines
    }
stats-goal-pages-left =
    { $count ->
        [one] Queda { $formatted } pàgina
       *[other] Queden { $formatted } pàgines
    }
stats-goal-pages-pill =
    { $count ->
        [one] Objectiu: { $goal } p.
       *[other] Objectiu: { $goal } p.
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] Avui: { $done } / { $goal } p.
       *[other] Avui: { $done } / { $goal } p.
    }
stats-goal-pill = Objectiu: { $goal }
stats-goal-today-progress = Avui: { $done } / { $goal }
stats-group-by-book = Agrupa per llibre
stats-kpi-avg-day = Mitjana per dia
stats-kpi-books-finished = Llibres acabats
stats-kpi-days-read = Dies amb lectura
stats-kpi-pages-read = Pàgines llegides
stats-kpi-reading-pace = Ritme de lectura
stats-kpi-time-read = Temps de lectura
stats-legend-less = Menys
stats-legend-more = Més
stats-longest-label = Més llarga
stats-month-finished =
    { $count ->
        [one] { $count } acabat
       *[other] { $count } acabats
    }
stats-no-sessions = Cap sessió
stats-no-time-logged = Cap temps registrat
stats-pace-wpm = { $wpm } ppm
stats-pages =
    { $count ->
        [one] { $formatted } pàgina
       *[other] { $formatted } pàgines
    }
stats-period-month = { $month } de { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Sessions de lectura ({ $count })
stats-removed-from-library = Tret de la biblioteca
stats-removed-tag = Tret
stats-reset = Restableix
stats-reset-book = Restableix
stats-reset-book-title = Vols restablir les estadístiques de lectura?
stats-reset-book-message = Se suprimiran el temps de lectura, les pàgines i les sessions de { $title }. Les dates en què el vas acabar es conserven. No es pot desfer.
stats-reset-done = S’han restablert les estadístiques de lectura
stats-reset-error = No s’han pogut restablir les estadístiques de lectura
stats-save-goal-error = No s’ha pogut desar l’objectiu
stats-save-setting-error = No s’ha pogut desar l’opció
stats-sessions-count =
    { $count ->
        [one] { $count } sessió
       *[other] { $count } sessions
    }
stats-set-goal = Fixa l’objectiu
stats-short-hours = { $hours } h
stats-short-hours-min = { $hours } h { $minutes }
stats-short-kpages = { $thousands }k
stats-span-all-time = Tot el període
stats-span-month = Mes
stats-span-week = Setmana
stats-span-year = Any
stats-status-finished = Acabat
stats-status-rereading = En relectura
stats-streak-label = Ratxa
stats-tab-books = Llibres
stats-tab-calendar = Calendari
stats-tab-overview = Resum
stats-thousands-sep = .
stats-title = Estadístiques de lectura
stats-under-min-short = < 1 min
stats-untimed-finished = Marcat com a acabat. Verso no té temps de lectura registrat (importat o acabat abans).
stats-untimed-finished-on = Marcat com a acabat el { $date }. Verso no té temps de lectura registrat (importat o acabat abans).
stats-untitled = Sense títol
stats-zero-mins = 0 min

## Wi-Fi Transfer Web App (#27)

web-book-added = S’ha afegit «{ $title }».
web-book-added-as = S’ha afegit «{ $title }» (desat com a { $filename }).
web-book-dnf = abandonat
web-book-dnf-progress = abandonat · { $percent } %
web-book-done = acabat
web-book-done-rereading = acabat · relectura al { $percent } %
web-book-download-title = Baixa { $name }
web-book-finished-title = Acabat { $date }
web-book-invalid-header = { $name }: no és un fitxer { $format } vàlid. Fes servir la pestanya «Fitxers» per a altres fitxers.
web-book-new = nou
web-book-unsupported = { $name }: aquí només es poden afegir llibres en format EPUB, PDF, FB2, còmic (CBZ, CBT), Markdown i text (TXT). Fes servir la pestanya «Fitxers» per a altres fitxers.
web-book-word = llibre
web-books-drop = Deixa anar els llibres aquí o
web-books-empty = Encara no hi ha llibres a la biblioteca.
web-books-formats = Admet els formats .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown i .txt.
web-books-group-loose = Llibres fora de les carpetes
web-books-group-root-loose = { $root } (fora de carpetes)
web-books-group-store-books = Llibres de la botiga
web-books-readonly = Els llibres són de només lectura fins que Verso es reiniciï, perquè has modificat les seves dades a «Fitxers». Toca «Fet» al { $device } i després «Reinicia».
web-books-search-empty = Cap llibre coincideix amb «{ $query }».
web-cancel = Cancel·la
web-catalog-add = Afegeix un catàleg
web-catalog-address = Adreça
web-catalog-confirm-delete = Es traurà el catàleg de Verso. Els llibres baixats es queden a la biblioteca.
web-catalog-delete-failed = No s’ha pogut treure el catàleg.
web-catalog-edit = Edita { $name }
web-catalog-empty = Encara no hi ha catàlegs. Afegeix-ne un per baixar-ne llibres en aquest { $device } per Wi-Fi.
web-catalog-http-hint = Aquest catàleg no està xifrat: altres persones de la xarxa podrien llegir les credencials.
web-catalog-name = Nom
web-catalog-password = Contrasenya
web-catalog-password-hint = La contrasenya no es torna a mostrar. Deixa el camp buit per conservar la desada. Aquesta pàgina no està xifrada i altres persones de la xarxa en podrien llegir les credencials. Introdueix-les només en una xarxa de confiança.
web-catalog-password-placeholder = Desada (deixa-ho buit per conservar-la)
web-catalog-preset = Perfil
web-catalog-readonly = Els catàlegs són de només lectura fins que Verso es reiniciï, perquè has modificat les seves dades a «Fitxers». Toca «Fet» al { $device } i després «Reinicia».
web-catalog-remove = Treu
web-catalog-save = Afegeix el catàleg
web-catalog-save-edited = S’ha desat el catàleg.
web-catalog-save-failed = No s’ha pogut desar el catàleg.
web-catalog-saved = S’ha afegit «{ $name }».
web-catalog-username = Nom d’usuari
web-choose-dest-first = Tria primer una carpeta de destinació.
web-choose-files = Tria fitxers
web-close = Tanca
web-confirm-delete-all-title = Vols suprimir tot el contingut de «{ $name }»?
web-confirm-delete-book = Se suprimiran el fitxer del llibre i el seu progrés de lectura del { $device }.
web-confirm-delete-dict = Se suprimiran el diccionari i la memòria cau del seu índex de la carpeta de Verso.
web-confirm-delete-file = Se suprimirà el fitxer del { $device }.
web-confirm-delete-folder-fallback = Se suprimiran la carpeta i tot el seu contingut.
web-confirm-delete-koreader = Se suprimiran KOReader i tota la seva configuració, el progrés de lectura i els ressaltats. No es pot desfer.
web-confirm-delete-library = És una carpeta de la biblioteca o en conté una. Se’n suprimiran tots els llibres i el progrés de lectura. No es pot desfer.
web-confirm-delete-link = Se suprimirà l’enllaç del { $device }, però no la destinació.
web-confirm-delete-shot = Se suprimirà la captura del { $device }.
web-confirm-delete-title = Vols suprimir «{ $name }»?
web-create = Crea
web-deepl-key-hint = Les claus gratuïtes (fins a 500.000 caràcters al mes a deepl.com) acaben en :fx. Les claus Pro es detecten automàticament. Per a les llengües que DeepL no admet, es fa servir el Traductor de Google. La clau només es desa en aquest { $device } i no s’inclou als informes de problemes. Aquesta pàgina no està xifrada i altres persones de la xarxa podrien llegir la clau. Enganxa-la només en una xarxa de confiança.
web-deepl-key-label = Clau de l’API de DeepL
web-deepl-key-placeholder = Enganxa la clau de l’API de DeepL (les gratuïtes acaben en :fx)
web-deepl-key-removed = S’ha suprimit la clau de l’API de DeepL.
web-deepl-key-saved = S’ha desat la clau de l’API de DeepL i s’ha activat DeepL.
web-deepl-paste-first = Enganxa primer una clau de l’API de DeepL.
web-deepl-remove = Suprimeix la clau
web-deepl-save = Desa la clau
web-deepl-saved-badge = ✓ Desat
web-delete = Suprimeix
web-delete-book-failed = No s’ha pogut suprimir el llibre.
web-delete-dict-failed = No s’ha pogut suprimir el diccionari.
web-delete-everything = Suprimeix-ho tot
web-delete-failed = No s’ha pogut suprimir.
web-delete-label = Suprimeix { $name }
web-delete-shot-failed = No s’ha pogut suprimir la captura.
web-deleted-item = S’ha suprimit «{ $name }».
web-dict-fallback-name = diccionari
web-dict-incomplete = Els fitxers del diccionari no estan complets.
web-dict-installed = S’ha instal·lat { $name }.
web-dict-start-failed = No s’ha pogut començar a pujar el diccionari.
web-dict-unpacking = s’està descomprimint…
web-dict-unsupported-archive = { $name }: format de fitxer comprimit no compatible. Descomprimeix-lo abans o torna’l a comprimir en .zip, .tar.gz o .tar.bz2.
web-dict-unsupported-file = { $name }: envia un fitxer .zip, .tar.gz o .tar.bz2, o els fitxers StarDict per separat. Fes servir la pestanya «Fitxers» per a altres fitxers.
web-dict-upload-cancelled = S’ha cancel·lat la pujada del diccionari.
web-dict-upload-incomplete = No s’ha acabat de pujar el diccionari. Torna-ho a provar.
web-dict-words =
    { $count ->
        [one] { $formatted } paraula
       *[other] { $formatted } paraules
    }
web-dicts-drop = Deixa anar aquí un arxiu StarDict o els fitxers per separat, o bé
web-dicts-empty = Encara no hi ha diccionaris instal·lats.
web-dicts-formats = Admet fitxers .zip, .tar.gz i .tar.bz2, i fitxers .ifo, .idx, .dict i .syn per separat.
web-dicts-installed =
    { $count ->
        [one] { $count } diccionari instal·lat
       *[other] { $count } diccionaris instal·lats
    }
web-dismiss = Tanca
web-download = Baixa
web-download-all-zip = Baixa-ho tot (.zip)
web-download-label = Baixa { $name }
web-enter-name = Introdueix un nom.
web-files-drop = Deixa anar els fitxers aquí o
web-files-files-count =
    { $count ->
        [one] { $count } fitxer
       *[other] { $count } fitxers
    }
web-files-folders-count =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetes
    }
web-files-locked = Només de lectura: Verso o el jailbreak necessiten que es mantingui tal com està. Per modificar-lo, activa el mode de desenvolupador: al { $device }, toca cinc vegades la línia de la versió a Configuració → Actualitzacions i baixades.
web-files-locked-system = Només de lectura, fins i tot en mode de desenvolupador: el sistema del { $device } necessita que es mantingui tal com està.
web-files-live-note = Verso aplicarà aquests canvis quan es reiniciï: toca «Fet» al { $device } i després «Reinicia». Fins aleshores, la pestanya «Llibres» és de només lectura.
web-restart-first = Primer reinicia Verso per aplicar els canvis: toca «Fet» al { $device }.
web-files-protected = Pots obrir aquesta carpeta i afegir-hi fitxers, però no pots canviar-li el nom, moure-la ni suprimir-la. Verso o el { $device } necessiten que es mantingui on és.
web-files-show-hidden = Mostra els fitxers ocults
web-files-shortcut-books = Llibres
web-files-shortcut-fonts = Tipus de lletra
web-files-shortcut-dictionaries = Diccionaris
web-files-shortcut-exports = Exportacions
web-files-shortcut-screenshots = Captures de pantalla
web-files-shortcut-sleep = Imatges de repòs
web-files-shortcut-reports = Informes
web-files-shortcut-everything = Tot
web-folder-create-failed = No s’ha pogut crear la carpeta.
web-folder-created = S’ha creat la carpeta «{ $name }».
web-folder-empty = Aquesta carpeta és buida.
web-folder-holds = Aquesta carpeta conté { $files } i { $folders } ({ $size }). Se’n suprimirà tot el contingut.
web-folder-holds-more = Aquesta carpeta conté més de { $files } i { $folders } ({ $size }). Se’n suprimirà tot el contingut.
web-folder-name-placeholder = Nom de la carpeta
web-folder-open-failed = No s’ha pogut obrir aquesta carpeta.
web-folder-readonly = Aquesta carpeta és de només lectura.
web-footer-source = Codi font (AGPLv3)
web-gone-body = Torna a obrir «Transferència per Wi-Fi» al { $device } i recarrega aquesta pàgina.
web-gone-title = S’ha aturat la transferència per Wi-Fi
web-hl-all = Tots els ressaltats
web-hl-all-error = No s’han pogut carregar els ressaltats.
web-hl-all-filter-empty = Cap ressaltat no coincideix amb aquests filtres.
web-hl-all-results =
    { $count ->
        [one] { $count } resultat
       *[other] { $count } resultats
    }
web-hl-all-search-label = Cerca a tots els ressaltats
web-hl-all-search-placeholder = Cerca a tots els ressaltats…
web-hl-books-count =
    { $count ->
        [one] { $count } llibre amb ressaltats
       *[other] { $count } llibres amb ressaltats
    }
web-hl-bookmarks-count =
    { $count ->
        [one] { $count } punt de llibre
       *[other] { $count } punts de llibre
    }
web-hl-by-book = Per llibre
web-hl-chip-bookmarks = Punts de llibre
web-hl-chip-notes = Notes
web-hl-color-blue = Blau
web-hl-color-green = Verd
web-hl-color-orange = Taronja
web-hl-color-pink = Rosa
web-hl-color-yellow = Groc
web-hl-count =
    { $count ->
        [one] { $count } ressaltat
       *[other] { $count } ressaltats
    }
web-hl-copy = Copia
web-hl-copied = Copiat
web-hl-download-label = Baixa els ressaltats de { $name }
web-hl-download-title = Baixa els ressaltats en Markdown
web-hl-empty = Encara no hi ha ressaltats.
web-hl-filter-label = Filtra els ressaltats
web-hl-notes-count =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notes
    }
web-hl-preview-bookmark = Punt de llibre
web-hl-preview-error = No s’han pogut carregar els ressaltats d’aquest llibre.
web-hl-preview-label = Previsualitza els ressaltats de { $name }
web-hl-preview-loading = S’estan carregant els ressaltats…
web-hl-preview-note = Nota
web-hl-preview-search-empty = Cap ressaltat no coincideix amb «{ $query }».
web-hl-preview-search-label = Cerca als ressaltats d’aquest llibre
web-hl-preview-search-placeholder = Cerca als ressaltats…
web-hl-preview-title = Previsualitza els ressaltats
web-hl-preview-untitled = Sense títol
web-hl-preview-untitled-chapter = Capítol sense títol
web-hl-search-empty = Cap llibre amb ressaltats coincideix amb «{ $query }».
web-hl-show-more = Mostra’n més (en queden { $count })
web-hl-style-highlight = Ressaltat
web-hl-style-strikethrough = Ratllat
web-hl-style-underline = Subratllat
web-hl-view-label = Vista dels ressaltats
web-kept-existing = S’ha conservat el fitxer que ja hi havia: { $name }.
web-loading = S’està carregant…
web-login-busy = Espera un moment i torna-ho a provar.
web-login-locked = Has introduït massa codis incorrectes i s’ha blocat l’accés. Al { $device }, toca Fet i torna a obrir Transferència per Wi-Fi per obtenir un codi nou.
web-login-new-code = Massa intents. Ara el { $device } mostra un codi nou.
web-login-wrong = El codi no és correcte. Comprova el codi que mostra el { $device }.
web-more-queued =
    { $count ->
       *[other] { $count } més a la cua
    }
web-move = Mou
web-move-confirm-title = Vols moure «{ $name }»?
web-move-dialog-title = Mou «{ $name }»
web-move-failed = No s’ha pogut moure.
web-move-here = Mou aquí
web-move-label = Mou { $name }
web-needs-documents-move = El { $device } desa els llibres a «documents». Si mous la carpeta, la pantalla d’inici del { $device } deixarà de trobar-los.
web-needs-documents-rename = El { $device } desa els llibres a «documents». Si canvies el nom de la carpeta, la pantalla d’inici del { $device } deixarà de trobar-los.
web-needs-koreader-move = KOReader necessita aquesta carpeta. Si la mous, KOReader no s’iniciarà.
web-needs-koreader-rename = KOReader necessita aquesta carpeta. Si li canvies el nom, KOReader no s’iniciarà.
web-needs-library-move = És una carpeta de la biblioteca de Verso o en conté una. Si la mous, Verso no en mostrarà els llibres fins que hi afegeixis la nova ubicació a Configuració → Biblioteca.
web-needs-library-rename = És una carpeta de la biblioteca de Verso o en conté una. Si en canvies el nom, Verso no en mostrarà els llibres fins que hi afegeixis la nova ubicació a Configuració → Biblioteca.
web-new-folder-btn = + Carpeta nova
web-new-folder-label = Nom de la carpeta nova
web-new-name-label = Nom nou
web-no-folders-here = No hi ha carpetes aquí.
web-ok = D’acord
web-provider-google = Traductor de Google
web-rename = Canvia el nom
web-rename-confirm-title = Vols canviar el nom de «{ $name }»?
web-rename-dialog-title = Canvia el nom de «{ $name }»
web-rename-failed = No s’ha pogut canviar el nom.
web-rename-label = Canvia el nom de { $name }
web-replace = Substitueix
web-replace-body = Ja hi ha un fitxer amb aquest nom en aquesta carpeta.
web-replace-title = Vols substituir «{ $name }»?
web-save = Desa
web-save-to = Desa a:
web-search-books-label = Cerca llibres
web-search-books-placeholder = Cerca llibres…
web-search-highlighted-label = Cerca llibres amb ressaltats
web-settings-catalogs = Catàlegs
web-settings-sync = Sincronització
web-settings-translation = Traducció
web-shot-close = Tanca la previsualització
web-shot-next = Captura següent
web-shot-prev = Captura anterior
web-shot-view = Mostra { $name }
web-shot-viewer-label = Previsualització de la captura: fes servir les fletxes esquerra i dreta per navegar i la tecla Esc per tancar
web-shots-count =
    { $count ->
        [one] { $count } captura
       *[other] { $count } captures
    }
web-shots-empty = Encara no hi ha captures. Toca el botó «Captura de pantalla» del tauler superior del { $device } per fer-ne una al cap de 3 segons.
web-shots-newest = Més recents
web-shots-oldest = Més antigues
web-shots-sort-label = Ordena les captures de pantalla
web-signin-code-label = Codi
web-signin-connect = Connecta
web-signin-prompt = Introdueix el codi que mostra el { $device }.
web-signin-warning = Aquesta pàgina no està xifrada. Fes servir la transferència per Wi-Fi només en una xarxa de confiança.
web-size-b = { $value } B
web-size-gb = { $value } GB
web-size-kb = { $value } KB
web-size-mb = { $value } MB
web-status-battery = Bateria: { $percent } %
web-status-battery-charging = Bateria: { $percent } %, en càrrega
web-status-free = { $size } lliures
web-sync-address = Adreça del servidor
web-sync-address-needs-password = Torna a introduir la contrasenya per al servidor nou.
web-sync-enter-password = Introdueix primer la contrasenya.
web-sync-http-hint = Aquest servidor no fa servir xifratge: algú podria llegir les teves credencials i posicions de lectura a la xarxa.
web-sync-koreader-hint = Al { $device } hi ha seleccionat el servidor públic de KOReader. Aquesta adreça no es fa servir.
web-sync-crosspoint-hint = Al { $device } hi ha seleccionat el servidor allotjat de CrossPoint Sync. Aquesta adreça no es fa servir.
web-sync-readest-hint = Inicia la sessió a Readest des del { $device }: Configuració → Lectura → Sincronització del progrés.
web-sync-readest-signed-in-hint = Has iniciat la sessió a Readest. Per iniciar o tancar la sessió, ves a Configuració → Lectura → Sincronització del progrés al { $device }.
web-sync-login = Credencials de sincronització del progrés
web-sync-mode-off = La sincronització del progrés està desactivada. Activa-la i tria el servidor al { $device }: Configuració → Lectura → Sincronització del progrés.
web-sync-mode-on = Activa o desactiva la sincronització i tria el servidor al { $device }: Configuració → Lectura → Sincronització del progrés.
web-sync-password = Contrasenya
web-sync-password-hint = En aquest { $device } només es desa un resum criptogràfic de la contrasenya, que no es torna a mostrar. Deixa el camp buit per conservar la contrasenya desada. Aquesta pàgina no està xifrada i altres persones de la xarxa en podrien llegir les credencials. Introdueix-les només en una xarxa de confiança.
web-sync-password-placeholder = Desada (deixa el camp buit per conservar-la)
web-sync-readonly = La configuració de sincronització és de només lectura fins que Verso es reiniciï, perquè has modificat les seves dades a «Fitxers». Toca «Fet» al { $device } i després «Reinicia».
web-sync-save-failed = No s’ha pogut desar la configuració de sincronització.
sync-web-address-too-long = L’adreça és massa llarga.
sync-web-address-spaces = L’adreça no pot contenir espais.
sync-web-address-scheme = Comença l’adreça amb https:// o http://.
sync-web-address-needs-password = Torna a introduir la contrasenya per al servidor nou.
sync-web-invalid-username = El nom d’usuari no és vàlid.
sync-web-password-empty = Introdueix una contrasenya.
sync-web-password-too-long = La contrasenya és massa llarga.
web-sync-saved = S’han desat les credencials de sincronització. Toca «Prova la connexió» al { $device } per comprovar-les.
web-sync-username = Nom d’usuari
web-tab-books = Llibres
web-tab-dictionaries = Diccionaris
web-tab-files = Fitxers
web-tab-highlights = Ressaltats
web-tab-screenshots = Captures de pantalla
web-tab-settings = Configuració
web-translate-hint-deepl = DeepL ({ $tier }) està actiu per a les llengües compatibles. Per a la resta es fa servir el Traductor de Google.
web-translate-hint-deepl-no-key = Has seleccionat DeepL, però encara no hi ha cap clau de l’API desada. Es farà servir el Traductor de Google fins que n’enganxis una a sota.
web-translate-hint-google = El Traductor de Google està actiu. Funciona sense clau de l’API ni configuració prèvia.
web-translate-readonly = La configuració de traducció és de només lectura fins que Verso es reiniciï, perquè has modificat les seves dades a «Fitxers». Toca «Fet» al { $device } i després «Reinicia».
web-translate-save-failed = No s’ha pogut desar la configuració de traducció.
web-translate-switched-deepl = S’ha activat DeepL.
web-translate-switched-google = S’ha activat el Traductor de Google.
web-translation-provider = Proveïdor de traducció
web-upload-cancelled = S’ha cancel·lat { $name }.
web-upload-failed-status = No s’ha pogut pujar el fitxer ({ $status }).
web-upload-incomplete = { $name }: no s’ha acabat de pujar el fitxer. Torna-ho a provar.
web-uploaded-file = S’ha pujat { $name }.
web-uploading = S’està pujant

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Text
text-sheet-tab-format = Format
text-sheet-font = Tipus de lletra
text-sheet-font-cap = TIPUS DE LLETRA
text-sheet-size-cap = MIDA
text-sheet-weight-cap = GRUIX
text-sheet-line-spacing-cap = INTERLINEAT
text-sheet-contrast-cap = CONTRAST
text-sheet-word-spacing-cap = ESPAI ENTRE PARAULES
text-sheet-word-spacing = Espai entre paraules
text-sheet-alignment-cap = ALINEACIÓ
text-sheet-paragraphs-cap = PARÀGRAFS
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Espaiat
text-sheet-paragraph-spacing-cap = ESPAI ENTRE PARÀGRAFS
text-sheet-hyphenation = Partició de paraules
text-sheet-book-styles = Estils del llibre
text-sheet-book-margins = Marges del llibre
text-sheet-book-line-spacing = Interlínia del llibre
text-sheet-align-book = Del llibre
text-sheet-align-left = A l’esquerra
text-sheet-align-justify = Justificat
text-sheet-para-book = Del llibre
text-sheet-para-indent = Amb sagnat
text-sheet-para-spaced = Amb separació
text-sheet-para-both = Tots dos
text-sheet-pt = { $value } pt
font-publisher = Lletra de l’editorial
font-inter-default = Inter (per defecte)
font-loading = S’estan carregant els tipus de lletra…
font-more = Més tipus de lletra…
font-more-faces = { $faces } · baixada de { $size }
font-more-size = Baixada de { $size }
reader-menu-contents = Índex
reader-menu-notes = Notes
reader-menu-view = Vista
reader-menu-layout = Pàgina
layout-title = Disposició de pàgina
layout-bar-top = Barra superior
layout-bar-bottom = Barra inferior
layout-margin-side = Lateral
layout-margin-top = Superior
layout-margin-bottom = Inferior
layout-progress-off = Desactivada
layout-progress-top = A dalt
layout-progress-bottom = A baix
layout-margin-mm = { $value } mm
layout-picker-nothing = Res
layout-bars-cap = BARRES
layout-progress-line-cap = LÍNIA DE PROGRÉS
layout-chapter-marks = Marques de capítol
layout-margins-cap = MARGES
layout-margins-mm-cap = MARGES (MM)
layout-reset = Restableix
layout-two-pages = 2 pàgines en horitzontal
layout-text-to-footer = Estén el text fins al peu
layout-tap-slot-hint = Toca una posició per canviar el que s’hi mostra
reader-opening-book = S’està obrint el llibre
reader-laying-out = S’està component…
reader-book-fallback = Llibre
reader-save-place-error = No s’ha pogut desar la posició de lectura
reader-save-text-error = No s’ha pogut desar la configuració del text
reader-open-picture-error = No s’ha pogut obrir aquesta imatge
reader-no-panels-found = No s’ha trobat cap vinyeta en aquesta pàgina
reader-select-text-error = No s’ha pogut seleccionar el text
reader-highlight-style-error = No s’ha pogut desar l’estil del ressaltat
reader-save-dict-set-error = No s’ha pogut desar el conjunt de diccionaris per a aquest llibre
reader-save-wiki-lang-error = No s’ha pogut desar la llengua de la Viquipèdia per a aquest llibre
reader-save-translate-lang-error = No s’ha pogut desar la llengua de traducció
reader-save-translate-service-error = No s’ha pogut desar el servei de traducció
reader-save-card-size-error = No s’ha pogut desar la mida de la targeta
reader-save-lookup-text-size-error = No s’ha pogut desar la mida del text
reader-back-previous = Torna a la posició anterior
reader-back-page = Torna a la pàg. { $page }
end-read-in = Llegit en { $time }
end-read-in-days =
    Llegit en { $time } al llarg de { $days } { $days ->
        [one] dia
       *[other] dies
    }
end-undo = Desfés
end-home = Inici
end-next-book = Següent: { $title }
end-finished = Acabat
offer-lost = No s’ha trobat la teva posició de KOReader. S’ha obert el llibre pel començament.
offer-another-device = Un altre dispositiu
offer-card-title = { $device }: pàg. { $page } · { $percent } %
offer-ahead = Més endavant
offer-behind = Més enrere
offer-ahead-at = { $age } · més endavant
offer-behind-at = { $age } · més enrere
offer-go-there = Ves-hi
offer-stay-here = Queda’t aquí
sync-pill-go-there = { $device }: pàg. { $page } · Ves-hi
image-fit = Ajusta
bookmark-remove-title = Vols treure el punt de llibre i la seva nota?
bookmark-remove-several-message = Aquesta pàgina té diversos punts de llibre i un té una nota. Si els treus, també se suprimirà la nota.
bookmark-remove-one-message = Aquest punt de llibre té una nota. Si el treus, també se suprimirà la nota.
bookmark-remove-action = Treu
search-title = Cerca al llibre
search-placeholder = Paraula o expressió
search-submit = Cerca
search-return = Torna
search-return-page = Torna a la pàgina { $page }
search-result-page = { $chapter } · pàgina { $page }
search-results = Llista
search-show-bar = Mostra la barra
search-counter = { $current } de { $total }
search-prompt = Escriu una paraula o una expressió
search-error = No s’ha pogut cercar en aquest llibre: { $error }
search-searching = S’està cercant… { $percent } %
search-searching-matches =
    { $count ->
        [one] { $count } coincidència
       *[other] { $count } coincidències
    } fins ara · { $percent } %
search-no-matches = Cap coincidència per a «{ $query }»
search-matches =
    { $count ->
        [one] { $count } coincidència
       *[other] { $count } coincidències
    }
search-first-matches =
    { $count ->
        [one] Primera coincidència ({ $count })
       *[other] Primeres { $count } coincidències
    }
notes-title = Notes
notes-note-title = Nota
notes-bookmark-label = Punt de llibre
notes-not-ready = Els ressaltats encara no estan a punt per desar-los. Torna-ho a provar d’aquí a un moment.
notes-highlight-missing = Aquest ressaltat ja no hi és.
notes-filter-all = Tot
notes-filter-highlights = Ressaltats
notes-filter-bookmarks = Punts de llibre
notes-import-button = Importa des de KOReader
notes-export = Exporta
notes-exporting = S’està exportant…
notes-exported-to = S’ha exportat a { $path }
notes-export-error = No s’ha pogut exportar: { $error }
notes-jump-passage = Ves al fragment
notes-jump-page = Ves a la pàgina
notes-remove = Treu
notes-add-note = Afegeix una nota
notes-edit-note = Edita la nota
notes-delete-note = Suprimeix la nota
notes-adjust = Ajusta
notes-retry-saving = Torna a provar de desar
notes-koreader-path-placeholder = Camí de les metadades de KOReader
notes-write-placeholder = Escriu una nota
notes-locating = S’està localitzant…
notes-unresolved = Sense localitzar
notes-row-note = Nota: { $note }
notes-blank-page = Pàgina sense text
notes-page-short = pàg. { $page }
notes-page-with-book = pàg. { $screen } (llibre: { $book })
notes-no-color-highlights = No hi ha ressaltats de color { $color }
notes-empty-highlights = Encara no hi ha ressaltats
notes-empty-bookmarks = Encara no hi ha punts de llibre
notes-empty-all = Encara no hi ha ressaltats ni punts de llibre
notes-loading = S’estan carregant les notes…
notes-load-error = No s’han pogut carregar els ressaltats: { $error }
notes-saved = Desat
notes-saved-after-retry = Desat després de tornar-ho a provar
notes-save-error = No s’han pogut desar els ressaltats i les notes: { $error }
notes-bookmark-error = No s’ha pogut afegir el punt de llibre: { $error }
notes-limit-note = Una nota pot contenir fins a { $limit } caràcters.
notes-import-validating = S’està llegint i validant…
notes-import-error =
    No s’ha pogut previsualitzar la importació: { $error }

    Torna a previsualitzar la importació per continuar.
notes-import-path-changed = El camí ha canviat. Previsualitza el fitxer nou per veure’n el contingut.
notes-import-choose-file = Tria un fitxer metadata.epub.lua i previsualitza la importació.
notes-import-confirm = Confirma la importació
notes-import-preview = Previsualitza la importació
notes-import-text-changed = La disposició del text ha canviat. Torna a previsualitzar la importació.
notes-import-highlights-changed = Els ressaltats han canviat. Torna a previsualitzar la importació.
notes-import-summary =
    Nous: { $highlights ->
        [one] { $highlights } ressaltat
       *[other] { $highlights } ressaltats
    }, { $bookmarks ->
        [one] { $bookmarks } punt de llibre
       *[other] { $bookmarks } punts de llibre
    } · { $duplicates } ja importats · { $unresolved } sense localitzar · { $unsupported } no compatibles
notes-import-unresolved-highlights = Els ressaltats que no s’han pogut localitzar s’importen sense pàgina.
notes-import-unresolved-bookmarks = Els punts de llibre que no s’han pogut localitzar no s’importen.
notes-import-one-way = La importació és unidireccional: no es modifiquen els fitxers de KOReader.
extend-previous = Anterior
extend-next = Següent
extend-done = Fet
extend-save = Desa
extend-cancel = Cancel·la

## Home, Books, Library & Book Details (#31)

common-delete = Suprimeix
book-author-unknown = Autor desconegut
book-details-author = Autor: { $author }
book-details-file = Fitxer: { $path }
book-details-format = Format: { $format }
book-details-language = Llengua: { $language }
book-details-metadata-error = Error de metadades: { $error }
book-details-series = Sèrie: { $series }
book-details-status = Estat: { $status }
book-details-status-pinned = Estat: { $status } (fixat a Inici)
book-details-status-removed = Estat: { $status } (tret d’Inici)
book-details-title = Detalls
book-stats-days-read = Dies de lectura: { $days }
book-stats-first-read = Primera lectura: { $date }
book-stats-heading = Estadístiques de lectura
book-stats-pace = Ritme de lectura: { $pace } paraules/min
book-stats-pages-read = Pàgines llegides: { $pages }
book-stats-time-read = Temps de lectura: { $duration }
book-status-did-not-finish = Abandonat
book-status-finished = Acabat
book-status-new = Nou
book-status-rereading = relectura al { $percent } %
home-card-library = Biblioteca
home-card-stats = Estadístiques
home-card-stats-short = Estadístiques
home-choose-folders = Tria les carpetes
home-continue-reading = Continua llegint
home-crash-details = Detalls
home-crash-help = Copia’l des de Transferència per Wi-Fi → Fitxers → Informes (o per USB) i adjunta’l a un informe d’error. Per obtenir tota la informació del dispositiu, ves a Configuració → Ajuda → Crea un informe de problemes.
home-crash-notice = Verso s’ha tancat inesperadament. S’ha desat un informe.
home-crash-saved-to = S’ha desat un informe de problemes a:
home-crash-title = Verso s’ha tancat inesperadament
home-finding-books = S’estan cercant els llibres
home-finding-books-ellipsis = S’estan cercant els llibres…
home-folder-missing = Verso no troba la carpeta de la biblioteca. Pot ser que s’hagi mogut, suprimit o que se n’hagi canviat el nom.
home-no-books = Encara no hi ha llibres. Verso llegeix fitxers EPUB, PDF, FB2, Markdown, de text i còmics.
home-open-library-prompt = Obre un llibre des de la biblioteca per començar a llegir
home-recent-heading = Llibres recents
home-send-books = Envia llibres per Wi-Fi
home-start-reading = Comença a llegir
home-stats-goal-met = Objectiu assolit · { $amount }
home-stats-goal-met-short = Objectiu assolit
home-stats-goal-min = Avui: { $done } / { $goal }
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } pàgina
       *[other] { $done }/{ $goal } pàgines
    }
home-stats-goal-pages-today =
    { $count ->
        [one] Avui: { $done } / { $goal } pàgina
       *[other] Avui: { $done } / { $goal } pàgines
    }
home-stats-none-week = Res aquesta setmana
home-stats-none-yet = Encara cap lectura
home-stats-pages-week = Setmana: { $amount }
home-stats-today = Avui: { $duration }
home-stats-week = Setmana: { $duration }
home-title = Inici
home-update-action = Actualitza
home-update-available = Verso { $version } disponible
home-update-from-file = Verso { $version } des d’un fitxer
library-action-delete = Esborra
library-action-delete-dots = Suprimeix…
library-action-details = Detalls
library-action-folder-details = Detalls
library-action-mark-all-finished = Marca’ls tots com a acabats
library-action-mark-all-unfinished = Marca’ls tots com a no acabats
library-action-mark-dnf = Marca com a abandonat
library-action-mark-finished = Marca com a acabat
library-action-mark-unfinished = Marca com a no acabat
library-action-move = Mou
library-action-new-folder = Carpeta nova…
library-action-open = Obre
library-action-paste = Enganxa
library-action-pin = Fixa a Inici
library-action-remove-home = Treu d’Inici
library-action-rename = Canvia el nom…
library-action-search-folder = Cerca en aquesta carpeta
library-action-search-group = Cerca en aquest grup
library-action-select = Selecciona
library-action-select-all = Tots
library-action-synopsis = Sinopsi
library-action-unpin = Desfixa d’Inici
library-add-books-hint = Afegeix llibres i toca «Refresca».
library-clash-apply-all = Aplica a la resta
library-clash-book = «{ $name }» o les seves dades de KOReader ja existeixen aquí.
library-clash-file = «{ $name }» ja existeix aquí.
library-clash-folder = Ja hi ha una carpeta anomenada «{ $name }».
library-clash-keep-both = Conserva tots dos
library-clash-skip = Omet
library-clash-title = El nom ja existeix
library-count-items =
    { $count ->
        [one] 1 element
       *[other] { $count } elements
    }
library-count-other-files =
    { $count ->
        [one] 1 altre fitxer
       *[other] { $count } fitxers més
    }
library-count-results =
    { $count ->
        [one] 1 resultat
       *[other] { $count } resultats
    }
library-counting-folder = S’està comptant el contingut de la carpeta…
library-counting-selection = S’estan comptant els elements seleccionats…
library-create-button = Crea
library-delete-book-body = Se suprimiran d’aquest dispositiu «{ $title }» i el seu progrés de lectura.
library-delete-book-error = No s’ha pogut suprimir el llibre: { $error }
library-delete-book-title = Vols suprimir el llibre?
library-delete-books-with-progress =
    { $count ->
        [one] 1 llibre i el seu progrés de lectura
       *[other] { $count } llibres i el seu progrés de lectura
    }
library-delete-folder-body = Se suprimiran d’aquest dispositiu «{ $name }» i tot el seu contingut: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] Se suprimirà d’aquest dispositiu la carpeta buida «{ $name }».
        [1] Se suprimiran d’aquest dispositiu «{ $name }» i la carpeta buida que conté.
       *[other] Se suprimiran d’aquest dispositiu «{ $name }» i les { $count } carpetes buides que conté.
    }
library-delete-folder-partial = { $error }. Abans d’aturar-se s’ha suprimit: { $books }.
library-delete-folder-title = Vols suprimir la carpeta?
library-delete-selection-body = Se suprimirà d’aquest dispositiu: { $items }.
library-delete-selection-title = Vols suprimir la selecció?
library-delete-selection-with-folders = Se suprimiran d’aquest dispositiu la selecció i tot el contingut de les seves carpetes: { $items }.
library-deleted-book-keep-sidecar = S’ha suprimit «{ $name }», però no se n’han pogut suprimir les dades de KOReader
library-deleted-items = S’ha suprimit: { $items }
library-deleted-items-sidecars = S’ha suprimit: { $items } (s’han conservat les dades de KOReader de { $books })
library-deleted-name = S’ha suprimit «{ $name }»
library-deleted-partial-header = S’han suprimit { $deleted } de { $total }:
library-deleted-sidecars-stayed = S’han suprimit els llibres, però se n’han conservat les dades de KOReader:
library-deleting = S’està suprimint…
library-deleting-items = S’està suprimint: { $items }…
library-deletion-incomplete-title = Supressió incompleta
library-empty = Buit
library-empty-books = Encara no hi ha llibres
library-empty-folder = Aquesta carpeta és buida
library-empty-genres = No hi ha gèneres. Es prenen de les etiquetes dels llibres: temes d’EPUB i etiquetes de calibre i Markdown.
library-empty-group = Aquest grup és buit
library-empty-series = No hi ha sèries. Es prenen de les metadades d’EPUB, FB2 i calibre.
library-finding-books = S’estan cercant llibres
library-finding-books-ellipsis = S’estan cercant llibres…
library-folder-books-including-subfolders = { $books }, incloses les subcarpetes
library-folder-created = S’ha creat la carpeta
library-folder-details-title = Detalls de la carpeta
library-folder-name-placeholder = Nom de la carpeta
library-folder-path = Camí de la carpeta
library-folder-renamed = S’ha canviat el nom de la carpeta
library-go-to-page = Ves a la pàgina
library-loading-states = S’estan carregant els estats de lectura…
library-mark-confirm-finished = Marca com a acabat
library-mark-confirm-unfinished = Marca com a no acabat
library-mark-folder-finished-body =
    { $count ->
        [one] Vols marcar com a acabat 1 llibre de «{ $name }» i les seves subcarpetes? Es conservarà la posició de lectura.
       *[other] Vols marcar com a acabats { $count } llibres de «{ $name }» i les seves subcarpetes? Es conservaran les posicions de lectura.
    }
library-mark-folder-finished-title = Vols marcar els llibres de la carpeta com a acabats?
library-mark-folder-finished-unknown-body = Vols marcar com a acabats els llibres de «{ $name }» i les seves subcarpetes? Es conservaran les posicions de lectura.
library-mark-folder-unfinished-body =
    { $count ->
        [one] Vols marcar com a no acabat 1 llibre de «{ $name }» i les seves subcarpetes? Tornarà a la posició on vas deixar la lectura.
       *[other] Vols marcar com a no acabats { $count } llibres de «{ $name }» i les seves subcarpetes? Tornaran a les posicions on vas deixar la lectura.
    }
library-mark-folder-unfinished-title = Vols marcar els llibres de la carpeta com a no acabats?
library-mark-folder-unfinished-unknown-body = Vols marcar com a no acabats els llibres de «{ $name }» i les seves subcarpetes? Tornaran a les posicions on vas deixar la lectura.
library-mark-group-finished-body =
    { $count ->
        [one] Vols marcar com a acabat 1 llibre de «{ $name }»? Es conservarà la posició de lectura.
       *[other] Vols marcar com a acabats { $count } llibres de «{ $name }»? Es conservaran les posicions de lectura.
    }
library-mark-group-finished-title = Vols marcar-los tots com a acabats?
library-mark-group-finished-unknown-body = Vols marcar com a acabats els llibres de «{ $name }»? Es conservaran les posicions de lectura.
library-mark-group-unfinished-body =
    { $count ->
        [one] Vols marcar com a no acabat 1 llibre de «{ $name }»? Tornarà a la posició on vas deixar la lectura.
       *[other] Vols marcar com a no acabats { $count } llibres de «{ $name }»? Tornaran a les posicions on vas deixar la lectura.
    }
library-mark-group-unfinished-title = Vols marcar-los tots com a no acabats?
library-mark-group-unfinished-unknown-body = Vols marcar com a no acabats els llibres de «{ $name }»? Tornaran a les posicions on vas deixar la lectura.
library-marked-dnf = Marcat com a abandonat
library-marked-finished = Marcat com a acabat
library-marked-group-finished = Marcats com a acabats: { $books } de «{ $name }»
library-marked-group-partial = No s’ha pogut desar l’estat del llibre: { $error }. S’ha marcat: { $books }.
library-marked-group-unfinished = Marcats com a no acabats: { $books } de «{ $name }»
library-marked-unfinished = Marcat com a no acabat
library-marking-progress = S’està marcant «{ $name }»…
library-missing-folders-line1 =
    { $count ->
        [one] Verso no troba la carpeta de la biblioteca { $paths }. Pot ser que s’hagi mogut, suprimit o que se n’hagi canviat el nom.
       *[other] Verso no troba les carpetes de la biblioteca { $paths }. Pot ser que s’hagin mogut, suprimit o que se n’hagi canviat el nom.
    }
library-missing-folders-line2 =
    { $count ->
        [one] Torna a triar la carpeta o toca «Refresca» si la carpeta torna a estar disponible.
       *[other] Torna a triar les carpetes o toca «Refresca» si tornen a estar disponibles.
    }
library-move-cancelled =
    { $skipped ->
        [0] S’han mogut { $moved } de { $total } · la resta s’ha deixat on era
       *[other] S’han mogut { $moved } de { $total } · se n’han omès { $skipped } · la resta s’ha deixat on era
    }
library-move-failed-header =
    { $skipped ->
        [0] S’han mogut { $moved } de { $total } abans d’aturar-se.
       *[other] S’han mogut { $moved } de { $total } (se n’han omès { $skipped }) abans d’aturar-se.
    }
library-move-incomplete-title = No s’ha pogut acabar de moure
library-move-partial-toast = S’han mogut { $moved } de { $total } abans d’aturar-se
library-moved-items =
    { $skipped ->
        [0] S’ha mogut: { $items }
       *[other] S’ha mogut: { $items } · se n’han omès { $skipped }
    }
library-new-folder-title = Carpeta nova
library-no-books-found-in = No s’ha trobat cap llibre a { $paths }.
library-no-books-short = No hi ha llibres
library-open-book-removed = S’ha tret el llibre
library-open-state-unreadable = No s’ha pogut llegir la posició desada d’aquest llibre. Torna-ho a provar d’aquí a un moment.
library-page-of = Pàgina { $page } de { $pages }
library-paste-choose-dest = Tria una carpeta de destinació
library-paste-choose-other = Tria una altra carpeta
library-paste-inside-moving = No es pot enganxar dins d’una carpeta que s’està movent
library-paste-or-cancel-first = Enganxa o cancel·la abans de continuar
library-pin-limit = Es poden fixar fins a { $max } llibres. Desfixa’n un abans de continuar.
library-pinned = Fixat a Inici
library-removed-from-home = Tret d’Inici
library-rename-button = Canvia el nom
library-rename-folder-title = Canvia el nom de la carpeta
library-row-dnf = Abandonat
library-save-choices-error = No s’han pogut desar l’ordre i la vista: { $error }
library-save-nav-error = No s’ha pogut desar la navegació de la biblioteca: { $error }
library-save-status-error = No s’ha pogut desar l’estat del llibre: { $error }
library-scanning = S’està escanejant…
library-scope-author = Aquest autor
library-scope-folder = Aquesta carpeta
library-scope-genre = Aquest gènere
library-scope-group = Aquest grup
library-scope-series = Aquesta sèrie
library-search-empty-scope = No hi ha llibres en aquest àmbit de cerca.
library-search-no-match = Cap llibre coincideix amb la cerca. Prova un altre títol, autor o nom de fitxer.
library-search-placeholder = Títol, autor, sèrie o gènere
library-search-title = Cerca
library-selection-changed = La selecció ha canviat. Torna a triar.
library-selection-count =
    { $count ->
        [0] Cap seleccionat
        [one] 1 seleccionat
       *[other] { $count } seleccionats
    }
library-selection-moving = S’està movent: { $items }
library-selection-word = seleccionats
library-starts-with = Comença per { $start }
library-synopsis-empty = Aquest llibre no té sinopsi
library-synopsis-empty-sheet = Aquest llibre no té sinopsi.
library-synopsis-error = No s’ha pogut llegir la sinopsi: { $error }
library-synopsis-title = Sinopsi
library-title = Biblioteca
library-unpinned = Desfixat d’Inici
library-updated = Biblioteca actualitzada
library-view-label = Vista
library-view-list = Llista
library-view-tiles = Quadrícula
