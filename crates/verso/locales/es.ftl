### Verso UI Localization (English)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Español
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = Cancelar
action-done = Hecho
action-ok = Aceptar
action-reset-default = Restablecer valores
action-save = Guardar
common-cancel = Cancelar
common-cancelling = Cancelando…
common-close = Cerrar
common-details = Detalles
common-ok = Aceptar
common-try-again = Reintentar
switch-off = Apagado
switch-on = Encendido

## Shared Formatting: Months & Dates

month-short-1 = ene
month-short-2 = feb
month-short-3 = mar
month-short-4 = abr
month-short-5 = may
month-short-6 = jun
month-short-7 = jul
month-short-8 = ago
month-short-9 = sept
month-short-10 = oct
month-short-11 = nov
month-short-12 = dic
month-long-1 = Enero
month-long-2 = Febrero
month-long-3 = Marzo
month-long-4 = Abril
month-long-5 = Mayo
month-long-6 = Junio
month-long-7 = Julio
month-long-8 = Agosto
month-long-9 = Septiembre
month-long-10 = Octubre
month-long-11 = Noviembre
month-long-12 = Diciembre
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = enero
month-genitive-2 = febrero
month-genitive-3 = marzo
month-genitive-4 = abril
month-genitive-5 = mayo
month-genitive-6 = junio
month-genitive-7 = julio
month-genitive-8 = agosto
month-genitive-9 = septiembre
month-genitive-10 = octubre
month-genitive-11 = noviembre
month-genitive-12 = diciembre
date-release = { $day } de { $month } de { $year }
clock-date = { $day } de { $month } de { $year }
clock-date-short = { $day } de { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } AM
clock-pm = { $time } PM
clock-since-today = hoy a las { $time }
clock-since-yesterday = ayer a las { $time }
clock-since-month-day = el { $day } de { $month }
clock-since-date = el { $day } de { $month } de { $year }
clock-ago-today = hoy
clock-ago-yesterday = ayer
clock-ago-days =
    { $count ->
        [one] hace { $count } día
       *[other] hace { $count } días
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = < 1 min
duration-min = { $minutes } min
duration-hours = { $hours } h
duration-hours-min = { $hours } h { $minutes } min
size-gb = { $value } GB
size-mb = { $value } MB
book-series-number = { $series } · Libro { $number }
browse-folders = Carpetas
browse-all-books = Todos los libros
browse-authors = Autores
browse-series = Series
browse-genres = Géneros
browse-status = Estado
browse-count-folders =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetas
    }
browse-count-books =
    { $count ->
        [one] { $count } libro
       *[other] { $count } libros
    }
browse-count-authors =
    { $count ->
        [one] { $count } autor
       *[other] { $count } autores
    }
browse-count-series =
    { $count ->
        [one] { $count } serie
       *[other] { $count } series
    }
browse-count-genres =
    { $count ->
        [one] { $count } género
       *[other] { $count } géneros
    }
browse-count-groups =
    { $count ->
        [one] { $count } grupo
       *[other] { $count } grupos
    }
status-reading = Leyendo
status-unread = Sin leer
status-finished = Terminado
status-did-not-finish = Abandonado
library-unknown-author = Autor desconocido
library-standalones = Independientes
library-count-standalones =
    { $count ->
        [one] { $count } independiente
       *[other] { $count } independientes
    }
library-language-unknown = Desconocido
library-language-detected = { $language } (detectado)
library-language-detected-tagged = { $language } (detectado; etiquetado { $tagged })
language-name-af = Afrikáans
language-name-ak = Akano
language-name-sq = Albanés
language-name-am = Amhárico
language-name-ar = Árabe
language-name-hy = Armenio
language-name-az = Azerí
language-name-eu = Euskera
language-name-be = Bielorruso
language-name-bn = Bengalí
language-name-bs = Bosnio
language-name-br = Bretón
language-name-bg = Búlgaro
language-name-my = Birmano
language-name-ca = Catalán
language-name-zh = Chino
language-name-hr = Croata
language-name-cs = Checo
language-name-da = Danés
language-name-nl = Neerlandés
language-name-en = Inglés
language-name-eo = Esperanto
language-name-et = Estonio
language-name-fo = Feroés
language-name-fi = Finés
language-name-fr = Francés
language-name-fy = Frisón
language-name-gl = Gallego
language-name-ka = Georgiano
language-name-de = Alemán
language-name-el = Griego
language-name-gu = Guyaratí
language-name-he = Hebreo
language-name-hi = Hindi
language-name-hu = Húngaro
language-name-is = Islandés
language-name-id = Indonesio
language-name-ga = Irlandés
language-name-it = Italiano
language-name-ja = Japonés
language-name-jv = Javanés
language-name-kn = Canarés
language-name-kk = Kazajo
language-name-km = Jemer
language-name-ko = Coreano
language-name-ky = Kirguís
language-name-lo = Laosiano
language-name-la = Latín
language-name-lv = Letón
language-name-lt = Lituano
language-name-lb = Luxemburgués
language-name-mk = Macedonio
language-name-ms = Malayo
language-name-ml = Malabar
language-name-mt = Maltés
language-name-mr = Maratí
language-name-mn = Mongol
language-name-ne = Nepalí
language-name-no = Noruego
language-name-nb = Noruego bokmål
language-name-nn = Noruego nynorsk
language-name-oc = Occitano
language-name-or = Odia
language-name-fa = Persa
language-name-pl = Polaco
language-name-pt = Portugués
language-name-pa = Punyabí
language-name-ro = Rumano
language-name-ru = Ruso
language-name-gd = Gaélico escocés
language-name-sr = Serbio
language-name-sn = Shona
language-name-si = Cingalés
language-name-sk = Eslovaco
language-name-sl = Esloveno
language-name-es = Español
language-name-sw = Suajili
language-name-sv = Sueco
language-name-tl = Tagalo
language-name-tg = Tayiko
language-name-ta = Tamil
language-name-tt = Tártaro
language-name-te = Telugu
language-name-th = Tailandés
language-name-tr = Turco
language-name-tk = Turcomano
language-name-uk = Ucraniano
language-name-ur = Urdu
language-name-uz = Uzbeko
language-name-vi = Vietnamita
language-name-cy = Galés
language-name-yi = Yidis
language-name-zu = Zulú
sort-title = Título
sort-author = Autor
sort-series = Serie
sort-recently-read = Leídos recientemente
sort-recently-added = Añadidos recientemente
bar-item-chapter-title = Título del capítulo
bar-item-chapter-pages-left = Cap. y pág. restantes
bar-item-book-title = Título del libro
bar-item-author = Autor
bar-item-pages-left = Pág. restantes del cap.
bar-item-page-in-chapter = Página del capítulo
bar-item-time-left-chapter = Tiempo restante cap.
bar-item-percent = Porcentaje
bar-item-page-total = Página / total
bar-item-book-page = Página del libro
bar-item-time-left-book = Tiempo restante libro
bar-item-clock-24 = Reloj (24 h)
bar-item-clock-12 = Reloj (12 h)
bar-item-battery = Batería
reader-bar-pages-left =
    { $count ->
        [one] queda { $count } pág.
       *[other] quedan { $count } pág.
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
        [one] queda { $count } pág.
       *[other] quedan { $count } pág.
    }
reader-bar-time-left-chapter = quedan { $time } en el cap.
reader-bar-time-left-book = quedan { $time } en el libro
annotation-style-highlight = Resaltar
annotation-style-underline = Subrayar
annotation-style-strikethrough = Tachar
color-yellow = Amarillo
color-orange = Naranja
color-blue = Azul
color-pink = Rosa
color-green = Verde
auto-rotate-off = No
auto-rotate-portrait = Vertical
auto-rotate-landscape = Horizontal
auto-rotate-all = Todo

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = El Wi-Fi está apagado. Enciéndelo para comprobar.
update-err-not-connected = El Wi-Fi aún no se ha conectado a una red.
update-err-no-connection = Sin conexión Wi-Fi. Comprueba que haya una red guardada al alcance.
update-err-timeout = El servidor de actualizaciones tardó demasiado en responder.
update-err-unreachable = Sin acceso al servidor. ¿Hay conexión a internet?
update-err-tls = Error de conexión segura. Revisa la fecha y hora del { $device }.
update-err-not-found = No se encontró ninguna versión en el servidor.
update-err-http-status = Error en el servidor de actualizaciones (error { $code }).
update-err-too-large = El servidor envió un archivo demasiado grande.
update-err-insecure = La dirección de actualización no es segura (HTTPS).
update-err-fetch-other = No se pudo descargar la información de la versión.
update-err-no-keys = Esta compilación no tiene claves para buscar versiones.
update-err-needs-newer = Esta versión requiere un Verso más reciente. Instálala a mano.
update-err-manifest = La información de la versión está dañada.
update-err-unsigned = La versión no está firmada por Verso y se ha ignorado.
update-err-stale = El servidor ofreció una versión antigua y se ha ignorado.
update-err-unread = No se pudieron leer los registros de actualización. Reintenta luego.
update-err-unknown = Falló la última comprobación.
update-status-checking = Comprobando…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = Intento { $tried }: { $error }
update-status-error-checked = { $error } Comprobado { $checked }.
update-status-error-tried-checked = Intento { $tried }: { $error } Comprobado { $checked }.
update-status-available = Verso { $version } disponible ({ $size } de descarga).
update-status-available-checked = Verso { $version } disponible ({ $size }). Comprobado { $checked }.
update-status-available-skipped = Verso { $version } disponible ({ $size }). La omitiste.
update-status-available-skipped-checked = Verso { $version } disponible ({ $size }). Omitida. Comprobado { $checked }.
update-status-from-file = Verso { $version } listo para instalar desde tu { $device }.
update-status-from-file-blocked = Verso { $version } está en tu { $device }, pero faltan archivos para instalar.
update-status-up-to-date = Actualizado. Comprobado { $checked }.
update-status-never-checked = Aún sin comprobar.
update-dl-title-wifi-off = Wi-Fi apagado
update-dl-title-not-connected = Wi-Fi sin conectar
update-dl-title-no-connection = Sin conexión Wi-Fi
update-dl-title-tls = Error de conexión segura
update-dl-title-server = Servidor inaccesible
update-dl-title-verification = Falló la verificación
update-dl-title-refused = No se puede instalar
update-dl-title-unread = Error al leer registros
update-dl-title-low-battery = Batería baja
update-dl-title-no-space = Espacio insuficiente
update-dl-title-up-to-date = Ya está actualizado
update-dl-title-newer = Hay una versión nueva
update-dl-title-update-first = Actualiza Verso primero
update-dl-title-already-installed = Ya instalado
update-dl-title-unavailable = No disponible
update-dl-title-already-removed = Ya eliminado
update-dl-title-stopped = Descarga detenida
update-dl-title-save = Error al guardar
update-dl-title-cancelled = Actualización cancelada
update-dl-err-wifi-off = Activa el Wi-Fi en Ajustes → Wi-Fi y transferencia y reintenta.
update-dl-err-not-connected = El Wi-Fi está activo pero sin red. Reintenta en un momento.
update-dl-err-manifest = Información dañada; no se descargó nada. Reintenta más tarde.
update-dl-err-unsigned = La versión no está firmada por Verso; no se descargó nada.
update-dl-err-low-battery = Batería al { $percent }%. Cárgala al { $min }% o enchufa el cargador.
update-dl-err-no-space = Se necesitan { $size } más en el { $device }. Borra algún libro y reintenta.
update-dl-err-disk-full = Se llenó el almacenamiento del { $device }. Borra libros y reintenta.
update-dl-err-up-to-date = Verso ya está en la última versión.
update-dl-err-release-changed = Ha salido Verso { $version }. Actualiza de nuevo para obtenerla.
update-dl-err-module-update-first = Esta descarga requiere el último Verso. Actualízalo y reintenta.
update-dl-err-module-installed = Esta descarga ya está instalada.
update-dl-err-module-unknown = Esta descarga ya no se ofrece.
update-dl-err-not-installed = Esta descarga no está instalada.
update-dl-err-network = Descarga interrumpida. Reintenta para continuar.
update-dl-err-damaged = La actualización descargada está dañada. Reintenta más tarde.
update-dl-err-storage = No se pudo guardar la actualización en el { $device }.
update-dl-err-cancelled = Actualización cancelada.
update-dl-title-part-damaged = Archivo copiado dañado
update-dl-title-files-changed = Un archivo ha cambiado
update-dl-title-blocked = Faltan archivos
update-dl-err-part-damaged = { $file } está dañado; no se cambió nada. Cópialo de nuevo.
update-dl-err-files-changed = El archivo cambió o se borró. Cópialo de nuevo al { $device }.
update-dl-err-blocked = Copia primero { $files } junto a la actualización.
dict-dl-err-not-found = No se encontró la lista de diccionarios en el servidor.
dict-dl-err-http-status = Problema en el servidor de diccionarios (error { $code }).
dict-dl-err-unreachable = Sin acceso al servidor de diccionarios. ¿Hay internet?
dict-dl-err-catalog-newer = La lista de diccionarios requiere un Verso más reciente.
dict-dl-err-catalog-damaged = La lista de diccionarios está dañada.
dict-dl-err-catalog-unsigned = La lista de diccionarios no está firmada y se ha ignorado.
dict-dl-err-stale = El servidor envió una lista antigua y se ha ignorado.
dict-dl-err-not-offered = Este diccionario ya no está disponible.
dict-dl-err-update-verso = Este diccionario requiere Verso { $version } o superior.
dict-dl-err-low-battery = Batería al { $percent }%. Cárgala al { $min }% o conecta el cargador.
dict-dl-err-no-space = Se necesitan { $needed } libres y hay { $free }. Borra libros o diccionarios.
dict-dl-err-disk-full = Almacenamiento lleno. Libera espacio y reintenta.
dict-dl-err-download = Descarga detenida. Reintenta para seguir donde se quedó.
dict-dl-err-damaged = La descarga estaba dañada; no se instaló nada. Reintenta.
dict-dl-err-storage = No se pudo guardar el diccionario: { $error }
dict-dl-err-not-installed = Este diccionario no está instalado.
dict-dl-err-cancelled = Cancelado.
sync-err-unauthorized = Usuario o contraseña incorrectos
sync-err-forbidden = El servidor denegó el acceso
sync-err-too-many-requests = El servidor está ocupado
sync-err-status = El servidor respondió { $code }
sync-err-network = Sin acceso al servidor: { $error }
sync-err-unreadable = No se pudo leer la respuesta del servidor
sync-err-not-sync-server = La dirección respondió, pero no como servidor de sincronización. Revisa la dirección
sync-err-conflict = Otro dispositivo tiene una posición más reciente
sync-err-not-kept = El servidor no guardó la posición: revisa dirección y usuario
sync-err-off = Sincronización de progreso desactivada
sync-err-no-login = Inicio de sesión no configurado
sync-err-storage = No se pudo leer el estado de sincronización
sync-addr-spaces = La dirección no puede tener espacios
sync-addr-scheme = Empieza la dirección con https:// o http://
translate-key-too-long = La clave API es demasiado larga.
translate-key-invalid = No parece una clave API de DeepL válida.
net-err-wifi-off = No se pudo apagar el Wi-Fi
net-err-wifi-on = No se pudo encender el Wi-Fi
net-err-bluetooth-switch = No se pudo cambiar el Bluetooth
net-err-bluetooth-on = No se pudo encender el Bluetooth
net-err-bluetooth-off = No se pudo apagar el Bluetooth
net-err-wifi-ssh = No se pudo cambiar Wi-Fi o SSH
net-err-ssh-stop-wifi-on = No se pudo detener SSH. Wi-Fi sigue encendido.
net-err-ssh-start = No se pudo iniciar SSH
net-err-ssh-stop = No se pudo detener SSH
ssh-not-installed = No instalado (falta { $path })
ssh-no-keys = Sin claves SSH: añade una en { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = ¿Salir de Verso?
exit-button = Salir
exit-message = Volverás a la pantalla de inicio del { $device }.
exit-ssh-title = SSH sigue activo
exit-ssh-message = SSH seguirá activo al cerrar Verso. Detenlo para cerrar conexiones remotas o sal y déjalo activo.
exit-ssh-stopping = Deteniendo SSH…
exit-stop-and-exit = Detener y salir
exit-stop-ssh-failed = No se pudo detener SSH. Reintenta o toca Salir.
exit-dictionary-busy = Guardando ajustes de diccionarios. Reintenta luego.
usb-title = USB conectado
usb-message =
    { $device ->
        [Kindle] Verso mantiene tus libros accesibles al cargar. Sal para pasar libros desde tu ordenador.
       *[other] Verso mantiene tus libros accesibles al cargar. Sal a { $device } para conectarte a tu ordenador y pasar libros.
    }
usb-exit-button =
    { $device ->
        [Kindle] Salir para conectar al ordenador
       *[other] Salir a { $device }
    }
usb-keep-reading = Seguir leyendo
sleep-refused-downloading = No se puede suspender durante una descarga
sleep-refused-kept-awake = No se puede suspender con «Mantener activo»
sleep-refused-failed = No se pudo suspender el { $device }
report-saved = Informe guardado: { $name }
report-failed = No se pudo crear el informe de problemas
report-sheet-title = Informe guardado
report-sheet-saved =
    Guardado en:
    { $path }

    Cópialo con Transferencia Wi-Fi → Archivos → Informes (o por USB) y adjúntalo al reporte de fallo. Se han omitido los nombres de los libros.
screenshot-countdown =
    { $count ->
        [one] Captura en { $count } segundo — toca para cancelar
       *[other] Captura en { $count } segundos — toca para cancelar
    }
screenshot-still-saving = Aún guardando la última captura
screenshot-save-failed = No se pudo guardar la captura
screenshot-saved = Captura guardada: { $name }
screenshot-no-space = Sin espacio para la captura
screenshot-frozen = No se puede guardar mientras Verso se reinicia
toast-save-auto-rotate-failed = Error al guardar rotación automática
toast-save-auto-brightness-failed = Error al guardar brillo automático
toast-auto-brightness-refused = El Kindle no activó el brillo automático
toast-save-dark-mode-failed = Error al guardar modo oscuro
toast-save-page-animation-failed = Error al guardar animación de página
toast-save-page-buttons-failed = Error al guardar botones de página
toast-save-orientation-failed = Error al guardar orientación
toast-creating-report = Creando informe…
toast-sync-setup-first = Configura primero la sincronización en Ajustes
toast-syncing = Sincronizando…
toast-synced = Sincronizado
untested-title = Aún sin probar en este { $device }
untested-message = Verso aún no se ha probado en { $model }. Si algo falla, ve a Ajustes → Ayuda → Crear informe de problemas.
developer-title = Desarrollador
developer-keep-awake = Mantener activo
developer-keep-awake-note = Sin suspensión automática hasta reiniciar el { $device }. El botón de encendido y la funda magnética no funcionarán mientras tanto.
developer-keep-awake-error = No se pudo cambiar «Mantener activo»

## Top Drawer & Rotation

tile-dark-mode = Oscuro
tile-orientation = Orientación
tile-refresh = Refrescar
tile-transfer = Transf. Wi-Fi
tile-transfer-short = Transferir
tile-calibre = Calibre
tile-settings = Ajustes
tile-sleep = Suspender
tile-exit = Salir
tile-report = Informe
tile-page-animation = Animación de paso
tile-swap-page-buttons = Invertir botones
tile-sync = Sincronizar
tile-screenshot = Captura
tile-about = Acerca de
drawer-turning-on = Activando…
drawer-turning-off = Desactivando…
drawer-auto = Auto
drawer-on = Sí
drawer-off = No
drawer-checking = Comprobando…
drawer-unknown = Desconocido
drawer-starting = Iniciando…
drawer-stopping = Deteniendo…
drawer-unavailable = No disponible
drawer-locked = Bloqueado
drawer-clear-screen = Limpiar pantalla
drawer-web-app = App web
drawer-books-files = Libros y archivos
drawer-calibre-sub = Recibir libros
drawer-all-options = Todas las opciones
drawer-now = Ahora
drawer-to-device = A { $device }
drawer-problem-report = Informe de problemas
drawer-ram-cpu = RAM y CPU
drawer-tile-animation = Animación
drawer-tile-swap-keys = Invertir
drawer-tile-sync = Sincronizar
drawer-in-seconds = En { $seconds } segundos
drawer-wifi-off = Wi-Fi apagado
drawer-waiting-wifi = Esperando Wi-Fi…
drawer-light = Luz
drawer-auto-brightness = Auto
drawer-warmth = Calidez
drawer-rotation = Rotación
drawer-problems = Problemas
orientation-portrait = Vertical
orientation-landscape = Horizontal
orientation-flipped = Invertida
orientation-upside-down = Boca abajo
orientation-left = Izquierda
orientation-landscape-left = Horizontal izq.
orientation-portrait-flipped = Vertical invertida
orientation-landscape-flipped = Horizontal invertida
rotation-tap-top = Toca el lado que deba quedar arriba.
rotation-auto-rotate = Autorrotar
keyboard-search = Buscar
pager-counter = { $current } de { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = No se pudo maquetar el texto: { $error }
contents-title = Índice
contents-leave-notes-out = Excluir notas del progreso
contents-loading = Cargando índice…
contents-empty = Este libro no tiene índice
contents-count-in = Contar en progreso
contents-leave-out = Excluir del progreso
contents-page-position = p. { $label }
footnote-title = Nota
footnote-title-numbered = Nota { $label }
footnote-go-to = Ir a la nota
footnote-empty = Esta nota no tiene texto.
page-view-title = Vista de página
page-view-view = Vista
page-view-crop = Recortar márgenes
page-view-contrast = Contraste
page-view-page = Página
page-view-width = Ancho
page-view-columns = Columnas
page-view-grid = Cuadrícula
page-view-panels = Viñetas
page-view-direction = Derecha a izquierda

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = Almacenamiento ({ $device })
folder-add-action = Añadir esta carpeta
folder-use-instead = Usar esta carpeta en su lugar
folder-overridden = Carpetas definidas por VERSO_BOOKS.
folder-library-add-note = Los libros de esta carpeta y sus subcarpetas saldrán en tu biblioteca.
folder-library-narrow-note = Tu biblioteca mostrará solo esta carpeta en lugar de { $outer }.
folder-library-already = Esta carpeta ya está en tu biblioteca.
folder-added = Añadida { $name }
folder-library-uses = La biblioteca ahora usa { $name }
folder-save-library-error = Error al guardar carpetas de biblioteca
folder-picker-title = Añadir carpeta
folder-open-error = No se pudo abrir esta carpeta.
folder-up-to = Subir a { $folder }
folder-no-subfolders = Sin subcarpetas
folder-choice-no-books = Aún no hay libros en este { $device }. Verso abre EPUB, PDF, FB2, TXT, cómics y Markdown, pero no AZW3, KFX o MOBI de Amazon. Envía algunos por Wi-Fi desde un ordenador o móvil.
folder-choice-loose-cap = Hay más de 1.000 libros sueltos en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelos a una carpeta por USB o con Archivos en Transferencia Wi-Fi.
folder-choice-loose =
    { $count ->
        [one] Hay { $count } libro suelto en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelo a una carpeta por USB o con Archivos en Transferencia Wi-Fi.
       *[other] Hay { $count } libros sueltos en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelos a una carpeta por USB o con Archivos en Transferencia Wi-Fi.
    }
folder-choice-zero-books = Sin libros
folder-choice-cap-books = 1.000+ libros
folder-choice-books-count =
    { $count ->
        [one] { $count } libro
       *[other] { $count } libros
    }
folder-choice-koreader-home = Carpeta principal de KOReader
folder-choice-looking = Buscando libros en este { $device }…
folder-choice-inside-chosen = Está dentro de { $folder }, ya elegida
folder-choice-keep-one = Mantén al menos una carpeta
dict-folder-verso-always = Es la carpeta de diccionarios de Verso y siempre se incluye.
dict-folder-already = Ya está en tus carpetas como «{ $name }».
dict-folder-max = Verso busca en un máximo de { $max } carpetas. Quita una antes.
dict-folder-search-note = Verso buscará diccionarios StarDict aquí y en sus subcarpetas.
dict-folder-already-simple = Ya está en tus carpetas de diccionarios.
dict-folder-save-error = Error al guardar carpetas de diccionarios
dict-folders-title = Carpetas de diccionarios
dict-folders-add-koreader = Añadir carpeta KOReader
dict-folders-rescan = Reexplorar
dict-folders-downloads = Descargas
dict-folders-zero = Sin diccionarios
dict-folders-count =
    { $count ->
        [one] { $count } diccionario
       *[other] { $count } diccionarios
    }
dict-folders-not-installed = No instalado
dict-folders-not-found = No encontrado
dict-folders-unreadable = No se pudo leer todo · { $count }
dict-folders-limit = Demasiados archivos · { $count }
dict-folders-always-included = Siempre incluida · { $status }
dict-folders-limit-detail = Verso detuvo el análisis aquí; pueden faltar diccionarios.
dict-folders-verso-detail = Verso siempre busca en su carpeta. Copia aquí diccionarios StarDict en cualquier subcarpeta.
dict-folders-downloads-detail = Aquí se instalan los de Obtener diccionarios. Bórralos desde allí.
dict-folders-list-heading = Diccionarios:
dict-folders-config-error = Error al leer ajustes de carpetas; solo se usa la de Verso. Añadir una los reemplazará. { $error }
dict-folders-note = Verso busca en estas carpetas y subcarpetas. Quitar una no borra archivos. Toca una para ver detalles.
dict-folder-removed = Eliminada { $name }
ko-import-title = Importar de KOReader
ko-import-action = Importar
ko-import-read-failed = No se pudieron leer datos de KOReader.
ko-import-failed = Error al importar desde KOReader.
ko-import-save-failed =
    { $imported }, pero falló al guardar: { $error }.

    Vuelve a importar para terminar el resto.
ko-import-scanning = Leyendo datos de KOReader…
ko-import-scanning-progress = Leyendo datos de KOReader… { $done } de { $total }
ko-import-importing-progress = Importando progreso… { $done } de { $total }
ko-import-importing-highlights = Importando resaltados… { $done } de { $total }
ko-import-done-none = Nada importado de KOReader
ko-import-done-progress =
    { $count ->
        [one] Progreso de KOReader importado para { $count } libro
       *[other] Progreso de KOReader importado para { $count } libros
    }
ko-import-done-highlights =
    { $count ->
        [one] Resaltados de KOReader importados para { $count } libro
       *[other] Resaltados de KOReader importados para { $count } libros
    }
ko-import-done-both =
    { $progress ->
        [one] Importado progreso de { $progress } libro y resaltados de { $highlights }
       *[other] Importado progreso de { $progress } libros y resaltados de { $highlights }
    }
ko-import-partial-progress =
    { $total ->
        [one] Importado progreso de { $done } de { $total } libro
       *[other] Importado progreso de { $done } de { $total } libros
    }
ko-import-partial-highlights =
    { $highlights-total ->
        [one] Importados resaltados de { $highlights-done } de { $highlights-total } libro
       *[other] Importados resaltados de { $highlights-done } de { $highlights-total } libros
    }
ko-import-partial-both =
    { $total ->
        [one] Importado progreso de { $done } de { $total } libro
       *[other] Importado progreso de { $done } de { $total } libros
    } y resaltados de { $highlights-total ->
        [one] { $highlights-done } de { $highlights-total } libro
       *[other] { $highlights-done } de { $highlights-total } libros
    }
ko-import-empty = No se encontró progreso ni resaltados de KOReader.
ko-import-empty-note = KOReader guarda progreso y resaltados en una carpeta .sdr junto a cada libro.
ko-import-found-progress =
    { $count ->
        [one] Progreso de KOReader hallado en { $count } libro:
       *[other] Progreso de KOReader hallado en { $count } libros:
    }
ko-import-not-started =
    { $count ->
        [one] { "    " }{ $count } sin empezar en Verso
       *[other] { "    " }{ $count } sin empezar en Verso
    }
ko-import-newer-ko =
    { $count ->
        [one] { "    " }{ $count } más reciente en KOReader
       *[other] { "    " }{ $count } más recientes en KOReader
    }
ko-import-newer-verso =
    { $count ->
        [one] { "    " }{ $count } más reciente en Verso (conservado)
       *[other] { "    " }{ $count } más recientes en Verso (conservados)
    }
ko-import-up-to-date =
    { $count ->
        [one] { "    " }{ $count } ya actualizado
       *[other] { "    " }{ $count } ya actualizados
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } abierto en el lector (omitido)
       *[other] { "    " }{ $count } abiertos en el lector (omitidos)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } marcado como terminado
       *[other] { "    " }{ $count } marcados como terminados
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } marcado como abandonado
       *[other] { "    " }{ $count } marcados como abandonados
    }
