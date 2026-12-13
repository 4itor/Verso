### Verso UI Localization (Español)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Español
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = Cancelar
action-done = Listo
action-ok = Aceptar
action-reset-default = Restablecer valores
action-save = Guardar
common-cancel = Cancelar
common-cancelling = Cancelando…
common-close = Cerrar
common-details = Detalles
common-ok = Aceptar
common-try-again = Reintentar
switch-off = Desactivado
switch-on = Activado

## Shared Formatting: Months & Dates

month-short-1 = ene
month-short-2 = feb
month-short-3 = mar
month-short-4 = abr
month-short-5 = may
month-short-6 = jun
month-short-7 = jul
month-short-8 = ago
month-short-9 = sep
month-short-10 = oct
month-short-11 = nov
month-short-12 = dic
month-long-1 = enero
month-long-2 = febrero
month-long-3 = marzo
month-long-4 = abril
month-long-5 = mayo
month-long-6 = junio
month-long-7 = julio
month-long-8 = agosto
month-long-9 = septiembre
month-long-10 = octubre
month-long-11 = noviembre
month-long-12 = diciembre
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = de enero
month-genitive-2 = de febrero
month-genitive-3 = de marzo
month-genitive-4 = de abril
month-genitive-5 = de mayo
month-genitive-6 = de junio
month-genitive-7 = de julio
month-genitive-8 = de agosto
month-genitive-9 = de septiembre
month-genitive-10 = de octubre
month-genitive-11 = de noviembre
month-genitive-12 = de diciembre
date-release = { $day } { $month } de { $year }
clock-date = { $day } { $month } de { $year }
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } AM
clock-pm = { $time } PM
clock-since-today = hoy a las { $time }
clock-since-yesterday = ayer a las { $time }
clock-since-month-day = el { $day } { $month }
clock-since-date = el { $day } { $month } de { $year }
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
library-standalones = Libros independientes
library-count-standalones =
    { $count ->
        [one] { $count } libro independiente
       *[other] { $count } libros independientes
    }
library-language-unknown = Desconocido
library-language-detected = { $language } (detectado)
library-language-detected-tagged = { $language } (detectado; etiquetado como { $tagged })
language-name-af = Afrikáans
language-name-ak = Akan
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
language-name-te = Télugu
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
bar-item-chapter-pages-left = Capítulo y páginas restantes
bar-item-book-title = Título del libro
bar-item-author = Autor
bar-item-pages-left = Páginas restantes del capítulo
bar-item-page-in-chapter = Página en el capítulo
bar-item-time-left-chapter = Tiempo restante del capítulo
bar-item-percent = Porcentaje
bar-item-page-total = Página / total
bar-item-book-page = Página del libro
bar-item-time-left-book = Tiempo restante del libro
bar-item-clock-24 = Reloj (24 h)
bar-item-clock-12 = Reloj (12 h)
bar-item-battery = Batería
battery-level = { $percent }%
battery-level-charging = { $percent }% · Cargando
reader-bar-pages-left =
    { $count ->
        [one] Queda { $count } página
       *[other] Quedan { $count } páginas
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
        [one] { $count } pág. rest.
       *[other] { $count } págs. rest.
    }
reader-bar-time-left-chapter = { $time } restantes en el capítulo
reader-bar-time-left-book = { $time } restantes en el libro
annotation-style-highlight = Resaltado
annotation-style-underline = Subrayado
annotation-style-strikethrough = Tachado
color-yellow = Amarillo
color-orange = Naranja
color-blue = Azul
color-pink = Rosa
color-green = Verde
auto-rotate-off = Desactivado
auto-rotate-portrait = Vertical
auto-rotate-landscape = Horizontal
auto-rotate-all = Todas

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = El Wi-Fi está desactivado. Actívalo para comprobar.
update-err-not-connected = El Wi-Fi aún no se ha conectado a ninguna red.
update-err-no-connection = No se pudo conectar al Wi-Fi. Comprueba que haya una red guardada al alcance.
update-err-timeout = El servidor de actualizaciones tardó demasiado en responder.
update-err-unreachable = No se pudo acceder al servidor de actualizaciones. ¿Hay conexión a internet?
update-err-tls = No se pudo establecer una conexión segura. Comprueba la fecha y la hora del { $device }.
update-err-not-found = No se encontró ninguna versión en el servidor de actualizaciones.
update-err-http-status = El servidor de actualizaciones tuvo un problema (error { $code }).
update-err-too-large = El servidor de actualizaciones envió un archivo demasiado grande.
update-err-insecure = La dirección de actualización no es segura (HTTPS).
update-err-fetch-other = No se pudo descargar la información de la versión.
update-err-no-keys = Esta compilación no tiene claves de lanzamiento; no puede comprobar actualizaciones.
update-err-needs-newer = Esta versión requiere un Verso más reciente. Instálala manualmente.
update-err-manifest = La información de la versión está dañada.
update-err-unsigned = La versión no está firmada por Verso y se ha ignorado.
update-err-stale = El servidor ofreció una versión anterior y se ha ignorado.
update-err-unread = No se pudieron leer los registros de actualización. Inténtalo en un minuto.
update-err-unknown = Falló la última comprobación.
update-status-checking = Comprobando…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = Intento { $tried }: { $error }
update-status-error-checked = { $error } Última comprobación { $checked }.
update-status-error-tried-checked = Intento { $tried }: { $error } Última comprobación { $checked }.
update-status-available = Verso { $version } está disponible ({ $size }).
update-status-available-checked = Verso { $version } está disponible ({ $size }). Comprobado { $checked }.
update-status-available-skipped = Verso { $version } está disponible ({ $size }). Omitida.
update-status-available-skipped-checked = Verso { $version } está disponible ({ $size }). Omitida. Comprobado { $checked }.
update-status-from-file = Verso { $version } está listo para instalarse desde un archivo en tu { $device }.
update-status-from-file-blocked = Verso { $version } está en tu { $device }, pero necesita más archivos para poder instalarse.
update-status-up-to-date = Actualizado. Comprobado { $checked }.
update-status-never-checked = Aún no se ha comprobado.
update-dl-title-wifi-off = Wi-Fi desactivado
update-dl-title-not-connected = Wi-Fi sin conexión
update-dl-title-no-connection = No se pudo conectar al Wi-Fi
update-dl-title-tls = Error de conexión segura
update-dl-title-server = No se pudo acceder al servidor
update-dl-title-verification = Error al verificar la actualización
update-dl-title-refused = No se puede instalar esta actualización
update-dl-title-unread = No se pudieron leer los registros
update-dl-title-low-battery = Batería baja
update-dl-title-no-space = Espacio insuficiente
update-dl-title-up-to-date = Ya está actualizado
update-dl-title-newer = Hay una versión más reciente
update-dl-title-update-first = Actualiza Verso primero
update-dl-title-already-installed = Ya instalado
update-dl-title-unavailable = No disponible
update-dl-title-already-removed = Ya eliminado
update-dl-title-stopped = Descarga detenida
update-dl-title-save = No se pudo guardar la actualización
update-dl-title-cancelled = Actualización cancelada
update-dl-err-wifi-off = Activa el Wi-Fi en Ajustes → Wi-Fi y transferencia y reinténtalo.
update-dl-err-not-connected = El Wi-Fi está activo, pero aún no se ha unido a una red. Reinténtalo en un momento.
update-dl-err-manifest = La información estaba dañada; no se descargó nada. Inténtalo más tarde.
update-dl-err-unsigned = No está firmada por Verso; no se descargó nada.
update-dl-err-low-battery = Batería al { $percent }%. Cárgala al { $min } % o conecta un cargador.
update-dl-err-no-space = Faltan { $size } en el { $device }. Borra algún libro y reinténtalo.
update-dl-err-disk-full = Almacenamiento del { $device } lleno. Borra algún libro y reinténtalo.
update-dl-err-up-to-date = Verso ya está actualizado.
update-dl-err-release-changed = Mientras tanto salió Verso { $version }. Actualiza de nuevo para obtenerla.
update-dl-err-module-update-first = Requiere una versión más reciente de Verso. Actualiza y reinténtalo.
update-dl-err-module-installed = Esta descarga ya está instalada.
update-dl-err-module-unknown = Esta descarga ya no está disponible.
update-dl-err-not-installed = Esta descarga no está instalada.
update-dl-err-network = Se interrumpió la descarga. Reinténtalo para continuar.
update-dl-err-damaged = La descarga estaba dañada; no se cambió nada. Inténtalo más tarde.
update-dl-err-storage = No se pudo guardar en el almacenamiento del { $device }.
update-dl-err-cancelled = Actualización cancelada.
update-dl-title-part-damaged = Un archivo copiado está dañado
update-dl-title-files-changed = Un archivo ha cambiado
update-dl-title-blocked = Faltan archivos
update-dl-err-part-damaged = { $file } está dañado; no se cambió nada. Cópialo de nuevo.
update-dl-err-files-changed = El archivo cambió o se eliminó. Cópialo de nuevo a tu { $device }.
update-dl-err-blocked = Copia primero { $files } junto a la actualización.
dict-dl-err-not-found = No se encontró la lista de diccionarios en el servidor.
dict-dl-err-http-status = Error { $code } en el servidor de diccionarios.
dict-dl-err-unreachable = No se pudo contactar con el servidor. ¿Hay conexión a internet?
dict-dl-err-catalog-newer = La lista requiere un Verso más reciente.
dict-dl-err-catalog-damaged = La lista de diccionarios está dañada.
dict-dl-err-catalog-unsigned = La lista no está firmada por Verso y se ha ignorado.
dict-dl-err-stale = El servidor envió una lista antigua y se ha ignorado.
dict-dl-err-not-offered = Este diccionario ya no está disponible.
dict-dl-err-update-verso = Requiere Verso { $version } o superior.
dict-dl-err-low-battery = Batería al { $percent }%. Cárgala al { $min } % o conecta un cargador.
dict-dl-err-no-space = Hacen falta { $needed } libres y hay { $free }. Borra libros o diccionarios.
dict-dl-err-disk-full = Almacenamiento lleno. Libera espacio y reinténtalo.
dict-dl-err-download = Descarga detenida. Reinténtalo para continuar.
dict-dl-err-damaged = Descarga dañada; no se instaló nada. Inténtalo de nuevo.
dict-dl-err-storage = No se pudo guardar el diccionario: { $error }
dict-dl-err-not-installed = Este diccionario no está instalado.
dict-dl-err-cancelled = Cancelado.
sync-err-unauthorized = Usuario o contraseña incorrectos
sync-err-forbidden = El servidor denegó el acceso
sync-err-too-many-requests = El servidor está ocupado
sync-err-status = El servidor respondió { $code }
sync-err-network = Error de red: { $error }
sync-err-unreadable = No se pudo leer la respuesta del servidor
sync-err-conflict = Otro dispositivo tiene una posición más reciente
sync-err-not-kept = El servidor no guardó la posición; revisa dirección y usuario
sync-err-off = Sincronización de progreso desactivada
sync-err-no-login = Falta configurar el acceso al servidor
sync-err-storage = No se pudo leer el estado de sincronización
sync-addr-spaces = La dirección no puede llevar espacios
sync-addr-scheme = Empieza la dirección con https:// o http://
translate-key-too-long = La clave API es demasiado larga.
translate-key-invalid = No parece una clave API de DeepL válida.
net-err-wifi-off = No se pudo desactivar el Wi-Fi
net-err-wifi-on = No se pudo activar el Wi-Fi
net-err-bluetooth-switch = No se pudo cambiar el Bluetooth
net-err-bluetooth-on = No se pudo activar el Bluetooth
net-err-bluetooth-off = No se pudo desactivar el Bluetooth
net-err-wifi-ssh = No se pudo cambiar el Wi-Fi ni SSH
net-err-ssh-stop-wifi-on = No se pudo detener SSH. El Wi-Fi sigue activo.
net-err-ssh-start = No se pudo iniciar SSH
net-err-ssh-stop = No se pudo detener SSH
ssh-not-installed = No instalado (falta { $path })
ssh-no-keys = Sin claves SSH: añade una en { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = ¿Salir de Verso?
exit-button = Salir
exit-message = Volverás al inicio del { $device }.
exit-ssh-title = SSH sigue activo
exit-ssh-message = SSH seguirá corriendo al cerrar Verso. Detenlo para cerrar conexiones o sal y déjalo activo.
exit-ssh-stopping = Deteniendo SSH…
exit-stop-and-exit = Detener y salir
exit-stop-ssh-failed = No se pudo detener SSH. Reinténtalo o elige Salir.
exit-dictionary-busy = Aún se están guardando los ajustes de diccionarios. Reinténtalo en un momento.
usb-title = USB conectado
usb-message =
    { $device ->
        [Kindle] Verso mantiene tus libros disponibles al cargar. Sal para transferir desde el PC.
       *[other] Verso mantiene tus libros disponibles al cargar. Sal a { $device } para conectar al PC y transferir.
    }
usb-exit-button =
    { $device ->
        [Kindle] Salir para conectar al PC
       *[other] Salir a { $device }
    }
usb-keep-reading = Seguir leyendo
sleep-refused-downloading = No se puede suspender mientras se descarga una actualización
sleep-refused-kept-awake = No se puede suspender con «Mantener encendido» activo
sleep-refused-failed = No se pudo suspender el { $device }
report-saved = Informe guardado: { $name }
report-failed = No se pudo crear el informe
report-sheet-title = Informe de problemas guardado
report-sheet-saved =
    Guardado en:
    { $path }

    Cópialo en Transferencia Wi-Fi → Archivos → Informes (o por USB) y adjúntalo al reporte. Sin nombres de libros.
screenshot-countdown =
    { $count ->
        [one] Captura en { $count } s — toca para cancelar
       *[other] Captura en { $count } s — toca para cancelar
    }
screenshot-still-saving = Guardando la captura anterior…
screenshot-save-failed = No se pudo guardar la captura
screenshot-saved = Captura guardada: { $name }
screenshot-no-space = Sin espacio para la captura
screenshot-frozen = No se puede guardar mientras Verso se reinicia
toast-save-auto-rotate-failed = No se pudo guardar la rotación automática
toast-save-auto-brightness-failed = No se pudo guardar el brillo automático
toast-save-dark-mode-failed = No se pudo guardar el modo oscuro
toast-save-page-animation-failed = No se pudo guardar la animación de página
toast-save-page-buttons-failed = No se pudieron guardar los botones de página
toast-save-orientation-failed = No se pudo guardar la orientación
toast-creating-report = Creando informe…
toast-sync-setup-first = Configura primero la sincronización en Ajustes
toast-syncing = Sincronizando…
toast-synced = Sincronizado
untested-title = Sin probar en este { $device }
untested-message = Verso no se ha probado en { $model }. Si ves fallos: Ajustes → Ayuda → Crear informe de problemas.
developer-title = Desarrollador
developer-keep-awake = Mantener encendido
developer-keep-awake-note = Sin suspensión automática hasta reiniciar el { $device }. Botón de encendido y funda inactivos mientras tanto.
developer-keep-awake-error = No se pudo cambiar «Mantener encendido»

## Top Drawer & Rotation

tile-dark-mode = Modo oscuro
tile-orientation = Orientación
tile-refresh = Refrescar
tile-transfer = Transferencia Wi-Fi
tile-transfer-short = Transferir
tile-settings = Ajustes
tile-sleep = Suspender
tile-exit = Salir
tile-report = Informe
tile-page-animation = Animación de página
tile-swap-page-buttons = Invertir botones de página
tile-sync = Sincronizar progreso
tile-screenshot = Captura
tile-about = Acerca de
drawer-turning-on = Activando…
drawer-turning-off = Desactivando…
drawer-auto = Automático
drawer-on = Activado
drawer-off = Desactivado
drawer-checking = Comprobando…
drawer-unknown = Desconocido
drawer-starting = Iniciando…
drawer-stopping = Deteniendo…
drawer-unavailable = No disponible
drawer-locked = Bloqueado
drawer-clear-screen = Limpiar pantalla
drawer-web-app = Aplicación web
drawer-books-files = Libros y archivos
drawer-all-options = Todas las opciones
drawer-now = Ahora
drawer-to-device = Ir a { $device }
drawer-problem-report = Informe de problemas
drawer-ram-cpu = RAM y CPU
drawer-tile-animation = Animación
drawer-tile-swap-keys = Invertir teclas
drawer-tile-sync = Sincronizar
drawer-in-seconds = En { $seconds } s
drawer-wifi-off = Wi-Fi desactivado
drawer-waiting-wifi = Esperando al Wi-Fi…
drawer-light = Luz
drawer-auto-brightness = Automático
drawer-warmth = Calidez
drawer-rotation = Rotación
drawer-problems = Problemas
orientation-portrait = Vertical
orientation-landscape = Horizontal
orientation-flipped = Invertida
orientation-upside-down = Boca abajo
orientation-left = Izquierda
orientation-landscape-left = Horizontal izquierda
orientation-portrait-flipped = Vertical invertida
orientation-landscape-flipped = Horizontal invertida
rotation-tap-top = Toca el borde que debe quedar arriba.
rotation-auto-rotate = Rotación automática
keyboard-search = Buscar
pager-counter = { $current } de { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = No se pudo maquetar este texto: { $error }
contents-title = Índice
contents-leave-notes-out = Excluir notas del progreso
contents-loading = Cargando índice…
contents-empty = Este libro no tiene índice
contents-count-in = Incluir en el progreso
contents-leave-out = Excluir del progreso
contents-page-position = pág. { $label }
footnote-title = Nota
footnote-title-numbered = Nota { $label }
footnote-go-to = Ir a la nota
footnote-empty = Esta nota está vacía.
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

folder-storage = Almacenamiento del { $device }
folder-add-action = Añadir esta carpeta
folder-use-instead = Usar esta carpeta en su lugar
folder-overridden = Las carpetas vienen fijadas por VERSO_BOOKS.
folder-library-add-note = Se incluirán los libros de esta carpeta y sus subcarpetas.
folder-library-narrow-note = Solo se mostrará esta carpeta en lugar de { $outer }.
folder-library-already = Esta carpeta ya está en la biblioteca.
folder-added = Carpeta { $name } añadida
folder-library-uses = La biblioteca ahora usa { $name }
folder-save-library-error = No se pudieron guardar las carpetas
folder-picker-title = Añadir carpeta
folder-open-error = No se pudo abrir esta carpeta.
folder-up-to = Subir a { $folder }
folder-no-subfolders = Sin subcarpetas
folder-choice-no-books = Aún no hay libros en este { $device }. Admite EPUB, PDF, FB2, TXT, cómics y Markdown (no AZW3, KFX ni MOBI). Envía libros por Wi-Fi.
folder-choice-loose-cap = Hay 1.000+ libros sueltos en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelos a una carpeta por USB o Transferencia Wi-Fi.
folder-choice-loose =
    { $count ->
        [one] Hay { $count } libro suelto en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelo a una carpeta por USB o Transferencia Wi-Fi.
       *[other] Hay { $count } libros sueltos en la raíz del { $device }, fuera de carpetas, donde Verso no busca. Muévelos a una carpeta por USB o Transferencia Wi-Fi.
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
folder-choice-inside-chosen = Ya está dentro de { $folder }
folder-choice-keep-one = Mantén al menos una carpeta
dict-folder-verso-always = Carpeta de diccionarios de Verso (siempre incluida).
dict-folder-already = Ya está en carpetas de diccionarios como «{ $name }».
dict-folder-max = Máximo de { $max } carpetas. Elimina una primero.
dict-folder-search-note = Busca diccionarios StarDict aquí y en sus subcarpetas.
dict-folder-already-simple = Ya está en carpetas de diccionarios.
dict-folder-save-error = No se pudieron guardar las carpetas de diccionarios
dict-folders-title = Carpetas de diccionarios
dict-folders-add-koreader = Añadir carpeta de KOReader
dict-folders-rescan = Volver a explorar
dict-folders-downloads = Descargas
dict-folders-zero = Sin diccionarios
dict-folders-count =
    { $count ->
        [one] { $count } diccionario
       *[other] { $count } diccionarios
    }
dict-folders-not-installed = No instalados
dict-folders-not-found = No encontrada
dict-folders-unreadable = Lectura incompleta · { $count }
dict-folders-limit = Demasiados archivos · { $count }
dict-folders-always-included = Siempre incluida · { $status }
dict-folders-limit-detail = Se detuvo la exploración aquí; pueden faltar diccionarios.
dict-folders-verso-detail = Verso siempre busca aquí. Copia diccionarios StarDict en cualquier subcarpeta.
dict-folders-downloads-detail = Diccionarios de Obtener diccionarios. Borra allí los que no quieras.
dict-folders-list-heading = Diccionarios:
dict-folders-config-error = Error al leer ajustes de carpetas; solo se busca en Verso. Añadir una los reemplazará. { $error }
dict-folders-note = Busca aquí y en subcarpetas. Quitar una carpeta no borra archivos. Toca para ver detalles.
dict-folder-removed = Carpeta { $name } quitada
ko-import-title = Importar desde KOReader
ko-import-action = Importar
ko-import-read-failed = No se pudieron leer los datos de KOReader.
ko-import-failed = No se pudo importar desde KOReader.
ko-import-save-failed =
    { $imported }, pero falló al guardar: { $error }.

    Repite la importación para terminar.
ko-import-scanning = Leyendo datos de KOReader…
ko-import-scanning-progress = Leyendo datos de KOReader… { $done } de { $total }
ko-import-importing-progress = Importando progreso… { $done } de { $total }
ko-import-importing-highlights = Importando resaltados… { $done } de { $total }
ko-import-done-none = Nada importado desde KOReader
ko-import-done-progress =
    { $count ->
        [one] Progreso importado para { $count } libro
       *[other] Progreso importado para { $count } libros
    }
ko-import-done-highlights =
    { $count ->
        [one] Resaltados importados para { $count } libro
       *[other] Resaltados importados para { $count } libros
    }
ko-import-done-both =
    { $progress ->
        [one] Progreso importado para { $progress } libro y resaltados para { $highlights }
       *[other] Progreso importado para { $progress } libros y resaltados para { $highlights }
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
    } y { $highlights-total ->
        [one] resaltados de { $highlights-done } de { $highlights-total } libro
       *[other] resaltados de { $highlights-done } de { $highlights-total } libros
    }
ko-import-empty = Sin progreso ni resaltados de KOReader.
ko-import-empty-note = KOReader guarda progreso y resaltados en una carpeta .sdr junto al libro.
ko-import-found-progress =
    { $count ->
        [one] Progreso encontrado para { $count } libro:
       *[other] Progreso encontrado para { $count } libros:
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
        [one] { "    " }{ $count } ya al día
       *[other] { "    " }{ $count } ya al día
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } abierto en el lector (omitido)
       *[other] { "    " }{ $count } abiertos en el lector (omitidos)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } marcado terminado
       *[other] { "    " }{ $count } marcados terminados
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } marcado abandonado
       *[other] { "    " }{ $count } marcados abandonados
    }