ko-import-finished-and-dnf =
    { "    " }{ $finished ->
        [one] { $finished } terminado
       *[other] { $finished } terminados
    }, { $dnf ->
        [one] { $dnf } abandonado
       *[other] { $dnf } abandonados
    }
ko-import-hl-count =
    { $count ->
        [one] { $count } resaltado
       *[other] { $count } resaltados
    }
ko-import-note-count =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notas
    }
ko-import-bm-count =
    { $count ->
        [one] { $count } marcador
       *[other] { $count } marcadores
    }
ko-import-with-highlights =
    { $books ->
        [one] { $books } libro con resaltados nuevos: { $kinds }
       *[other] { $books } libros con resaltados nuevos: { $kinds }
    }
ko-import-unreadable =
    { $count ->
        [one] No se leyó { $count } libro: { $names }
       *[other] No se leyeron { $count } libros: { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] No se leyó { $count } libro: { $names } y { $more } más
       *[other] No se leyeron { $count } libros: { $names } y { $more } más
    }
ko-import-note-up-to-date = Nada que importar: Verso ya lo tiene todo.
ko-import-note-one-way = Solo importa; no modifica KOReader.

## Updates, Rollback & What's New

update-blocked = Inicia Verso normalmente para instalar actualizaciones.
update-action = Actualizar
update-later = Más tarde
update-skip = Omitir versión
update-no-notes = Sin notas para esta versión.
update-meta-line = Descarga de { $size } · publicada el { $date }
update-meta-two-lines =
    Descarga de { $size }
    Publicada el { $date }
update-meta-file-line = Desde archivo en tu { $device } · publicada el { $date }
update-meta-file-two-lines =
    Desde archivo en tu { $device }
    Publicada el { $date }
update-file-parts = También instala: { $names }
update-file-blocked = Copia primero { $files } junto al zip, o borra la descarga en Descargas.
update-whats-new = Novedades
update-title = Actualizar
downloads-title = Descargas
update-installing-module = Instalando { $name }
update-removing-module = Eliminando { $name }
update-waiting-check = Esperando a que termine la comprobación…
update-refused-title = No se pudo reiniciar
update-refused-body = Verso no pudo guardar tu lectura y siguió abierto. La actualización está descargada y se instalará al reintentar.
update-preparing = Preparando…
update-downloading-progress = Descargando… { $done } de { $total }
update-checking-files = Comprobando archivos descargados…
update-updating = Actualizando…
update-restarting = Reiniciando…
update-restarts-soon = Verso se reiniciará en un momento.
update-to-version = Actualizar a { $version }
update-note-unchanged = Sin cambios: Verso { $version } sigue instalado.
update-note-kept = Tus libros, ajustes y posiciones de lectura se mantienen intactos.
update-note-restarts = Verso se reinicia solo al acabar la descarga. Tus libros, ajustes y lecturas se mantienen intactos.
go-back-title = ¿Volver a Verso { $version }?
go-back-confirm = Volver
go-back-message = Verso se reiniciará con la versión { $previous } y no volverá a ofrecer la { $current }. Tus libros, ajustes y lecturas se mantienen.
go-back-going = Volviendo…
rollback-reason-exit = Se detuvo con el error { $code } al iniciar.
rollback-reason-abort = Se detuvo por un error interno al iniciar.
rollback-reason-signal = Se cerró de golpe al iniciar (señal { $signal }).
rollback-reason-hang = No se abrió en dos minutos.
rollback-reason-interrupted = Se interrumpió dos veces al iniciar (p. ej., un reinicio).
rollback-reason-install = No se pudieron colocar sus archivos en su sitio.
rollback-reason-other = El lanzador indicó el motivo: «{ $reason }».
rollback-new-version = la versión nueva
rollback-previous-version = la versión anterior
rollback-download-undone = Descarga deshecha
rollback-module-requested = Se deshizo el cambio en tus descargas, como pediste. { $version } sigue instalado.
rollback-module-failed = Verso no inició tras cambiar las descargas y se deshizo el cambio. { $version } sigue instalado.
rollback-title-previous = Vuelta a la versión anterior
rollback-title-version = Vuelta a Verso { $version }
rollback-summary-requested = Verso volvió a { $version }, como pediste.
rollback-summary-failed = { $from } no arrancó, así que Verso volvió a { $to }.
rollback-wont-offer-again = No volverá a ofrecer { $version }.
whats-new-from = Desde Verso { $version }
whats-new-updated-title = Actualizado a Verso { $version }
whats-new-title = Novedades en Verso { $version }

## Settings: Top-Level, Pages & Shared

settings-title = Ajustes
settings-search-placeholder = Buscar ajustes
settings-no-match = Sin ajustes coincidentes
settings-save-failed = Error al guardar { $what }
settings-summary-lookup = Traducción: { $translate }
settings-summary-help = Configuración, informes y Acerca de
settings-summary-about = Modelo, memoria, almacenamiento y CPU
settings-page-about = Acerca de este { $device }
settings-page-reading = Lectura
settings-page-display = Pantalla
settings-page-library = Biblioteca
settings-page-lookup = Diccionarios y traducción
settings-page-wifi = Wi-Fi y transferencia
settings-page-updates = Actualizaciones y descargas
settings-page-help = Ayuda
settings-page-advanced = Avanzado
settings-page-dark-mode = Modo oscuro
settings-page-sleep-screen = Pantalla de reposo
settings-page-sleep-options = Imágenes
settings-page-sleep-picture = Imagen de reposo
settings-page-language = Idioma
settings-page-translate = Traducción
settings-page-library-folders = Carpetas de libros
settings-page-home = Inicio
settings-page-home-card = Seguir leyendo
settings-page-covers = Portadas
settings-page-progress-bars = Barras de progreso
settings-page-top-drawer = Panel superior
settings-page-keyboard-layouts = Teclados
settings-page-text = Texto
settings-page-page-layout = Diseño pág.
settings-page-pages = Páginas
settings-page-tap-zones = Zonas táctiles
settings-page-highlights = Resaltados
settings-page-text-files = Archivos TXT
settings-page-interface = Interfaz
settings-page-interface-font = Fuente de la interfaz
settings-page-progress-sync = Sincronización
settings-page-sync-server = Servidor
settings-page-sync-options = Ajustes sincr.
settings-page-refresh = Refresco total
settings-page-catalogs = Catálogos
settings-page-catalog-one = Catálogo
settings-page-catalog-folder = Guardar libros en
settings-page-calibre = Calibre
settings-page-calibre-folder = Enviar libros a
settings-page-catalog-preset = Preajuste de catálogo
settings-short-lookup = Diccionarios
settings-short-updates = Actualizaciones
settings-short-about = Acerca de
settings-short-keyboard-layouts = Teclados
settings-short-sync-options = Ajustes sincr.
settings-kw-display = pantalla, visualización, orientación
settings-kw-library = libros, ubicación, carpetas
settings-kw-lookup = buscar, definiciones, diccionarios, traducir
settings-kw-wifi = inalámbrico, red, transferencia
settings-kw-updates = versión, mejorar, actualizaciones
settings-kw-help = soporte, fallo, informe
settings-kw-dark-mode = noche, invertir, oscuro
settings-kw-sleep-screen = salvapantallas, fondo, portada, reposo
settings-kw-sleep-options = salvapantallas, fondo, orden, ajustar, imágenes, aleatorio, elegida
settings-kw-sleep-picture = salvapantallas, fondo, imagen, foto, elegida, fija, única
settings-kw-language = idioma, español, inglés, ruso, interfaz
settings-kw-translate = deepl, google, traducir
settings-kw-top-drawer = iconos, ajustes rápidos, panel
settings-kw-home = recientes, estadísticas, lectura, empezar a leer
settings-kw-home-card = seguir leyendo, tarjeta, espacios, líneas, sinopsis, serie
settings-kw-covers = miniaturas, insignias, estirar, proporción, márgenes
settings-kw-progress-bars = lectura, porcentaje, puntos
settings-kw-keyboard-layouts = escribir, idioma, teclado, distribución
settings-kw-text = fuente, tipografía, tamaño, grosor, negrita, interlineado, espaciado, contraste, alineación, justificar, párrafos, sangría, guiones, estilos, css
settings-kw-page-layout = márgenes, barras, barra superior, barra inferior, encabezado, pie, línea de progreso, marcas de capítulo, barra de estado
settings-kw-pages = números de página, página del libro, editorial, páginas reales, numeración, notas al pie, notas finales, notas
settings-kw-tap-zones = tocar, pasar páginas, zurdo, mitades, marcador, rtl, árabe, hebreo, derecha a izquierda
settings-kw-highlights = subrayado, tachado, resaltados
settings-kw-text-files = txt, texto plano, readme
settings-kw-interface = apariencia, idioma, interfaz
settings-kw-interface-font = tipografía, interfaz, menús, inter
settings-kw-progress-sync = sincronizar, bookorbit, koreader, crosspoint, servidor, kosync, posición
settings-kw-sync-server = sincronizar, bookorbit, koreader, crosspoint, kosync, dirección, usuario, contraseña, detalles, título, metadatos
settings-kw-sync-options = sincronizar, abrir, despertar, intervalo, wi-fi, batería, coincidencia
settings-kw-refresh = ghosting, parpadeo, refresco, tinta electrónica
settings-kw-catalogs = opds, calibre, descargar libros
settings-kw-catalog-one = catálogo opds
settings-kw-catalog-folder = descargas, carpeta de libros
settings-kw-calibre = calibre, dispositivo inalámbrico, enviar al dispositivo, ordenador
settings-kw-calibre-folder = calibre, destino de los libros
settings-kw-catalog-preset = preajuste, calibre, kavita, komga
settings-kw-about = dispositivo, sistema, modelo, memoria, ram, almacenamiento, cpu, firmware, actividad, monitor, versión
settings-what-auto-rotate = rotación automática
settings-what-auto-wifi = Wi-Fi automático
settings-what-corner-tap = toque en esquina
settings-what-reading-mark = marca de lectura
settings-what-dark-mode = modo oscuro
settings-what-deepl-key = clave API de DeepL
settings-what-drawer-tiles = iconos del panel superior
settings-what-exit-confirm = confirmación al salir
settings-what-folder-previews = vistas previas de carpeta
settings-what-hanging = puntuación colgante
settings-what-highlight-colour = color de resaltado
settings-what-highlight-style = estilo de resaltado
settings-what-home = Inicio
settings-what-home-card = la tarjeta «Seguir leyendo»
settings-what-interface-font = fuente de interfaz
settings-what-keyboard-layouts = teclados
settings-what-kindle-store = ajuste de Tienda Kindle
settings-what-koreader = progreso de KOReader
settings-what-language = idioma
settings-what-notes-progress = notas fuera de progreso
settings-what-orientation = orientación
settings-what-page-animation = animación de paso
settings-what-page-buttons = botones de página
settings-what-double-tap = doble toque
settings-what-page-layout = diseño de pág.
settings-what-page-chars = caracteres por página
settings-what-page-numbers = números de página
settings-what-page-refresh = refresco completo
settings-what-screen-refresh = refresco de menús
settings-what-progress-bars = barras de progreso
settings-what-progress-sync = sincronización de progreso
settings-what-provider = proveedor de traducción
settings-what-rtl-turns = paso de página RTL
settings-what-series-numbers = números de serie
settings-what-format-tags = etiquetas de formato
settings-what-settings = ajustes
settings-what-skip-hidden = saltar secciones ocultas
settings-what-sleep-screen = pantalla de reposo
settings-what-store-books = libros de la tienda
settings-what-stretch-covers = estirar portadas
settings-what-sync-address = dirección de sincr.
settings-what-sync-options = ajustes sincr.
settings-what-sync-password = contraseña de sincr.
settings-what-sync-server = servidor de sincr.
settings-what-sync-username = usuario de sincr.
settings-what-tap-zones = zonas táctiles
settings-what-transfer-code = código de transferencia
settings-what-text = ajustes de texto
settings-what-text-files = archivos TXT
settings-what-prelayout = premaquetado en segundo plano
settings-what-text-shaping = modelado de texto
settings-what-font-hinting = optimización de fuente
settings-what-update-checks = comprobación de actualizaciones

## Settings: About

about-note-off = Las lecturas se toman al abrir la página.
about-note-3s = Se actualiza cada 3 s. Las cifras incluyen el coste de medirlas.
about-interval-3s = 3s
about-model = Modelo
about-firmware = Firmware
about-uptime = Tiempo activo
about-ip-address = Dirección IP
about-not-connected = Sin conexión
about-ram-pair = { $avail } / { $total } MB
about-ram-pair-est = { $avail } / { $total } MB (est.)
about-ram-free-total = RAM libre / total
about-verso-ram = RAM usada por Verso
about-storage-free-total = Almacenamiento libre / total
about-system-cpu = CPU del sistema
about-verso-cpu = CPU de Verso
about-load = Carga
about-mib = { $value } MB
about-with-share = { $value } · { $percent }%
about-uptime-under-min = <1m
about-uptime-min = { $minutes }m
about-uptime-hours-min = { $hours }h { $minutes }m
about-uptime-days-hours = { $days }d { $hours }h
about-storage-gb = { $free } / { $total } GB
about-storage-mb = { $free } / { $total } MB
about-device = Dispositivo
about-resources = Recursos
about-auto-refresh = Autorrefresco
about-refresh = Refrescar
about-refresh-search = Refrescar info del sistema
about-kw-device = modelo, firmware, versión, tiempo activo
about-kw-resources = memoria, ram, almacenamiento, cpu, carga
about-kw-interval = en vivo, intervalo, cada
about-kw-refresh = actualizar, releer

## Settings: Advanced

advanced-shaping-full = Completo
advanced-shaping-light = Ligero
advanced-shaping-full-note = HarfBuzz con ligaduras como «fi» y «Th», y soporte total para árabe o hindi. Es el más lento al maquetar.
advanced-shaping-light-note = HarfBuzz con interletraje pero sin ligaduras; maqueta un 10–30 % más rápido. Árabe y hebreo usan Completo. Por defecto.
advanced-shaping-freetype-note = El modelado más simple. Maqueta unas tres veces más rápido, pero sin ligaduras y con espaciado más tosco.
advanced-summary-shaping = modelado de texto { $shaping }
advanced-summary-hanging = puntuación colgante
advanced-summary-confirm-exit = confirmación al salir
advanced-summary-kindle-store-kept = Tienda Kindle activa
advanced-summary-developer = modo desarrollador
advanced-shaping = Modelado de texto
advanced-hanging = Puntuación colgante
advanced-hanging-note = La puntuación al final de línea sobresale en el margen.
advanced-next-book = Ambos se aplican desde el próximo libro que abras.
advanced-prelayout = Premaquetado en segundo plano
advanced-prelayout-auto = Automático
advanced-prelayout-charging = Solo cargando
advanced-prelayout-note = Prepara libros en reposo para abrirlos más rápido.
advanced-kw-prelayout = batería, cargando, preparar libros, caché, rendimiento
advanced-confirm-exit = Confirmar antes de salir
advanced-confirm-exit-note = Pregunta antes de cerrar Verso y si detener SSH si está activo.
advanced-kindle-store = Detener Tienda Kindle
advanced-kindle-store-note = Libera unos 10 MB mientras Verso funciona. Se aplica al reiniciar Verso.
advanced-developer = Desarrollador
advanced-kw-shaping = ligaduras, escrituras, fuentes
advanced-kw-hanging = tipografía, margen
advanced-kw-confirm-exit = salir, cerrar, ssh
advanced-kw-kindle-store = memoria, ram, amazon, tienda, servicios
advanced-kw-developer = depuración

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Sin parpadeo
dark-preset-fewer-flashes-note = Nunca parpadea en modo oscuro. Se acumula ghosting.
dark-preset-balanced = Equilibrado
dark-preset-balanced-note = Parpadea igual que el modo claro y solo en partes cambiadas de imágenes. Por defecto.
dark-preset-less-ghosting = Menos ghosting
dark-preset-less-ghosting-note = Parpadea cada 12 páginas, inicio de capítulo e imágenes. Mínimo ghosting.
dark-preset-custom = Personalizado
dark-preset-custom-note = Tu propia mezcla. Toca un preajuste para partir de él.
dark-use = Usar modo oscuro
dark-preset = Preajuste
dark-preset-search = Preajuste de modo oscuro
dark-full-refresh = Refresco completo
dark-refresh-as-light = Igual
dark-refresh-every-6 = Cada 6
dark-refresh-every-12 = Cada 12
dark-refresh-every-24 = Cada 24
dark-refresh-never = Nunca
dark-full-refresh-search = Refresco completo en modo oscuro
dark-chapter-flash = Parpadeo al inicio de capítulo
dark-chapter-flash-search = Parpadeo al inicio de capítulo en modo oscuro
dark-pictures = Imágenes y portadas
dark-pictures-no-flash = Sin parpadeo
dark-pictures-changed = Zona cambiada
dark-pictures-full = Parpadeo completo
dark-pictures-search = Imágenes y portadas en modo oscuro
dark-kw-use = noche
dark-kw-refresh = ghosting, parpadeo
dark-kw-pictures = parpadeo, imágenes
display-auto-rotate-portrait = Autorrotar en vertical
display-auto-rotate-landscape = Autorrotar en horizontal
display-summary-no-refresh = sin refresco completo
display-summary-refresh-every-page = refresco completo cada página
display-summary-refresh-every-pages =
    { $count ->
        [one] refresco completo cada { $count } página
       *[other] refresco completo cada { $count } páginas
    }
display-summary-dark = modo oscuro
display-orientation = Orientación
display-auto-rotate-note = Vertical y Horizontal mantienen su forma y solo giran 180°.
display-refresh-every-page = Cada página
display-full-refresh-note = Limpia el ghosting. Capítulos e imágenes siempre parpadean.
refresh-pages = Páginas de libro
refresh-pages-search = Refresco completo de páginas
refresh-screens = Menús y biblioteca
refresh-screens-search = Refresco completo de menús y biblioteca
refresh-screens-note = Cuenta cada pantalla abierta o cerrada y cada página de lista. Las portadas ya parpadean.
refresh-every-screen = Cada pantalla
refresh-every-3 = Cada 3
refresh-summary-screens =
    { $count ->
        [one] menús cada pantalla
       *[other] menús cada { $count } pantallas
    }
display-page-animation = Animación de paso de página
display-page-animation-note = Un barrido por la página al pasarla.
display-hinting = Optimización propia de la fuente
display-hinting-note = Dibuja las letras con el hinting integrado por su diseñador.
display-kw-hinting = nítido, píxeles, cuadrícula, glifos
display-kw-orientation = rotar, horizontal, vertical
display-kw-auto-rotate = sensor, orientación, vertical, horizontal, bloquear
display-kw-flash = ghosting, parpadeo
display-kw-animation = animación, deslizar, paso de página
interface-font-not-found = No se encontró { $font }, usando Inter
interface-page-sub = Fuente, modo oscuro, panel superior, teclados e idioma
interface-kw-keyboard = idioma, escritura, ruso, danés
keyboard-kw-layout = teclado, distribución, idioma
keyboard-layouts-note = Con más de uno activo, la tecla del globo en el teclado alterna entre ellos.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Enciende o apaga el Wi-Fi
drawer-tile-bluetooth-note = Enciende o apaga el Bluetooth
drawer-tile-ssh-note = Acceso de desarrollador por Wi-Fi
drawer-tile-dark-note = Activa o desactiva el modo oscuro
drawer-tile-orientation-note = Gira la pantalla
drawer-tile-refresh-note = Limpia el ghosting
drawer-tile-transfer-note = Libros y archivos desde un navegador
drawer-tile-calibre-note = Libros de calibre desde tu ordenador
drawer-tile-settings-note = Todas las opciones
drawer-tile-sleep-note = Igual que el botón de encendido
drawer-tile-exit-note = Volver al inicio de { $device }
drawer-tile-report-note = Guarda un informe de problemas
drawer-tile-page-animation-note = Activa o desactiva la animación
drawer-tile-swap-buttons-note = Cada botón pasa hacia el otro lado
drawer-tile-sync-note = Sincroniza tu lectura ahora
drawer-tile-screenshot-note =
    { $count ->
        [one] Toca para capturar tras { $count } segundo
       *[other] Toca para capturar tras { $count } segundos
    }
drawer-tile-about-note = Dispositivo, memoria, almacenamiento y CPU
drawer-tiles-count =
    { $count ->
        [one] { $count } icono
       *[other] { $count } iconos
    }
drawer-shown-count = { $shown } de { $max }
drawer-shown = Visibles
drawer-more-tiles = Más iconos
drawer-always-last = Siempre al final
drawer-full = Máximo 12 iconos. Desactiva uno primero.
help-create-report = Crear informe de problemas
help-creating-report = Creando informe…
help-open-guide = Guía de usuario
help-open-guide-note = Manual de Verso para esta versión: instalación, lectura, biblioteca, diccionarios y ajustes. Está en inglés.
help-kw-guide = manual, guía, instrucciones
help-run-setup = Ejecutar configuración inicial
help-run-setup-note = Repite las páginas iniciales: carpetas, paso de página, diseño y KOReader.
help-create-report-note = Archivo de texto con versión, ajustes y registro reciente para reportar fallos. Omite nombres de libros.
help-kw-setup = primera vez, bienvenido
help-kw-report = fallo, registro, comentarios, soporte
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Pila
library-preview-latest = Última
library-preview-icon = Icono
library-preview-covers-note = Cuatro portadas en cuadrícula, las más recientes primero.
library-preview-stack-note = Tres portadas apiladas, la más reciente delante.
library-preview-latest-note = Portada del último libro leído.
library-preview-icon-note = Icono de carpeta y número de libros.
library-folders-note = Verso muestra libros EPUB, PDF, FB2, cómic, Markdown y texto de las carpetas activas y sus subcarpetas. Desactivar una conserva sus libros y progreso en el { $device }.
library-folders-count =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetas
    }
library-store-books = Libros de la tienda
library-store-books-folder = Libros de la tienda
library-store-books-note =
    { $count ->
        [one] Se oculta { $count } libro protegido con DRM.
       *[other] Se ocultan { $count } libros protegidos con DRM.
    }
library-covers-grids = Cuadrículas de portadas
library-covers-stacked = Portadas apiladas
library-covers-latest = Últimas portadas
library-covers-icons = Iconos de carpeta
library-summary-grids = cuadrículas de portadas
library-summary-stacked = portadas apiladas
library-summary-latest = últimas portadas
library-summary-icons = iconos de carpeta
library-covers-stretched = estiradas
library-covers-series = números de serie
library-covers-formats = formatos
library-koreader-import = Importar de KOReader
library-kw-folders = libros, ubicación, añadir carpeta
library-kw-text-files = txt, texto plano
library-kw-store-books = kobo, kepub, drm, protegidos, ocultos
library-kw-home = recientes, estadísticas, lectura
library-kw-covers = miniaturas, insignias, estirar, proporción, márgenes
library-kw-koreader = progreso, posiciones, koreader
library-kw-calibre = calibre, dispositivo inalámbrico, enviar al dispositivo
library-reset-stats = Restablecer estadísticas
library-reset-stats-note = Borra tiempo, páginas y sesiones de todos los libros. Se mantienen las fechas de fin.
library-reset-stats-title = ¿Restablecer estadísticas?
library-reset-stats-message = Se borrarán el tiempo, páginas y sesiones de cada libro, junto a tus rachas y calendario. Las fechas de fin y la meta diaria se conservan. No se puede deshacer.
library-kw-reset-stats = estadísticas, tiempo de lectura, rachas, limpiar, borrar, empezar de cero
catalog-none = Ninguno
catalog-count-one = 1 catálogo
catalog-count =
    { $count ->
        [one] { $count } catálogo
       *[other] { $count } catálogos
    }