ko-import-finished-and-dnf = { "    " }{ $finished } terminados, { $dnf } abandonados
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
        [one] No se pudo leer { $count } libro: { $names }
       *[other] No se pudieron leer { $count } libros: { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] No se pudo leer { $count } libro: { $names } y { $more } más
       *[other] No se pudieron leer { $count } libros: { $names } y { $more } más
    }
ko-import-note-up-to-date = Nada que importar; ya está todo en Verso.
ko-import-note-one-way = Importación en un sentido; no altera archivos de KOReader.

## Updates, Rollback & What's New

update-blocked = Inicia Verso normalmente para instalar actualizaciones.
update-action = Actualizar
update-later = Más tarde
update-skip = Omitir esta versión
update-no-notes = Sin notas para esta versión.
update-meta-line = Descarga de { $size } · { $date }
update-meta-two-lines =
    Descarga de { $size }
    Publicado: { $date }
update-meta-file-line = Desde un archivo en tu { $device } · publicado el { $date }
update-meta-file-two-lines =
    Desde un archivo en tu { $device }
    Publicado el { $date }
update-file-parts = También instala: { $names }
update-file-blocked = Copia primero { $files } junto al zip, o elimina esa descarga en Descargas.
update-whats-new = Novedades
update-title = Actualización
downloads-title = Descargas
update-installing-module = Instalando { $name }
update-removing-module = Eliminando { $name }
update-waiting-check = Esperando a que termine la comprobación…
update-refused-title = No se pudo reiniciar
update-refused-body = No se pudo guardar tu lectura y Verso siguió abierto. Se instalará al reintentarlo.
update-preparing = Preparando…
update-downloading-progress = Descargando… { $done } de { $total }
update-checking-files = Comprobando archivos descargados…
update-updating = Actualizando…
update-restarting = Reiniciando…
update-restarts-soon = Verso se reiniciará en un momento.
update-to-version = Actualizar a { $version }
update-note-unchanged = Sin cambios: sigue instalada Verso { $version }.
update-note-kept = Libros, ajustes y posiciones se mantienen intactos.
update-note-restarts = Reinicia solo al descargar. Libros, ajustes y posiciones se mantienen.
go-back-title = ¿Volver a Verso { $version }?
go-back-confirm = Volver
go-back-message = Reiniciará con { $previous } y no ofrecerá { $current } de nuevo. Libros, ajustes y posiciones se mantienen.
go-back-going = Volviendo…
rollback-reason-exit = Error { $code } al iniciar.
rollback-reason-abort = Error interno al iniciar.
rollback-reason-signal = Cierre inesperado al iniciar (señal { $signal }).
rollback-reason-hang = No abrió en dos minutos.
rollback-reason-interrupted = Interrumpido dos veces al iniciar (por ejemplo, por un reinicio).
rollback-reason-install = No se pudieron colocar sus archivos.
rollback-reason-other = Motivo del lanzador: «{ $reason }».
rollback-new-version = la nueva versión
rollback-previous-version = la versión anterior
rollback-download-undone = Descarga revertida
rollback-module-requested = Cambio de descargas revertido. Sigue instalada { $version }.
rollback-module-failed = Falló el inicio tras cambiar descargas; revertido. Sigue instalada { $version }.
rollback-title-previous = Vuelta a la versión anterior
rollback-title-version = Vuelta a Verso { $version }
rollback-summary-requested = Verso volvió a { $version }.
rollback-summary-failed = { $from } no inició; Verso volvió a { $to }.
rollback-wont-offer-again = No se ofrecerá { $version } de nuevo.
whats-new-from = Desde Verso { $version }
whats-new-updated-title = Actualizado a Verso { $version }
whats-new-title = Novedades en Verso { $version }

## Settings: Top-Level, Pages & Shared

settings-title = Ajustes
settings-search-placeholder = Buscar ajustes
settings-no-match = Ningún ajuste coincide
settings-save-failed = No se pudo guardar { $what }
settings-summary-lookup = Traducir: { $translate }
settings-summary-help = Asistente, informes y Acerca de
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
settings-page-sleep-screen = Pantalla de suspensión
settings-page-sleep-options = Imágenes
settings-page-sleep-picture = Imagen de suspensión
settings-page-language = Idioma
settings-page-translate = Traducir
settings-page-library-folders = Carpetas de la biblioteca
settings-page-home = Inicio
settings-page-covers = Portadas
settings-page-progress-bars = Barras de progreso
settings-page-top-drawer = Panel superior
settings-page-keyboard-layouts = Distribuciones de teclado
settings-page-text = Texto
settings-page-page-layout = Diseño de página
settings-page-pages = Páginas
settings-page-tap-zones = Zonas táctiles
settings-page-highlights = Resaltados
settings-page-text-files = Archivos de texto
settings-page-interface = Interfaz
settings-page-interface-font = Fuente de la interfaz
settings-page-progress-sync = Sincronización de progreso
settings-page-sync-server = Servidor
settings-page-sync-options = Opciones de sincronización
settings-page-refresh = Refresco completo
settings-page-catalogs = Catálogos
settings-page-catalog-one = Catálogo
settings-page-catalog-folder = Guardar libros en
settings-page-catalog-preset = Preajuste del catálogo
settings-short-lookup = Diccionarios
settings-short-updates = Actualizaciones
settings-short-about = Acerca de
settings-short-keyboard-layouts = Teclados
settings-short-sync-options = Opciones de sincr.
settings-kw-display = pantalla, visualización, orientación
settings-kw-library = libros, ubicación, carpetas
settings-kw-lookup = consulta, definiciones, diccionarios, traducir
settings-kw-wifi = inalámbrico, red, transferencia
settings-kw-updates = versión, mejorar, actualizaciones
settings-kw-help = soporte, error, fallo, informe
settings-kw-dark-mode = noche, invertir, oscuro
settings-kw-sleep-screen = salvapantallas, fondo, portada, suspensión, reposo
settings-kw-sleep-options = salvapantallas, fondo, orden, ajustar, imágenes, aleatorio, seleccionada
settings-kw-sleep-picture = salvapantallas, fondo, imagen, foto, seleccionada, fija, única
settings-kw-language = idioma, español, inglés, ruso, interfaz
settings-kw-translate = deepl, google, traducir
settings-kw-top-drawer = mosaico, ajustes rápidos, panel
settings-kw-home = recientes, estadísticas, estadísticas de lectura, empezar a leer
settings-kw-covers = miniaturas, insignias, estirar, relación de aspecto, márgenes
settings-kw-progress-bars = lectura, porcentaje, puntos
settings-kw-keyboard-layouts = escritura, idioma, teclado, distribución
settings-kw-text = fuente, tipografía, tamaño, grosor, negrita, interlineado, espaciado entre palabras, contraste, alineación, justificar, párrafos, sangría, separación silábica, estilos del libro, css
settings-kw-page-layout = márgenes, barras, barra superior, barra inferior, encabezado, pie de página, línea de progreso, marcas de capítulo, barra de estado
settings-kw-pages = números de página, página del libro, editorial, páginas reales, numeración, notas al pie, notas finales, notas
settings-kw-tap-zones = tocar, pasar páginas, zurdo, mitades, marcador, rtl, árabe, hebreo, derecha a izquierda
settings-kw-highlights = subrayado, tachado, resaltados
settings-kw-text-files = txt, texto plano, léeme
settings-kw-interface = apariencia, idioma, interfaz
settings-kw-interface-font = tipografía, iu, menús, inter
settings-kw-progress-sync = sincronización, bookorbit, koreader, crosspoint, servidor, kosync, posición
settings-kw-sync-server = sincronización, bookorbit, koreader, crosspoint, kosync, dirección, usuario, contraseña, detalles, título, metadatos
settings-kw-sync-options = sincronización, abrir, despertar, intervalo, wi-fi, batería, coincidir
settings-kw-refresh = efecto fantasma, ghosting, parpadeo, refresco, tinta electrónica
settings-kw-catalogs = opds, calibre, descargar libros
settings-kw-catalog-one = catálogo opds
settings-kw-catalog-folder = descargas, carpeta de libros
settings-kw-catalog-preset = preajuste, calibre, kavita, komga
settings-kw-about = dispositivo, sistema, modelo, memoria, ram, almacenamiento, cpu, firmware, tiempo activo, monitor, versión
settings-what-auto-rotate = rotación automática
settings-what-auto-wifi = Wi-Fi automático
settings-what-corner-tap = toque en la esquina
settings-what-reading-mark = marca de lectura
settings-what-dark-mode = modo oscuro
settings-what-deepl-key = clave API de DeepL
settings-what-drawer-tiles = accesos del panel superior
settings-what-exit-confirm = confirmación al salir
settings-what-folder-previews = vistas previas de carpetas
settings-what-hanging = puntuación colgante
settings-what-highlight-colour = color de resaltado
settings-what-highlight-style = estilo de resaltado
settings-what-home = Inicio
settings-what-interface-font = fuente de la interfaz
settings-what-keyboard-layouts = distribuciones de teclado
settings-what-kindle-store = ajuste de la Tienda Kindle
settings-what-koreader = progreso de KOReader
settings-what-language = idioma
settings-what-notes-progress = excluir notas del progreso
settings-what-orientation = orientación
settings-what-page-animation = animación de paso de página
settings-what-page-buttons = botones de página
settings-what-double-tap = doble toque
settings-what-page-layout = diseño de página
settings-what-page-chars = caracteres por página
settings-what-page-numbers = números de página
settings-what-page-refresh = refresco de página
settings-what-screen-refresh = refresco de menús
settings-what-progress-bars = barras de progreso
settings-what-progress-sync = sincronización de progreso
settings-what-provider = proveedor de traducción
settings-what-rtl-turns = paso de página de derecha a izquierda
settings-what-series-numbers = números de serie
settings-what-format-tags = etiquetas de formato
settings-what-settings = ajustes
settings-what-skip-hidden = omitir secciones ocultas
settings-what-sleep-screen = pantalla de suspensión
settings-what-stretch-covers = estirar portadas
settings-what-sync-address = dirección de sincronización
settings-what-sync-options = opciones de sincronización
settings-what-sync-password = contraseña de sincronización
settings-what-sync-server = servidor de sincronización
settings-what-sync-username = usuario de sincronización
settings-what-tap-zones = zonas táctiles
settings-what-transfer-code = código de transferencia
settings-what-text = ajustes de texto
settings-what-text-files = archivos de texto
settings-what-prelayout = premaquetado en segundo plano
settings-what-text-shaping = modelado de texto
settings-what-font-hinting = hinting de fuentes
settings-what-update-checks = comprobación de actualizaciones

## Settings: About

about-note-off = Las lecturas se toman al abrir la página.
about-note-3s = Se actualiza cada 3 s (incluye el coste de leerlo).
about-interval-3s = 3 s
about-model = Modelo
about-firmware = Firmware
about-uptime = Tiempo activo
about-ram-pair = { $avail } / { $total } MB
about-ram-pair-est = { $avail } / { $total } MB (est.)
about-ram-free-total = RAM libre / total
about-verso-ram = RAM usada por Verso
about-storage-free-total = Almacenamiento libre / total
about-system-cpu = CPU del sistema
about-verso-cpu = CPU de Verso
about-load = Carga
about-mib = { $value } MB
about-uptime-under-min = <1 min
about-uptime-min = { $minutes } min
about-uptime-hours-min = { $hours } h { $minutes } min
about-uptime-days-hours = { $days } d { $hours } h
about-storage-gb = { $free } / { $total } GB
about-storage-mb = { $free } / { $total } MB
about-device = Dispositivo
about-resources = Recursos
about-auto-refresh = Refresco automático
about-refresh = Refrescar
about-refresh-search = Refrescar información del sistema
about-kw-device = modelo, firmware, versión, tiempo activo
about-kw-resources = memoria, ram, almacenamiento, cpu, carga
about-kw-interval = en vivo, intervalo, cada
about-kw-refresh = actualizar, releer

## Settings: Advanced

advanced-shaping-full = Completo
advanced-shaping-light = Ligero
advanced-shaping-full-note = HarfBuzz con ligaduras («fi», «Th») y árabe/hindi completos. El más lento al maquetar.
advanced-shaping-light-note = HarfBuzz con kerning sin ligaduras; 10–30 % más rápido. Árabe, hebreo y similares usan Completo. Predeterminado.
advanced-shaping-freetype-note = Modelado básico; unas 3 veces más rápido, sin ligaduras y con espaciado o guiones más simples.
advanced-summary-shaping = modelado de texto { $shaping }
advanced-summary-hanging = puntuación colgante
advanced-summary-confirm-exit = confirmación al salir
advanced-summary-kindle-store-kept = Tienda Kindle activa
advanced-summary-developer = modo desarrollador
advanced-shaping = Modelado de texto
advanced-hanging = Puntuación colgante
advanced-hanging-note = La puntuación al final de línea sobresale en el margen.
advanced-next-book = Ambos aplican desde el próximo libro que abras.
advanced-prelayout = Premaquetado en segundo plano
advanced-prelayout-auto = Automático
advanced-prelayout-charging = Solo al cargar
advanced-prelayout-note = Prepara libros en reposo para abrirlos más rápido.
advanced-kw-prelayout = batería, carga, preparar libros, caché, rendimiento
advanced-confirm-exit = Confirmar antes de salir
advanced-confirm-exit-note = Preguntar al cerrar Verso y si detener SSH si está activo.
advanced-kindle-store = Detener la Tienda Kindle
advanced-kindle-store-note = Libera ~10 MB con Verso abierto. Aplica al reiniciar Verso.
advanced-developer = Desarrollador
advanced-kw-shaping = ligaduras, escrituras, fuentes
advanced-kw-hanging = tipografía, margen
advanced-kw-confirm-exit = salir, cerrar, ssh
advanced-kw-kindle-store = memoria, ram, amazon, tienda, servicios
advanced-kw-developer = depurar, debug

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Menos parpadeos
dark-preset-fewer-flashes-note = Sin parpadeos en modo oscuro; se acumula efecto fantasma.
dark-preset-balanced = Equilibrado
dark-preset-balanced-note = Parpadea como en claro y solo en zonas cambiadas de imágenes. Predeterminado.
dark-preset-less-ghosting = Menos efecto fantasma
dark-preset-less-ghosting-note = Parpadea cada 12 páginas, al iniciar capítulo y en imágenes. Menos ghosting.
dark-preset-custom = Personalizado
dark-preset-custom-note = Ajustes a medida. Toca un preajuste para partir de él.
dark-use = Usar modo oscuro
dark-preset = Preajuste
dark-preset-search = Preajuste de modo oscuro
dark-full-refresh = Refresco completo
dark-refresh-as-light = Igual que en claro
dark-refresh-every-6 = Cada 6
dark-refresh-every-12 = Cada 12
dark-refresh-every-24 = Cada 24
dark-refresh-never = Nunca
dark-full-refresh-search = Refresco completo en modo oscuro
dark-chapter-flash = Parpadeo al iniciar capítulo
dark-chapter-flash-search = Parpadeo al iniciar capítulo en modo oscuro
dark-pictures = Imágenes y portadas
dark-pictures-no-flash = Sin parpadeo
dark-pictures-changed = Área modificada
dark-pictures-full = Parpadeo completo
dark-pictures-search = Imágenes y portadas en modo oscuro
dark-kw-use = noche
dark-kw-refresh = efecto fantasma, parpadeo
dark-kw-pictures = parpadeo, imágenes
display-auto-rotate-portrait = Rotación automática en vertical
display-auto-rotate-landscape = Rotación automática en horizontal
display-summary-no-refresh = sin refresco completo
display-summary-refresh-every-page = refresco completo cada página
display-summary-refresh-every-pages =
    { $count ->
        [one] refresco completo cada { $count } página
       *[other] refresco completo cada { $count } páginas
    }
display-summary-dark = modo oscuro
display-orientation = Orientación
display-auto-rotate-note = Vertical y Horizontal conservan su forma y solo giran boca abajo.
display-refresh-every-page = Cada página
display-full-refresh-note = Limpia el efecto fantasma. Capítulos e imágenes siempre parpadean.
refresh-pages = Páginas del libro
refresh-pages-search = Refresco completo de páginas del libro
refresh-screens = Menús y biblioteca
refresh-screens-search = Refresco completo de menús y biblioteca
refresh-screens-note = Cuenta cada pantalla abierta o cerrada y cada página de lista. Portadas ya parpadean.
refresh-every-screen = Cada pantalla
refresh-every-3 = Cada 3
refresh-summary-screens =
    { $count ->
        [one] menús cada pantalla
       *[other] menús cada { $count } pantallas
    }
display-page-animation = Animación de paso de página
display-page-animation-note = Un barrido al pasar de página.
display-hinting = Hinting propio de la fuente
display-hinting-note = Dibuja las letras usando el hinting integrado por su diseñador en la fuente.
display-kw-hinting = nítido, píxeles, cuadrícula, glifos, hinting
display-kw-orientation = rotar, girar, horizontal, vertical
display-kw-auto-rotate = sensor, orientación, vertical, horizontal, bloquear
display-kw-flash = efecto fantasma, parpadeo
display-kw-animation = animación, barrido, paso de página
interface-font-not-found = No se encontró { $font }; usando Inter
interface-page-sub = Fuente, modo oscuro, panel superior, teclados e idioma
interface-kw-keyboard = idioma, escritura, ruso, danés
keyboard-kw-layout = teclado, distribución, idioma
keyboard-layouts-note = Con más de uno activo, la tecla del globo alterna entre ellos.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Activa o desactiva el Wi-Fi
drawer-tile-bluetooth-note = Activa o desactiva el Bluetooth
drawer-tile-ssh-note = Acceso para desarrolladores por Wi-Fi
drawer-tile-dark-note = Activa o desactiva el modo oscuro
drawer-tile-orientation-note = Gira la pantalla
drawer-tile-refresh-note = Limpia el efecto fantasma
drawer-tile-transfer-note = Libros y archivos desde el navegador
drawer-tile-settings-note = Todas las opciones
drawer-tile-sleep-note = Como el botón de encendido
drawer-tile-exit-note = Volver al inicio del { $device }
drawer-tile-report-note = Guarda un informe de problemas
drawer-tile-page-animation-note = Activa o desactiva la animación
drawer-tile-swap-buttons-note = Invierte el sentido de cada botón
drawer-tile-sync-note = Sincroniza tu posición ahora
drawer-tile-screenshot-note =
    { $count ->
        [one] Toca para capturar tras { $count } s
       *[other] Toca para capturar tras { $count } s
    }
drawer-tile-about-note = Dispositivo, memoria, almacenamiento y CPU
drawer-tiles-count =
    { $count ->
        [one] { $count } acceso
       *[other] { $count } accesos
    }