catalog-add = Añadir catálogo
catalog-empty-note = Añade un catálogo para descargar libros por Wi-Fi en este dispositivo.
catalog-save-to = Guardar libros en
catalog-folder-default = Carpeta con más libros
catalog-folder-default-row = Carpeta con más libros
catalog-folder-auto = Predeterminada
catalog-preset = Preajuste
catalog-preset-other = Otro
catalog-name = Nombre
catalog-address = Dirección
catalog-username = Usuario
catalog-password = Contraseña
catalog-login = Inicio de sesión
catalog-test-connection = Probar conexión
catalog-test-idle = Comprueba la dirección y los datos sin descargar nada.
catalog-testing = Probando conexión…
catalog-test-ok = Conectado: la dirección y los datos funcionan.
catalog-test-error = { $error }.
catalog-test-login = Usuario o contraseña incorrectos
catalog-test-forbidden = El servidor rechazó este catálogo
catalog-test-not-a-catalog = Esta dirección no es un catálogo OPDS
catalog-test-unreachable = No se pudo conectar con el servidor en esta dirección.
catalog-connected-toast = Conectado: dirección y datos correctos.
catalog-enter-password = Introduce una contraseña
catalog-not-set = Sin definir
catalog-remove = Eliminar
catalog-remove-title = ¿Eliminar catálogo?
catalog-remove-message = ¿Eliminar «{ $name }»? Los libros descargados siguen en la biblioteca. No se puede deshacer.
catalog-removed-elsewhere = Este catálogo se eliminó desde otro sitio.
catalog-save-failed = No se pudo guardar el catálogo
catalog-http-warning = Catálogo sin cifrar: tus datos pueden verse en la red.
catalog-kw-open = opds, calibre, libros online, descargar libros
catalog-kw-add = nuevo catálogo, opds
catalog-kw-save-to = carpeta descargas, dónde van los libros
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = nombre del catálogo
catalog-kw-address = url opds, dirección servidor
catalog-kw-login = usuario, contraseña
catalog-kw-test = comprobar conexión
catalog-kw-remove = borrar catálogo
catalog-kw-folder = carpeta descargas
catalog-kw-folder-default = carpeta automática
settings-what-catalog-folder = dónde guardar libros descargados
settings-what-calibre-address = la dirección de calibre
settings-what-calibre-password = la contraseña de calibre
settings-what-calibre-folder = la carpeta a la que calibre envía los libros
catalog-prev = Anterior
catalog-next = Siguiente
catalog-loading = Cargando…
catalog-truncated = Mostrando primeras { $limit } entradas; la lista sigue en el servidor
catalog-search-failed = No se pudo buscar en este catálogo
catalog-search-placeholder = Buscar en este catálogo
catalog-download = Descargar
catalog-download-format = Descargar { $format }
catalog-sample = Muestra
catalog-not-available = No disponible en Verso
catalog-in-library = En biblioteca
catalog-book-gone = Este libro ya no está en la biblioteca
catalog-state-waiting = Esperando
catalog-state-preparing = Preparando…
catalog-state-downloading = Descargando { $percent }%
catalog-state-finishing = Finalizando…
catalog-state-downloaded = Descargado
catalog-sheet-error = { $error }
catalog-err-login = Usuario o contraseña incorrectos
catalog-err-wifi-off = Enciende el Wi-Fi para descargar este libro
catalog-err-not-connected = Conectando al Wi-Fi…
catalog-err-no-connection = No se pudo conectar al Wi-Fi
catalog-err-unreachable = Sin acceso al catálogo
catalog-err-timeout = El catálogo tardó demasiado en responder
catalog-err-busy = El catálogo está ocupado. Reintenta luego
catalog-err-status = El servidor respondió { $code }
catalog-err-forbidden = El servidor rechazó la descarga
catalog-err-not-found = Este libro ya no está en el catálogo
catalog-err-too-large = Este libro es demasiado grande
catalog-err-space = Espacio insuficiente en el { $device }
catalog-err-unreadable = No se pudo leer el libro descargado
catalog-err-live-edited = Cambiaron los datos. Reintenta la descarga
catalog-err-unsupported = Verso no puede leer este formato
catalog-err-unknown-catalog = Este catálogo ya no está guardado
catalog-err-disk = No se pudo guardar el libro
catalog-web-invalid = Revisa nombre, dirección y datos, y reintenta.
catalog-web-not-found = Este catálogo ya no está guardado
catalog-web-save-failed = No se pudo guardar el catálogo.
home-recent-books-summary = libros recientes
home-reading-stats-summary = estadísticas
home-continue-only = Solo seguir leyendo
home-card-hint = Toca un espacio para elegir qué mostrar. Algunos datos solo aparecen después de abrir el libro por primera vez.
home-item-series = Serie
home-item-synopsis = Sinopsis
home-card-sample-title = Un verano junto al mar
home-card-sample-author = Ada Lovelace
home-card-sample-series = La trilogía del mar
home-card-sample-chapter = El puerto en invierno
home-card-sample-synopsis = Un relato tranquilo sobre un verano junto al mar y la gente que vuelve allí cada año.
home-recent-books = Libros recientes
home-recent-books-note = Muestra libros abiertos hace poco o sin empezar si no lees ninguno.
home-reading-stats = Estadísticas de lectura
home-reading-stats-note = Muestra la tarjeta de estadísticas abajo en Inicio. El tiempo se sigue registrando.
home-kw-recent = empezar a leer, estantería, portadas
home-kw-stats = estadísticas, tiempo, racha, tarjeta
covers-folder-previews = Vistas previas de carpeta
covers-stretch = Estirar portadas para rellenar
covers-stretch-note = Rellena el marco sin dejar márgenes.
covers-series-badges = Números de serie en portadas
covers-series-badges-note = De los metadatos de serie de cada libro.
covers-kw-previews = miniaturas
covers-kw-stretch = proporción, márgenes, bordes, ajustar
covers-kw-series = insignias
covers-format-tags = Formatos en los libros
covers-format-tags-note = Muestra PDF, CBZ, FB2 y otros en portadas y lista. EPUB, al ser el más común, se omite.
covers-kw-formats = pdf, epub, cbz, fb2, tipo archivo, extensión, insignias
progress-style-solid = Continua
progress-style-dotted = Punteada
progress-by-length = según extensión
progress-style = Estilo
progress-style-search = Estilo de barra de progreso
progress-length = Largo según extensión del libro
progress-length-note = Los libros más largos tienen barras más largas.
progress-kw-style = lectura, porcentaje, puntos
progress-kw-length = tamaño, páginas
folders-add = Añadir carpeta
lookup-dictionaries = Diccionarios
lookup-page-sub = Diccionarios, Obtener diccionarios y Traducción
lookup-dictionaries-sub = Conjuntos StarDict, orden y carpetas
lookup-get-dictionaries = Obtener diccionarios
lookup-get-dictionaries-sub = Diccionarios gratuitos para descargar
lookup-kw-dictionaries = stardict, consulta, definiciones, palabras, idiomas
lookup-kw-get-dictionaries = descargar, instalar, wikcionario, sinónimos
text-files-any-size = Cualquier tamaño
text-files-over-kb = Más de { $kb } KB
text-files-min-heading = Tamaño mínimo en KB
text-files-min-placeholder = Tamaño en KB
text-files-range-error = Introduce de 0 a 100.000
text-files-show = Mostrar archivos de texto
text-files-kb = { $kb } KB
text-files-min-size = Tamaño mínimo
text-files-note = Verso lista archivos .txt de al menos este tamaño. README, LICENSE y similares se ocultan. 0 muestra todos.
text-files-kw-show = txt, texto plano
text-files-kw-min = txt, kb, pequeño, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Barras superior e inferior
page-layout-top = Barra superior
page-layout-bottom = Barra inferior
page-layout-progress-only = Solo línea de progreso
page-layout-none = Sin barras
zones-standard = Estándar
zones-left-handed = Zurdo
zones-halves = Mitades
zones-standard-note = Toca a la izquierda para retroceder y en el resto para avanzar.
zones-left-handed-note = Toca a la derecha para retroceder y en el resto para avanzar.
zones-halves-note = Toca la mitad izquierda para retroceder y la derecha para avanzar.
zones-swipe-tail = Deslizar a los lados también pasa página. Toca el centro para el menú.
zones-rtl-turned-off = Paso de página RTL desactivado
zones-summary-corner = toque en esquina desactivado
zones-summary-mark = marca de lectura desactivada
zones-label = Zonas táctiles
zones-corner = Tocar esquina sup. derecha para marcar
zones-reading-mark = Mantener pulsado un margen para marcar línea
zones-rtl = Invertir paso de página en libros RTL
zones-rtl-note = En árabe, hebreo y otros libros de derecha a izquierda, toques, deslizamientos, animación, barra y deslizador van de derecha a izquierda.
zones-kw-label = toque, pasar páginas, zurdo
zones-kw-corner = quitar marcador
zones-kw-reading-mark = marca lectura, punto, dónde me quedé
zones-kw-rtl = rtl, árabe, hebreo, derecha a izquierda, dirección
tap-zone-back = Atrás
tap-zone-next = Sig.
tap-zone-menu = Menú
pages-screen = Páginas de pantalla
pages-book = Páginas del libro
pages-summary-notes-out = notas fuera de progreso
pages-summary-notes-skipped = notas omitidas
pages-numbers = Numeración de páginas
pages-numbers-note = Se usa en el índice, menú de lectura, resaltados y búsquedas. Las páginas del libro son las de la editorial si existen.
pages-hide-notes = Excluir notas del progreso
pages-hide-notes-note = Para libros con notas etiquetadas; el índice lo ajusta por libro.
pages-skip-hidden = Saltar secciones ocultas al pasar página
pages-skip-hidden-note = Al avanzar desde el texto principal se saltan las notas excluidas.
pages-chars = Caracteres por página
pages-chars-note = Cuántos caracteres forman una página generada si no hay numeración editorial.
pages-kw-chars = generadas, caracteres, página libro, páginas estables
pages-kw-numbers = página libro, editorial, páginas reales, numeración
pages-kw-hide-notes = notas al pie, notas finales, oculto, no lineal, porcentaje
pages-kw-skip-hidden = notas al pie, notas finales, notas, no lineal, paso página
reading-summary-zones = zonas: { $zone }
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = comprobación de KOReader
reading-summary-sync = sincronización de progreso
reading-swap-buttons = Invertir botones de paso
reading-swap-buttons-note = Cada botón pasa página en sentido opuesto.
reading-double-tap = Doble toque para pasar página
reading-double-tap-note = Toca dos veces atrás o en el borde del Kindle para avanzar página.
reading-koreader = Comprobar progreso de KOReader
reading-koreader-note = Al abrir un libro, ofrece la posición más reciente de KOReader.
reading-kw-sync = bookorbit, servidor, posición
reading-kw-swap = invertir, teclas
reading-kw-double-tap = toque, atrás, marco, gesto, siguiente página
reading-kw-koreader = sincronizar, posición, koreader
highlights-style = Estilo
highlights-colour = Color
highlights-note-colour = Resaltar guarda los nuevos con este estilo y color. Cambiarlos en los detalles o manteniendo Resaltar también los actualiza aquí.
highlights-note-mono = Resaltar guarda los nuevos con este estilo. Cambiarlo en los detalles o manteniendo Resaltar también lo actualiza aquí.
highlights-kw-style = subrayado, tachado
highlights-kw-colour = color
text-summary = { $font } · { $size } pt
text-applies-all-books = Se aplica a todos los libros
text-sample-1 = El mar yacía liso y pálido bajo la luz temprana, con una sola hilera de gaviotas girando despacio sobre el espigón.
text-sample-2 = Dobló la carta dos veces, la guardó entre las páginas y echó a andar por el sendero antes de que levantara la niebla.

## Settings: Sleep Screen

sleep-show-book-cover = Portada del libro
sleep-show-pictures = Imágenes
sleep-show-cover-while-reading = Portada al leer
sleep-order-shuffle = Aleatorio
sleep-order-in-order = En orden
sleep-order-selected = Elegida
sleep-fit-fill = Rellenar
sleep-fit-fit = Ajustar
sleep-bg-transparent = Transparente
sleep-bg-white = Blanco
sleep-bg-black = Negro
sleep-cover-note = Portada del libro actual o último leído. Para tus propias fotos, elige Imágenes.
sleep-summary-cover-fill = portada rellena
sleep-summary-cover-on-white = fondo blanco
sleep-folder-note = Pon imágenes PNG o JPEG en verso/sleep por USB o con Transferencia Wi-Fi → Archivos → Imágenes de reposo.
sleep-subfolders-note = No se usan imágenes en subcarpetas de verso/sleep.
sleep-show = Mostrar
sleep-show-search = Pantalla de reposo muestra
sleep-cover-fill = Rellenar pantalla con la portada
sleep-cover-fill-search = Portada rellena la pantalla
sleep-cover-background = Fondo de portada
sleep-cover-background-search = Fondo de portada en reposo
sleep-order = Orden
sleep-order-search = Orden de imágenes en reposo
sleep-picture = Imagen
sleep-none = Ninguna
# $folder is sleep-folder-note.
sleep-picture-empty = Aún no hay imágenes listas. { $folder }
sleep-fit = Ajuste
sleep-fit-search = Ajuste de imagen en reposo
sleep-background = Fondo
sleep-background-search = Fondo de imagen en reposo
sleep-background-note = Se ve en zonas transparentes y bandas de Ajustar. Transparente muestra la pantalla anterior.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] Sin imágenes listas: se mostrará la portada
        [one] { $ready } imagen lista
       *[other] { $ready } imágenes listas
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] Sin imágenes listas: se mostrará la portada
        [one] { $ready } imagen lista
       *[other] { $ready } imágenes listas
    }, { $skipped ->
        [one] { $skipped } omitida
       *[other] { $skipped } omitidas
    }. { $folder }
sleep-kw-show = salvapantallas, fondo, portada, imágenes
sleep-kw-cover-fill = salvapantallas, recortar, zoom, escalar, bandas, ajustar
sleep-kw-cover-background = salvapantallas, blanco, negro, bandas
sleep-kw-order = salvapantallas, aleatorio, azar, única, fija, una
sleep-kw-fit = salvapantallas, recortar, escalar
sleep-kw-background = salvapantallas, transparente, superposición, blanco, negro

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (sin clave)
translate-note-google = Google Translate funciona de serie sin configurar nada.
translate-note-google-with-key = Google Translate activo. Tu clave DeepL { $tier } se guarda por si vuelves.
translate-note-deepl-with-key = Usando tu clave API DeepL { $tier }. Los idiomas no soportados usan Google Translate.
translate-note-deepl-no-key = Sin clave DeepL: se usa Google Translate hasta que añadas una. Pégala en Transferencia Wi-Fi → Traducción.
translate-enter-key = Introducir clave API DeepL
translate-deepl-key = Clave API de DeepL
translate-type-key = Escribir clave
translate-key-saved = Clave API de DeepL guardada
translate-enter-api-key = Introduce una clave API
translate-provider = Proveedor
translate-provider-search = Proveedor de traducción
translate-remove-key = Eliminar clave
translate-remove-key-search = Eliminar clave DeepL
translate-wifi-transfer = Transferencia Wi-Fi
translate-key-removed = Clave API de DeepL eliminada
translate-kw-provider = deepl, google
translate-kw-key = token, clave
translate-kw-transfer = pegar, clave
updates-summary-available = Verso { $version } disponible
updates-summary-auto = comprueba automáticamente
updates-summary-manual = comprueba al pedirlo
updates-button = Actualizar
updates-card-download = Descarga de { $size }
updates-card-download-skipped = Descarga de { $size } · Omitida
updates-card-download-checked = Descarga de { $size } · Comprobado { $when }
updates-card-from-file = Listo para instalar desde un archivo en tu { $device }
updates-card-from-file-blocked = En tu { $device }, esperando más archivos
updates-refused-older = { $name } es para un Verso anterior.
updates-refused-not-release = { $name } no es un zip oficial de Verso 0.6.0 o posterior.
updates-refused-needs-newer = { $name } requiere un Verso más reciente.
updates-refused-not-signed = { $name } no está firmado por Verso y se ignoró.
updates-refused-damaged = { $name } está dañado.
updates-dev-on = Modo desarrollador activado
updates-dev-off = Modo desarrollador desactivado
updates-dev-off-restart = Modo desarrollador desactivado. Reinicia el { $device } para que pueda suspenderse.
updates-install-search = Instalar actualización
updates-version = Versión
updates-check = Buscar actualizaciones
updates-whats-new = Novedades
updates-auto-off = No. Verso solo comprueba cuando se lo pides.
updates-auto-dev = Desactivado en compilaciones de desarrollo.
updates-auto-every = Cada { $hours } horas, al iniciar o despertar con Wi-Fi.
updates-auto-check = Comprobar automáticamente
updates-auto-check-search = Buscar actualizaciones automáticamente
updates-go-back = Volver a { $version }
updates-downloads = Descargas
updates-installed-version = Instalado: Verso { $version }
updates-kw-version = acerca de, compilación
updates-kw-check = mejorar, nueva versión
updates-kw-whats-new = notas de versión, cambios
updates-kw-go-back = bajar versión, revertir, versión anterior
wifi-summary-on = sí
wifi-summary-off = no
wifi-summary-auto = automático
wifi-note-turning-on = Activando…
wifi-note-turning-off = Desactivando…
wifi-note-checking = Comprobando Wi-Fi…
wifi-note-manual-until-sleep = Activo hasta suspender el { $device }; luego Auto.
wifi-note-auto-on = Auto. Encendido mientras algo lo necesite.
wifi-note-auto-off = Auto. Apagado hasta que algo lo necesite.
wifi-note-on-ssh = Encendido. Apagar el Wi-Fi también detiene SSH.
wifi-note-on-saved = Encendido. Usa redes guardadas en ajustes del { $device }.
wifi-note-off = Apagado. Enciéndelo para usar una red Wi-Fi guardada.
wifi-note-unknown = No se pudo leer el estado del Wi-Fi. Reabre Ajustes.
wifi-auto-note-90s = Activa el Wi-Fi cuando se necesita y lo desactiva 90 segundos después.
wifi-auto-note-later = Empieza la próxima vez que abras Verso.
wifi-auto-label = Wi-Fi automático
wifi-transfer = Transferencia Wi-Fi
wifi-transfer-code-label = Pedir código
wifi-transfer-code-note = Si se desactiva, cualquiera en la misma red Wi-Fi podrá entrar. Desactívalo solo en redes de confianza.
wifi-section-developers = Para desarrolladores
wifi-ssh-label = Servidor SSH
wifi-kw-wifi = inalámbrico, red, internet
wifi-kw-auto = inalámbrico, red
wifi-kw-transfer = subir, enviar, ordenador, navegador
wifi-kw-code = código, pin, contraseña, emparejar, acceso
wifi-kw-ssh = terminal, remoto, desarrolladores
ssh-note-starting = Iniciando…
ssh-note-stopping = Deteniendo…
ssh-note-port-keys = Puerto { $port }, solo acceso por clave
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    o root@{ $ip }. Sigue activo al cerrar Verso. Apágalo para ahorrar batería.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Sigue activo al cerrar Verso. Apágalo para ahorrar batería.
ssh-note-waiting-wifi = Encendido. Esperando conexión Wi-Fi…
ssh-note-no-wifi-connection = Encendido, pero sin red Wi-Fi. Revisa la red en ajustes del { $device }.
ssh-note-no-network = Encendido, pero sin red. Enciende el Wi-Fi para conectar.
sync-dir-auto = Automático
sync-dir-manual = Manual
sync-preset-other = Otro
sync-summary-check-only = { $server } · solo comprobar
sync-summary-send-only = { $server } · solo enviar
sync-summary-manual = { $server } · Manual
sync-ago-just-now = ahora mismo
sync-ago-minutes =
    { $count ->
        [one] hace { $count } min
       *[other] hace { $count } min
    }
sync-ago-hours =
    { $count ->
        [one] hace { $count } hora
       *[other] hace { $count } horas
    }
sync-ago-earlier = antes
sync-note-wrong-login = Usuario o contraseña incorrectos. La sincr. automática esperará a que los cambies.
sync-note-synced = Sincronizado { $when }.
sync-note-unreachable = Sin acceso al servidor. Intento { $when }.
sync-note-error = { $error }. Intento { $when }.
sync-note-idle = Envía posiciones pendientes y comprueba el libro abierto.
sync-now = Sincronizar ahora
sync-label = Sincronizar
sync-search = Sincronizar progreso
sync-off-note = Sigue leyendo donde lo dejaste en un móvil, web u otro lector mediante un servidor BookOrbit o KOReader.
sync-check-server = Comprobar servidor
sync-send-position = Enviar mi posición
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Ajustes sincr.
sync-kw-sync = sincronizar, posición, bookorbit, koreader, crosspoint, servidor
sync-kw-check = sincronizar, automático, manual, recibir
sync-kw-send = sincronizar, automático, manual, enviar
sync-kw-actions = comprobar, enviar
sync-http-warning = Servidor sin cifrar: tus datos y posiciones pueden verse en la red.
sync-http-warning-highlights = Este servidor no cifra la conexión. Otros usuarios de la red pueden leer tus credenciales, posiciones de lectura y resaltados.
sync-koreader-note = Servidor público de KOReader. Crea primero la cuenta en KOReader.
sync-crosspoint-library-note = Crea primero una cuenta en la app CrossPoint Sync o su web. Por defecto oculta libros sin título ni nombre de archivo.
sync-server-login-missing = { $server } · sin datos de acceso
sync-username = Usuario
sync-password = Contraseña
sync-test-connection = Probar conexión
sync-server-address-heading = Dirección del servidor
sync-enter-password = Introduce una contraseña
sync-server-search = Servidor de sincronización
sync-not-set = Sin definir
sync-address = Dirección
sync-address-search = Dirección del servidor de sincr.
sync-login = Usuario y contraseña
sync-testing = Probando conexión…
sync-test-ok = Conectado: la dirección y los datos funcionan.
sync-test-unreachable = No se pudo conectar con el servidor.
sync-test-error = { $error }.
sync-test-bookorbit-login = Usuario o contraseña incorrectos. Usa las credenciales de Ajustes → KOReader en BookOrbit, no las de tu cuenta de BookOrbit.
sync-test-idle = Comprueba la dirección y los datos sin sincronizar.
sync-connected-toast = Conectado
sync-server-kw-preset = bookorbit, koreader, crosspoint, kosync
sync-server-kw-address = servidor, url
sync-server-kw-login = acceso, cuenta, nombre de usuario
sync-server-kw-test = comprobar, acceso
sync-readest-note = Solo se sincronizan las posiciones de lectura de los EPUB. Readest las aplica al volver a abrir el libro.
sync-readest-sign-in = Iniciar sesión con Readest
sync-readest-sign-in-again = Volver a iniciar sesión
sync-readest-account = Sesión iniciada como { $username }
sync-readest-test-idle = Comprueba el acceso sin sincronizar.
sync-readest-getting-code = Obteniendo un código…
sync-readest-open = Escanea el código QR o abre { $link } e introduce este código:
sync-readest-waiting = Esperando aprobación…
sync-readest-sign-out = Cerrar sesión
sync-readest-signing-out = Cerrando sesión…
sync-readest-sign-out-anyway = Cerrar sesión de todos modos
sync-readest-signed-out = Readest cerró la sesión en este { $device }
sync-readest-note-signed-out = Readest cerró la sesión en este { $device }. La sincronización automática se reanudará cuando vuelvas a iniciar sesión.
sync-readest-err-expired = El código de acceso ha caducado
sync-readest-err-refused = Readest rechazó el inicio de sesión
sync-readest-err-network = No se pudo conectar con Readest: { $error }
sync-readest-err-status = Readest respondió con el código { $code }
sync-readest-err-unreadable = No se pudo leer la respuesta de Readest
sync-readest-err-storage = No se pudieron guardar las credenciales de Readest
sync-readest-err-key-id = El identificador de la clave guardada de Readest no es válido
sync-send-details = Enviar detalles del libro
sync-send-details-note = Envía título, autor, idioma y archivo junto a la posición para que el servidor identifique el libro.
sync-server-kw-details = sincronizar, metadatos, título, autor, archivo
sync-send-highlights = Enviar resaltados
sync-send-highlights-note = Envía tus resaltados y sus notas al servidor sin recibir nada a cambio. El servidor puede reenviarlos a los servicios conectados.
sync-send-highlights-readest-note = No se transfieren las notas, los colores ni las modificaciones.
sync-send-highlights-unsupported = El servidor no admite resaltados.
sync-server-kw-highlights = sincronización, resaltados, notas, recortes
sync-opt-minutes =
    { $count ->
        [one] { $count } min
       *[other] { $count } min
    }
sync-opt-never = Nunca
sync-opt-always = Siempre
sync-opt-open-only = solo al abrir
sync-opt-wake-only = solo al despertar
sync-opt-checks-off = sin comprobar
sync-opt-no-reading-send = sin envío al leer
sync-opt-every-min =
    { $count ->
        [one] cada { $count } min
       *[other] cada { $count } min
    }
sync-opt-wifi-never = Wi-Fi nunca
sync-opt-wifi-always = Wi-Fi siempre
sync-opt-default = Por defecto
sync-opt-check-open = Comprobar al abrir un libro
sync-opt-check-wake = Comprobar al despertar el { $device }
sync-opt-check-manual-note = Solo se usa si Comprobar servidor está en Automático.
sync-opt-both-checks-off-note = Con ambos desactivados funciona como Manual (solo Sincronizar ahora).
sync-opt-send-reading = Enviar mientras lees
sync-opt-send-every-note = Envía al pasar página tras este tiempo. Al cerrar o suspender siempre envía.
sync-opt-send-manual-note = Solo se usa si Enviar mi posición está en Automático.
sync-opt-turn-wifi = Encender Wi-Fi para sincronizar
sync-opt-wifi-auto-note = Al abrir, despertar o cerrar un libro, con este nivel de batería o cargando. Sincronizar ahora siempre enciende el Wi-Fi.
sync-opt-wifi-manual-note = Solo se usa con Wi-Fi automático (Ajustes → Wi-Fi y transferencia).
sync-opt-kw-check-open = sincronizar, comprobar, abrir, libro
sync-opt-kw-check-wake = sincronizar, comprobar, despertar, reposo
sync-opt-kw-send-every = sincronizar, enviar, intervalo, lectura, minutos
sync-opt-kw-wifi = sincronizar, inalámbrico, batería
sync-opt-match = Emparejar libros por
sync-opt-match-contents = Contenido del archivo
sync-opt-match-filename = Nombre de archivo
sync-opt-match-note = Usa el mismo criterio que en tus otros dispositivos.
sync-opt-by-filename = por nombre de archivo
sync-opt-kw-match = sincronizar, emparejar, documento, binario, nombre archivo, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = Error al leer ajustes de carpetas; solo se busca en la de Verso. { $error }
dicts-warn-folder-absent = { $folder } no está disponible.
dicts-warn-folder-limit = { $folder } tiene demasiados archivos; pueden faltar diccionarios.
dicts-warn-sets-not-added = No se pudieron añadir diccionarios nuevos a los conjuntos. { $error }
dicts-warn-prefs-unreadable = Error al leer preferencias; todos los diccionarios están activos por orden. Cambiar uno sobrescribe los ajustes. { $error }
dicts-err-forget-present = Solo se puede olvidar un diccionario ausente. Reexplora primero.
dicts-err-delete-failed = No se pudo borrar el diccionario. { $error }
dicts-err-delete-missing = Este diccionario ya no está instalado.
dicts-err-delete-not-native = Solo se pueden borrar aquí diccionarios de la carpeta de Verso.
dicts-err-delete-read-detail = No se pudieron leer los diccionarios instalados.
dicts-err-delete-stopped = El servicio de diccionarios se detuvo. Reintenta.
dicts-err-prefs-reread = Se releyeron las preferencias y no se guardó el cambio. Hazlo de nuevo.
dicts-err-prefs-too-big = Las preferencias superan 1 MiB. Borra conjuntos sin usar u olvida diccionarios ausentes.
dicts-assigned-to = Asignado a { $name }
dicts-built-in = Integrado
dicts-card-always-bottom = Siempre abajo
dicts-card-away-from-word = Se abre lejos de la palabra
dicts-card-away-sub = No: la ficha pequeña se abre lejos de la palabra
dicts-card-text-size = Tamaño del texto
dicts-card-text-size-hint = Automático sigue el tamaño de fuente del libro, de 9 a 14 pt. También puedes cambiarlo en la ficha, con Aa.
dicts-delete = Eliminar
dicts-delete-dictionary = Eliminar…
dicts-delete-dictionary-message = ¿Eliminar «{ $name }»? Se borrarán sus archivos de Verso y se olvidará en todos los conjuntos. No se puede deshacer.
dicts-delete-dictionary-title = Eliminar diccionario
dicts-delete-set-message = ¿Eliminar «{ $name }»? Se perderá su orden, activación e idiomas. Sus libros pasarán al conjunto de su idioma o Por defecto.
dicts-delete-set-title = Eliminar conjunto
dicts-deleting = Eliminando…
dicts-detail-from-pack = De Obtener diccionarios: { $name }.
dicts-detail-read-error = Error de lectura:
dicts-detail-source = Origen:
dicts-detail-source-path = Ruta de origen:
dicts-details = Detalles
dicts-details-title = Detalles del diccionario
dicts-disable = Desactivar
dicts-edit-language-codes = Editar códigos de idioma
dicts-editor-languages-placeholder = Códigos de idioma
dicts-editor-set-placeholder = Nombre del conjunto
dicts-enable = Activar
dicts-enter-set-name = Introduce un nombre de conjunto
dicts-folders = Carpetas
dicts-forget = Olvidar diccionario
dicts-forget-sub = Quitar sus preferencias de cada conjunto
dicts-get-dictionaries = Obtener diccionarios
dicts-hint-languages = Códigos separados por comas: es, en, fr. Vacío los borra. Asignar un idioma lo mueve de su conjunto anterior.
dicts-hint-new = Los conjuntos nuevos empiezan con todo desactivado. Actívalos en el orden que prefieras.
dicts-hint-rename = Elige un nombre para este conjunto de diccionarios.
dicts-invalid-language-tag = Etiqueta de idioma no válida
dicts-languages = Idiomas
dicts-loc-needs-preparation = Requiere preparación · { $location }
dicts-loc-read-error = Error de lectura · { $location }
dicts-lookup-card = Ficha de consulta
dicts-missing = Ausente
dicts-missing-details = Este diccionario ya no está en el disco. Su orden y estado se conservan hasta que lo olvides.
dicts-missing-title = Diccionario ausente
dicts-move-error = No se pudo mover el diccionario. Toca Reexplorar y reintenta.
dicts-new-set = Nuevo conjunto
dicts-no-read-error = Sin error de lectura.
dicts-not-installed = No instalado
dicts-note-card = La ficha se abre con su último tamaño: el botón de expandir junto a × lo cambia. En horizontal, abajo significa a la derecha.
dicts-note-checking = Comprobando diccionarios…
dicts-note-dictionary-other = Este diccionario está en otra carpeta y aquí solo puede desactivarse.
dicts-note-dictionary-pack = Este diccionario viene de Obtener diccionarios. Bórralo desde allí.
dicts-remove-in-get-dictionaries = Eliminar en Obtener diccionarios
dicts-note-empty-set = No hay diccionarios. Añade una carpeta o copia archivos StarDict en la carpeta de Verso.
dicts-note-set = Las consultas prueban los diccionarios por orden numérico. Toca un círculo para activarlo o no.
dicts-note-sets = Los cambios se guardan al instante. Toca una fila para gestionarla.
dicts-note-warnings = Hubo problemas con carpetas o preferencias. Toca aquí para ver detalles.
dicts-note-wordforms = Busca formas base si un diccionario no tiene la palabra. Toca una fila para ver detalles.
dicts-problems-title = Problemas de diccionarios
dicts-rename = Renombrar
dicts-rescan = Reexplorar
dicts-retry-reading = Reintentar lectura
dicts-save-prefs-error = Error al guardar preferencias: { $error }
dicts-save-setting-error = No se pudo guardar el ajuste
dicts-section-options = Opciones
dicts-set-default = Por defecto
dicts-set-fallback-sub = Reserva para libros sin conjunto asignado
dicts-set-languages-sub = Idiomas: { $languages }
dicts-set-no-languages = Sin idiomas asignados
dicts-title = Diccionarios
dicts-title-dictionary = Diccionario
dicts-title-new-set = Nuevo conjunto
dicts-title-rename-set = Renombrar conjunto
dicts-title-set = Conjunto de diccionarios
dicts-title-set-languages = Idiomas del conjunto
dicts-unassigned = Sin asignar
dicts-unavailable = Ese diccionario ya no está disponible
dicts-unreadable-tap = No se pudo leer · Toca para detalles
dicts-wordforms = Formas de palabras
dicts-wordforms-builtin-detail = Integrado en Verso.
dicts-wordforms-details-title = Formas de palabras ({ $language })
dicts-wordforms-error-detail = No se pudieron leer; las palabras en { $language } no tendrán formas base. Reexplorar lo reintenta.
dicts-wordforms-files = Archivos en carpeta hunspell: { $files }
dicts-wordforms-footer = Si un diccionario no tiene una palabra en { $language }, Verso busca sus formas base.
dicts-wordforms-hunspell-detail = Origen: diccionario Hunspell { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } requiere atención
       *[other] { $count } requieren atención
    }
dicts-wordforms-none = Ninguno instalado
dicts-wordforms-not-installed-detail = No instalado. Si una versión ofrece formas de palabras en { $language }, están en Ajustes → Actualizaciones y descargas → Descargas.
dicts-wordforms-not-used = Sin usar ({ $why }): { $files }
dicts-wordforms-offer-sub = No instalado · Descarga de { $size }
dicts-wordforms-pack-detail = Origen: { $source }
dicts-wordforms-row-title = Formas de palabras ({ $language })
dicts-wordforms-russian-available = Ruso disponible
dicts-wordforms-unsupported-detail = El diccionario Hunspell { $dictionary } usa codificación { $encoding } incompatible, así que las palabras en { $language } no tendrán formas base. Instala una copia UTF-8 y toca Reexplorar.
dicts-wordforms-unsupported-sub = Codificación { $encoding } no admitida · usa copia UTF-8
dicts-wordforms-unused-first = solo se usa el primero por nombre
dicts-wordforms-unused-own = { $language } usa sus propias formas
lookup-action-extend = Ampliar
lookup-action-highlight = Resaltar
lookup-action-note = Nota
lookup-action-search = Buscar
lookup-bar-dict = Dicc.
lookup-bar-extend = Ampliar
lookup-bar-highlight = Resaltar
lookup-bar-note = Nota
lookup-bar-search = Buscar
lookup-bar-translate = Traducir
lookup-bar-wiki = Wiki
lookup-base-forms-of =
    { $count ->
        [one] Forma base de «{ $query }»
       *[other] Formas base de «{ $query }»
    }
lookup-char-count =
    { $count ->
        [one] { $count } carácter
       *[other] { $count } caracteres
    }
lookup-choice-chosen = Elegido
lookup-choice-this-book = Este libro
lookup-choose-language = Elegir idioma
lookup-connecting-wifi = Conectando al Wi-Fi…
lookup-dict-current = Actual
lookup-download = Descargar
lookup-download-size = Descargar ({ $size })
lookup-empty-query = Buscar una palabra
lookup-entry-count =
    { $count ->
        [one] { $count } entrada
       *[other] { $count } entradas
    }
lookup-forms-hint = Las formas rusas hallan formas base como читать para читала.
lookup-found-count =
    { $count ->
        [one] { $count } hallada
       *[other] { $count } halladas
    }
lookup-layout-error = No se pudo maquetar el texto: { $error }
lookup-looking-up = Buscando…
lookup-entry-no-text = Esta entrada no tiene definición de texto admitida.
lookup-entries-omitted = [Más entradas omitidas]
lookup-manage = Gestionar diccionarios
lookup-match-base-form = { $headwords } (forma base)
lookup-match-current = Actual
lookup-match-parts = { $headwords } (partes)
lookup-msg-disabled = Todos los diccionarios están desactivados. Abre Diccionarios para activar uno.
lookup-msg-incomplete = Búsqueda incompleta: falló algún diccionario. Abre Gestionar diccionarios para ver detalles.
lookup-msg-missing = Sin diccionarios. Añade uno StarDict a la carpeta dictionaries/ de Verso, abre Diccionarios y toca Reexplorar.
lookup-msg-no-result = Sin definición. Edita la palabra arriba o cambia de conjunto.
lookup-msg-no-result-long = Sin definición. Prueba con otro conjunto de diccionarios.
lookup-msg-read-error = Error al leer esta entrada. Abre Gestionar diccionarios o elige otro resultado.
lookup-parts-of = Partes de «{ $query }»
lookup-picker-back = Atrás
lookup-picker-choose-set = Elige un conjunto para este libro
lookup-picker-no-languages = Sin idiomas asignados
lookup-picker-set-change = Conjunto: { $set } · Cambiar
lookup-preparing = Preparando…
lookup-provider-deepl-api-key = Con tu clave API
lookup-provider-deepl-no-from = No traduce desde { $language }, responde Google
lookup-provider-deepl-no-into = No traduce a { $language }, responde Google
lookup-provider-google = Google Translate
lookup-provider-google-sub = Sin configuración
lookup-retry = Reintentar
lookup-save-prefs-error = No se pudieron guardar las preferencias
lookup-searching = Buscando…
lookup-size-automatic = Automático
lookup-submit = Buscar
lookup-tab-dictionary = Diccionario
lookup-tab-translate = Traducción
lookup-tab-wikipedia = Wikipedia
lookup-title-dictionary = Buscar palabra
lookup-title-translate = Traducir texto
lookup-title-wikipedia = Buscar en Wikipedia
lookup-translate-already-in = Ya está en { $language }
lookup-translate-already-in-body = Está en el idioma al que traduces. Elige otro idioma.
lookup-translate-auto = Auto
lookup-translate-auto-detected = Auto ({ $language })
lookup-translate-detect-auto = Detectar automáticamente
lookup-translate-fallback-from = { $service } · DeepL no traduce desde { $language }
lookup-translate-fallback-into = { $service } · DeepL no traduce a { $language }
lookup-translate-fallback-no-key = { $service } · Sin clave DeepL
lookup-translate-into-which = ¿A qué idioma traducir?
lookup-translate-unasked = Edita las palabras de arriba para traducirlas.
lookup-translate-waiting = Traduciendo…
lookup-wiki-empty-article = Este artículo no tiene texto para mostrar.
lookup-wiki-no-article-edit = Edita las palabras de arriba o elige otro idioma.
lookup-wiki-no-exact = Sin coincidencia exacta · { $count }
lookup-wiki-opening = Abriendo «{ $title }»…
lookup-wiki-other-matches = Otras coincidencias
lookup-wiki-redirected = Redirigido desde «{ $from }»
lookup-wiki-result-count =
    { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }
lookup-wiki-searching = Buscando en Wikipedia ({ $language })…
lookup-wiki-unasked = Edita las palabras de arriba para buscarlas.
lookup-word-placeholder = Palabra
online-err-busy = Demasiadas peticiones desde esta red. Espera un minuto y reintenta.
online-err-choose-another-language = Elige otro idioma.
online-err-connecting = Reintenta en un momento.
online-err-no-article = Puede haberse movido o borrado.
online-err-no-connection = Comprueba que haya una red guardada y reintenta.
online-err-query-too-long = Busca pocas palabras cada vez.
online-err-quota = Has alcanzado tu límite mensual de caracteres. Cambia a Google en Ajustes o reintenta más tarde.
online-err-refused = Respondió «{ $code }». Reintenta más tarde.
online-err-status = Respondió con el error { $code }. Reintenta más tarde.
online-err-text-too-long = Selecciona hasta 4.000 caracteres cada vez.
online-err-timeout = La conexión puede ir lenta.
online-err-title-busy = { $service } está ocupado
online-err-title-connecting = El Wi-Fi aún se está conectando
online-err-title-language = { $service } no tiene este idioma
online-err-title-no-article = Artículo no encontrado
online-err-title-no-connection = Sin conexión Wi-Fi
online-err-title-problem = { $service } tuvo un problema
online-err-title-query-too-long = Demasiado largo para buscar
online-err-title-quota = Cuota de { $service } superada
online-err-title-same-language = Ambos idiomas son iguales
online-err-title-text-too-long = Demasiado largo para traducir
online-err-title-timeout = { $service } tardó mucho en responder
online-err-title-tls = Error de conexión segura
online-err-title-unauthorized = { $service } rechazó la clave API
online-err-title-unreachable = Sin acceso a { $service }
online-err-title-wifi-off = Wi-Fi apagado
online-err-tls = Revisa la fecha y hora del { $device } y reintenta.
online-err-too-large = La respuesta es demasiado grande para mostrarla.
online-err-unauthorized = Revisa tu clave DeepL en Ajustes → Diccionarios y traducción → Traducción, o pégala en Transferencia Wi-Fi.
online-err-unreachable = Esta red puede no tener acceso a internet.
online-err-unreadable = No se pudo leer la respuesta.
online-err-wifi-off = Enciéndelo en el panel superior o en ajustes del { $device } y reintenta.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Bienvenido
setup-page-library = Biblioteca
setup-page-turning = Paso de página
setup-page-layout = Tu página
setup-page-koreader = Desde KOReader
setup-page-ready = Listo
setup-skip = Omitir
setup-back = Atrás
setup-next = Siguiente
setup-finish = Empezar a leer
setup-skip-setup = Omitir configuración
setup-start = Empezar
setup-add-folder = Añadir otra carpeta…
setup-welcome-subtitle = Unos pocos ajustes antes de empezar. Podrás cambiarlos luego en Ajustes.
setup-library-intro = Verso muestra libros EPUB, PDF, FB2, cómic, Markdown y texto de las carpetas activas aquí y sus subcarpetas.
setup-turning-hint-portrait = Toca la página de arriba para probar. Deslizar a los lados también pasa página.
setup-turning-hint-landscape = Toca la página de la izquierda para probar. Deslizar a los lados también pasa página.
setup-zone-back = Atrás: página anterior.
setup-zone-next = Sig.: página siguiente.
setup-zone-menu = Menú: índice, notas, tamaño de texto y más.
setup-zone-bookmark = Marcador: marca la página o quita su marca.
setup-corner-note = Tócala de nuevo para quitar el marcador.
setup-gesture-menu = Toca el centro de una página para ver el menú.
setup-gesture-drawer = Desliza desde arriba para luz, Wi-Fi y Ajustes.
setup-gesture-lookup = Mantén pulsada una palabra para buscarla en el diccionario.
setup-gesture-bookmark = Toca la esquina superior derecha para marcar una página.
setup-updates-every = Cada { $hours } horas, solo si el Wi-Fi ya está encendido.
setup-ready-rerun = Repetir configuración: Ajustes → Ayuda.
setup-koreader-intro = Trae el progreso de lectura, resaltados, notas y marcadores desde KOReader para cada libro de tu biblioteca.
setup-waiting-library = Esperando análisis de biblioteca…
setup-page-count = { $current } de { $total }
transfer-stop-title = ¿Detener transferencia Wi-Fi?
transfer-stop-message = Aún se está recibiendo un archivo. Detenerla ahora lo cancelará.
transfer-keep-waiting = Seguir esperando
transfer-stop-button = Detener
transfer-restart-title = Reinicia Verso para aplicar cambios
transfer-restart-button = Reiniciar
transfer-exit-button = Salir
transfer-restart-message = Has cambiado datos de Verso por Wi-Fi. Verso los lee al iniciar; hasta entonces podría sobrescribirlos. Reinicia ahora para aplicarlos.
transfer-exit-message = Has cambiado datos de Verso por Wi-Fi. Sal y vuelve a abrirlo para aplicar cambios; hasta entonces podría sobrescribirlos. Salir no guarda.
transfer-later-toast = Verso podría sobrescribir tus cambios hasta que se reinicie.
transfer-restarting = Reiniciando…
transfer-stopping = Deteniendo…
transfer-start-again = Iniciar de nuevo
transfer-saved-networks = Verso usa las redes guardadas en ajustes del { $device }.
transfer-starting-title = Encendiendo Wi-Fi…
transfer-waiting-title = Esperando conexión Wi-Fi…
transfer-no-network-title = Wi-Fi sin conectar
transfer-no-network-note = Comprueba la red en ajustes del { $device } y reintenta.
transfer-stopped-title = Transferencia Wi-Fi detenida
transfer-stopped-idle-note = Se detiene tras 10 minutos sin actividad para ahorrar batería.
transfer-stopped-slept-note = Se detiene mientras el { $device } está en reposo.
transfer-failed-wifi-title = No se pudo encender el Wi-Fi
transfer-failed-wifi-note = Reintenta o enciende el Wi-Fi en ajustes del { $device }.
transfer-failed-port-title = El puerto 80 está en uso
transfer-failed-port-note = Otro programa del { $device } lo está usando.
transfer-failed-server-title = Error al iniciar transferencia Wi-Fi
transfer-failed-server-note = Reintenta. Tienes los detalles en verso.log.
transfer-open-prompt = En tu móvil u ordenador, abre
transfer-or-ip = o { $ip }
transfer-code-label = Código
transfer-code-note = Solo en la misma red Wi-Fi. El código QR ya lo incluye.
transfer-locked-label = Acceso bloqueado
transfer-locked-note = Demasiados códigos erróneos. Toca Hecho y abre de nuevo Transferencia Wi-Fi para generar otro.
transfer-no-code-label = Sin código necesario
transfer-no-code-note = Cualquiera en esta red Wi-Fi puede entrar. Vuelve a activarlo en Ajustes → Wi-Fi y transferencia.
transfer-received-label = Recibido
transfer-received-empty = Los libros y diccionarios que envíes saldrán aquí.
transfer-activity-receiving = recibiendo…
transfer-activity-deleted = Eliminado: { $name }
transfer-activity-dictionary = Diccionario: { $name }
transfer-setting-catalogs-saved = Catálogos guardados desde la web
transfer-setting-sync-saved = Datos de sincronización guardados
transfer-setting-translate = Traducción: { $provider }
calibre-title = Calibre
calibre-disconnect = Desconectar
calibre-slept-title = Sin conexión
calibre-slept-note = La conexión se interrumpe mientras el { $device } está en reposo.
calibre-searching-title = Buscando calibre…
calibre-start-note = En calibre, haz clic en «Conectar y compartir» y luego en «Iniciar conexión con dispositivo inalámbrico».
calibre-connecting-title = Conectando con { $host }…
calibre-connected-title = Conectado a «{ $library }»
calibre-connected-note = En { $host }. Los libros que envíes desde calibre aparecerán en tu biblioteca.
calibre-not-found-title = No se encontró calibre
calibre-not-found-note = En calibre, haz clic en «Conectar y compartir» y luego en «Iniciar conexión con dispositivo inalámbrico». El ordenador debe estar en la misma red Wi-Fi. Si sigue sin aparecer, escribe la dirección de calibre en Ajustes → Biblioteca → Calibre.
calibre-failed-address-title = Dirección de calibre no válida
calibre-failed-address-note = Revísala en Ajustes → Biblioteca → Calibre. Debe tener un formato como 192.168.1.20:9090.
calibre-failed-connect-title = No se pudo conectar con { $host }
calibre-failed-connect-note = Comprueba que la conexión con dispositivos inalámbricos siga activa en calibre y vuelve a intentarlo.
calibre-failed-connect-typed-note = Revisa la dirección de calibre en Ajustes → Biblioteca → Calibre y comprueba que la conexión inalámbrica esté activa en calibre.
calibre-failed-library-title = No se pueden recibir libros
calibre-failed-lost-title = Se perdió la conexión
calibre-failed-lost-note = Calibre o la red Wi-Fi dejó de responder.
calibre-ended-title = Calibre se desconectó
calibre-ended-note = Calibre cerró la conexión.
calibre-wrong-password-title = Contraseña incorrecta
calibre-wrong-password-note = Calibre solicita una contraseña. Revísala en Ajustes → Biblioteca → Calibre.
calibre-busy-title = Calibre está ocupado
calibre-busy-note = Calibre está conectado a { $device }. Desconéctalo desde allí y vuelve a intentarlo.
calibre-busy-another = otro dispositivo
calibre-received-label = Recibidos
calibre-received-empty = Aquí aparecerán los libros que envíes desde calibre.
calibre-receiving = Recibiendo «{ $title }»
calibre-receiving-count = { $this } de { $total }
calibre-received =
    { $count ->
        [one] { $count } libro recibido
       *[other] { $count } libros recibidos
    }
calibre-deleted =
    { $count ->
        [one] { $count } libro eliminado
       *[other] { $count } libros eliminados
    }
calibre-not-received = no recibido
calibre-connect = Conectar con calibre
calibre-connect-note = Primero, en calibre, haz clic en «Conectar y compartir» y luego en «Iniciar conexión con dispositivo inalámbrico».
calibre-kw-connect = calibre, inalámbrico, enviar al dispositivo
calibre-address = Dirección de calibre
calibre-address-automatic = Automática
calibre-address-note = La opción automática busca calibre en tu red Wi-Fi. Si no lo encuentra, escribe la dirección que muestra calibre, por ejemplo, 192.168.1.20:9090.
calibre-kw-address = ip, host, puerto, servidor
calibre-address-invalid = Escribe una dirección como 192.168.1.20:9090.
calibre-address-is-catalog = Las direcciones de catálogos van en Biblioteca → Catálogos.
calibre-password = Contraseña
calibre-password-none = Ninguna
calibre-kw-password = contraseña
calibre-folder-default = En la primera carpeta de libros
calibre-folder-default-sub = En { $folder }
calibre-err-no-library-folder = Primero añade una carpeta de libros.
calibre-err-records-read = No se pudo leer la lista de libros enviados por calibre.
calibre-err-records-save = No se pudo guardar la lista de libros enviados por calibre: { $error }
calibre-err-file-name = No se pudo elegir un nombre de archivo: { $error }
calibre-err-make-folder = No se pudo crear la carpeta { $folder }.
calibre-err-folder = No se pueden enviar libros a { $folder }: { $error }.
calibre-err-restart-first = Primero reinicia Verso en el { $device }.
calibre-err-name-taken = Ya hay otro libro de calibre con este nombre en el { $device }.
calibre-err-format = Verso no puede leer este tipo de libro.
calibre-err-write = No se pudo escribir el libro: { $error }
calibre-err-save-book = No se pudo guardar el libro: { $error }
calibre-err-delete = No se pudo eliminar { $name }: { $error }
downloads-install = Instalar
downloads-remove = Eliminar
downloads-row-installed = Instalado · { $size }
downloads-row-available = Descarga de { $size }
downloads-row-from-file = Desde archivo en tu { $device } · { $size }
downloads-row-update-first = Descarga de { $size } · Actualiza Verso primero
downloads-checking = Buscando descargas…
downloads-note = Instalar o quitar fuentes o formas de palabras reinicia Verso. Tus libros, ajustes y lecturas se conservan.
downloads-empty-title = Aún sin descargas
downloads-empty-note = Aquí aparecerán fuentes y formas de palabras opcionales cuando haya disponibles.
downloads-update-first = Actualiza Verso primero
downloads-update-first-note = Las descargas son de la última versión, Verso { $version }. Actualiza en Ajustes → Actualizaciones y descargas.
module-remove-title = ¿Eliminar { $name }?
module-remove-message = Verso se reiniciará al Inicio para quitarlo. Sus { $size } de archivos se borrarán en la próxima actualización o descarga.
module-install-message = { $about }Descarga de { $download }, { $unpacked } instalado. Verso se reiniciará al Inicio para instalarlo.
module-install-from-file-message = { $about }Se instala desde el archivo de { $size } en tu { $device }, sin descarga. { $unpacked } instalado. Verso se reiniciará al Inicio.
module-fonts-reopen-note = Verso debe volver a maquetar los libros. Puede que tarden más en abrirse la primera vez.
module-blocked-remove = Inicia Verso normalmente para quitar descargas.
module-blocked-install = Inicia Verso normalmente para instalar descargas.
get-dicts-heading-books = En los idiomas de tus libros
get-dicts-heading-others = Otros idiomas
get-dicts-state-installed = Instalado
get-dicts-state-update = Actualización
get-dicts-state-waiting = Esperando
get-dicts-state-preparing = Preparando…
get-dicts-state-downloading = Descargando { $percent }%
get-dicts-state-unpacking = Desempaquetando…
get-dicts-state-installing = Instalando…
get-dicts-state-removing = Eliminando…
get-dicts-thesaurus = Sinónimos de { $language }
get-dicts-licence = Licencia: { $licence }.
get-dicts-source = Origen: { $url }
get-dicts-search-placeholder = Idioma o diccionario
get-dicts-needs-newer = Actualiza Verso
get-dicts-failed = Error
get-dicts-note-fetching = Obteniendo lista de diccionarios…
get-dicts-note-stale = Mostrando lista del { $date }. { $error }
get-dicts-note-checking = Buscando nuevos diccionarios…
get-dicts-note-ready = Los diccionarios se instalan en segundo plano y quedan listos al instante. Toca uno para ver detalles.
get-dicts-toast-removed = Eliminado { $name }
get-dicts-toast-ready = { $name } está listo
get-dicts-empty-search = Sin diccionarios coincidentes
get-dicts-empty = No hay diccionarios para mostrar
pack-sheet-installed = Instalado: { $unpacked }.
pack-sheet-removing = Eliminando sus { $unpacked }.
pack-sheet-large = Descarga grande: { $download }, y { $unpacked } instalado. Conecta antes el cargador.
pack-sheet-update = Actualización: { $download } de descarga, { $unpacked } instalado.
pack-sheet-available = Descarga de { $download }, { $unpacked } instalado.
pack-sheet-needs-newer = Requiere Verso { $version } o superior. Actualiza en Ajustes → Actualizaciones y descargas.
get-dicts-action-update = Actualizar
get-dicts-action-stop = Detener

## Weekdays & Reading Stats (#25)

weekday-short-1 = lun
weekday-short-2 = mar
weekday-short-3 = mié
weekday-short-4 = jue
weekday-short-5 = vie
weekday-short-6 = sáb
weekday-short-7 = dom
weekday-initial-1 = L
weekday-initial-2 = M
weekday-initial-3 = X
weekday-initial-4 = J
weekday-initial-5 = V
weekday-initial-6 = S
weekday-initial-7 = D
stats-books-count =
    { $count ->
        [one] { $count } libro
       *[other] { $count } libros
    }
stats-books-empty-all = Aún no has leído ningún libro.
stats-books-empty-finished = Aún no has terminado ningún libro.
stats-books-finished-count =
    { $count ->
        [one] { $count } terminado
       *[other] { $count } terminados
    }
stats-calendar-landscape-note = { $duration } · { $days }d
stats-calendar-tap-hint = Toca un día para ver sesiones
stats-cell-hours-min = { $hours }h{ $minutes }
stats-chart-daily = Lectura diaria
stats-chart-days-read = { $days } de lectura
stats-chart-days-read-goal = { $days } de lectura · meta { $goal }
stats-chart-monthly = Lectura mensual
stats-chart-weekly = Lectura semanal
stats-chart-yearly = Lectura anual
stats-chart-pages-goal = { $days } de lectura · meta { $goal } pág.
stats-compact-min = { $minutes }m
stats-compact-pages = { $pages }p
stats-daily-goal-heading = Meta diaria de lectura
stats-daily-goal-label = Meta diaria
stats-day-empty = Sin lectura registrada este día.
stats-day-summary = { $duration }, { $pages }, { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
        [one] { $count } día
       *[other] { $count } días
    }
stats-days-compact = { $days }d
stats-empty-note = Abre un libro y lee unas páginas. Aquí saldrán tu tiempo de lectura, rachas e historial.
stats-empty-title = Aún sin estadísticas
stats-filter-all = Todos
stats-filter-finished = Terminados
stats-finished-date = Terminado: { $date }
stats-finished-on = Terminado el { $date }
stats-first-read = Primera lectura: { $date }
stats-goal-kind-pages = Páginas
stats-goal-kind-time = Tiempo
stats-goal-left = quedan { $duration }
stats-goal-met = Meta cumplida
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } página
       *[other] { $formatted } páginas
    }
stats-goal-pages-left =
    { $count ->
        [one] queda { $formatted } página
       *[other] quedan { $formatted } páginas
    }
stats-goal-pages-pill =
    { $count ->
        [one] Meta: { $goal } pág.
       *[other] Meta: { $goal } págs.
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] Hoy: { $done } / { $goal } página
       *[other] Hoy: { $done } / { $goal } páginas
    }
stats-goal-pill = Meta: { $goal }
stats-goal-today-progress = Hoy: { $done } / { $goal }
stats-group-by-book = Agrupar por libro
stats-kpi-avg-day = Media / día leído
stats-kpi-books-finished = Libros acabados
stats-kpi-days-read = Días leídos
stats-kpi-pages-read = Páginas leídas
stats-kpi-reading-pace = Ritmo de lectura
stats-kpi-time-read = Tiempo
stats-legend-less = Menos
stats-legend-more = Más
stats-longest-label = Más larga
stats-month-finished =
    { $count ->
        [one] { $count } terminado
       *[other] { $count } terminados
    }
stats-no-sessions = Sin sesiones
stats-no-time-logged = Sin tiempo registrado
stats-pace-wpm = { $wpm } ppm
stats-pages =
    { $count ->
        [one] { $formatted } página
       *[other] { $formatted } páginas
    }