drawer-shown-count = { $shown } de { $max }
drawer-shown = Mostrados
drawer-more-tiles = Más accesos
drawer-always-last = Siempre al final
drawer-full = Máximo 12 accesos. Desactiva uno antes.
help-create-report = Crear informe de problemas
help-creating-report = Creando informe…
help-open-guide = Guía del usuario
help-open-guide-note = Manual de esta versión: instalación, lectura, biblioteca, diccionarios y ajustes (en inglés).
help-kw-guide = manual, guía, instrucciones
help-run-setup = Ejecutar configuración inicial
help-run-setup-note = Repite las pantallas iniciales: carpetas, paso de página, diseño y KOReader.
help-create-report-note = Archivo de texto con versión, ajustes y registro reciente para reportar fallos (sin nombres de libros).
help-kw-setup = primera vez, bienvenida, asistente
help-kw-report = error, fallo, registro, comentarios, soporte
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Pila
library-preview-latest = Última
library-preview-icon = Icono
library-preview-covers-note = Cuatro portadas en cuadrícula; las leídas más reciente primero.
library-preview-stack-note = Tres portadas apiladas; la más reciente delante.
library-preview-latest-note = Portada del último libro leído.
library-preview-icon-note = Icono de carpeta y cantidad de libros.
library-folders-note = Muestra EPUB, PDF, FB2, cómics, Markdown y TXT de carpetas activas y subcarpetas. Desactivar conserva libros y progreso en el { $device }.
library-folders-count =
    { $count ->
        [one] { $count } carpeta
       *[other] { $count } carpetas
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
library-kw-home = recientes, estadísticas, estadísticas de lectura
library-kw-covers = miniaturas, insignias, estirar, relación de aspecto, márgenes
library-kw-koreader = progreso, posiciones, koreader
library-reset-stats = Restablecer estadísticas de lectura
library-reset-stats-note = Borra el tiempo, las páginas y las sesiones de todos los libros. Las fechas de finalización se conservan.
library-reset-stats-title = ¿Restablecer todas las estadísticas?
library-reset-stats-message = Se borrarán el tiempo, las páginas y las sesiones de lectura de todos los libros, junto con tus rachas y calendario. Las fechas de finalización y tu objetivo diario se conservan. Esta acción no se puede deshacer.
library-kw-reset-stats = estadísticas, tiempo de lectura, rachas, borrar, eliminar, empezar de cero
catalog-none = Ninguno
catalog-count-one = 1 catálogo
catalog-count =
    { $count ->
        [one] { $count } catálogo
       *[other] { $count } catálogos
    }
catalog-add = Añadir catálogo
catalog-empty-note = Añade un catálogo para descargar libros desde este dispositivo por Wi-Fi.
catalog-save-to = Guardar libros en
catalog-folder-default = Carpeta con más libros
catalog-folder-default-row = Carpeta con más libros
catalog-folder-auto = Predeterminada del sistema
catalog-preset = Preajuste
catalog-preset-other = Otro
catalog-name = Nombre
catalog-address = Dirección
catalog-username = Usuario
catalog-password = Contraseña
catalog-login = Inicio de sesión
catalog-test-connection = Probar conexión
catalog-test-idle = Comprueba la dirección y el acceso sin descargar nada.
catalog-testing = Probando conexión…
catalog-test-ok = Conectado: la dirección y el acceso funcionan.
catalog-test-error = { $error }.
catalog-test-login = Usuario o contraseña incorrectos
catalog-test-forbidden = El servidor rechazó este catálogo
catalog-test-not-a-catalog = Esta dirección no es un catálogo OPDS
catalog-connected-toast = Conectado: la dirección y el acceso funcionan.
catalog-enter-password = Introduce una contraseña
catalog-not-set = Sin configurar
catalog-remove = Eliminar
catalog-remove-title = ¿Eliminar catálogo?
catalog-remove-message = ¿Eliminar «{ $name }»? Los libros descargados permanecerán en la biblioteca. Esta acción no se puede deshacer.
catalog-removed-elsewhere = Este catálogo se eliminó desde otro lugar.
catalog-save-failed = No se pudo guardar el catálogo
catalog-http-warning = Este catálogo no está cifrado: tus credenciales pueden leerse en la red.
catalog-kw-open = opds, calibre, libros en línea, descargar libros
catalog-kw-add = nuevo catálogo, opds
catalog-kw-save-to = carpeta de descargas, destino de libros
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = nombre del catálogo
catalog-kw-address = url opds, dirección del servidor
catalog-kw-login = usuario, contraseña
catalog-kw-test = comprobar conexión
catalog-kw-remove = eliminar catálogo
catalog-kw-folder = carpeta de descargas
catalog-kw-folder-default = carpeta automática
settings-what-catalog-folder = carpeta de libros descargados
catalog-prev = Anterior
catalog-next = Siguiente
catalog-loading = Cargando…
catalog-truncated = Mostrando las primeras { $limit } entradas; la lista continúa en el servidor
catalog-search-failed = No se pudo buscar en este catálogo
catalog-search-placeholder = Buscar en este catálogo
catalog-download = Descargar
catalog-download-format = Descargar { $format }
catalog-sample = Muestra
catalog-not-available = No disponible en Verso
catalog-in-library = En la biblioteca
catalog-book-gone = Este libro ya no está en la biblioteca
catalog-state-waiting = Esperando
catalog-state-preparing = Preparando…
catalog-state-downloading = Descargando { $percent }%
catalog-state-finishing = Finalizando…
catalog-state-downloaded = Descargado
catalog-sheet-error = { $error }
catalog-err-login = Usuario o contraseña incorrectos
catalog-err-wifi-off = Activa el Wi-Fi para descargar este libro
catalog-err-not-connected = Conectando al Wi-Fi…
catalog-err-no-connection = No se pudo conectar al Wi-Fi
catalog-err-unreachable = No se pudo contactar con el catálogo
catalog-err-timeout = El catálogo tardó demasiado en responder
catalog-err-busy = El catálogo está ocupado. Inténtalo más tarde
catalog-err-status = El servidor respondió { $code }
catalog-err-forbidden = El servidor rechazó esta descarga
catalog-err-not-found = Este libro ya no está en el catálogo
catalog-err-too-large = Este libro es demasiado grande para descargarlo
catalog-err-space = Espacio insuficiente en el { $device }
catalog-err-unreadable = No se pudo leer el libro descargado
catalog-err-live-edited = Los datos cambiaron. Intenta descargarlo de nuevo
catalog-err-unsupported = Verso no admite este formato
catalog-err-unknown-catalog = Este catálogo ya no está guardado
catalog-err-disk = No se pudo guardar el libro
catalog-web-invalid = Revisa el nombre, la dirección y el acceso, y reinténtalo.
catalog-web-not-found = Este catálogo ya no está guardado
catalog-web-save-failed = No se pudo guardar el catálogo.
home-recent-books-summary = libros recientes
home-reading-stats-summary = estadísticas de lectura
home-continue-only = Solo seguir leyendo
home-recent-books = Libros recientes
home-recent-books-note = Muestra libros abiertos hace poco, o sin empezar si no hay ninguno en curso.
home-reading-stats = Estadísticas de lectura
home-reading-stats-note = Muestra la tarjeta al final de Inicio. El tiempo de lectura se registra igual.
home-kw-recent = empezar a leer, estantería, portadas
home-kw-stats = estadísticas, tiempo, racha, tarjeta
covers-folder-previews = Vistas previas de carpetas
covers-stretch = Estirar portadas para rellenar
covers-stretch-note = Ocupa todo el marco sin márgenes.
covers-series-badges = Números de serie en las portadas
covers-series-badges-note = Según los metadatos de serie de cada libro.
covers-kw-previews = miniaturas
covers-kw-stretch = relación de aspecto, márgenes, bordes, ajustar
covers-kw-series = insignias, etiquetas
covers-format-tags = Formatos en los libros
covers-format-tags-note = Muestra PDF, CBZ, FB2 y otros formatos en portadas y en vista de lista. EPUB, el más habitual, no se muestra.
covers-kw-formats = pdf, epub, cbz, fb2, tipo de archivo, extensión, etiquetas
progress-style-solid = Continua
progress-style-dotted = Punteada
progress-by-length = según extensión
progress-style = Estilo
progress-style-search = Estilo de la barra de progreso
progress-length = Longitud proporcional al libro
progress-length-note = Los libros más largos muestran barras más largas.
progress-kw-style = lectura, porcentaje, puntos
progress-kw-length = tamaño, páginas, extensión
folders-add = Añadir carpeta
lookup-dictionaries = Diccionarios
lookup-page-sub = Diccionarios, Obtener diccionarios y Traducir
lookup-dictionaries-sub = Conjuntos StarDict, orden y carpetas
lookup-get-dictionaries = Obtener diccionarios
lookup-get-dictionaries-sub = Diccionarios gratuitos para descargar
lookup-kw-dictionaries = stardict, consulta, definiciones, palabras, idiomas
lookup-kw-get-dictionaries = descargar, instalar, wikcionario, sinónimos
text-files-any-size = Cualquier tamaño
text-files-over-kb = Más de { $kb } KB
text-files-min-heading = Tamaño mínimo en KB
text-files-min-placeholder = Tamaño en KB
text-files-range-error = Introduce un valor entre 0 y 100.000
text-files-show = Mostrar archivos de texto
text-files-kb = { $kb } KB
text-files-min-size = Tamaño mínimo
text-files-note = Muestra .txt desde este tamaño. Oculta README, LICENSE y similares. 0 muestra todos.
text-files-kw-show = txt, texto plano
text-files-kw-min = txt, kb, pequeño, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Barras superior e inferior
page-layout-top = Barra superior
page-layout-bottom = Barra inferior
page-layout-progress-only = Solo línea de progreso
page-layout-none = Sin barras
zones-standard = Estándar
zones-left-handed = Para zurdos
zones-halves = Mitades
zones-standard-note = Izquierda para retroceder; el resto para avanzar.
zones-left-handed-note = Derecha para retroceder; el resto para avanzar.
zones-halves-note = Mitad izquierda para retroceder; mitad derecha para avanzar.
zones-swipe-tail = Deslizar a izquierda o derecha también pasa página. Toca el centro para el menú.
zones-rtl-turned-off = paso de página RTL desactivado
zones-summary-corner = toque en esquina para marcar desactivado
zones-summary-mark = marca de lectura desactivada
zones-label = Zonas táctiles
zones-corner = Tocar esquina superior derecha para marcar
zones-reading-mark = Mantener pulsado un margen lateral para marcar línea
zones-rtl = Invertir paso de página en libros RTL
zones-rtl-note = En árabe, hebreo y otros idiomas RTL, toques, deslizamientos, animación, barra y deslizador van de derecha a izquierda.
zones-kw-label = tocar, pasar páginas, zurdo
zones-kw-corner = quitar marcador
zones-kw-reading-mark = marca de lectura, punto, dónde me quedé
zones-kw-rtl = rtl, árabe, hebreo, derecha a izquierda, dirección
tap-zone-back = Atrás
tap-zone-next = Siguiente
tap-zone-menu = Menú
pages-screen = Páginas de pantalla
pages-book = Páginas del libro
pages-summary-notes-out = notas excluidas del progreso
pages-summary-notes-skipped = notas omitidas
pages-numbers = Números de página
pages-numbers-note = En índice, menú, resaltados y búsquedas. Usa las páginas de la editorial si el libro las trae.
pages-hide-notes = Excluir notas del progreso
pages-hide-notes-note = Para notas marcadas; ajustable por libro en el índice.
pages-skip-hidden = Omitir secciones ocultas al pasar página
pages-skip-hidden-note = Salta las notas excluidas del progreso al avanzar desde el texto.
pages-chars = Caracteres por página
pages-chars-note = Caracteres por página generada en libros sin páginas de editorial.
pages-kw-chars = generadas, caracteres, página del libro, páginas estables
pages-kw-numbers = página del libro, editorial, páginas reales, numeración
pages-kw-hide-notes = notas al pie, notas finales, ocultas, no lineal, porcentaje
pages-kw-skip-hidden = notas al pie, notas finales, notas, no lineal, paso de página
reading-summary-zones = zonas táctiles: { $zone }
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = comprobar KOReader
reading-summary-sync = sincronización de progreso
reading-swap-buttons = Invertir botones de paso de página
reading-swap-buttons-note = Cada botón pasa en sentido contrario.
reading-double-tap = Doble toque para pasar página
reading-double-tap-note = Toca dos veces la parte trasera o el lateral del Kindle para avanzar.
reading-koreader = Comprobar progreso de KOReader
reading-koreader-note = Al abrir un libro, ofrece ir a la posición más reciente de KOReader.
reading-kw-sync = bookorbit, servidor, posición
reading-kw-swap = invertir, teclas, botones
reading-kw-double-tap = toque, trasera, marco, gesto, página siguiente
reading-kw-koreader = sincronización, posición, koreader
highlights-style = Estilo
highlights-colour = Color
highlights-note-colour = Crea resaltados nuevos con este estilo y color (o al elegirlos en detalles o mantener Resaltar).
highlights-note-mono = Crea resaltados nuevos con este estilo (o al elegirlo en detalles o mantener Resaltar).
highlights-kw-style = subrayado, tachado
highlights-kw-colour = color
text-summary = { $font } · { $size } pt
text-applies-all-books = Aplica a todos los libros
text-sample-1 = El mar descansaba llano y pálido bajo la primera luz, con una sola fila de gaviotas girando despacio sobre el muro del puerto.
text-sample-2 = Dobló la carta dos veces, la guardó entre las páginas y echó a andar por el sendero del acantilado antes de que se levantara la niebla.

## Settings: Sleep Screen

sleep-show-book-cover = Portada del libro
sleep-show-pictures = Imágenes
sleep-show-cover-while-reading = Portada mientras lees
sleep-order-shuffle = Aleatorio
sleep-order-in-order = En orden
sleep-order-selected = Seleccionada
sleep-fit-fill = Rellenar
sleep-fit-fit = Ajustar
sleep-bg-transparent = Transparente
sleep-bg-white = Blanco
sleep-bg-black = Negro
sleep-cover-note = Portada del libro actual o último leído. Elige Imágenes para usar las tuyas.
sleep-summary-cover-fill = portada a pantalla completa
sleep-summary-cover-on-white = fondo blanco
sleep-folder-note = Pon PNG o JPEG en verso/sleep por USB o Transferencia Wi-Fi → Archivos → Imágenes de suspensión.
sleep-subfolders-note = No se usan imágenes en subcarpetas de verso/sleep.
sleep-show = Mostrar
sleep-show-search = La pantalla de suspensión muestra
sleep-cover-fill = Rellenar la pantalla con la portada
sleep-cover-fill-search = La portada de suspensión rellena la pantalla
sleep-cover-background = Fondo de la portada
sleep-cover-background-search = Fondo de la portada de suspensión
sleep-order = Orden
sleep-order-search = Orden de imágenes de suspensión
sleep-picture = Imagen
sleep-none = Ninguna
# $folder is sleep-folder-note.
sleep-picture-empty = Aún no hay imágenes listas. { $folder }
sleep-fit = Ajuste
sleep-fit-search = Ajuste de imagen de suspensión
sleep-background = Fondo
sleep-background-search = Fondo de imagen de suspensión
sleep-background-note = Se ve tras zonas transparentes y bandas de Ajustar. Transparente deja la pantalla anterior.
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
    }, { $skipped } omitidas. { $folder }
sleep-kw-show = salvapantallas, fondo, portada, imágenes
sleep-kw-cover-fill = salvapantallas, recortar, zoom, escalar, bandas, ajustar
sleep-kw-cover-background = salvapantallas, blanco, negro, bandas
sleep-kw-order = salvapantallas, aleatorio, orden, única, fija
sleep-kw-fit = salvapantallas, recortar, escalar
sleep-kw-background = salvapantallas, transparente, superposición, blanco, negro

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (sin clave)
translate-note-google = Google Translate funciona sin configuración previa.
translate-note-google-with-key = Google Translate activo. Tu clave de DeepL { $tier } se conserva.
translate-note-deepl-with-key = Usando clave API de DeepL { $tier }. Idiomas no admitidos pasan a Google Translate.
translate-note-deepl-no-key = Sin clave de DeepL; usa Google Translate hasta añadir una en Transferencia Wi-Fi → Traducir.
translate-enter-key = Introducir clave API de DeepL
translate-deepl-key = Clave API de DeepL
translate-type-key = Escribir clave
translate-key-saved = Clave API de DeepL guardada
translate-enter-api-key = Introduce una clave API
translate-provider = Proveedor
translate-provider-search = Proveedor de traducción
translate-remove-key = Eliminar clave
translate-remove-key-search = Eliminar clave de DeepL
translate-wifi-transfer = Transferencia Wi-Fi
translate-key-removed = Clave API de DeepL eliminada
translate-kw-provider = deepl, google
translate-kw-key = token, clave
translate-kw-transfer = pegar, clave
updates-summary-available = Verso { $version } está disponible
updates-summary-auto = comprobación automática
updates-summary-manual = comprobación manual
updates-button = Actualizar
updates-card-download = Descarga de { $size }
updates-card-download-skipped = Descarga de { $size } · Omitida
updates-card-download-checked = Descarga de { $size } · Comprobado { $when }
updates-card-from-file = Listo para instalar desde un archivo en tu { $device }
updates-card-from-file-blocked = En tu { $device }, esperando más archivos
updates-refused-older = { $name } es para una versión anterior de Verso.
updates-refused-not-release = { $name } no es un zip de lanzamiento de Verso (0.6.0 o posterior).
updates-refused-needs-newer = { $name } requiere un Verso más reciente.
updates-refused-not-signed = { $name } no está firmado por Verso y se ha ignorado.
updates-refused-damaged = { $name } está dañado.
updates-dev-on = Modo desarrollador activado
updates-dev-off = Modo desarrollador desactivado
updates-dev-off-restart = Modo desarrollador desactivado. Reinicia el { $device } para permitir suspender.
updates-install-search = Instalar actualización
updates-version = Versión
updates-check = Buscar actualizaciones
updates-whats-new = Novedades
updates-auto-off = Desactivada. Solo comprueba cuando lo pidas.
updates-auto-dev = Desactivada en compilaciones de desarrollo.
updates-auto-every = Cada { $hours } h, al iniciar o despertar con Wi-Fi activo.
updates-auto-check = Comprobar automáticamente
updates-auto-check-search = Buscar actualizaciones automáticamente
updates-go-back = Volver a { $version }
updates-downloads = Descargas
updates-installed-version = Instalada: Verso { $version }
updates-kw-version = acerca de, compilación
updates-kw-check = mejorar, nueva versión
updates-kw-whats-new = notas de la versión, cambios
updates-kw-go-back = degradar, revertir, versión anterior
wifi-summary-on = activado
wifi-summary-off = desactivado
wifi-summary-auto = automático
wifi-note-turning-on = Activando…
wifi-note-turning-off = Desactivando…
wifi-note-checking = Comprobando Wi-Fi…
wifi-note-manual-until-sleep = Activado hasta suspender el { $device }; luego Automático.
wifi-note-auto-on = Automático. Activo cuando algo lo requiere.
wifi-note-auto-off = Automático. Apagado hasta que algo lo requiera.
wifi-note-on-ssh = Activado. Al apagar el Wi-Fi se detiene SSH.
wifi-note-on-saved = Activado. Usa las redes guardadas en { $device }.
wifi-note-off = Desactivado. Actívalo para usar una red guardada.
wifi-note-unknown = No se pudo leer el Wi-Fi. Reabre Ajustes.
wifi-auto-note-available = Enciende el Wi-Fi cuando se necesita y lo apaga a los 3 min.
wifi-auto-note-later = Empezará la próxima vez que abras Verso.
wifi-auto-label = Wi-Fi automático
wifi-transfer = Transferencia Wi-Fi
wifi-transfer-code-label = Pedir código
wifi-transfer-code-note = Sin código, cualquiera en la misma red puede abrirla. Úsalo solo en redes de confianza.
wifi-section-developers = Para desarrolladores
wifi-ssh-label = Servidor SSH
wifi-kw-wifi = inalámbrico, red, internet
wifi-kw-auto = inalámbrico, red
wifi-kw-transfer = subir, enviar, ordenador, navegador
wifi-kw-code = código, pin, contraseña, emparejamiento, inicio de sesión
wifi-kw-ssh = terminal, remoto, desarrolladores
ssh-note-starting = Iniciando…
ssh-note-stopping = Deteniendo…
ssh-note-port-keys = Puerto { $port }, solo acceso por clave
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    o root@{ $ip }. Sigue activo al cerrar Verso; apágalo para ahorrar batería.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Sigue activo al cerrar Verso; apágalo para ahorrar batería.
ssh-note-waiting-wifi = Activado. Esperando al Wi-Fi…
ssh-note-no-wifi-connection = Activado, pero sin conexión Wi-Fi. Revisa la red en { $device }.
ssh-note-no-network = Activado, pero sin red. Activa el Wi-Fi.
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
sync-note-wrong-login = Usuario o contraseña incorrectos. La sincronización automática esperará.
sync-note-synced = Sincronizado { $when }.
sync-note-unreachable = Sin conexión con el servidor. Intento { $when }.
sync-note-error = { $error }. Intento { $when }.
sync-note-idle = Envía posiciones pendientes y comprueba el libro abierto.
sync-now = Sincronizar ahora
sync-label = Sincronización
sync-search = Sincronización de progreso
sync-off-note = Continúa leyendo en móvil, web u otro lector con BookOrbit o KOReader.
sync-check-server = Comprobar el servidor
sync-send-position = Enviar mi posición
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Opciones de sincronización
sync-kw-sync = sincronización, posición, bookorbit, koreader, crosspoint, servidor
sync-kw-check = sincronización, automático, manual, recibir
sync-kw-send = sincronización, automático, manual, enviar
sync-kw-actions = comprobar, enviar
sync-http-warning = Servidor sin cifrar: credenciales y posiciones viajan visibles en la red.
sync-koreader-note = Servidor público de KOReader. Crea la cuenta en KOReader primero.
sync-crosspoint-library-note = Crea cuenta en CrossPoint Sync (app o web). Oculta por defecto libros sin título ni archivo.
sync-server-login-missing = { $server } · falta inicio de sesión
sync-username = Usuario
sync-password = Contraseña
sync-test-connection = Probar conexión
sync-server-address-heading = Dirección del servidor
sync-enter-password = Introduce una contraseña
sync-server-search = Servidor de sincronización
sync-not-set = Sin configurar
sync-address = Dirección
sync-address-search = Dirección del servidor de sincronización
sync-login = Usuario y contraseña
sync-testing = Probando conexión…
sync-test-ok = Conectado: dirección y acceso válidos.
sync-test-unreachable = No se pudo contactar con el servidor.
sync-test-error = { $error }.
sync-test-idle = Comprueba dirección y acceso sin sincronizar.
sync-connected-toast = Conectado
sync-server-kw-preset = bookorbit, koreader, crosspoint, kosync
sync-server-kw-address = servidor, url
sync-server-kw-login = acceso, cuenta, nombre de usuario
sync-server-kw-test = comprobar, acceso
sync-send-details = Enviar detalles del libro
sync-send-details-note = Envía título, autor, idioma y archivo junto con la posición.
sync-server-kw-details = sincronización, metadatos, título, autor, nombre de archivo
sync-opt-minutes =
    { $count ->
        [one] { $count } min
       *[other] { $count } min
    }
sync-opt-never = Nunca
sync-opt-always = Siempre
sync-opt-open-only = solo al abrir
sync-opt-wake-only = solo al despertar
sync-opt-checks-off = comprobaciones desactivadas
sync-opt-no-reading-send = sin envío al leer
sync-opt-every-min =
    { $count ->
        [one] cada { $count } min
       *[other] cada { $count } min
    }
sync-opt-wifi-never = Wi-Fi nunca
sync-opt-wifi-always = Wi-Fi siempre
sync-opt-default = Predeterminado
sync-opt-check-open = Comprobar al abrir un libro
sync-opt-check-wake = Comprobar al despertar el { $device }
sync-opt-check-manual-note = Solo aplica si Comprobar el servidor está en Automático.
sync-opt-both-checks-off-note = Con ambos desactivados, solo comprueba al pulsar Sincronizar ahora.
sync-opt-send-reading = Enviar mientras lees
sync-opt-send-every-note = Envía al pasar página tras este intervalo. Al cerrar o suspender siempre envía.
sync-opt-send-manual-note = Solo aplica si Enviar mi posición está en Automático.
sync-opt-turn-wifi = Activar Wi-Fi para sincronizar
sync-opt-wifi-auto-note = Al abrir, despertar o cerrar, con esta batería o cargando. Sincronizar ahora siempre activa el Wi-Fi.
sync-opt-wifi-manual-note = Solo con Wi-Fi automático (Ajustes → Wi-Fi y transferencia).
sync-opt-kw-check-open = sincronización, comprobar, abrir, libro
sync-opt-kw-check-wake = sincronización, comprobar, despertar, suspender
sync-opt-kw-send-every = sincronización, enviar, intervalo, lectura, minutos
sync-opt-kw-wifi = sincronización, inalámbrico, batería
sync-opt-match = Emparejar libros por
sync-opt-match-contents = Contenido del archivo
sync-opt-match-filename = Nombre del archivo
sync-opt-match-note = Usa el mismo criterio que en tus otros dispositivos.
sync-opt-by-filename = por nombre de archivo
sync-opt-kw-match = sincronización, emparejar, documento, binario, nombre de archivo, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = Error al leer carpetas de diccionarios; solo se busca en Verso. { $error }
dicts-warn-folder-absent = { $folder } no está disponible.
dicts-warn-folder-limit = { $folder } tiene demasiados archivos; pueden faltar diccionarios.
dicts-warn-sets-not-added = No se pudieron añadir diccionarios nuevos a conjuntos. { $error }
dicts-warn-prefs-unreadable = Preferencias ilegibles; todos activados en el orden encontrado. Al cambiar se sobrescriben. { $error }
dicts-err-forget-present = Solo se puede olvidar un diccionario ausente. Reexplora primero.
dicts-err-delete-failed = No se pudo eliminar el diccionario. { $error }
dicts-err-delete-missing = Este diccionario ya no está instalado.
dicts-err-delete-not-native = Solo se borran aquí diccionarios de la carpeta de Verso.
dicts-err-delete-read-detail = No se pudieron leer los diccionarios instalados.
dicts-err-delete-stopped = Servicio de diccionarios detenido. Reinténtalo.
dicts-err-prefs-reread = Preferencias releídas sin cambios. Repite el cambio.
dicts-err-prefs-too-big = Preferencias mayores a 1 MiB. Borra conjuntos o diccionarios ausentes.
dicts-assigned-to = Asignado a { $name }
dicts-built-in = Integrado
dicts-card-always-bottom = Siempre abajo
dicts-card-away-from-word = Se abre lejos de la palabra
dicts-card-away-sub = Desactivado: tarjeta pequeña lejos de la palabra
dicts-delete = Eliminar
dicts-delete-dictionary = Eliminar…
dicts-delete-dictionary-message = ¿Borrar «{ $name }» de Verso y de todos los conjuntos? No se puede deshacer.
dicts-delete-dictionary-title = Eliminar diccionario
dicts-delete-set-message = ¿Borrar «{ $name }» (orden, estados e idiomas)? Los libros pasarán a su idioma o a Predeterminado.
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
dicts-enter-set-name = Introduce un nombre para el conjunto
dicts-folders = Carpetas
dicts-forget = Olvidar diccionario
dicts-forget-sub = Quitar preferencias de todos los conjuntos
dicts-get-dictionaries = Obtener diccionarios
dicts-hint-languages = Códigos separados por coma: es, en, fr. Vacío borra. Asignar mueve del conjunto anterior.
dicts-hint-new = Empiezan desactivados; actívalos en el orden de consulta deseado.
dicts-hint-rename = Nombre para este conjunto de diccionarios.
dicts-invalid-language-tag = Etiqueta de idioma no válida
dicts-languages = Idiomas
dicts-loc-needs-preparation = Requiere preparación · { $location }
dicts-loc-read-error = Error de lectura · { $location }
dicts-lookup-card = Tarjeta de consulta
dicts-missing = Ausente
dicts-missing-details = Ya no está en disco; su orden y estado se mantienen hasta olvidarlo.
dicts-missing-title = Diccionario ausente
dicts-move-error = No se pudo mover. Toca Volver a explorar y reinténtalo.
dicts-new-set = Nuevo conjunto
dicts-no-read-error = Sin errores de lectura.
dicts-not-installed = No instalados
dicts-note-card = Conserva el último tamaño (botón junto a ×). En horizontal, abajo es a la derecha.
dicts-note-checking = Comprobando diccionarios…
dicts-note-dictionary-other = Está en otra carpeta; aquí solo puedes desactivarlo.
dicts-note-dictionary-pack = Viene de Obtener diccionarios; bórralo desde allí.
dicts-remove-in-get-dictionaries = Eliminar en Obtener diccionarios
dicts-note-empty-set = Sin diccionarios. Añade una carpeta o copia StarDict en la carpeta de Verso.
dicts-note-set = Consulta los diccionarios numerados en orden. Toca el círculo para activar/desactivar.
dicts-note-sets = Se guarda al instante. Toca una fila para gestionarla.
dicts-note-warnings = Hubo avisos en carpetas o preferencias. Toca para ver detalles.
dicts-note-wordforms = Busca formas base si falta la palabra. Toca una fila para ver detalles.
dicts-problems-title = Problemas con diccionarios
dicts-rename = Renombrar
dicts-rescan = Volver a explorar
dicts-retry-reading = Reintentar lectura
dicts-save-prefs-error = No se pudieron guardar preferencias: { $error }
dicts-save-setting-error = No se pudo guardar el ajuste
dicts-section-options = Opciones
dicts-set-default = Predeterminado
dicts-set-fallback-sub = Respaldo si el libro no tiene conjunto
dicts-set-languages-sub = Idiomas: { $languages }
dicts-set-no-languages = Sin idiomas asignados
dicts-title = Diccionarios
dicts-title-dictionary = Diccionario
dicts-title-new-set = Nuevo conjunto
dicts-title-rename-set = Renombrar conjunto
dicts-title-set = Conjunto de diccionarios
dicts-title-set-languages = Idiomas del conjunto
dicts-unassigned = Sin asignar
dicts-unavailable = Diccionario no disponible
dicts-unreadable-tap = Ilegible · Toca para detalles
dicts-wordforms = Formas de palabras
dicts-wordforms-builtin-detail = Integrado en Verso.
dicts-wordforms-details-title = Formas de palabras en { $language }
dicts-wordforms-error-detail = Ilegible; { $language } sin formas base. Reexplora para reintentar.
dicts-wordforms-files = Archivos en hunspell: { $files }
dicts-wordforms-footer = Si falta una palabra en { $language }, busca sus formas base.
dicts-wordforms-hunspell-detail = Origen: Hunspell { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } requiere atención
       *[other] { $count } requieren atención
    }
dicts-wordforms-none = Ninguna instalada
dicts-wordforms-not-installed-detail = No instalado. Cuando esté disponible, las formas de palabras para { $language } aparecen en Ajustes → Actualizaciones y descargas → Descargas.
dicts-wordforms-not-used = No usado ({ $why }): { $files }
dicts-wordforms-offer-sub = No instalado · Descarga de { $size }
dicts-wordforms-pack-detail = Origen: { $source }
dicts-wordforms-row-title = Formas de palabras en { $language }
dicts-wordforms-russian-available = Ruso disponible
dicts-wordforms-unsupported-detail = El diccionario Hunspell { $dictionary } usa la codificación { $encoding }, incompatible con Verso, por lo que las palabras en { $language } no tendrán formas base. Instala una copia en UTF-8 y pulsa Volver a explorar.
dicts-wordforms-unsupported-sub = Codificación { $encoding } no compatible · usa UTF-8
dicts-wordforms-unused-first = solo se usa el primero por nombre
dicts-wordforms-unused-own = { $language } usa formas propias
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
lookup-empty-query = Consultar una palabra
lookup-entry-count =
    { $count ->
        [one] { $count } entrada
       *[other] { $count } entradas
    }