stats-period-month = { $month } de { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Sesiones de lectura ({ $count })
stats-removed-from-library = Eliminado de la biblioteca
stats-removed-tag = Eliminado
stats-reset = Restablecer
stats-reset-book = Restablecer
stats-reset-book-title = ¿Restablecer estadísticas?
stats-reset-book-message = Se eliminarán el tiempo de lectura, las páginas y las sesiones de { $title }. Se conservarán las fechas de finalización. Esta acción no se puede deshacer.
stats-reset-done = Estadísticas restablecidas
stats-reset-error = Error al restablecer estadísticas
stats-save-goal-error = No se pudo guardar la meta
stats-save-setting-error = No se pudo guardar el ajuste
stats-sessions-count =
    { $count ->
        [one] { $count } sesión
       *[other] { $count } sesiones
    }
stats-set-goal = Fijar meta
stats-short-hours = { $hours }h
stats-short-hours-min = { $hours }h { $minutes }m
stats-short-kpages = { $thousands }k
stats-span-all-time = Histórico
stats-span-month = Mes
stats-span-week = Semana
stats-span-year = Año
stats-status-finished = Terminado
stats-status-rereading = Releyendo
stats-streak-label = Racha
stats-tab-books = Libros
stats-tab-calendar = Calendario
stats-tab-overview = Resumen
stats-thousands-sep = .
stats-title = Estadísticas de lectura
stats-under-min-short = <1m
stats-untimed-finished = Marcado como terminado. No se registró tiempo en Verso (importado o terminado antes).
stats-untimed-finished-on = Marcado como terminado el { $date }. Sin tiempo registrado en Verso (importado o terminado antes).
stats-untitled = Sin título
stats-zero-mins = 0 min

## Wi-Fi Transfer Web App (#27)

web-book-added = Añadido «{ $title }».
web-book-added-as = Añadido «{ $title }» (guardado como { $filename }).
web-book-dnf = abandonado
web-book-dnf-progress = abandonado · { $percent }%
web-book-done = terminado
web-book-done-rereading = terminado · releyendo { $percent }%
web-book-download-title = Descargar { $name }
web-book-finished-title = Terminado el { $date }
web-book-invalid-header = { $name }: No es un archivo { $format } válido. Usa la pestaña Archivos para otros archivos.
web-book-new = nuevo
web-book-unsupported = { $name }: aquí solo se admiten libros EPUB, PDF, FB2, cómic (CBZ, CBT), Markdown y texto (TXT). Usa la pestaña Archivos para el resto.
web-book-word = libro
web-books-drop = Suelta libros aquí o
web-books-empty = Aún no hay libros en la biblioteca.
web-books-formats = Admite .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown y .txt.
web-books-group-loose = Libros sueltos
web-books-group-root-loose = { $root } (sueltos)
web-books-group-store-books = Libros de la tienda
web-books-readonly = Libros de solo lectura hasta que Verso se reinicie, pues cambiaste sus datos en Archivos. Toca Hecho en el { $device } y Reiniciar.
web-books-search-empty = Ningún libro coincide con «{ $query }».
web-cancel = Cancelar
web-catalog-add = Añadir catálogo
web-catalog-address = Dirección
web-catalog-confirm-delete = Esto elimina el catálogo de Verso. Los libros descargados siguen en la biblioteca.
web-catalog-delete-failed = No se pudo eliminar el catálogo.
web-catalog-edit = Editar { $name }
web-catalog-empty = Sin catálogos aún. Añade uno para descargar libros por Wi-Fi en este { $device }.
web-catalog-http-hint = Catálogo sin cifrar: tus datos pueden verse en la red.
web-catalog-name = Nombre
web-catalog-password = Contraseña
web-catalog-password-hint = La contraseña no vuelve a mostrarse: déjala vacía para conservarla. Página sin cifrar; úsala solo en una red de confianza.
web-catalog-password-placeholder = Guardada (dejar vacía para mantener)
web-catalog-preset = Preajuste
web-catalog-readonly = Catálogos de solo lectura hasta reiniciar Verso, pues cambiaste sus datos en Archivos. Toca Hecho en el { $device } y Reiniciar.
web-catalog-remove = Eliminar
web-catalog-save = Añadir catálogo
web-catalog-save-edited = Catálogo guardado.
web-catalog-save-failed = No se pudo guardar el catálogo.
web-catalog-saved = Añadido «{ $name }».
web-catalog-username = Usuario
web-choose-dest-first = Elige antes una carpeta de destino.
web-choose-files = Elegir archivos
web-close = Cerrar
web-confirm-delete-all-title = ¿Eliminar todo en «{ $name }»?
web-confirm-delete-book = Esto elimina el archivo del libro y tu progreso del { $device }.
web-confirm-delete-dict = Esto elimina el diccionario y su caché de índices de la carpeta de Verso.
web-confirm-delete-file = Esto elimina el archivo del { $device }.
web-confirm-delete-folder-fallback = Esto elimina la carpeta y todo su contenido.
web-confirm-delete-koreader = Se borrarán KOReader y todos sus ajustes, progreso y resaltados. No se puede deshacer.
web-confirm-delete-library = Es o contiene una carpeta de biblioteca: se borrarán todos sus libros y progreso. No se puede deshacer.
web-confirm-delete-link = Esto elimina el enlace del { $device } (el destino no se borra).
web-confirm-delete-shot = Esto elimina la captura del { $device }.
web-confirm-delete-title = ¿Eliminar «{ $name }»?
web-create = Crear
web-deepl-key-hint = Las claves gratuitas (hasta 500.000 caracteres/mes en deepl.com) acaban en :fx; las Pro se detectan solas. Los idiomas sin soporte usan Google Translate. Tu clave se guarda solo en este { $device } y no sale en informes. Página sin cifrar: pégala solo en una red de confianza.
web-deepl-key-label = Clave API de DeepL
web-deepl-key-placeholder = Pega tu clave API de DeepL (las gratuitas acaban en :fx)
web-deepl-key-removed = Clave API de DeepL eliminada.
web-deepl-key-saved = Clave guardada y cambiado a DeepL.
web-deepl-paste-first = Pega antes una clave API de DeepL.
web-deepl-remove = Eliminar clave
web-deepl-save = Guardar clave
web-deepl-saved-badge = ✓ Guardada
web-delete = Eliminar
web-delete-book-failed = No se pudo eliminar el libro.
web-delete-dict-failed = No se pudo eliminar el diccionario.
web-delete-everything = Eliminar todo
web-delete-failed = No se pudo eliminar.
web-delete-label = Eliminar { $name }
web-delete-shot-failed = No se pudo eliminar la captura.
web-deleted-item = Eliminado «{ $name }».
web-dict-fallback-name = diccionario
web-dict-incomplete = Faltan archivos del diccionario.
web-dict-installed = Instalado { $name }.
web-dict-start-failed = Error al iniciar subida de diccionario.
web-dict-unpacking = desempaquetando…
web-dict-unsupported-archive = { $name }: archivo comprimido no admitido. Descomprímelo antes o usa .zip, .tar.gz o .tar.bz2.
web-dict-unsupported-file = { $name }: envía un .zip, .tar.gz, .tar.bz2 o archivos StarDict sueltos. Usa Archivos para el resto.
web-dict-upload-cancelled = Subida de diccionario cancelada.
web-dict-upload-incomplete = La subida del diccionario no terminó. Reinténtalo.
web-dict-words =
    { $count ->
        [one] { $formatted } palabra
       *[other] { $formatted } palabras
    }
web-dicts-drop = Suelta aquí un paquete StarDict o archivos sueltos, o
web-dicts-empty = Aún no hay diccionarios instalados.
web-dicts-formats = Admite .zip, .tar.gz, .tar.bz2 o archivos .ifo/.idx/.dict/.syn sueltos.
web-dicts-installed =
    { $count ->
        [one] { $count } diccionario instalado
       *[other] { $count } diccionarios instalados
    }
web-dismiss = Cerrar
web-download = Descargar
web-download-all-zip = Descargar todo (.zip)
web-download-label = Descargar { $name }
web-enter-name = Introduce un nombre.
web-files-drop = Suelta archivos aquí o
web-files-files-count =
    { $count ->
        [one] { $count } archivo
       *[other] { $count } archivos
    }
web-files-folders-count =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetas
    }
web-files-locked = Solo lectura: Verso o el jailbreak necesitan que se mantenga tal como está. Para modificarlo, activa el modo de desarrollador: en el { $device }, toca cinco veces la línea de la versión en Ajustes → Actualizaciones y descargas.
web-files-locked-system = Solo lectura, incluso en modo de desarrollador: el sistema del { $device } necesita que se mantenga tal como está.
web-files-live-note = Verso aplica estos cambios al reiniciar: toca Hecho en el { $device } y Reiniciar. Mientras, Libros es de solo lectura.
web-restart-first = Reinicia Verso primero para aplicar cambios: toca Hecho en el { $device }.
web-files-protected = Puedes abrir esta carpeta y añadir archivos, pero no cambiarle el nombre, moverla ni eliminarla. Verso o el { $device } necesitan que siga donde está.
web-files-show-hidden = Mostrar archivos ocultos
web-files-shortcut-books = Libros
web-files-shortcut-fonts = Fuentes
web-files-shortcut-dictionaries = Diccionarios
web-files-shortcut-exports = Exportaciones
web-files-shortcut-screenshots = Capturas
web-files-shortcut-sleep = Imágenes de reposo
web-files-shortcut-reports = Informes
web-files-shortcut-everything = Todo
web-folder-create-failed = No se pudo crear la carpeta.
web-folder-created = Carpeta «{ $name }» creada.
web-folder-empty = Esta carpeta está vacía.
web-folder-holds = Esta carpeta contiene { $files } y { $folders } ({ $size }). Se borrará todo su contenido.
web-folder-holds-more = Esta carpeta contiene más de { $files } y { $folders } ({ $size }). Se borrará todo su contenido.
web-folder-name-placeholder = Nombre de carpeta
web-folder-open-failed = No se pudo abrir esa carpeta.
web-folder-readonly = Esta carpeta es de solo lectura.
web-footer-source = Código fuente (AGPLv3)
web-gone-body = Abre de nuevo Transferencia Wi-Fi en el { $device } y recarga esta página.
web-gone-title = La transferencia Wi-Fi se ha detenido
web-hl-all = Todos los resaltados
web-hl-all-error = No se pudieron cargar los resaltados.
web-hl-all-filter-empty = Ningún resaltado coincide con estos filtros.
web-hl-all-results =
    { $count ->
        [one] { $count } resultado
       *[other] { $count } resultados
    }
web-hl-all-search-label = Buscar en todos los resaltados
web-hl-all-search-placeholder = Buscar en todos los resaltados…
web-hl-books-count =
    { $count ->
        [one] { $count } libro con resaltados
       *[other] { $count } libros con resaltados
    }
web-hl-bookmarks-count =
    { $count ->
        [one] { $count } marcador
       *[other] { $count } marcadores
    }
web-hl-by-book = Por libro
web-hl-chip-bookmarks = Marcadores
web-hl-chip-notes = Notas
web-hl-color-blue = Azul
web-hl-color-green = Verde
web-hl-color-orange = Naranja
web-hl-color-pink = Rosa
web-hl-color-yellow = Amarillo
web-hl-count =
    { $count ->
        [one] { $count } resaltado
       *[other] { $count } resaltados
    }
web-hl-copy = Copiar
web-hl-copied = Copiado
web-hl-download-label = Descargar resaltados de { $name }
web-hl-download-title = Descargar resaltados en Markdown
web-hl-empty = Aún no hay resaltados.
web-hl-filter-label = Filtrar resaltados
web-hl-notes-count =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notas
    }
web-hl-preview-bookmark = Marcador
web-hl-preview-error = No se pudieron cargar los resaltados de este libro.
web-hl-preview-label = Vista previa de resaltados de { $name }
web-hl-preview-loading = Cargando resaltados…
web-hl-preview-note = Nota
web-hl-preview-search-empty = Ningún resaltado coincide con «{ $query }».
web-hl-preview-search-label = Buscar en los resaltados de este libro
web-hl-preview-search-placeholder = Buscar resaltados…
web-hl-preview-title = Vista previa de resaltados
web-hl-preview-untitled = Sin título
web-hl-preview-untitled-chapter = Capítulo sin título
web-hl-search-empty = Ningún libro resaltado coincide con «{ $query }».
web-hl-show-more = Mostrar más (restantes: { $count })
web-hl-style-highlight = Resaltar
web-hl-style-strikethrough = Tachar
web-hl-style-underline = Subrayar
web-hl-view-label = Vista de resaltados
web-kept-existing = Se conservó el archivo existente: { $name }.
web-loading = Cargando…
web-login-busy = Espera un momento y reintenta.
web-login-locked = Demasiados códigos erróneos. Acceso bloqueado: en el { $device }, toca Hecho y abre de nuevo Transferencia Wi-Fi.
web-login-new-code = Demasiados intentos. El { $device } muestra ahora un nuevo código.
web-login-wrong = Ese código no funciona. Revisa el código en el { $device }.
web-more-queued =
    { $count ->
       *[other] { $count } más en cola
    }
web-move = Mover
web-move-confirm-title = ¿Mover «{ $name }»?
web-move-dialog-title = Mover «{ $name }»
web-move-failed = No se pudo mover.
web-move-here = Mover aquí
web-move-label = Mover { $name }
web-needs-documents-move = El { $device } guarda sus libros en «documents»: si la mueves, el inicio del { $device } no los verá.
web-needs-documents-rename = El { $device } guarda sus libros en «documents»: si la renombras, el inicio del { $device } no los verá.
web-needs-koreader-move = KOReader necesita esta carpeta: si la mueves, KOReader no arrancará.
web-needs-koreader-rename = KOReader necesita esta carpeta: si la renombras, KOReader no arrancará.
web-needs-library-move = Es o contiene una carpeta de biblioteca de Verso: si la mueves, añade la nueva ruta en Ajustes → Biblioteca.
web-needs-library-rename = Es o contiene una carpeta de biblioteca de Verso: si la renombras, añade la nueva ruta en Ajustes → Biblioteca.
web-new-folder-btn = + Nueva carpeta
web-new-folder-label = Nombre de la nueva carpeta
web-new-name-label = Nuevo nombre
web-no-folders-here = Aquí no hay carpetas.
web-ok = Aceptar
web-provider-google = Google Translate
web-rename = Renombrar
web-rename-confirm-title = ¿Renombrar «{ $name }»?
web-rename-dialog-title = Renombrar «{ $name }»
web-rename-failed = No se pudo renombrar.
web-rename-label = Renombrar { $name }
web-replace = Reemplazar
web-replace-body = Ya existe un archivo con este nombre en esta carpeta.
web-replace-title = ¿Reemplazar «{ $name }»?
web-save = Guardar
web-save-to = Guardar en:
web-search-books-label = Buscar libros
web-search-books-placeholder = Buscar libros…
web-search-highlighted-label = Buscar libros resaltados
web-settings-catalogs = Catálogos
web-settings-sync = Sincronizar
web-settings-translation = Traducción
web-shot-close = Cerrar vista previa
web-shot-next = Captura siguiente
web-shot-prev = Captura anterior
web-shot-view = Ver { $name }
web-shot-viewer-label = Vista previa — usa flechas izquierda y derecha para navegar, Escape para cerrar
web-shots-count =
    { $count ->
        [one] { $count } captura
       *[other] { $count } capturas
    }
web-shots-empty = Aún sin capturas. En el { $device }, toca el icono Captura en el panel superior para capturar tras 3 segundos.
web-shots-newest = Más recientes
web-shots-oldest = Más antiguas
web-shots-sort-label = Ordenar capturas
web-signin-code-label = Código
web-signin-connect = Conectar
web-signin-prompt = Introduce el código mostrado en tu { $device }.
web-signin-warning = Esta página no está cifrada: usa Transferencia Wi-Fi solo en redes de confianza.
web-size-b = { $value } B
web-size-gb = { $value } GB
web-size-kb = { $value } KB
web-size-mb = { $value } MB
web-status-battery = { $percent }% de batería
web-status-battery-charging = { $percent }% de batería, cargando
web-status-free = { $size } libres
web-sync-address = Dirección del servidor
web-sync-address-needs-password = Vuelve a introducir la contraseña para el nuevo servidor.
web-sync-enter-password = Introduce antes la contraseña.
web-sync-http-hint = Servidor sin cifrar: tus datos y posiciones pueden verse en la red.
web-sync-koreader-hint = El servidor público de KOReader está elegido en el { $device }, así que esta dirección no se usa.
web-sync-crosspoint-hint = El servidor de CrossPoint Sync está elegido en el { $device }, así que esta dirección no se usa.
web-sync-readest-hint = Inicia sesión en Readest desde el { $device } en Ajustes → Lectura → Sincronización.
web-sync-readest-signed-in-hint = Has iniciado sesión en Readest. Para iniciar o cerrar sesión, ve a Ajustes → Lectura → Sincronización en el { $device }.
web-sync-login = Acceso de sincronización
web-sync-mode-off = Sincronización desactivada. Actívala y elige servidor en el { $device }: Ajustes → Lectura → Sincronizar progreso.
web-sync-mode-on = Activa o desactiva la sincr. y elige servidor en el { $device }: Ajustes → Lectura → Sincronizar progreso.
web-sync-password = Contraseña
web-sync-password-hint = Solo se guarda un resumen criptográfico en este { $device } y no vuelve a mostrarse: déjala vacía para mantenerla. Página sin cifrar; úsala solo en una red de confianza.
web-sync-password-placeholder = Guardada (dejar vacía para mantener)
web-sync-readonly = Ajustes de sincr. de solo lectura hasta reiniciar Verso, pues cambiaste datos en Archivos. Toca Hecho en el { $device } y Reiniciar.
web-sync-save-failed = No se pudieron guardar los ajustes de sincr.
sync-web-address-too-long = La dirección es demasiado larga.
sync-web-address-spaces = La dirección no puede tener espacios.
sync-web-address-scheme = Empieza la dirección con https:// o http://.
sync-web-address-needs-password = Vuelve a introducir la contraseña para el nuevo servidor.
sync-web-invalid-username = Usuario no válido.
sync-web-password-empty = Introduce una contraseña.
sync-web-password-too-long = La contraseña es demasiado larga.
web-sync-saved = Acceso guardado. Toca Probar conexión en el { $device } para verificarlo.
web-sync-username = Usuario
web-tab-books = Libros
web-tab-dictionaries = Diccionarios
web-tab-files = Archivos
web-tab-highlights = Resaltados
web-tab-screenshots = Capturas
web-tab-settings = Ajustes
web-translate-hint-deepl = DeepL ({ $tier }) activo para idiomas admitidos; el resto usa Google Translate.
web-translate-hint-deepl-no-key = DeepL seleccionado, pero sin clave API: se usa Google Translate hasta que pegues una abajo.
web-translate-hint-google = Google Translate activo. Funciona de serie sin clave API.
web-translate-readonly = Ajustes de traducción de solo lectura hasta reiniciar Verso, pues cambiaste datos en Archivos. Toca Hecho en el { $device } y Reiniciar.
web-translate-save-failed = No se pudieron guardar los ajustes de traducción.
web-translate-switched-deepl = Cambiado a DeepL.
web-translate-switched-google = Cambiado a Google Translate.
web-translation-provider = Proveedor de traducción
web-upload-cancelled = Cancelado { $name }.
web-upload-failed-status = Falló la subida ({ $status }).
web-upload-incomplete = { $name }: la subida no terminó. Reinténtalo.
web-uploaded-file = Subido { $name }.
web-uploading = Subiendo

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Texto
text-sheet-tab-format = Formato
text-sheet-font = Fuente
text-sheet-font-cap = FUENTE
text-sheet-size-cap = TAMAÑO
text-sheet-weight-cap = GROSOR
text-sheet-line-spacing-cap = INTERLINEADO
text-sheet-contrast-cap = CONTRASTE
text-sheet-word-spacing-cap = ESPACIO ENTRE PALABRAS
text-sheet-word-spacing = Espacio entre palabras
text-sheet-alignment-cap = ALINEACIÓN
text-sheet-paragraphs-cap = PÁRRAFOS
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Espaciado
text-sheet-paragraph-spacing-cap = ESPACIO ENTRE PÁRRAFOS
text-sheet-hyphenation = Guiones
text-sheet-book-styles = Estilos del libro
text-sheet-book-margins = Márgenes del libro
text-sheet-book-line-spacing = Interlínea del libro
text-sheet-align-book = Libro
text-sheet-align-left = Izquierda
text-sheet-align-justify = Justificado
text-sheet-para-book = Libro
text-sheet-para-indent = Sangría
text-sheet-para-spaced = Espaciado
text-sheet-para-both = Ambos
text-sheet-pt = { $value } pt
font-publisher = Fuente de la editorial
font-inter-default = Inter (por defecto)
font-loading = Cargando fuentes…
font-more = Más fuentes…
font-more-faces = { $faces } · descarga de { $size }
font-more-size = descarga de { $size }
reader-menu-contents = Índice
reader-menu-notes = Notas
reader-menu-view = Vista
reader-menu-layout = Diseño
layout-title = Diseño de página
layout-bar-top = Barra superior
layout-bar-bottom = Barra inferior
layout-margin-side = Lateral
layout-margin-top = Superior
layout-margin-bottom = Inferior
layout-progress-off = No
layout-progress-top = Arriba
layout-progress-bottom = Abajo
layout-margin-mm = { $value } mm
layout-picker-nothing = Nada
layout-bars-cap = BARRAS
layout-progress-line-cap = LÍNEA DE PROGRESO
layout-chapter-marks = Marcas de capítulo
layout-margins-cap = MÁRGENES
layout-margins-mm-cap = MÁRGENES (MM)
layout-reset = Restablecer
layout-two-pages = Dos páginas en horizontal
layout-text-to-footer = Extender texto hasta el pie
layout-tap-slot-hint = Toca un hueco para cambiar lo que muestra
reader-opening-book = Abriendo libro
reader-laying-out = Maquetando…
reader-book-fallback = Libro
reader-save-place-error = No se pudo guardar tu posición
reader-save-text-error = No se pudieron guardar los ajustes de texto
reader-open-picture-error = No se pudo abrir esta imagen
reader-no-panels-found = No hay viñetas en esta página
reader-select-text-error = No se pudo seleccionar el texto
reader-highlight-style-error = No se pudo recordar el estilo de resaltado
reader-save-dict-set-error = No se pudo guardar el conjunto de diccionarios para este libro
reader-save-wiki-lang-error = No se pudo guardar el idioma de Wikipedia
reader-save-translate-lang-error = No se pudo guardar el idioma de traducción
reader-save-translate-service-error = No se pudo guardar el servicio de traducción
reader-save-card-size-error = No se pudo guardar el tamaño de ficha
reader-save-lookup-text-size-error = No se pudo guardar el tamaño del texto
reader-back-previous = Volver adonde estabas
reader-back-page = Volver a p. { $page }
end-read-in = Leído en { $time }
end-read-in-days =
    Leído en { $time } durante { $days } { $days ->
        [one] día
       *[other] días
    }