lookup-forms-hint = Las formas rusas hallan lemas como читать para читала.
lookup-found-count = { $count } encontradas
lookup-layout-error = No se pudo maquetar este texto: { $error }
lookup-looking-up = Consultando…
lookup-entry-no-text = Entrada sin definición de texto compatible.
lookup-entries-omitted = [Más entradas omitidas]
lookup-manage = Gestionar diccionarios
lookup-match-base-form = { $headwords } (forma base)
lookup-match-current = Actual
lookup-match-parts = { $headwords } (partes)
lookup-msg-disabled = Diccionarios desactivados. Ábrelos para activar uno.
lookup-msg-incomplete = Búsqueda incompleta; faltaban diccionarios legibles.
lookup-msg-missing = Sin diccionarios. Pon StarDict en dictionaries/ y toca Volver a explorar.
lookup-msg-no-result = Sin definición. Cambia la palabra o el conjunto.
lookup-msg-no-result-long = Sin definición. Prueba otro conjunto.
lookup-msg-read-error = No se pudo leer la entrada. Prueba otro resultado.
lookup-parts-of = Partes de «{ $query }»
lookup-picker-back = Atrás
lookup-picker-choose-set = Elige un conjunto para este libro
lookup-picker-no-languages = Sin idiomas asignados
lookup-picker-set-change = Conjunto: { $set } · Cambiar
lookup-preparing = Preparando…
lookup-provider-deepl-api-key = Con tu clave API
lookup-provider-deepl-no-from = No traduce desde { $language }; usa Google
lookup-provider-deepl-no-into = No traduce a { $language }; usa Google
lookup-provider-google = Google Translate
lookup-provider-google-sub = Sin configuración
lookup-retry = Reintentar
lookup-save-prefs-error = No se pudieron guardar las preferencias
lookup-searching = Buscando…
lookup-submit = Consultar
lookup-tab-dictionary = Diccionario
lookup-tab-translate = Traducir
lookup-tab-wikipedia = Wikipedia
lookup-title-dictionary = Consultar palabra
lookup-title-translate = Traducir texto
lookup-title-wikipedia = Buscar en Wikipedia
lookup-translate-already-in = Ya está en { $language }
lookup-translate-already-in-body = Ya está en el idioma de destino; elige otro.
lookup-translate-auto = Automático
lookup-translate-auto-detected = Automático ({ $language })
lookup-translate-detect-auto = Detectar automáticamente
lookup-translate-fallback-from = { $service } · DeepL sin soporte desde { $language }
lookup-translate-fallback-into = { $service } · DeepL sin soporte hacia { $language }
lookup-translate-fallback-no-key = { $service } · Sin clave de DeepL
lookup-translate-into-which = ¿Traducir a qué idioma?
lookup-translate-unasked = Edita el texto de arriba para traducir.
lookup-translate-waiting = Traduciendo…
lookup-wiki-empty-article = Artículo sin texto.
lookup-wiki-no-article-edit = Edita el texto o elige otro idioma.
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
lookup-wiki-unasked = Edita el texto de arriba para buscar.
lookup-word-placeholder = Palabra
online-err-busy = Demasiadas peticiones. Espera un minuto y reinténtalo.
online-err-choose-another-language = Elige otro idioma.
online-err-connecting = Reinténtalo en un momento.
online-err-no-article = Puede haberse movido o borrado.
online-err-no-connection = Comprueba que haya una red guardada cerca.
online-err-query-too-long = Consulta pocas palabras a la vez.
online-err-quota = Límite mensual alcanzado. Cambia a Google en Ajustes.
online-err-refused = Respondió «{ $code }». Inténtalo más tarde.
online-err-status = Error { $code }. Inténtalo más tarde.
online-err-text-too-long = Selecciona hasta 4.000 caracteres.
online-err-timeout = La conexión parece lenta.
online-err-title-busy = { $service } ocupado
online-err-title-connecting = Conectando al Wi-Fi
online-err-title-language = Idioma no compatible con { $service }
online-err-title-no-article = Sin artículo
online-err-title-no-connection = Sin conexión Wi-Fi
online-err-title-problem = Problema con { $service }
online-err-title-query-too-long = Consulta demasiado larga
online-err-title-quota = Cuota de { $service } agotada
online-err-title-same-language = Mismo idioma
online-err-title-text-too-long = Texto demasiado largo
online-err-title-timeout = { $service } tardó demasiado
online-err-title-tls = Error de conexión segura
online-err-title-unauthorized = Clave API rechazada por { $service }
online-err-title-unreachable = Sin acceso a { $service }
online-err-title-wifi-off = Wi-Fi desactivado
online-err-tls = Revisa fecha y hora del { $device } y reinténtalo.
online-err-too-large = Respuesta demasiado grande para mostrar.
online-err-unauthorized = Revisa la clave de DeepL en Ajustes o en Transferencia Wi-Fi.
online-err-unreachable = Sin acceso a internet en esta red.
online-err-unreadable = Respuesta ilegible.
online-err-wifi-off = Actívalo en el panel superior o en ajustes del { $device }.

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
setup-welcome-subtitle = Ajustes iniciales; podrás cambiarlos luego en Ajustes.
setup-library-intro = Muestra EPUB, PDF, FB2, cómics, Markdown y TXT de carpetas activas y subcarpetas.
setup-turning-hint-portrait = Toca arriba para probar. Deslizar a los lados también pasa página.
setup-turning-hint-landscape = Toca a la izquierda para probar. Deslizar a los lados también pasa página.
setup-zone-back = Atrás: página anterior.
setup-zone-next = Siguiente: página siguiente.
setup-zone-menu = Menú: índice, notas, texto y más.
setup-zone-bookmark = Marcador: marca o quita la marca.
setup-corner-note = Toca de nuevo para quitarlo.
setup-gesture-menu = Toca el centro para abrir el menú.
setup-gesture-drawer = Desliza hacia abajo arriba para luz, Wi-Fi y Ajustes.
setup-gesture-lookup = Mantén pulsada una palabra para consultarla.
setup-gesture-bookmark = Toca arriba a la derecha para marcar.
setup-updates-every = Cada { $hours } h solo con Wi-Fi ya activo.
setup-ready-rerun = Repetir asistente: Ajustes → Ayuda.
setup-koreader-intro = Importa progreso, resaltados, notas y marcadores desde KOReader.
setup-waiting-library = Esperando a explorar la biblioteca…
setup-page-count = { $current } de { $total }
transfer-stop-title = ¿Detener Transferencia Wi-Fi?
transfer-stop-message = Hay un archivo recibiéndose; detener ahora cancelará la subida.
transfer-keep-waiting = Seguir esperando
transfer-stop-button = Detener
transfer-restart-title = Reinicia Verso para aplicar cambios
transfer-restart-button = Reiniciar
transfer-exit-button = Salir
transfer-restart-message = Editaste datos por Wi-Fi; Verso los carga al iniciar y podría sobrescribirlos. Reinicia ya.
transfer-exit-message = Editaste datos por Wi-Fi; cierra y reabre Verso para aplicarlos. Salir no guarda estado.
transfer-later-toast = Puede sobrescribir tus cambios hasta reiniciar.
transfer-restarting = Reiniciando…
transfer-stopping = Deteniendo…
transfer-start-again = Iniciar de nuevo
transfer-saved-networks = Usa las redes guardadas en { $device }.
transfer-starting-title = Activando Wi-Fi…
transfer-waiting-title = Esperando conexión Wi-Fi…
transfer-no-network-title = Wi-Fi no conectado
transfer-no-network-note = Revisa la red en { $device } y reinténtalo.
transfer-stopped-title = Transferencia Wi-Fi detenida
transfer-stopped-idle-note = Se detiene tras 10 min inactiva para ahorrar batería.
transfer-stopped-slept-note = Se detiene al suspender el { $device }.
transfer-failed-wifi-title = No se pudo activar el Wi-Fi
transfer-failed-wifi-note = Reinténtalo o activa el Wi-Fi en { $device }.
transfer-failed-port-title = Puerto 80 en uso
transfer-failed-port-note = Otro proceso en { $device } usa el puerto 80.
transfer-failed-server-title = No se pudo iniciar Transferencia Wi-Fi
transfer-failed-server-note = Reinténtalo. Detalles en verso.log.
transfer-open-prompt = En tu teléfono o PC, abre
transfer-or-ip = o { $ip }
transfer-code-label = Código
transfer-code-note = Solo en tu red Wi-Fi. El QR incluye el código.
transfer-locked-label = Acceso bloqueado
transfer-locked-note = Demasiados códigos incorrectos. Toca Listo y vuelve a abrir Transferencia Wi-Fi para obtener un nuevo código.
transfer-no-code-label = Sin código
transfer-no-code-note = Cualquiera en la red puede entrar. Reactiva el código en Ajustes.
transfer-received-label = Recibidos
transfer-received-empty = Aquí verás libros y diccionarios enviados.
transfer-activity-receiving = recibiendo…
transfer-activity-deleted = Eliminado: { $name }
transfer-activity-dictionary = Diccionario: { $name }
transfer-setting-catalogs-saved = Catálogos guardados desde la página web
transfer-setting-sync-saved = Acceso de sincronización guardado
transfer-setting-translate = Traducir: { $provider }
downloads-install = Instalar
downloads-remove = Eliminar
downloads-row-installed = Instalado · { $size }
downloads-row-available = Descarga de { $size }
downloads-row-from-file = Desde un archivo en tu { $device } · { $size }
downloads-row-update-first = Descarga de { $size } · Actualiza Verso antes
downloads-checking = Comprobando descargas…
downloads-note = Añadir o quitar fuentes o formas de palabras reinicia Verso; mantiene libros y progreso.
downloads-empty-title = Sin descargas aún
downloads-empty-note = Fuentes opcionales y formas de palabras aparecerán aquí si la versión las ofrece.
downloads-update-first = Actualiza Verso primero
downloads-update-first-note = Descargas de la última versión (Verso { $version }). Actualiza en Ajustes.
module-remove-title = ¿Eliminar { $name }?
module-remove-message = Reiniciará a Inicio para quitarlo; sus { $size } se borrarán al actualizar o descargar.
module-install-message = { $about }Descarga { $download } ({ $unpacked } instalado). Reinicia a Inicio al instalar.
module-install-from-file-message = { $about }Se instala desde el archivo de { $size } en tu { $device }, sin descarga ({ $unpacked } una vez instalado). Reinicia a Inicio al instalar.
module-fonts-reopen-note = Reconstruirá el diseño; abrir libros puede tardar un poco más la primera vez.
module-blocked-remove = Inicia Verso normalmente para quitar descargas.
module-blocked-install = Inicia Verso normalmente para instalar descargas.
get-dicts-heading-books = En los idiomas de tus libros
get-dicts-heading-others = Otros idiomas
get-dicts-state-installed = Instalado
get-dicts-state-update = Actualizar
get-dicts-state-waiting = Esperando
get-dicts-state-preparing = Preparando…
get-dicts-state-downloading = Descargando { $percent }%
get-dicts-state-unpacking = Desempaquetando…
get-dicts-state-installing = Instalando…
get-dicts-state-removing = Eliminando…
get-dicts-thesaurus = Diccionario de sinónimos en { $language }
get-dicts-licence = Licencia: { $licence }.
get-dicts-source = Origen: { $url }
get-dicts-search-placeholder = Idioma o diccionario
get-dicts-needs-newer = Actualiza Verso
get-dicts-failed = Error
get-dicts-note-fetching = Obteniendo lista de diccionarios…
get-dicts-note-stale = Lista del { $date }. { $error }
get-dicts-note-checking = Buscando diccionarios nuevos…
get-dicts-note-ready = Se instalan en segundo plano y quedan listos. Toca uno para ver detalles.
get-dicts-toast-removed = Eliminado { $name }
get-dicts-toast-ready = { $name } listo
get-dicts-empty-search = Ningún diccionario coincide
get-dicts-empty = Sin diccionarios
pack-sheet-installed = Instalado: { $unpacked }.
pack-sheet-removing = Eliminando { $unpacked }.
pack-sheet-large = Descarga grande: { $download } ({ $unpacked } instalado). Conecta el cargador.
pack-sheet-update = Actualización: { $download } ({ $unpacked } instalado).
pack-sheet-available = Descarga { $download } ({ $unpacked } instalado).
pack-sheet-needs-newer = Requiere Verso { $version } o superior. Actualiza en Ajustes.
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
stats-calendar-landscape-note = { $duration } · { $days } d
stats-calendar-tap-hint = Toca un día para ver sesiones
stats-cell-hours-min = { $hours }h{ $minutes }
stats-chart-daily = Lectura diaria
stats-chart-days-read = { $days } leídos
stats-chart-days-read-goal = { $days } leídos · objetivo { $goal }
stats-chart-monthly = Lectura mensual
stats-chart-weekly = Lectura semanal
stats-chart-yearly = Lectura anual
stats-chart-pages-goal = { $days } leídos · objetivo { $goal } págs.
stats-compact-min = { $minutes } min
stats-compact-pages = { $pages } pág.
stats-daily-goal-heading = Objetivo diario de lectura
stats-daily-goal-label = Objetivo diario
stats-day-empty = Sin lectura registrada este día.
stats-day-summary = { $duration } · { $pages } · { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
        [one] { $count } día
       *[other] { $count } días
    }
stats-days-compact = { $days } d
stats-empty-note = Lee unas páginas y aquí aparecerán tiempo, rachas e historial.
stats-empty-title = Sin estadísticas de lectura
stats-filter-all = Todos
stats-filter-finished = Terminados
stats-finished-date = Terminado: { $date }
stats-finished-on = Terminado el { $date }
stats-first-read = Primera lectura: { $date }
stats-goal-kind-pages = Páginas
stats-goal-kind-time = Tiempo
stats-goal-left = Quedan { $duration }
stats-goal-met = Objetivo cumplido
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } página
       *[other] { $formatted } páginas
    }
stats-goal-pages-left =
    { $count ->
        [one] Queda { $formatted } página
       *[other] Quedan { $formatted } páginas
    }
stats-goal-pages-pill =
    { $count ->
        [one] Objetivo: { $goal } página
       *[other] Objetivo: { $goal } páginas
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] Hoy: { $done } / { $goal } página
       *[other] Hoy: { $done } / { $goal } páginas
    }
stats-goal-pill = Objetivo: { $goal }
stats-goal-today-progress = Hoy: { $done } / { $goal }
stats-group-by-book = Agrupar por libro
stats-kpi-avg-day = Media / día de lectura
stats-kpi-books-finished = Libros terminados
stats-kpi-days-read = Días leídos
stats-kpi-pages-read = Páginas leídas
stats-kpi-reading-pace = Ritmo de lectura
stats-kpi-time-read = Tiempo leído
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
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } de { $year }
stats-reading-sessions = Sesiones de lectura ({ $count })
stats-removed-from-library = Eliminado de la biblioteca
stats-removed-tag = Eliminado
stats-reset = Restablecer
stats-reset-book = Restablecer
stats-reset-book-title = ¿Restablecer estadísticas de lectura?
stats-reset-book-message = Se borrarán el tiempo, las páginas y las sesiones de lectura de { $title }. Las fechas de finalización se conservan. Esta acción no se puede deshacer.
stats-reset-done = Estadísticas de lectura restablecidas
stats-reset-error = No se pudieron restablecer las estadísticas de lectura
stats-save-goal-error = No se pudo guardar el objetivo
stats-save-setting-error = No se pudo guardar el ajuste
stats-sessions-count =
    { $count ->
        [one] { $count } sesión
       *[other] { $count } sesiones
    }
stats-set-goal = Fijar objetivo
stats-short-hours = { $hours } h
stats-short-hours-min = { $hours } h { $minutes } m
stats-short-kpages = { $thousands } mil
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
stats-under-min-short = < 1 m
stats-untimed-finished = Marcado como leído. No se registró tiempo de lectura en Verso (importado o marcado como leído anteriormente).
stats-untimed-finished-on = Marcado como leído el { $date }. No se registró tiempo de lectura en Verso (importado o marcado como leído anteriormente).
stats-untitled = Sin título
stats-zero-mins = 0 min

## Wi-Fi Transfer Web App (#27)

web-book-added = «{ $title }» añadido.
web-book-added-as = «{ $title }» añadido (como { $filename }).
web-book-dnf = abandonado
web-book-dnf-progress = abandonado · { $percent }%
web-book-done = terminado
web-book-done-rereading = terminado · releyendo { $percent }%
web-book-download-title = Descargar { $name }
web-book-finished-title = Terminado el { $date }
web-book-invalid-header = { $name }: no es un { $format } válido. Usa Archivos para otros tipos.
web-book-new = nuevo
web-book-unsupported = { $name }: solo admite EPUB, PDF, FB2, CBZ, CBT, MD y TXT. Usa Archivos.
web-book-word = libro
web-books-drop = Suelta libros aquí, o
web-books-empty = Aún no hay libros en la biblioteca.
web-books-formats = Admite .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown y .txt.
web-books-group-loose = Libros sueltos
web-books-group-root-loose = { $root } (sueltos)
web-books-readonly = Solo lectura hasta reiniciar Verso por cambios en Archivos. Toca Listo en el { $device } y luego Reiniciar.
web-books-search-empty = Ningún libro coincide con «{ $query }».
web-cancel = Cancelar
web-catalog-add = Añadir catálogo
web-catalog-address = Dirección
web-catalog-confirm-delete = Esto elimina el catálogo de Verso. Los libros descargados permanecerán en la biblioteca.
web-catalog-delete-failed = No se pudo eliminar el catálogo.
web-catalog-edit = Editar { $name }
web-catalog-empty = Aún no hay catálogos. Añade uno para descargar libros desde este { $device } por Wi-Fi.
web-catalog-http-hint = Este catálogo no está cifrado: tus credenciales pueden leerse en la red.
web-catalog-name = Nombre
web-catalog-password = Contraseña
web-catalog-password-hint = La contraseña no volverá a mostrarse: déjala vacía para conservar la guardada. Esta página no está cifrada, así que otros usuarios en la red podrían leerla: introdúcela solo en una red de confianza.
web-catalog-password-placeholder = Guardada (vacío para conservar)
web-catalog-preset = Preajuste
web-catalog-readonly = Solo lectura hasta reiniciar Verso por cambios en Archivos. Toca Listo en el { $device } y luego Reiniciar.
web-catalog-remove = Eliminar
web-catalog-save = Añadir catálogo
web-catalog-save-edited = Catálogo guardado.
web-catalog-save-failed = No se pudo guardar el catálogo.
web-catalog-saved = «{ $name }» añadido.
web-catalog-username = Usuario
web-choose-dest-first = Elige antes una carpeta de destino.
web-choose-files = Elegir archivos
web-close = Cerrar
web-confirm-delete-all-title = ¿Borrar todo de «{ $name }»?
web-confirm-delete-book = Borra el libro y su progreso del { $device }.
web-confirm-delete-dict = Borra el diccionario y su caché de Verso.
web-confirm-delete-file = Borra el archivo del { $device }.
web-confirm-delete-folder-fallback = Borra la carpeta y todo su contenido.
web-confirm-delete-koreader = Borra KOReader, ajustes, progreso y resaltados. Irreversible.
web-confirm-delete-library = Es o contiene una carpeta de biblioteca: borra sus libros y progreso. Irreversible.
web-confirm-delete-link = Quita el enlace del { $device } (no borra el destino).
web-confirm-delete-shot = Borra la captura del { $device }.
web-confirm-delete-title = ¿Borrar «{ $name }»?
web-create = Crear
web-deepl-key-hint = Claves gratis (hasta 500.000 car./mes en deepl.com) acaban en :fx; Pro se detecta solo. Idiomas sin soporte usan Google. Se guarda solo en { $device } y no va en informes. Página sin cifrar: úsala en redes de confianza.
web-deepl-key-label = Clave API de DeepL
web-deepl-key-placeholder = Pega clave API de DeepL (gratis acaban en :fx)
web-deepl-key-removed = Clave API de DeepL eliminada.
web-deepl-key-saved = Clave de DeepL guardada y activada.
web-deepl-paste-first = Pega primero una clave API de DeepL.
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
web-deleted-item = «{ $name }» eliminado.
web-dict-fallback-name = diccionario
web-dict-incomplete = Archivos del diccionario incompletos.
web-dict-installed = { $name } instalado.
web-dict-start-failed = No se pudo iniciar la subida.
web-dict-unpacking = desempaquetando…
web-dict-unsupported-archive = { $name }: archivo comprimido no compatible. Descomprime o usa .zip, .tar.gz o .tar.bz2.
web-dict-unsupported-file = { $name }: envía .zip, .tar.gz, .tar.bz2 o StarDict sueltos. Usa Archivos.
web-dict-upload-cancelled = Subida cancelada.
web-dict-upload-incomplete = Subida incompleta. Reinténtalo.
web-dict-words =
    { $count ->
        [one] { $formatted } palabra
       *[other] { $formatted } palabras
    }
web-dicts-drop = Suelta un paquete StarDict o archivos aquí, o
web-dicts-empty = Sin diccionarios instalados.
web-dicts-formats = Admite .zip, .tar.gz, .tar.bz2 o .ifo/.idx/.dict/.syn sueltos.
web-dicts-installed =
    { $count ->
        [one] { $count } diccionario instalado
       *[other] { $count } diccionarios instalados
    }
web-dismiss = Descartar
web-download = Descargar
web-download-all-zip = Descargar todo (.zip)
web-download-label = Descargar { $name }
web-enter-name = Introduce un nombre.
web-files-drop = Suelta archivos aquí, o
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
web-files-live-note = Aplica al reiniciar Verso: toca Listo en { $device } y luego Reiniciar. La biblioteca queda en solo lectura.
web-restart-first = Reinicia Verso para aplicar cambios: toca Listo en { $device }.
web-files-show-hidden = Mostrar archivos ocultos
web-files-shortcut-books = Libros
web-files-shortcut-fonts = Fuentes
web-files-shortcut-dictionaries = Diccionarios
web-files-shortcut-exports = Exportaciones
web-files-shortcut-screenshots = Capturas
web-files-shortcut-sleep = Imágenes de suspensión
web-files-shortcut-reports = Informes
web-files-shortcut-everything = Todo
web-folder-create-failed = No se pudo crear la carpeta.
web-folder-created = Carpeta «{ $name }» creada.
web-folder-empty = Carpeta vacía.
web-folder-holds = Contiene { $files } y { $folders } ({ $size }). Se borrará todo.
web-folder-holds-more = Contiene más de { $files } y { $folders } ({ $size }). Se borrará todo.
web-folder-name-placeholder = Nombre de carpeta
web-folder-open-failed = No se pudo abrir la carpeta.
web-folder-readonly = Carpeta de solo lectura.
web-footer-source = Código fuente (AGPLv3)
web-gone-body = Abre Transferencia Wi-Fi en { $device } y recarga esta página.
web-gone-title = Transferencia Wi-Fi detenida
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
web-hl-download-label = Descargar resaltados de { $name }
web-hl-download-title = Descargar resaltados en Markdown
web-hl-empty = Sin resaltados aún.
web-hl-notes-count =
    { $count ->
        [one] { $count } nota
       *[other] { $count } notas
    }
web-hl-preview-bookmark = Marcador
web-hl-preview-error = No se pudieron cargar los resaltados.
web-hl-preview-label = Vista previa de resaltados de { $name }
web-hl-preview-loading = Cargando resaltados…
web-hl-preview-note = Nota
web-hl-preview-title = Vista previa de resaltados
web-hl-preview-untitled = Sin título
web-hl-preview-untitled-chapter = Capítulo sin título
web-hl-search-empty = Ningún libro resaltado coincide con «{ $query }».
web-hl-style-highlight = Resaltado
web-hl-style-strikethrough = Tachado
web-hl-style-underline = Subrayado
web-kept-existing = Se conservó el archivo existente: { $name }.
web-login-busy = Espera un momento y reinténtalo.
web-login-locked = Demasiados códigos incorrectos. Acceso bloqueado: en el { $device }, toca Listo y vuelve a abrir Transferencia Wi-Fi para obtener un nuevo código.
web-login-new-code = Demasiados intentos. Nuevo código en { $device }.
web-login-wrong = Código incorrecto. Revísalo en { $device }.
web-more-queued =
    { $count ->
        [one] { $count } más en cola
       *[other] { $count } más en cola
    }
web-move = Mover
web-move-confirm-title = ¿Mover «{ $name }»?
web-move-dialog-title = Mover «{ $name }»
web-move-failed = No se pudo mover.
web-move-here = Mover aquí
web-move-label = Mover { $name }
web-needs-documents-move = { $device } guarda libros en «documents»; si la mueves, Inicio no los hallará.
web-needs-documents-rename = { $device } guarda libros en «documents»; si la renombras, Inicio no los hallará.
web-needs-koreader-move = KOReader requiere esta carpeta; si la mueves, no abrirá.
web-needs-koreader-rename = KOReader requiere esta carpeta; si la renombras, no abrirá.
web-needs-library-move = Es o contiene una carpeta de biblioteca; si la mueves, añádela en Ajustes → Biblioteca.
web-needs-library-rename = Es o contiene una carpeta de biblioteca; si la renombras, añádela en Ajustes → Biblioteca.
web-new-folder-btn = + Nueva carpeta
web-new-folder-label = Nombre de la nueva carpeta
web-new-name-label = Nuevo nombre
web-no-folders-here = Sin carpetas aquí.
web-ok = Aceptar
web-provider-google = Google Translate
web-readonly = Solo lectura
web-rename = Renombrar
web-rename-confirm-title = ¿Renombrar «{ $name }»?
web-rename-dialog-title = Renombrar «{ $name }»
web-rename-failed = No se pudo renombrar.
web-rename-label = Renombrar { $name }
web-replace = Reemplazar
web-replace-body = Ya existe un archivo con este nombre aquí.
web-replace-title = ¿Reemplazar «{ $name }»?
web-save = Guardar
web-save-to = Guardar en:
web-search-books-label = Buscar libros
web-search-books-placeholder = Buscar libros…
web-search-highlighted-label = Buscar libros con resaltados
web-settings-catalogs = Catálogos
web-settings-sync = Sincronización
web-settings-translation = Traducción
web-shot-close = Cerrar vista previa
web-shot-next = Captura siguiente
web-shot-prev = Captura anterior
web-shot-view = Ver { $name }
web-shot-viewer-label = Vista previa: flechas izq./der. para navegar, Escape para cerrar
web-shots-count =
    { $count ->
        [one] { $count } captura
       *[other] { $count } capturas
    }
web-shots-empty = Sin capturas aún. Toca Captura en el panel superior de { $device } (3 s).
web-signin-code-label = Código
web-signin-connect = Conectar
web-signin-prompt = Introduce el código de { $device }.
web-signin-warning = Página sin cifrar: usa Transferencia Wi-Fi solo en redes de confianza.
web-size-b = { $value } B
web-size-gb = { $value } GB
web-size-kb = { $value } KB
web-size-mb = { $value } MB
web-status-battery = { $percent }% batería
web-status-battery-charging = { $percent }% batería, cargando
web-status-free = { $size } libres
web-sync-address = Dirección del servidor
web-sync-address-needs-password = Vuelve a introducir la contraseña para el nuevo servidor.
web-sync-enter-password = Introduce primero la contraseña.
web-sync-http-hint = Servidor sin cifrar: credenciales y posiciones visibles en la red.
web-sync-koreader-hint = { $device } usa el servidor público de KOReader; no se usa esta dirección.
web-sync-crosspoint-hint = { $device } usa el servidor alojado de CrossPoint; no se usa esta dirección.
web-sync-login = Acceso de sincronización
web-sync-mode-off = Sincronización desactivada. Actívala en { $device }: Ajustes → Lectura → Sincronización.
web-sync-mode-on = Activa/desactiva y elige servidor en { $device }: Ajustes → Lectura → Sincronización.
web-sync-password = Contraseña
web-sync-password-hint = Solo se guarda el hash en { $device } y no vuelve a verse; déjalo vacío para mantenerla. Sin cifrar: úsalo en redes de confianza.
web-sync-password-placeholder = Guardada (vacío para conservar)
web-sync-readonly = Solo lectura hasta reiniciar Verso por cambios en Archivos. Toca Listo en el { $device } y luego Reiniciar.
web-sync-save-failed = No se pudieron guardar los ajustes de sincronización.
sync-web-address-too-long = Dirección demasiado larga.
sync-web-address-spaces = La dirección no puede llevar espacios.
sync-web-address-scheme = Empieza con https:// o http://.
sync-web-address-needs-password = Vuelve a introducir la contraseña para el nuevo servidor.
sync-web-invalid-username = Usuario no válido.
sync-web-password-empty = Introduce una contraseña.
sync-web-password-too-long = Contraseña demasiado larga.
web-sync-saved = Acceso guardado. Toca Probar conexión en { $device }.
web-sync-username = Usuario
web-tab-books = Libros
web-tab-dictionaries = Diccionarios
web-tab-files = Archivos
web-tab-highlights = Resaltados
web-tab-screenshots = Capturas
web-tab-settings = Ajustes
web-translate-hint-deepl = DeepL ({ $tier }) activo en idiomas compatibles; el resto usa Google Translate.
web-translate-hint-deepl-no-key = DeepL elegido sin clave; usará Google Translate hasta pegar una.
web-translate-hint-google = Google Translate activo sin clave API.
web-translate-readonly = Solo lectura hasta reiniciar Verso por cambios en Archivos. Toca Listo en el { $device } y luego Reiniciar.
web-translate-save-failed = No se pudieron guardar los ajustes de traducción.
web-translate-switched-deepl = Cambiado a DeepL.
web-translate-switched-google = Cambiado a Google Translate.
web-translation-provider = Proveedor de traducción
web-upload-cancelled = { $name } cancelado.
web-upload-failed-status = Error al subir ({ $status }).
web-upload-incomplete = { $name }: subida incompleta. Reinténtalo.
web-uploaded-file = { $name } subido.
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
text-sheet-word-spacing-cap = ESPACIADO DE PALABRAS
text-sheet-word-spacing = Espaciado de palabras
text-sheet-alignment-cap = ALINEACIÓN
text-sheet-paragraphs-cap = PÁRRAFOS
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Espaciado
text-sheet-paragraph-spacing-cap = ESPACIADO DE PÁRRAFOS
text-sheet-hyphenation = Separación silábica
text-sheet-book-styles = Estilos del libro
text-sheet-book-margins = Márgenes del libro
text-sheet-align-book = Libro
text-sheet-align-left = Izquierda
text-sheet-align-justify = Justificado
text-sheet-para-book = Libro
text-sheet-para-indent = Sangría
text-sheet-para-spaced = Espaciado
text-sheet-para-both = Ambos
text-sheet-pt = { $value } pt
font-publisher = Fuente de la editorial
font-inter-default = Inter (predeterminada)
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
layout-progress-off = Desactivada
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
layout-tap-slot-hint = Toca un hueco para cambiar qué muestra
reader-opening-book = Abriendo libro
reader-laying-out = Maquetando…
reader-book-fallback = Libro
reader-save-place-error = No se pudo guardar tu posición
reader-save-text-error = No se pudieron guardar los ajustes de texto
reader-open-picture-error = No se pudo abrir esta imagen
reader-no-panels-found = No hay viñetas en esta página
reader-select-text-error = No se pudo seleccionar texto
reader-highlight-style-error = No se pudo guardar el estilo de resaltado
reader-save-dict-set-error = No se pudo guardar el conjunto de diccionarios
reader-save-wiki-lang-error = No se pudo guardar el idioma de Wikipedia
reader-save-translate-lang-error = No se pudo guardar el idioma de traducción
reader-save-translate-service-error = No se pudo guardar el servicio de traducción
reader-save-card-size-error = No se pudo guardar el tamaño de tarjeta
reader-back-previous = Volver a tu posición anterior
reader-back-page = Volver a pág. { $page }
end-read-in = Leído en { $time }
end-read-in-days =
    Leído en { $time } en { $days } { $days ->
        [one] día
       *[other] días
    }