end-undo = Deshacer
end-home = Inicio
end-next-book = Siguiente: { $title }
end-finished = Terminado
offer-lost = No se halló tu posición de KOReader. Abierto al inicio.
offer-another-device = Otro dispositivo
offer-card-title = { $device }: p. { $page } · { $percent }%
offer-ahead = Por delante de esta página
offer-behind = Por detrás de esta página
offer-ahead-at = { $age } · por delante
offer-behind-at = { $age } · por detrás
offer-go-there = Ir allí
offer-stay-here = Quedarse aquí
sync-pill-go-there = { $device }: p. { $page } · Ir allí
image-fit = Ajustar
bookmark-remove-title = ¿Quitar marcador y su nota?
bookmark-remove-several-message = Esta página tiene varios marcadores y uno tiene nota. Quitarlos también borra la nota.
bookmark-remove-one-message = Este marcador tiene una nota. Quitarlo también borra la nota.
bookmark-remove-action = Quitar
search-title = Buscar en el libro
search-placeholder = Palabra o frase
search-submit = Buscar
search-return = Volver
search-return-page = Volver a página { $page }
search-result-page = { $chapter } · página { $page }
search-results = Lista
search-show-bar = Mostrar barra
search-counter = { $current } de { $total }
search-prompt = Escribe una palabra o frase
search-error = No se pudo buscar en el libro: { $error }
search-searching = Buscando… { $percent }%
search-searching-matches =
    { $count ->
        [one] { $count } coincidencia
       *[other] { $count } coincidencias
    } hasta ahora · { $percent }%
search-no-matches = Sin coincidencias para «{ $query }»
search-matches =
    { $count ->
        [one] { $count } coincidencia
       *[other] { $count } coincidencias
    }
search-first-matches =
    { $count ->
        [one] Primera { $count } coincidencia
       *[other] Primeras { $count } coincidencias
    }
notes-title = Notas
notes-note-title = Nota
notes-bookmark-label = Marcador
notes-not-ready = Los resaltados aún no pueden guardarse. Reintenta luego.
notes-highlight-missing = Este resaltado ya no está aquí.
notes-filter-all = Todo
notes-filter-highlights = Resaltados
notes-filter-bookmarks = Marcadores
notes-import-button = Importar de KOReader
notes-export = Exportar
notes-exporting = Exportando…
notes-exported-to = Exportado a { $path }
notes-export-error = No se pudo exportar: { $error }
notes-jump-passage = Ir al pasaje
notes-jump-page = Ir a la página
notes-remove = Quitar
notes-add-note = Añadir nota
notes-edit-note = Editar nota
notes-delete-note = Borrar nota
notes-adjust = Ajustar
notes-retry-saving = Reintentar guardado
notes-koreader-path-placeholder = Ruta de metadatos de KOReader
notes-write-placeholder = Escribe una nota
notes-locating = Localizando…
notes-unresolved = Sin resolver
notes-row-note = Nota: { $note }
notes-blank-page = Página sin texto
notes-page-short = p. { $page }
notes-page-with-book = p. { $screen } (libro { $book })
notes-no-color-highlights = Sin resaltados en { $color }
notes-empty-highlights = Aún sin resaltados
notes-empty-bookmarks = Aún sin marcadores
notes-empty-all = Aún sin resaltados ni marcadores
notes-loading = Cargando notas…
notes-load-error = No se pudieron cargar los resaltados: { $error }
notes-saved = Guardado
notes-saved-after-retry = Guardado tras reintentar
notes-save-error = No se pudieron guardar resaltados y notas: { $error }
notes-bookmark-error = No se pudo marcar la página: { $error }
notes-limit-note = Una nota admite hasta { $limit } caracteres.
notes-import-validating = Leyendo y validando…
notes-import-error =
    No se pudo previsualizar la importación: { $error }

    Previsualiza de nuevo para seguir.
notes-import-path-changed = La ruta cambió. Previsualiza el nuevo archivo para ver su contenido.
notes-import-choose-file = Elige un archivo metadata.epub.lua y previsualiza la importación.
notes-import-confirm = Confirmar importación
notes-import-preview = Previsualizar importación
notes-import-text-changed = Cambió el diseño del texto. Previsualiza de nuevo.
notes-import-highlights-changed = Cambiaron los resaltados. Previsualiza de nuevo.
notes-import-summary =
    Nuevo: { $highlights ->
        [one] { $highlights } resaltado
       *[other] { $highlights } resaltados
    }, { $bookmarks ->
        [one] { $bookmarks } marcador
       *[other] { $bookmarks } marcadores
    } · ya importados: { $duplicates } · sin resolver: { $unresolved } · no admitidos: { $unsupported }
notes-import-unresolved-highlights = Los resaltados sin resolver se importan sin página.
notes-import-unresolved-bookmarks = Los marcadores sin resolver se omiten.
notes-import-one-way = Solo importa; no toca KOReader.
extend-previous = Anterior
extend-next = Siguiente
extend-done = Hecho
extend-save = Guardar
extend-cancel = Cancelar

## Home, Books, Library & Book Details (#31)

common-delete = Eliminar
book-author-unknown = Autor desconocido
book-details-author = Autor: { $author }
book-details-file = Archivo: { $path }
book-details-format = Formato: { $format }
book-details-language = Idioma: { $language }
book-details-metadata-error = Error de metadatos: { $error }
book-details-series = Serie: { $series }
book-details-status = Estado: { $status }
book-details-status-pinned = Estado: { $status } (fijado en Inicio)
book-details-status-removed = Estado: { $status } (quitado de Inicio)
book-details-title = Detalles
book-stats-days-read = Días leídos: { $days }
book-stats-first-read = Primera lectura: { $date }
book-stats-heading = Estadísticas de lectura
book-stats-pace = Ritmo: { $pace } palabras/min
book-stats-pages-read = Páginas leídas: { $pages }
book-stats-time-read = Tiempo leído: { $duration }
book-status-did-not-finish = Abandonado
book-status-finished = Terminado
book-status-new = Nuevo
book-status-rereading = releyendo { $percent }%
home-card-library = Biblioteca
home-card-stats = Estadísticas
home-card-stats-short = Estadísticas
home-choose-folders = Elegir carpetas
home-continue-reading = Seguir leyendo
home-crash-details = Detalles
home-crash-help = Cópialo con Transferencia Wi-Fi → Archivos → Informes (o por USB) y adjúntalo al reporte de fallo. Para más detalles, Ajustes → Ayuda → Crear informe de problemas.
home-crash-notice = Verso se cerró de forma inesperada. Se guardó un informe.
home-crash-saved-to = Se guardó un informe de problemas en:
home-crash-title = Verso se cerró de forma inesperada
home-finding-books = Buscando tus libros
home-finding-books-ellipsis = Buscando tus libros…
home-folder-missing = Verso no halla tu carpeta de biblioteca. Pudo renombrarse, moverse o borrarse.
home-no-books = Aún sin libros. Verso lee EPUB, PDF, FB2, cómic, Markdown y texto.
home-open-library-prompt = Abre un libro de la Biblioteca para empezar a leer
home-recent-heading = Libros recientes
home-send-books = Enviar libros por Wi-Fi
home-start-reading = Empezar a leer
home-stats-goal-met = Meta cumplida · { $amount }
home-stats-goal-met-short = Meta cumplida hoy
home-stats-goal-min = { $done } / { $goal } hoy
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } pág.
       *[other] { $done }/{ $goal } pág.
    }
home-stats-goal-pages-today =
    { $count ->
        [one] { $done } / { $goal } página hoy
       *[other] { $done } / { $goal } páginas hoy
    }
home-stats-none-week = Nada esta semana
home-stats-none-yet = Aún sin lecturas
home-stats-pages-week = Semana: { $amount }
home-stats-today = { $duration } hoy
home-stats-week = Semana: { $duration }
home-title = Inicio
home-update-action = Actualizar
home-update-available = Verso { $version } disponible
home-update-from-file = Verso { $version } desde archivo
library-action-delete = Eliminar
library-action-delete-dots = Eliminar…
library-action-details = Detalles
library-action-folder-details = Detalles
library-action-mark-all-finished = Marcar todo terminado
library-action-mark-all-unfinished = Marcar todo sin terminar
library-action-mark-dnf = Marcar abandonado
library-action-mark-finished = Marcar terminado
library-action-mark-unfinished = Marcar sin terminar
library-action-move = Mover
library-action-new-folder = Nueva carpeta…
library-action-open = Abrir
library-action-paste = Pegar
library-action-pin = Fijar en Inicio
library-action-remove-home = Quitar de Inicio
library-action-rename = Renombrar…
library-action-search-folder = Buscar en esta carpeta
library-action-search-group = Buscar en este grupo
library-action-select = Seleccionar
library-action-select-all = Todo
library-action-synopsis = Sinopsis
library-action-unpin = Desfijar de Inicio
library-add-books-hint = Añade libros y toca Refrescar.
library-clash-apply-all = Aplicar al resto
library-clash-book = «{ $name }» o sus datos de KOReader ya existen aquí.
library-clash-file = «{ $name }» ya existe aquí.
library-clash-folder = Ya existe una carpeta llamada «{ $name }» aquí.
library-clash-keep-both = Conservar ambos
library-clash-skip = Omitir
library-clash-title = Nombre ya en uso
library-count-items =
    { $count ->
        [one] 1 elemento
       *[other] { $count } elementos
    }
library-count-other-files =
    { $count ->
        [one] 1 otro archivo
       *[other] { $count } otros archivos
    }
library-count-results =
    { $count ->
        [one] 1 resultado
       *[other] { $count } resultados
    }
library-counting-folder = Contando contenido…
library-counting-selection = Contando selección…
library-create-button = Crear
library-delete-book-body = «{ $title }» y su progreso de lectura se eliminarán de este dispositivo.
library-delete-book-error = No se pudo eliminar el libro: { $error }
library-delete-book-title = ¿Eliminar libro?
library-delete-books-with-progress =
    { $count ->
        [one] 1 libro y su progreso de lectura
       *[other] { $count } libros y su progreso de lectura
    }
library-delete-folder-body = «{ $name }» y todo su contenido se eliminarán de este dispositivo: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] La carpeta vacía «{ $name }» se eliminará de este dispositivo.
        [1] «{ $name }» y su carpeta vacía se eliminarán de este dispositivo.
       *[other] «{ $name }» y sus { $count } carpetas vacías se eliminarán de este dispositivo.
    }
library-delete-folder-partial = { $error }. Eliminados antes de detenerse: { $books }.
library-delete-folder-title = ¿Eliminar carpeta?
library-delete-selection-body = { $items } se eliminarán de este dispositivo.
library-delete-selection-title = ¿Eliminar selección?
library-delete-selection-with-folders = La selección y todo en sus carpetas se eliminarán de este dispositivo: { $items }.
library-deleted-book-keep-sidecar = Eliminado «{ $name }», pero no se pudieron borrar sus datos KOReader
library-deleted-items = Eliminado: { $items }
library-deleted-items-sidecars = Eliminado: { $items } (conservados datos KOReader de { $books })
library-deleted-name = Eliminado «{ $name }»
library-deleted-partial-header = Eliminados: { $deleted } de { $total }:
library-deleted-sidecars-stayed = Eliminados, pero quedaron sus datos KOReader:
library-deleting = Eliminando…
library-deleting-items = Eliminando { $items }…
library-deletion-incomplete-title = Eliminación incompleta
library-empty = Vacío
library-empty-books = Aún sin libros
library-empty-folder = Esta carpeta está vacía
library-empty-genres = Sin géneros. Vienen de las etiquetas del libro: temas EPUB, calibre o Markdown.
library-empty-group = Este grupo está vacío
library-empty-series = Sin series. Vienen de los metadatos EPUB, FB2 y calibre.
library-finding-books = Buscando libros
library-finding-books-ellipsis = Buscando libros…
library-folder-books-including-subfolders = { $books }, incluidas subcarpetas
library-folder-created = Carpeta creada
library-folder-details-title = Detalles de carpeta
library-folder-name-placeholder = Nombre de carpeta
library-folder-path = Ruta de carpeta
library-folder-renamed = Carpeta renombrada
library-go-to-page = Ir a página
library-loading-states = Cargando estados de lectura…
library-mark-confirm-finished = Marcar terminado
library-mark-confirm-unfinished = Marcar sin terminar
library-mark-folder-finished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» y subcarpetas como terminado? Se conservan las posiciones.
       *[other] ¿Marcar { $count } libros en «{ $name }» y subcarpetas como terminados? Se conservan las posiciones.
    }
library-mark-folder-finished-title = ¿Marcar carpeta terminada?
library-mark-folder-finished-unknown-body = ¿Marcar los libros en «{ $name }» y subcarpetas como terminados? Se conservan las posiciones.
library-mark-folder-unfinished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» y subcarpetas como sin terminar? Volverá adonde lo dejaste.
       *[other] ¿Marcar { $count } libros en «{ $name }» y subcarpetas como sin terminar? Volverán adonde los dejaste.
    }
library-mark-folder-unfinished-title = ¿Marcar carpeta sin terminar?
library-mark-folder-unfinished-unknown-body = ¿Marcar los libros en «{ $name }» y subcarpetas como sin terminar? Volverán adonde los dejaste.
library-mark-group-finished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» como terminado? Se conservan las posiciones.
       *[other] ¿Marcar { $count } libros en «{ $name }» como terminados? Se conservan las posiciones.
    }
library-mark-group-finished-title = ¿Marcar todo terminado?
library-mark-group-finished-unknown-body = ¿Marcar los libros en «{ $name }» como terminados? Se conservan las posiciones.
library-mark-group-unfinished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» como sin terminar? Volverá adonde lo dejaste.
       *[other] ¿Marcar { $count } libros en «{ $name }» como sin terminar? Volverán adonde los dejaste.
    }
library-mark-group-unfinished-title = ¿Marcar todo sin terminar?
library-mark-group-unfinished-unknown-body = ¿Marcar los libros en «{ $name }» como sin terminar? Volverán adonde los dejaste.
library-marked-dnf = Marcado abandonado
library-marked-finished = Marcado terminado
library-marked-group-finished = Marcados como terminados en «{ $name }»: { $books }
library-marked-group-partial = Error al guardar estado: { $error }. Marcados: { $books }.
library-marked-group-unfinished = Marcados como sin terminar en «{ $name }»: { $books }
library-marked-unfinished = Marcado sin terminar
library-marking-progress = Marcando «{ $name }»…
library-missing-folders-line1 =
    { $count ->
        [1] Verso no halla la carpeta { $paths }. Pudo renombrarse, moverse o borrarse.
       *[other] Verso no halla las carpetas { $paths }. Pudieron renombrarse, moverse o borrarse.
    }
library-missing-folders-line2 =
    { $count ->
        [1] Elige de nuevo tus carpetas o toca Refrescar si ya volvió.
       *[other] Elige de nuevo tus carpetas o toca Refrescar si ya volvieron.
    }
library-move-cancelled =
    { $skipped ->
        [0] Movidos: { $moved } de { $total } · resto sin mover
       *[other] Movidos: { $moved } de { $total } · omitidos: { $skipped } · resto sin mover
    }
library-move-failed-header =
    { $skipped ->
        [0] Movidos antes de detenerse: { $moved } de { $total }.
       *[other] Movidos antes de detenerse: { $moved } de { $total } (omitidos: { $skipped }).
    }
library-move-incomplete-title = Movimiento incompleto
library-move-partial-toast = Movidos antes de detenerse: { $moved } de { $total }
library-moved-items =
    { $skipped ->
        [0] Movido: { $items }
       *[other] Movido: { $items } · omitidos: { $skipped }
    }
library-new-folder-title = Nueva carpeta
library-no-books-found-in = No se hallaron libros en { $paths }.
library-no-books-short = Sin libros
library-open-book-removed = El libro fue eliminado
library-open-state-unreadable = No se pudo leer la posición guardada. Reintenta luego.
library-page-of = Página { $page } de { $pages }
library-paste-choose-dest = Elige una carpeta de destino
library-paste-choose-other = Elige una carpeta distinta
library-paste-inside-moving = No se puede pegar dentro de una carpeta en movimiento
library-paste-or-cancel-first = Pega o cancela primero
library-pin-limit = Máximo { $max } libros fijados. Desfija uno antes.
library-pinned = Fijado en Inicio
library-removed-from-home = Quitado de Inicio
library-rename-button = Renombrar
library-rename-folder-title = Renombrar carpeta
library-row-dnf = Aband.
library-save-choices-error = Error al guardar orden y vista: { $error }
library-save-nav-error = Error al guardar navegación: { $error }
library-save-status-error = Error al guardar estado del libro: { $error }
library-scanning = Explorando…
library-scope-author = Este autor
library-scope-folder = Esta carpeta
library-scope-genre = Este género
library-scope-group = Este grupo
library-scope-series = Esta serie
library-search-empty-scope = Sin libros en este ámbito.
library-search-no-match = Sin coincidencias. Prueba otro título, autor o archivo.
library-search-placeholder = Título, autor, serie o género
library-search-title = Buscar
library-selection-changed = Cambió la selección; elige de nuevo
library-selection-count =
    { $count ->
        [one] 1 seleccionado
       *[other] { $count } seleccionados
    }
library-selection-moving = Moviendo { $items }
library-selection-word = seleccionados
library-starts-with = Empieza por { $start }
library-synopsis-empty = Este libro no tiene sinopsis
library-synopsis-empty-sheet = Este libro no tiene sinopsis.
library-synopsis-error = No se pudo leer la sinopsis: { $error }
library-synopsis-title = Sinopsis
library-title = Biblioteca
library-unpinned = Desfijado de Inicio
library-updated = Biblioteca actualizada
library-view-label = Vista
library-view-list = Lista
library-view-tiles = Mosaico