end-undo = Deshacer
end-home = Inicio
end-next-book = Siguiente: { $title }
end-finished = Terminado
offer-lost = No se halló tu posición de KOReader; abierto al inicio.
offer-another-device = Otro dispositivo
offer-card-title = { $device }: pág. { $page } · { $percent }%
offer-ahead = Más adelante
offer-behind = Más atrás
offer-ahead-at = { $age } · más adelante
offer-behind-at = { $age } · más atrás
offer-go-there = Ir allí
offer-stay-here = Quedarse aquí
sync-pill-go-there = { $device }: pág. { $page } · Ir allí
image-fit = Ajustar
bookmark-remove-title = ¿Quitar marcador y nota?
bookmark-remove-several-message = Hay varios marcadores aquí y uno tiene nota; se borrará al quitarlos.
bookmark-remove-one-message = Este marcador tiene nota; se borrará al quitarlo.
bookmark-remove-action = Quitar
search-title = Buscar en el libro
search-placeholder = Palabra o frase
search-submit = Buscar
search-return = Volver
search-return-page = Volver a pág. { $page }
search-result-page = { $chapter } · pág. { $page }
search-results = Resultados
search-show-bar = Mostrar barra
search-counter = { $current } de { $total }
search-prompt = Escribe palabra o frase
search-error = Error al buscar: { $error }
search-searching = Buscando… { $percent }%
search-searching-matches =
    { $count ->
        [one] { $count } coincidencia
       *[other] { $count } coincidencias
    } · { $percent }%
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
notes-not-ready = Resaltados aún no listos; reinténtalo en un momento.
notes-highlight-missing = Este resaltado ya no está aquí.
notes-filter-all = Todo
notes-filter-highlights = Resaltados
notes-filter-bookmarks = Marcadores
notes-import-button = Importar desde KOReader
notes-export = Exportar
notes-exporting = Exportando…
notes-exported-to = Exportado a { $path }
notes-export-error = No se pudo exportar: { $error }
notes-jump-passage = Ir al pasaje
notes-jump-page = Ir a la página
notes-remove = Eliminar
notes-add-note = Añadir nota
notes-edit-note = Editar nota
notes-delete-note = Eliminar nota
notes-adjust = Ajustar
notes-retry-saving = Reintentar guardado
notes-koreader-path-placeholder = Ruta de metadatos de KOReader
notes-write-placeholder = Escribe una nota
notes-locating = Localizando…
notes-unresolved = Sin resolver
notes-row-note = Nota: { $note }
notes-blank-page = Página sin texto
notes-page-short = pág. { $page }
notes-page-with-book = pág. { $screen } (libro { $book })
notes-no-color-highlights = Sin resaltados { $color }
notes-empty-highlights = Sin resaltados aún
notes-empty-bookmarks = Sin marcadores aún
notes-empty-all = Sin resaltados ni marcadores
notes-loading = Cargando notas…
notes-load-error = No se pudieron cargar resaltados: { $error }
notes-saved = Guardado
notes-saved-after-retry = Guardado tras reintentar
notes-save-error = No se pudieron guardar resaltados y notas: { $error }
notes-bookmark-error = No se pudo marcar la página: { $error }
notes-limit-note = Máximo { $limit } caracteres por nota.
notes-import-validating = Leyendo y validando…
notes-import-error =
    Error al previsualizar: { $error }

    Previsualiza de nuevo para continuar.
notes-import-path-changed = Cambió la ruta; previsualiza el archivo nuevo.
notes-import-choose-file = Elige metadata.epub.lua y previsualiza la importación.
notes-import-confirm = Confirmar importación
notes-import-preview = Previsualizar importación
notes-import-text-changed = Cambió el diseño; previsualiza de nuevo.
notes-import-highlights-changed = Cambiaron los resaltados; previsualiza de nuevo.
notes-import-summary =
    Nuevos: { $highlights ->
        [one] { $highlights } resaltado
       *[other] { $highlights } resaltados
    }, { $bookmarks ->
        [one] { $bookmarks } marcador
       *[other] { $bookmarks } marcadores
    } · { $duplicates } ya importados · { $unresolved } sin resolver · { $unsupported } no admitidos
notes-import-unresolved-highlights = Sin resolver: se importan sin página.
notes-import-unresolved-bookmarks = Sin resolver: se omiten.
notes-import-one-way = En un sentido; no modifica KOReader.
extend-previous = Anterior
extend-next = Siguiente
extend-done = Listo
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
book-stats-pace = Ritmo de lectura: { $pace } palabras/min
book-stats-pages-read = Páginas leídas: { $pages }
book-stats-time-read = Tiempo leído: { $duration }
book-status-did-not-finish = Abandonado
book-status-finished = Terminado
book-status-new = Nuevo
book-status-rereading = releyendo { $percent }%
home-card-library = Biblioteca
home-card-stats = Estadísticas de lectura
home-card-stats-short = Estadísticas
home-choose-folders = Elegir carpetas
home-continue-reading = Seguir leyendo
home-crash-details = Detalles
home-crash-help = Cópialo en Transferencia Wi-Fi → Archivos → Informes (o USB) y adjúntalo. Para más datos: Ajustes → Ayuda → Crear informe.
home-crash-notice = Verso se cerró inesperadamente; informe guardado.
home-crash-saved-to = Informe guardado en:
home-crash-title = Verso se cerró inesperadamente
home-finding-books = Buscando tus libros
home-finding-books-ellipsis = Buscando tus libros…
home-folder-missing = No se encuentra la carpeta de biblioteca (movida, renombrada o borrada).
home-no-books = Sin libros aún. Admite EPUB, PDF, FB2, cómics, Markdown y TXT.
home-open-library-prompt = Abre un libro desde Biblioteca para empezar
home-recent-heading = Libros recientes
home-send-books = Enviar libros por Wi-Fi
home-start-reading = Empezar a leer
home-stats-goal-met = Objetivo cumplido · { $amount } hoy
home-stats-goal-met-short = Objetivo cumplido hoy
home-stats-goal-min = { $done } / { $goal } hoy
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } pág.
       *[other] { $done }/{ $goal } págs.
    }
home-stats-goal-pages-today =
    { $count ->
        [one] { $done } / { $goal } página hoy
       *[other] { $done } / { $goal } páginas hoy
    }
home-stats-none-week = Nada esta semana
home-stats-none-yet = Sin lectura aún
home-stats-pages-week = { $amount } esta semana
home-stats-today = { $duration } hoy
home-stats-week = { $duration } esta semana
home-title = Inicio
home-update-action = Actualizar
home-update-available = Verso { $version } disponible
home-update-from-file = Verso { $version } desde un archivo
library-action-delete = Eliminar
library-action-delete-dots = Eliminar…
library-action-details = Detalles
library-action-folder-details = Detalles
library-action-mark-all-finished = Marcar todos terminados
library-action-mark-all-unfinished = Marcar todos no terminados
library-action-mark-dnf = Marcar abandonado
library-action-mark-finished = Marcar terminado
library-action-mark-unfinished = Marcar no terminado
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
library-action-select-all = Seleccionar todo
library-action-synopsis = Sinopsis
library-action-unpin = Desfijar de Inicio
library-add-books-hint = Añade libros y toca Refrescar.
library-clash-apply-all = Aplicar a los restantes
library-clash-book = «{ $name }» o sus datos de KOReader ya existen aquí.
library-clash-file = «{ $name }» ya existe aquí.
library-clash-folder = Ya existe una carpeta «{ $name }» aquí.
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
library-delete-book-body = Se borrará «{ $title }» y su progreso de este dispositivo.
library-delete-book-error = No se pudo eliminar: { $error }
library-delete-book-title = ¿Eliminar libro?
library-delete-books-with-progress =
    { $count ->
        [one] 1 libro y su progreso
       *[other] { $count } libros y su progreso
    }
library-delete-folder-body = Se borrará «{ $name }» y su contenido de este dispositivo: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] Se borrará la carpeta vacía «{ $name }» de este dispositivo.
        [1] Se borrarán «{ $name }» y su carpeta vacía de este dispositivo.
       *[other] Se borrarán «{ $name }» y sus { $count } carpetas vacías de este dispositivo.
    }
library-delete-folder-partial = { $error }. Eliminados { $books } antes de detenerse.
library-delete-folder-title = ¿Eliminar carpeta?
library-delete-selection-body = Se borrarán { $items } de este dispositivo.
library-delete-selection-title = ¿Eliminar selección?
library-delete-selection-with-folders = Se borrarán la selección y el contenido de sus carpetas: { $items }.
library-deleted-book-keep-sidecar = Borrado «{ $name }», pero quedó su carpeta de KOReader
library-deleted-items = Eliminados { $items }
library-deleted-items-sidecars = Eliminados { $items } (conservados datos KOReader de { $books })
library-deleted-name = «{ $name }» eliminado
library-deleted-partial-header = Eliminados { $deleted } de { $total }:
library-deleted-sidecars-stayed = Eliminados, pero quedaron datos de KOReader:
library-deleting = Eliminando…
library-deleting-items = Eliminando { $items }…
library-deletion-incomplete-title = Eliminación incompleta
library-empty = Vacía
library-empty-books = Sin libros aún
library-empty-folder = Carpeta vacía
library-empty-genres = Sin géneros (vienen de etiquetas EPUB, calibre o Markdown).
library-empty-group = Grupo vacío
library-empty-series = Sin series (vienen de metadatos EPUB, FB2 o calibre).
library-finding-books = Buscando libros
library-finding-books-ellipsis = Buscando libros…
library-folder-books-including-subfolders = { $books }, con subcarpetas
library-folder-created = Carpeta creada
library-folder-details-title = Detalles de la carpeta
library-folder-name-placeholder = Nombre de carpeta
library-folder-path = Ruta de carpeta
library-folder-renamed = Carpeta renombrada
library-go-to-page = Ir a la página
library-loading-states = Cargando estados…
library-mark-confirm-finished = Marcar terminado
library-mark-confirm-unfinished = Marcar no terminado
library-mark-folder-finished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» y subcarpetas como terminado? Se conserva la posición.
       *[other] ¿Marcar { $count } libros en «{ $name }» y subcarpetas como terminados? Se conserva la posición.
    }
library-mark-folder-finished-title = ¿Marcar carpeta terminada?
library-mark-folder-finished-unknown-body = ¿Marcar libros de «{ $name }» y subcarpetas como terminados? Se conserva la posición.
library-mark-folder-unfinished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» y subcarpetas como no terminado? Vuelve a tu posición.
       *[other] ¿Marcar { $count } libros en «{ $name }» y subcarpetas como no terminados? Vuelven a tu posición.
    }
library-mark-folder-unfinished-title = ¿Marcar carpeta no terminada?
library-mark-folder-unfinished-unknown-body = ¿Marcar libros de «{ $name }» y subcarpetas como no terminados? Vuelven a tu posición.
library-mark-group-finished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» como terminado? Se conserva la posición.
       *[other] ¿Marcar { $count } libros en «{ $name }» como terminados? Se conserva la posición.
    }
library-mark-group-finished-title = ¿Marcar todos terminados?
library-mark-group-finished-unknown-body = ¿Marcar libros de «{ $name }» como terminados? Se conserva la posición.
library-mark-group-unfinished-body =
    { $count ->
        [one] ¿Marcar 1 libro en «{ $name }» como no terminado? Vuelve a tu posición.
       *[other] ¿Marcar { $count } libros en «{ $name }» como no terminados? Vuelven a tu posición.
    }
library-mark-group-unfinished-title = ¿Marcar todos no terminados?
library-mark-group-unfinished-unknown-body = ¿Marcar libros de «{ $name }» como no terminados? Vuelven a tu posición.
library-marked-dnf = Marcado abandonado
library-marked-finished = Marcado terminado
library-marked-group-finished = Marcados { $books } en «{ $name }» como terminados
library-marked-group-partial = Error al guardar estado: { $error }. Marcados { $books }.
library-marked-group-unfinished = Marcados { $books } en «{ $name }» como no terminados
library-marked-unfinished = Marcado no terminado
library-marking-progress = Marcando «{ $name }»…
library-missing-folders-line1 =
    { $count ->
        [1] No se halla la carpeta { $paths } (movida, renombrada o borrada).
       *[other] No se hallan las carpetas { $paths } (movidas, renombradas o borradas).
    }
library-missing-folders-line2 =
    { $count ->
        [1] Elige carpetas de nuevo o toca Refrescar si volvió.
       *[other] Elige carpetas de nuevo o toca Refrescar si volvieron.
    }
library-move-cancelled =
    { $skipped ->
        [0] Movidos { $moved } de { $total }; resto sin mover
       *[other] Movidos { $moved } de { $total } · { $skipped } omitidos; resto sin mover
    }
library-move-failed-header =
    { $skipped ->
        [0] Movidos { $moved } de { $total } antes de detenerse.
       *[other] Movidos { $moved } de { $total } ({ $skipped } omitidos) antes de detenerse.
    }
library-move-incomplete-title = Movimiento incompleto
library-move-partial-toast = Movidos { $moved } de { $total } antes de detenerse
library-moved-items =
    { $skipped ->
        [0] Movidos { $items }
       *[other] Movidos { $items } · { $skipped } omitidos
    }
library-new-folder-title = Nueva carpeta
library-no-books-found-in = Sin libros en { $paths }.
library-no-books-short = Sin libros
library-open-book-removed = Libro eliminado
library-open-state-unreadable = No se pudo leer la posición guardada. Reinténtalo en un momento.
library-page-of = Página { $page } de { $pages }
library-paste-choose-dest = Elige carpeta de destino
library-paste-choose-other = Elige otra carpeta
library-paste-inside-moving = No se puede pegar dentro de la carpeta que se mueve
library-paste-or-cancel-first = Pega o cancela primero
library-pin-limit = Máximo { $max } libros fijados. Desfija uno antes.
library-pinned = Fijado en Inicio
library-removed-from-home = Quitado de Inicio
library-rename-button = Renombrar
library-rename-folder-title = Renombrar carpeta
library-row-dnf = Aband.
library-save-choices-error = No se pudo guardar orden y vista: { $error }
library-save-nav-error = No se pudo guardar navegación: { $error }
library-save-status-error = No se pudo guardar estado: { $error }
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
library-synopsis-empty = Sin sinopsis
library-synopsis-empty-sheet = Este libro no tiene sinopsis.
library-synopsis-error = No se pudo leer la sinopsis: { $error }
library-synopsis-title = Sinopsis
library-title = Biblioteca
library-unpinned = Desfijado de Inicio
library-updated = Biblioteca actualizada
library-view-label = Vista
library-view-list = Lista
library-view-tiles = Mosaico
