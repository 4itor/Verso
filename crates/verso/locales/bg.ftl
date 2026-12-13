### Verso UI Localization (Bulgarian)
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Български
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = Отказ
action-done = Готово
action-ok = ОК
action-reset-default = Възстановяване по подразбиране
action-save = Запазване
common-cancel = Отказ
common-cancelling = Отказване…
common-close = Затваряне
common-details = Подробности
common-ok = ОК
common-try-again = Опитайте отново
switch-off = Изкл.
switch-on = Вкл.

## Shared Formatting: Months & Dates

month-short-1 = яну
month-short-2 = фев
month-short-3 = мар
month-short-4 = апр
month-short-5 = май
month-short-6 = юни
month-short-7 = юли
month-short-8 = авг
month-short-9 = сеп
month-short-10 = окт
month-short-11 = ное
month-short-12 = дек
month-long-1 = януари
month-long-2 = февруари
month-long-3 = март
month-long-4 = април
month-long-5 = май
month-long-6 = юни
month-long-7 = юли
month-long-8 = август
month-long-9 = септември
month-long-10 = октомври
month-long-11 = ноември
month-long-12 = декември
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = януари
month-genitive-2 = февруари
month-genitive-3 = март
month-genitive-4 = април
month-genitive-5 = май
month-genitive-6 = юни
month-genitive-7 = юли
month-genitive-8 = август
month-genitive-9 = септември
month-genitive-10 = октомври
month-genitive-11 = ноември
month-genitive-12 = декември
date-release = { $day } { $month } { $year } г.
clock-date = { $day } { $month } { $year } г.
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } пр.об.
clock-pm = { $time } сл.об.
clock-since-today = днес в { $time }
clock-since-yesterday = вчера в { $time }
clock-since-month-day = на { $day } { $month }
clock-since-date = на { $day } { $month } { $year } г.
clock-ago-today = днес
clock-ago-yesterday = вчера
clock-ago-days =
    { $count ->
        [one] преди { $count } ден
       *[other] преди { $count } дни
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = < 1 мин
duration-min = { $minutes } мин
duration-hours = { $hours } ч
duration-hours-min = { $hours } ч { $minutes } мин
size-gb = { $value } ГБ
size-mb = { $value } МБ
book-series-number = { $series } · Книга { $number }
browse-folders = Папки
browse-all-books = Всички книги
browse-authors = Автори
browse-series = Серии
browse-genres = Жанрове
browse-status = Състояние
browse-count-folders =
    { $count ->
        [one] { $count } папка
       *[other] { $count } папки
    }
browse-count-books =
    { $count ->
        [one] { $count } книга
       *[other] { $count } книги
    }
browse-count-authors =
    { $count ->
        [one] { $count } автор
       *[other] { $count } автори
    }
browse-count-series =
    { $count ->
        [one] { $count } серия
       *[other] { $count } серии
    }
browse-count-genres =
    { $count ->
        [one] { $count } жанр
       *[other] { $count } жанра
    }
browse-count-groups =
    { $count ->
        [one] { $count } група
       *[other] { $count } групи
    }
status-reading = Чете се
status-unread = Непрочетена
status-finished = Прочетена
status-did-not-finish = Недочетена
library-unknown-author = Неизвестен автор
library-standalones = Самостоятелни
library-count-standalones =
    { $count ->
        [one] { $count } самостоятелна книга
       *[other] { $count } самостоятелни книги
    }
library-language-unknown = Неизвестен
library-language-detected = { $language } (разпознат)
library-language-detected-tagged = { $language } (разпознат; отбелязан { $tagged })
language-name-af = Африканс
language-name-ak = Акан
language-name-sq = Албански
language-name-am = Амхарски
language-name-ar = Арабски
language-name-hy = Арменски
language-name-az = Азербайджански
language-name-eu = Баски
language-name-be = Беларуски
language-name-bn = Бенгалски
language-name-bs = Босненски
language-name-br = Бретонски
language-name-bg = Български
language-name-my = Бирмански
language-name-ca = Каталонски
language-name-zh = Китайски
language-name-hr = Хърватски
language-name-cs = Чешки
language-name-da = Датски
language-name-nl = Нидерландски
language-name-en = Английски
language-name-eo = Есперанто
language-name-et = Естонски
language-name-fo = Фарьорски
language-name-fi = Фински
language-name-fr = Френски
language-name-fy = Фризийски
language-name-gl = Галисийски
language-name-ka = Грузински
language-name-de = Немски
language-name-el = Гръцки
language-name-gu = Гуджарати
language-name-he = Иврит
language-name-hi = Хинди
language-name-hu = Унгарски
language-name-is = Исландски
language-name-id = Индонезийски
language-name-ga = Ирландски
language-name-it = Италиански
language-name-ja = Японски
language-name-jv = Явански
language-name-kn = Каннада
language-name-kk = Казахски
language-name-km = Кхмерски
language-name-ko = Корейски
language-name-ky = Киргизки
language-name-lo = Лаоски
language-name-la = Латински
language-name-lv = Латвийски
language-name-lt = Литовски
language-name-lb = Люксембургски
language-name-mk = Македонски
language-name-ms = Малайски
language-name-ml = Малаялам
language-name-mt = Малтийски
language-name-mr = Маратхи
language-name-mn = Монголски
language-name-ne = Непалски
language-name-no = Норвежки
language-name-nb = Норвежки букмол
language-name-nn = Норвежки нюношк
language-name-oc = Окситански
language-name-or = Одия
language-name-fa = Персийски
language-name-pl = Полски
language-name-pt = Португалски
language-name-pa = Панджаби
language-name-ro = Румънски
language-name-ru = Руски
language-name-gd = Шотландски келтски
language-name-sr = Сръбски
language-name-sn = Шона
language-name-si = Сингалски
language-name-sk = Словашки
language-name-sl = Словенски
language-name-es = Испански
language-name-sw = Суахили
language-name-sv = Шведски
language-name-tl = Тагалог
language-name-tg = Таджикски
language-name-ta = Тамилски
language-name-tt = Татарски
language-name-te = Телугу
language-name-th = Тайландски
language-name-tr = Турски
language-name-tk = Туркменски
language-name-uk = Украински
language-name-ur = Урду
language-name-uz = Узбекски
language-name-vi = Виетнамски
language-name-cy = Уелски
language-name-yi = Идиш
language-name-zu = Зулу
sort-title = Заглавие
sort-author = Автор
sort-series = Серия
sort-recently-read = Наскоро четени
sort-recently-added = Наскоро добавени
bar-item-chapter-title = Заглавие на главата
bar-item-chapter-pages-left = Глава, оставащи стр.
bar-item-book-title = Заглавие на книгата
bar-item-author = Автор
bar-item-pages-left = Оставащи стр.
bar-item-page-in-chapter = Страница в главата
bar-item-time-left-chapter = До края на главата
bar-item-percent = Процент
bar-item-page-total = Страница / общо
bar-item-book-page = Страница в книгата
bar-item-time-left-book = До края на книгата
bar-item-clock-24 = Часовник (24 ч)
bar-item-clock-12 = Часовник (12 ч)
bar-item-battery = Батерия
battery-level = { $percent }%
battery-level-charging = { $percent }% · Зарежда се
reader-bar-pages-left =
    { $count ->
        [one] остава { $count } страница
       *[other] остават { $count } страници
    }
# Pages left after the chapter title in "Chapter and pages left"; keep it short.
reader-bar-chapter-pages-left =
    { $count ->
        [one] ост. { $count } стр.
       *[other] ост. { $count } стр.
    }
reader-bar-time-left-chapter = { $time } до края на главата
reader-bar-time-left-book = { $time } до края на книгата
annotation-style-highlight = Маркиране
annotation-style-underline = Подчертаване
annotation-style-strikethrough = Зачертаване
color-yellow = Жълто
color-orange = Оранжево
color-blue = Синьо
color-pink = Розово
color-green = Зелено
auto-rotate-off = Изкл.
auto-rotate-portrait = Портрет
auto-rotate-landscape = Пейзаж
auto-rotate-all = Всички

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = Wi-Fi е изключен. Включете го, за да проверите.
update-err-not-connected = Wi-Fi още не се е свързал с мрежа.
update-err-no-connection = Не може да се свърже с Wi-Fi. Проверете дали има запазена мрежа в обхват.
update-err-timeout = Сървърът за актуализации отговаря твърде дълго.
update-err-unreachable = Сървърът за актуализации е недостъпен. Мрежата има ли връзка с интернет?
update-err-tls = Не може да се установи защитена връзка. Проверете датата и часа на { $device }.
update-err-not-found = На сървъра за актуализации не е намерена версия.
update-err-http-status = Сървърът за актуализации има проблем (грешка { $code }).
update-err-too-large = Сървърът за актуализации изпрати неочаквано голям файл.
update-err-insecure = Адресът за актуализации не е защитен (HTTPS).
update-err-fetch-other = Информацията за версията не може да бъде изтеглена.
update-err-no-keys = Тази компилация няма ключове за версии, затова не може да проверява.
update-err-needs-newer = Тази версия изисква по-нов Verso. Инсталирайте я ръчно.
update-err-manifest = Информацията за версията е повредена.
update-err-unsigned = Версията не е подписана от Verso и затова е пренебрегната.
update-err-stale = Сървърът предложи по-стара версия от предишната и затова тя е пренебрегната.
update-err-unread = Записите за актуализации на Verso не могат да бъдат прочетени. Опитайте отново след минута.
update-err-unknown = Последната проверка е неуспешна.
update-status-checking = Проверява се…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = Опит { $tried }: { $error }
update-status-error-checked = { $error } Последна проверка { $checked }.
update-status-error-tried-checked = Опит { $tried }: { $error } Последна проверка { $checked }.
update-status-available = Verso { $version } е наличен, { $size } за изтегляне.
update-status-available-checked = Verso { $version } е наличен, { $size } за изтегляне. Проверено { $checked }.
update-status-available-skipped = Verso { $version } е наличен, { $size } за изтегляне. Пропуснахте го.
update-status-available-skipped-checked = Verso { $version } е наличен, { $size } за изтегляне. Пропуснахте го. Проверено { $checked }.
update-status-up-to-date = Актуален. Проверено { $checked }.
update-status-never-checked = Още не е проверявано.
update-dl-title-wifi-off = Wi-Fi е изключен
update-dl-title-not-connected = Wi-Fi не е свързан
update-dl-title-no-connection = Не може да се свърже с Wi-Fi
update-dl-title-tls = Не може да се установи защитена връзка
update-dl-title-server = Сървърът за актуализации е недостъпен
update-dl-title-verification = Актуализацията не премина проверка
update-dl-title-refused = Тази актуализация не може да се инсталира
update-dl-title-unread = Записите за актуализации не могат да се прочетат
update-dl-title-low-battery = Батерията е слаба
update-dl-title-no-space = Няма достатъчно място
update-dl-title-up-to-date = Вече е актуален
update-dl-title-newer = Излезе по-нова версия
update-dl-title-update-first = Първо актуализирайте Verso
update-dl-title-already-installed = Вече е инсталирано
update-dl-title-unavailable = Не е налично
update-dl-title-already-removed = Вече е премахнато
update-dl-title-stopped = Изтеглянето е спряно
update-dl-title-save = Актуализацията не може да се запази
update-dl-title-cancelled = Актуализацията е отказана
update-dl-err-wifi-off = Включете Wi-Fi от Настройки → Wi-Fi и пренос и опитайте отново.
update-dl-err-not-connected = Wi-Fi е включен, но още не се е присъединил към мрежа. Опитайте отново след малко.
update-dl-err-manifest = Информацията за версията беше повредена, затова нищо не е изтеглено. Опитайте отново по-късно.
update-dl-err-unsigned = Версията не е подписана от Verso, затова нищо не е изтеглено.
update-dl-err-low-battery = Батерията е на { $percent }%. Заредете я до { $min }% или включете зарядно, за да актуализирате.
update-dl-err-no-space = Актуализацията изисква още { $size } място на { $device }. Премахнете няколко книги и опитайте отново.
update-dl-err-disk-full = Хранилището на { $device } се напълни по време на изтеглянето. Премахнете няколко книги и опитайте отново.
update-dl-err-up-to-date = Verso вече е актуален.
update-dl-err-release-changed = Междувременно излезе Verso { $version }. Актуализирайте отново, за да я получите.
update-dl-err-module-update-first = Това изтегляне изисква най-новия Verso. Актуализирайте Verso и опитайте отново.
update-dl-err-module-installed = Това изтегляне вече е инсталирано.
update-dl-err-module-unknown = Това изтегляне вече не се предлага.
update-dl-err-not-installed = Това изтегляне не е инсталирано.
update-dl-err-network = Изтеглянето беше прекъснато. Опитайте отново, за да продължи.
update-dl-err-damaged = Изтеглената актуализация беше повредена, затова нищо не е променено. Опитайте отново по-късно.
update-dl-err-storage = Актуализацията не може да се запази в хранилището на { $device }.
update-dl-err-cancelled = Актуализацията е отказана.
dict-dl-err-not-found = Списъкът с речници не е намерен на сървъра.
dict-dl-err-http-status = Сървърът за речници има проблем (грешка { $code }).
dict-dl-err-unreachable = Сървърът за речници е недостъпен. Мрежата има ли връзка с интернет?
dict-dl-err-catalog-newer = Списъкът с речници изисква по-нов Verso.
dict-dl-err-catalog-damaged = Списъкът с речници е повреден.
dict-dl-err-catalog-unsigned = Списъкът с речници не е подписан от Verso и затова е пренебрегнат.
dict-dl-err-stale = Сървърът изпрати по-стар списък с речници и затова той е пренебрегнат.
dict-dl-err-not-offered = Този речник вече не се предлага.
dict-dl-err-update-verso = Този речник изисква Verso { $version } или по-нов.
dict-dl-err-low-battery = Батерията е на { $percent }%. Заредете до { $min }% или включете зарядно.
dict-dl-err-no-space = Нужни са { $needed } свободно място, а има { $free }. Първо премахнете няколко книги или речника.
dict-dl-err-disk-full = Хранилището се напълни. Освободете място и опитайте отново.
dict-dl-err-download = Изтеглянето е спряно. Опитайте отново, за да продължи от мястото, на което е спряло.
dict-dl-err-damaged = Изтеглянето беше повредено, затова нищо не е инсталирано. Опитайте отново.
dict-dl-err-storage = Речникът не може да се запази: { $error }
dict-dl-err-not-installed = Този речник не е инсталиран.
dict-dl-err-cancelled = Отказано.
sync-err-unauthorized = Грешно потребителско име или парола
sync-err-forbidden = Сървърът отказа достъп
sync-err-too-many-requests = Сървърът е зает
sync-err-status = Сървърът отговори { $code }
sync-err-network = Сървърът е недостъпен: { $error }
sync-err-unreadable = Отговорът на сървъра не може да се прочете
sync-err-conflict = Друго устройство има по-нова позиция
sync-err-not-kept = Сървърът не запази позицията: проверете адреса и потребителското име
sync-err-off = Синхронизирането на напредъка е изключено
sync-err-no-login = Няма зададен вход за сървъра
sync-err-storage = Запазеното състояние на синхронизиране не може да се прочете
sync-addr-spaces = Адресът не може да съдържа интервали
sync-addr-scheme = Адресът трябва да започва с https:// или http://
translate-key-too-long = API ключът е твърде дълъг.
translate-key-invalid = Това не прилича на API ключ за DeepL.
net-err-wifi-off = Wi-Fi не може да се изключи
net-err-wifi-on = Wi-Fi не може да се включи
net-err-bluetooth-switch = Bluetooth не може да се превключи
net-err-bluetooth-on = Bluetooth не може да се включи
net-err-bluetooth-off = Bluetooth не може да се изключи
net-err-wifi-ssh = Wi-Fi или SSH не могат да се превключат
net-err-ssh-stop-wifi-on = SSH не може да се спре. Wi-Fi остава включен.
net-err-ssh-start = SSH не може да се стартира
net-err-ssh-stop = SSH не може да се спре
ssh-not-installed = Не е инсталиран ({ $path } липсва)
ssh-no-keys = Няма SSH ключове: добавете един в { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = Изход от Verso?
exit-button = Изход
exit-message = Ще се върнете към началния екран на { $device }.
exit-ssh-title = SSH все още работи
exit-ssh-message = SSH ще продължи да работи, след като Verso се затвори. Спрете го, за да затворите отдалечените връзки, или излезте и го оставете да работи.
exit-ssh-stopping = SSH се спира…
exit-stop-and-exit = Спиране и изход
exit-stop-ssh-failed = SSH не може да се спре. Опитайте отново или изберете Изход.
exit-dictionary-busy = Настройките на речника още се запазват. Опитайте отново след малко.
usb-title = USB е свързан
usb-message =
    { $device ->
        [Kindle] Verso държи книгите ви достъпни по време на зареждане. Излезте, за да прехвърлите книги от компютъра.
       *[other] Verso държи книгите ви достъпни по време на зареждане. Излезте към { $device }, за да се свържете с компютъра и да прехвърлите книги.
    }
usb-exit-button =
    { $device ->
        [Kindle] Изход за свързване с компютър
       *[other] Изход към { $device }
    }
usb-keep-reading = Продължаване на четенето
sleep-refused-downloading = Не може да заспи, докато се изтегля актуализация
sleep-refused-kept-awake = Не може да заспи, докато „Без заспиване“ е включено
sleep-refused-failed = { $device } не може да премине в режим на заспиване
report-saved = Отчетът е запазен: { $name }
report-failed = Отчетът за проблем не може да се създаде
report-sheet-title = Отчетът за проблем е запазен
report-sheet-saved =
    Запазен в:
    { $path }

    Копирайте го през Wi-Fi пренос → Файлове → Отчети (или през USB) и го приложете към доклад за грешка. Имената на книгите са премахнати.
screenshot-countdown =
    { $count ->
        [one] Екранна снимка след { $count } секунда — докоснете за отказ
       *[other] Екранна снимка след { $count } секунди — докоснете за отказ
    }
screenshot-still-saving = Предишната екранна снимка още се запазва
screenshot-save-failed = Екранната снимка не може да се запази
screenshot-saved = Екранната снимка е запазена: { $name }
screenshot-no-space = Няма достатъчно място за екранна снимка
screenshot-frozen = Не може да се запази, докато Verso се рестартира
toast-save-auto-rotate-failed = Автоматичното завъртане не може да се запази
toast-save-auto-brightness-failed = Автоматичната яркост не може да се запази
toast-save-dark-mode-failed = Тъмният режим не може да се запази
toast-save-page-animation-failed = Анимацията при обръщане на страница не може да се запази
toast-save-page-buttons-failed = Бутоните за страници не могат да се запазят
toast-save-orientation-failed = Ориентацията не може да се запази
toast-creating-report = Създава се отчет за проблем…
toast-sync-setup-first = Първо настройте синхронизирането на напредъка от Настройки
toast-syncing = Синхронизиране…
toast-synced = Синхронизирано
untested-title = Още не е тествано на { $device }
untested-message = Verso още не е тестван на { $model }. Ако нещо изглежда грешно, отидете на Настройки → Помощ → Създаване на отчет за проблем.
developer-title = За разработчици
developer-keep-awake = Без заспиване
developer-keep-awake-note = Няма неактивно заспиване, докато { $device } не се рестартира. Бутонът за захранване и калъфът за заспиване не работят междувременно.
developer-keep-awake-error = „Без заспиване“ не може да се промени

## Top Drawer & Rotation

tile-dark-mode = Тъмен режим
tile-orientation = Ориентация
tile-refresh = Опресняване
tile-transfer = Wi-Fi пренос
tile-transfer-short = Пренос
tile-settings = Настройки
tile-sleep = Заспиване
tile-exit = Изход
tile-report = Отчет
tile-page-animation = Анимация при обръщане
tile-swap-page-buttons = Размяна на бутоните
tile-sync = Синхронизиране на напредъка
tile-screenshot = Екранна снимка
tile-about = Информация
drawer-turning-on = Включване…
drawer-turning-off = Изключване…
drawer-auto = Авто
drawer-on = Вкл.
drawer-off = Изкл.
drawer-checking = Проверка…
drawer-unknown = Неизвестно
drawer-starting = Стартиране…
drawer-stopping = Спиране…
drawer-unavailable = Недостъпно
drawer-locked = Заключено
drawer-clear-screen = Изчистване на екрана
drawer-web-app = Уеб приложение
drawer-books-files = Книги и файлове
drawer-all-options = Всички опции
drawer-now = Сега
drawer-to-device = Към { $device }
drawer-problem-report = Отчет за проблем
drawer-ram-cpu = RAM и процесор
drawer-tile-animation = Анимация
drawer-tile-swap-keys = Размяна
drawer-tile-sync = Синхр.
drawer-in-seconds = След { $seconds } секунди
drawer-wifi-off = Wi-Fi е изключен
drawer-waiting-wifi = Изчакване на Wi-Fi…
drawer-light = Светлина
drawer-auto-brightness = Авто
drawer-warmth = Топлина
drawer-rotation = Завъртане
drawer-problems = Проблеми
orientation-portrait = Портрет
orientation-landscape = Пейзаж
orientation-flipped = Обърнато
orientation-upside-down = С главата надолу
orientation-left = Наляво
orientation-landscape-left = Пейзаж наляво
orientation-portrait-flipped = Портрет с главата надолу
orientation-landscape-flipped = Пейзаж с главата надолу
rotation-tap-top = Докоснете страната, която трябва да е отгоре.
rotation-auto-rotate = Автоматично завъртане
keyboard-search = Търсене
pager-counter = { $current } от { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = Този текст не може да се оформи: { $error }
contents-title = Съдържание
contents-leave-notes-out = Изключване на бележките от напредъка
contents-loading = Зареждане на съдържанието…
contents-empty = Тази книга няма съдържание
contents-count-in = Отчитане в напредъка
contents-leave-out = Изключване от напредъка
contents-page-position = стр. { $label }
footnote-title = Бележка
footnote-title-numbered = Бележка { $label }
footnote-go-to = Към бележката
footnote-empty = Тази бележка няма текст.
page-view-title = Изглед на страницата
page-view-view = Изглед
page-view-crop = Изрязване на полетата
page-view-contrast = Контраст
page-view-page = Страница
page-view-width = Ширина
page-view-columns = Колони
page-view-grid = Мрежа
page-view-panels = Панели
page-view-direction = Отдясно наляво

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = Хранилище на { $device }
folder-add-action = Добавяне на тази папка
folder-use-instead = Използване на тази папка вместо това
folder-overridden = Папките на библиотеката са зададени чрез VERSO_BOOKS.
folder-library-add-note = Книгите в тази папка и нейните подпапки ще се показват във вашата библиотека.
folder-library-narrow-note = Библиотеката ви ще показва само тази папка вместо { $outer }.
folder-library-already = Тази папка вече е във вашата библиотека.
folder-added = Добавена е { $name }
folder-library-uses = Библиотеката вече използва { $name }
folder-save-library-error = Папките на библиотеката не могат да се запазят
folder-picker-title = Добавяне на папка
folder-open-error = Тази папка не може да се отвори.
folder-up-to = Нагоре до { $folder }
folder-no-subfolders = Няма подпапки
folder-choice-no-books = Още няма книги на { $device }. Verso чете EPUB, PDF, FB2, TXT, комикси и Markdown, но не AZW3, KFX и MOBI на Amazon. Изпратете книги по Wi-Fi от компютър или телефон.
folder-choice-loose-cap = 1000+ книги са пръснати на най-горното ниво на { $device }, извън всяка папка, където Verso не търси. Преместете ги в папка през USB или с Файлове в Wi-Fi пренос.
folder-choice-loose =
    { $count ->
        [one] { $count } книга е пръсната на най-горното ниво на { $device }, извън всяка папка, където Verso не търси. Преместете я в папка през USB или с Файлове в Wi-Fi пренос.
       *[other] { $count } книги са пръснати на най-горното ниво на { $device }, извън всяка папка, където Verso не търси. Преместете ги в папка през USB или с Файлове в Wi-Fi пренос.
    }
folder-choice-zero-books = Няма книги
folder-choice-cap-books = 1000+ книги
folder-choice-books-count =
    { $count ->
        [one] { $count } книга
       *[other] { $count } книги
    }
folder-choice-koreader-home = Домашната папка на KOReader
folder-choice-looking = Търсене на книги на { $device }…
folder-choice-inside-chosen = Намира се в { $folder }, която е избрана
folder-choice-keep-one = Оставете поне една папка
dict-folder-verso-always = Това е папката за речници на Verso, която винаги е включена.
dict-folder-already = Вече е във вашите папки за речници като „{ $name }“.
dict-folder-max = Verso може да търси най-много в { $max } папки. Първо премахнете една.
dict-folder-search-note = Verso ще търси в тази папка и нейните подпапки за речници StarDict.
dict-folder-already-simple = Вече е във вашите папки за речници.
dict-folder-save-error = Папките за речници не могат да се запазят
dict-folders-title = Папки за речници
dict-folders-add-koreader = Добавяне на папката на KOReader
dict-folders-rescan = Повторно сканиране
dict-folders-downloads = Изтегляния
dict-folders-zero = Няма речници
dict-folders-count =
    { $count ->
        [one] { $count } речник
       *[other] { $count } речника
    }
dict-folders-not-installed = Не е инсталиран
dict-folders-not-found = Не е намерена
dict-folders-unreadable = Не всичко може да се прочете · { $count }
dict-folders-limit = Твърде много файлове · { $count }
dict-folders-always-included = Винаги включена · { $status }
dict-folders-limit-detail = Verso спря сканирането тук, затова може да липсват някои речници.
dict-folders-verso-detail = Verso винаги търси в собствената си папка. Копирайте речници StarDict тук, във всяка подпапка.
dict-folders-downloads-detail = Речниците от „Изтегляне на речници“ се инсталират тук. Премахвайте ги оттам.
dict-folders-list-heading = Речници:
dict-folders-config-error = Настройките на папките за речници не могат да се прочетат, затова се търси само в папката на Verso. Добавянето на папка ги замества. { $error }
dict-folders-note = Verso търси в тези папки и техните подпапки. Премахването на папка не изтрива нищо. Докоснете папка за подробности.
dict-folder-removed = Премахната е { $name }
ko-import-title = Импортиране от KOReader
ko-import-action = Импортиране
ko-import-read-failed = Данните на KOReader не могат да се прочетат.
ko-import-failed = Не може да се импортира от KOReader.
ko-import-save-failed =
    { $imported }, после не може да се запази: { $error }.

    Стартирайте импортирането отново, за да завършите останалото.
ko-import-scanning = Четене на данните на KOReader…
ko-import-scanning-progress = Четене на данните на KOReader… { $done } от { $total }
ko-import-importing-progress = Импортиране на напредъка… { $done } от { $total }
ko-import-importing-highlights = Импортиране на маркировките… { $done } от { $total }
ko-import-done-none = Нищо не е импортирано от KOReader
ko-import-done-progress =
    { $count ->
        [one] Импортиран е напредъкът от KOReader за { $count } книга
       *[other] Импортиран е напредъкът от KOReader за { $count } книги
    }
ko-import-done-highlights =
    { $count ->
        [one] Импортирани са маркировките от KOReader за { $count } книга
       *[other] Импортирани са маркировките от KOReader за { $count } книги
    }
ko-import-done-both =
    { $progress ->
        [one] Импортирани са напредъкът от KOReader за { $progress } книга и маркировките за { $highlights }
       *[other] Импортирани са напредъкът от KOReader за { $progress } книги и маркировките за { $highlights }
    }
ko-import-partial-progress =
    { $total ->
        [one] Импортиран е напредъкът на { $done } от { $total } книга
       *[other] Импортиран е напредъкът на { $done } от { $total } книги
    }
ko-import-partial-highlights =
    { $highlights-total ->
        [one] Импортирани са маркировките на { $highlights-done } от { $highlights-total } книга
       *[other] Импортирани са маркировките на { $highlights-done } от { $highlights-total } книги
    }
ko-import-partial-both =
    { $total ->
        [one] Импортирани са напредъкът на { $done } от { $total } книга
       *[other] Импортирани са напредъкът на { $done } от { $total } книги
    } и { $highlights-total ->
        [one] маркировките на { $highlights-done } от { $highlights-total } книга
       *[other] маркировките на { $highlights-done } от { $highlights-total } книги
    }
ko-import-empty = Не са намерени напредък или маркировки от KOReader.
ko-import-empty-note = KOReader пази напредъка и маркировките на всяка книга в папка .sdr до книгата.
ko-import-found-progress =
    { $count ->
        [one] Напредък от KOReader за { $count } книга:
       *[other] Напредък от KOReader за { $count } книги:
    }
ko-import-not-started =
    { $count ->
        [one] { "    " }{ $count } незапочната във Verso
       *[other] { "    " }{ $count } незапочнати във Verso
    }
ko-import-newer-ko =
    { $count ->
        [one] { "    " }{ $count } по-нова в KOReader
       *[other] { "    " }{ $count } по-нови в KOReader
    }
ko-import-newer-verso =
    { $count ->
        [one] { "    " }{ $count } по-нова във Verso (запазена)
       *[other] { "    " }{ $count } по-нови във Verso (запазени)
    }
ko-import-up-to-date =
    { $count ->
        [one] { "    " }{ $count } вече актуална
       *[other] { "    " }{ $count } вече актуални
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } отворена в четеца (пропусната)
       *[other] { "    " }{ $count } отворени в четеца (пропуснати)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } отбелязана като прочетена
       *[other] { "    " }{ $count } отбелязани като прочетени
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } отбелязана като недочетена
       *[other] { "    " }{ $count } отбелязани като недочетени
    }
ko-import-finished-and-dnf = { "    " }прочетени: { $finished }, недочетени: { $dnf }
ko-import-hl-count =
    { $count ->
        [one] { $count } маркировка
       *[other] { $count } маркировки
    }
ko-import-note-count =
    { $count ->
        [one] { $count } бележка
       *[other] { $count } бележки
    }
ko-import-bm-count =
    { $count ->
        [one] { $count } отметка
       *[other] { $count } отметки
    }
ko-import-with-highlights =
    { $books ->
        [one] { $books } книга с нови маркировки: { $kinds }
       *[other] { $books } книги с нови маркировки: { $kinds }
    }
ko-import-unreadable =
    { $count ->
        [one] { $count } нечетима книга: { $names }
       *[other] { $count } нечетими книги: { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] { $count } нечетима книга: { $names } и още { $more }
       *[other] { $count } нечетими книги: { $names } и още { $more }
    }
ko-import-note-up-to-date = Няма какво да се импортира: Verso вече има всичко.
ko-import-note-one-way = Импортът е еднопосочен: KOReader не се променя.

## Updates, Rollback & What's New

update-blocked = Стартирайте Verso нормално, за да инсталирате актуализации.
update-action = Актуализиране
update-later = По-късно
update-skip = Пропускане на тази версия
update-no-notes = Няма бележки за тази версия.
update-meta-line = { $size } за изтегляне · издадена { $date }
update-meta-two-lines =
    { $size } за изтегляне
    Издадена { $date }
update-whats-new = Какво е новото
update-title = Актуализация
downloads-title = Изтегляния
update-installing-module = Инсталира се { $name }
update-removing-module = Премахва се { $name }
update-waiting-check = Изчакване на приключването на проверката за актуализации…
update-refused-title = Не може да се рестартира
update-refused-body = Verso не можа да запази състоянието на четене, затова остана отворен. Актуализацията е изтеглена и ще се инсталира при следващия опит.
update-preparing = Подготовка…
update-downloading-progress = Изтегляне… { $done } от { $total }
update-checking-files = Проверка на изтеглените файлове…
update-updating = Актуализиране…
update-restarting = Рестартиране…
update-restarts-soon = Verso ще се рестартира след малко.
update-to-version = Актуализиране до { $version }
update-note-unchanged = Нищо не е променено: Verso { $version } остава инсталиран.
update-note-kept = Книгите, настройките и позициите ви за четене остават непроменени.
update-note-restarts = Verso се рестартира сам след края на изтеглянето. Книгите, настройките и позициите ви за четене остават непроменени.
go-back-title = Връщане към Verso { $version }?
go-back-confirm = Връщане
go-back-message = Verso ще се рестартира с версия { $previous } и повече няма да предлага { $current }. Книгите, настройките и позициите ви за четене остават непроменени.
go-back-going = Връщане…
rollback-reason-exit = Спря с грешка { $code } при стартиране.
rollback-reason-abort = Спря поради вътрешна грешка при стартиране.
rollback-reason-signal = Срина се при стартиране (сигнал { $signal }).
rollback-reason-hang = Не се отвори в рамките на две минути.
rollback-reason-interrupted = Беше прекъсната два пъти при стартиране, например от рестартиране.
rollback-reason-install = Файловете ѝ не можаха да бъдат поставени на място.
rollback-reason-other = Стартовият модул даде причина „{ $reason }“.
rollback-new-version = новата версия
rollback-previous-version = предишната версия
rollback-download-undone = Изтеглянето е отменено
rollback-module-requested = Промяната в изтеглянията ви беше отменена по ваше искане. { $version } остава инсталирана.
rollback-module-failed = Verso не стартира след промяната на изтеглянията ви, затова промяната беше отменена. { $version } остава инсталирана.
rollback-title-previous = Обратно към предишната версия
rollback-title-version = Обратно към Verso { $version }
rollback-summary-requested = Verso се върна към { $version } по ваше искане.
rollback-summary-failed = { $from } не стартира, затова Verso се върна към { $to }.
rollback-wont-offer-again = Повече няма да предлага { $version }.
whats-new-from = От Verso { $version }
whats-new-updated-title = Актуализирано до Verso { $version }
whats-new-title = Какво е новото във Verso { $version }

## Settings: Top-Level, Pages & Shared

settings-title = Настройки
settings-search-placeholder = Търсене в настройките
settings-no-match = Няма съвпадащи настройки
settings-save-failed = Не може да се запази: { $what }
settings-summary-lookup = Превод: { $translate }
settings-summary-help = Първоначална настройка, отчети за проблем и Информация
settings-summary-about = Модел, памет, хранилище и процесор
settings-page-about = Информация за { $device }
settings-page-reading = Четене
settings-page-display = Екран
settings-page-library = Библиотека
settings-page-lookup = Речници и превод
settings-page-wifi = Wi-Fi и пренос
settings-page-updates = Актуализации и изтегляния
settings-page-help = Помощ
settings-page-advanced = Разширени
settings-page-dark-mode = Тъмен режим
settings-page-sleep-screen = Екран за заспиване
settings-page-sleep-options = Изображения
settings-page-sleep-picture = Изображение за заспиване
settings-page-language = Език
settings-page-translate = Превод
settings-page-library-folders = Папки на библиотеката
settings-page-home = Начало
settings-page-covers = Корици
settings-page-progress-bars = Ленти за напредък
settings-page-top-drawer = Горен панел
settings-page-keyboard-layouts = Клавиатурни подредби
settings-page-text = Текст
settings-page-page-layout = Оформление на страницата
settings-page-pages = Страници
settings-page-tap-zones = Зони за докосване
settings-page-highlights = Маркировки
settings-page-text-files = Текстови файлове
settings-page-interface = Интерфейс
settings-page-interface-font = Шрифт на интерфейса
settings-page-progress-sync = Синхронизиране на напредъка
settings-page-sync-server = Сървър
settings-page-sync-options = Опции за синхронизиране
settings-page-refresh = Пълно опресняване
settings-page-catalogs = Каталози
settings-page-catalog-one = Каталог
settings-page-catalog-folder = Запазване на книги в
settings-page-catalog-preset = Предварителна настройка на каталога
settings-short-lookup = Речници
settings-short-updates = Актуализации
settings-short-about = Информация
settings-short-keyboard-layouts = Клавиатури
settings-short-sync-options = Опции за синхронизиране
settings-kw-display = екран, дисплей, ориентация
settings-kw-library = книги, местоположение, папки
settings-kw-lookup = справка, дефиниции, речници, превод
settings-kw-wifi = безжична, мрежа, пренос
settings-kw-updates = версия, надграждане, актуализации
settings-kw-help = поддръжка, грешка, отчет
settings-kw-dark-mode = нощ, инверсия, тъмен
settings-kw-sleep-screen = скрийнсейвър, тапет, корица, заспиване
settings-kw-sleep-options = скрийнсейвър, тапет, ред, побиране, фон, изображения, разбъркване, избрани
settings-kw-sleep-picture = скрийнсейвър, тапет, картина, снимка, изображение, избрано, фиксирано, единично
settings-kw-language = език, английски, руски, български, интерфейс
settings-kw-translate = deepl, google, превод
settings-kw-top-drawer = плочки, бързи настройки, панел
settings-kw-home = скорошни, статистика, статистика за четене, започване на четене
settings-kw-covers = миниатюри, значки, разтягане, съотношение, полета
settings-kw-progress-bars = четене, процент, точки
settings-kw-keyboard-layouts = писане, език, клавиатура, подредба
settings-kw-text = шрифт, гарнитура, размер, дебелина, удебелен, междуредие, разстояние между думите, контраст, подравняване, двустранно подравняване, абзаци, отстъп, пренасяне, стилове на книгата, css, типография
settings-kw-page-layout = полета, ленти, горна лента, долна лента, заглавна част, долна част, линия на напредъка, маркери на глави, лента на състоянието
settings-kw-pages = номера на страници, страница в книгата, издател, реални страници, номерация, бележки под линия, крайни бележки, бележки
settings-kw-tap-zones = докосване, обръщане на страници, левичари, половини, отметка, rtl, арабски, иврит, отдясно наляво
settings-kw-highlights = подчертаване, зачертаване, маркировки
settings-kw-text-files = txt, обикновен текст, readme
settings-kw-interface = външен вид, език, интерфейс
settings-kw-interface-font = гарнитура, потребителски интерфейс, менюта, inter
settings-kw-progress-sync = синхронизиране, bookorbit, koreader, crosspoint, сървър, kosync, позиция
settings-kw-sync-server = синхронизиране, bookorbit, koreader, crosspoint, kosync, адрес, вход, парола, подробности, заглавие, метаданни
settings-kw-sync-options = синхронизиране, отваряне, събуждане, интервал, wi-fi, батерия, съвпадение
settings-kw-refresh = остатъчни следи, мигане, опресняване, e-ink
settings-kw-catalogs = opds, calibre, изтегляне на книги
settings-kw-catalog-one = opds каталог
settings-kw-catalog-folder = изтегляния, къде отиват книгите
settings-kw-catalog-preset = предварителна настройка, calibre, kavita, komga
settings-kw-about = устройство, система, модел, памет, ram, хранилище, процесор, фърмуер, време на работа, монитор, версия
settings-what-auto-rotate = автоматично завъртане
settings-what-auto-wifi = автоматичен Wi-Fi
settings-what-corner-tap = докосването на ъгъл
settings-what-reading-mark = знакът за четене
settings-what-dark-mode = тъмен режим
settings-what-deepl-key = API ключ за DeepL
settings-what-drawer-tiles = плочките на горния панел
settings-what-exit-confirm = потвърждението при изход
settings-what-folder-previews = прегледите на папки
settings-what-hanging = висящата пунктуация
settings-what-highlight-colour = цветът на маркировката
settings-what-highlight-style = стилът на маркировката
settings-what-home = Начало
settings-what-interface-font = шрифт на интерфейса
settings-what-keyboard-layouts = клавиатурни подредби
settings-what-kindle-store = настройката за Kindle Store
settings-what-koreader = напредък от KOReader
settings-what-language = език
settings-what-notes-progress = бележки извън напредъка
settings-what-orientation = ориентация
settings-what-page-animation = анимация при обръщане на страница
settings-what-page-buttons = бутоните за страници
settings-what-double-tap = двойно докосване
settings-what-page-layout = оформление на страницата
settings-what-page-chars = знаци на страница
settings-what-page-numbers = номера на страници
settings-what-page-refresh = опресняване на страниците
settings-what-screen-refresh = опресняване на менюто
settings-what-progress-bars = ленти за напредък
settings-what-progress-sync = синхронизиране на напредъка
settings-what-provider = доставчик на превод
settings-what-rtl-turns = обръщане на страници отдясно наляво
settings-what-series-numbers = номера на серии
settings-what-format-tags = форматите върху книгите
settings-what-settings = настройки
settings-what-skip-hidden = пропускане на скрити раздели
settings-what-sleep-screen = екран за заспиване
settings-what-stretch-covers = разтягане на корици
settings-what-sync-address = адрес за синхронизиране
settings-what-sync-options = опции за синхронизиране
settings-what-sync-password = парола за синхронизиране
settings-what-sync-server = сървър за синхронизиране
settings-what-sync-username = потребителско име за синхронизиране
settings-what-tap-zones = зони за докосване
settings-what-transfer-code = кодът за пренос
settings-what-text = текстови настройки
settings-what-text-files = текстови файлове
settings-what-prelayout = предварително оформяне на заден план
settings-what-text-shaping = оформяне на текста
settings-what-update-checks = проверки за актуализации

## Settings: About

about-note-off = Показанията се вземат при отваряне на страницата.
about-note-3s = Прочита се отново на всеки 3 секунди. Показанията включват цената на това.
about-interval-3s = 3 с
about-model = Модел
about-firmware = Фърмуер
about-uptime = Време на работа
about-ram-pair = { $avail } / { $total } МБ
about-ram-pair-est = { $avail } / { $total } МБ (прибл.)
about-ram-free-total = RAM свободна / общо
about-verso-ram = RAM, използвана от Verso
about-storage-free-total = Хранилище свободно / общо
about-system-cpu = Процесор на системата
about-verso-cpu = Процесор на Verso
about-load = Натоварване
about-mib = { $value } МБ
about-uptime-under-min = <1 мин
about-uptime-min = { $minutes } мин
about-uptime-hours-min = { $hours } ч { $minutes } мин
about-uptime-days-hours = { $days } д { $hours } ч
about-storage-gb = { $free } / { $total } ГБ
about-storage-mb = { $free } / { $total } МБ
about-device = Устройство
about-resources = Ресурси
about-auto-refresh = Автоматично опресняване
about-refresh = Опресняване
about-refresh-search = Опресняване на системната информация
about-kw-device = модел, фърмуер, версия, време на работа
about-kw-resources = памет, ram, хранилище, процесор, натоварване
about-kw-interval = на живо, интервал, такт
about-kw-refresh = актуализиране, повторно четене

## Settings: Advanced

advanced-shaping-full = Пълно
advanced-shaping-light = Леко
advanced-shaping-full-note = HarfBuzz с лигатури като „fi“ и „Th“ и пълна поддръжка на писмености като арабската или хинди. Най-бавно оформя книгата.
advanced-shaping-light-note = HarfBuzz с кернинг, но без лигатури; книгите се оформят с 10–30% по-бързо, а арабската, ивритът и други сложни писмености автоматично използват Пълно. По подразбиране.
advanced-shaping-freetype-note = Най-простото оформяне. Книгите се оформят около три пъти по-бързо, но без лигатури, а разстоянията и пренасянето могат да изглеждат по-грубо.
advanced-summary-shaping = { $shaping } оформяне на текста
advanced-summary-hanging = висяща пунктуация
advanced-summary-confirm-exit = потвърждение при изход
advanced-summary-kindle-store-kept = Kindle Store продължава да работи
advanced-summary-developer = режим за разработчици
advanced-shaping = Оформяне на текста
advanced-hanging = Висяща пунктуация
advanced-hanging-note = Пунктуацията в края на редовете виси в полето.
advanced-next-book = И двете се прилагат от следващата отворена книга.
advanced-prelayout = Предварително оформяне на заден план
advanced-prelayout-auto = Автоматично
advanced-prelayout-charging = Само при зареждане
advanced-prelayout-note = Подготвя книгите в празно време, за да се отварят по-бързо.
advanced-kw-prelayout = батерия, зареждане, подготовка на книги, кеш, производителност
advanced-confirm-exit = Потвърждаване преди изход
advanced-confirm-exit-note = Питане преди затваряне на Verso и дали да се спре SSH, ако работи.
advanced-kindle-store = Спиране на Kindle Store
advanced-kindle-store-note = Освобождава около 10 МБ, докато Verso работи. Влиза в сила при следващото стартиране на Verso.
advanced-developer = За разработчици
advanced-kw-shaping = лигатури, писмености, шрифтове
advanced-kw-hanging = типография, поле
advanced-kw-confirm-exit = изход, затваряне, ssh
advanced-kw-kindle-store = памет, ram, amazon, съхранени, услуги
advanced-kw-developer = дебъг

## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = По-малко мигания
dark-preset-fewer-flashes-note = Тъмният режим никога не мига. Остатъчните следи се натрупват при страници и изображения.
dark-preset-balanced = Балансирано
dark-preset-balanced-note = Мига толкова често, колкото светлият режим, и само променените части на изображенията. По подразбиране.
dark-preset-less-ghosting = По-малко остатъчни следи
dark-preset-less-ghosting-note = Мига на всеки 12 страници, в началото на главите и при изображения. Най-малко остатъчни следи.
dark-preset-custom = По избор
dark-preset-custom-note = Вашата собствена комбинация. Докоснете предварителна настройка, за да започнете отначало от нея.
dark-use = Използване на тъмен режим
dark-preset = Предварителна настройка
dark-preset-search = Предварителна настройка на тъмния режим
dark-full-refresh = Пълно опресняване
dark-refresh-as-light = Като при светлия
dark-refresh-every-6 = На всеки 6
dark-refresh-every-12 = На всеки 12
dark-refresh-every-24 = На всеки 24
dark-refresh-never = Никога
dark-full-refresh-search = Пълно опресняване в тъмен режим
dark-chapter-flash = Мигане в началото на главите
dark-chapter-flash-search = Мигане в началото на главите в тъмен режим
dark-pictures = Изображения и корици
dark-pictures-no-flash = Без мигане
dark-pictures-changed = Променената област
dark-pictures-full = Пълно мигане
dark-pictures-search = Изображения и корици в тъмен режим
dark-kw-use = нощ
dark-kw-refresh = остатъчни следи, мигане
dark-kw-pictures = мигане, изображения
display-auto-rotate-portrait = Автоматично завъртане в портрет
display-auto-rotate-landscape = Автоматично завъртане в пейзаж
display-summary-no-refresh = без пълно опресняване
display-summary-refresh-every-page = пълно опресняване на всяка страница
display-summary-refresh-every-pages =
    { $count ->
        [one] пълно опресняване на всяка { $count } страница
       *[other] пълно опресняване на всеки { $count } страници
    }
display-summary-dark = тъмен режим
display-orientation = Ориентация
display-auto-rotate-note = „Портрет“ и „Пейзаж“ запазват тази форма и само се обръщат с главата надолу.
display-refresh-every-page = На всяка страница
display-full-refresh-note = Премахва остатъчните следи. Главите и изображенията винаги мигат.
refresh-pages = Страници на книгата
refresh-pages-search = Пълно опресняване на страниците на книгата
refresh-screens = Менюта и библиотека
refresh-screens-search = Пълно опресняване на менюта и библиотека
refresh-screens-note = Отчита всеки екран, който отваряте или затваряте, и всяка страница на списък. Кориците в библиотеката вече мигат.
refresh-every-screen = На всеки екран
refresh-every-3 = На всеки 3
refresh-summary-screens =
    { $count ->
        [one] менюта на всеки екран
       *[other] менюта на всеки { $count } екрана
    }
display-page-animation = Анимация при обръщане на страница
display-page-animation-note = Плъзгане през страницата при обръщането ѝ.
display-kw-orientation = завъртане, пейзаж, портрет
display-kw-auto-rotate = сензор, ориентация, портрет, пейзаж, заключване
display-kw-flash = остатъчни следи, мигане
display-kw-animation = анимация, плъзгане, обръщане на страница
interface-font-not-found = { $font } не е намерен, използва се Inter
interface-page-sub = Шрифт, тъмен режим, горен панел, клавиатурни подредби и език
interface-kw-keyboard = език, писане, руски, датски
keyboard-kw-layout = клавиатура, подредба, език
keyboard-layouts-note = Когато са включени повече от една, клавишът с глобус на клавиатурата превключва между тях.

## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Включване или изключване на Wi-Fi
drawer-tile-bluetooth-note = Включване или изключване на Bluetooth
drawer-tile-ssh-note = Достъп за разработчици през Wi-Fi
drawer-tile-dark-note = Включване или изключване на тъмния режим
drawer-tile-orientation-note = Завъртане на екрана
drawer-tile-refresh-note = Премахване на остатъчните следи
drawer-tile-transfer-note = Книги и файлове от браузър
drawer-tile-settings-note = Всички опции
drawer-tile-sleep-note = Като бутона за захранване
drawer-tile-exit-note = Обратно към началния екран на { $device }
drawer-tile-report-note = Запазване на отчет за проблем
drawer-tile-page-animation-note = Включване или изключване на анимацията
drawer-tile-swap-buttons-note = Всеки бутон обръща в другата посока
drawer-tile-sync-note = Синхронизиране на позицията за четене сега
drawer-tile-screenshot-note =
    { $count ->
        [one] Докоснете за снимка след { $count } секунда
       *[other] Докоснете за снимка след { $count } секунди
    }
drawer-tile-about-note = Устройство, памет, хранилище и процесор
drawer-tiles-count =
    { $count ->
        [one] { $count } плочка
       *[other] { $count } плочки
    }
drawer-shown-count = { $shown } от { $max }
drawer-shown = Показани
drawer-more-tiles = Още плочки
drawer-always-last = Винаги последна
drawer-full = До 12 плочки. Първо изключете една.
help-create-report = Създаване на отчет за проблем
help-creating-report = Създава се отчет…
help-open-guide = Ръководство за потребителя
help-open-guide-note = Наръчникът на Verso за тази версия: инсталиране, четене, библиотеката, речници и настройки. Той е на английски.
help-kw-guide = наръчник, ръководство, инструкции
help-run-setup = Повторно стартиране на първоначалната настройка
help-run-setup-note = Отново страниците за първоначална настройка: папки на библиотеката, обръщане на страници, вашата страница и KOReader.
help-create-report-note = Текстов файл с версията, настройките и последния дневник за доклад за грешка. Имената на книгите са изключени.
help-kw-setup = първоначално, добре дошли
help-kw-report = грешка, дневник, обратна връзка, поддръжка
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Купчина
library-preview-latest = Последна
library-preview-icon = Иконка
library-preview-covers-note = Четири корици в мрежа, първо най-скоро четената.
library-preview-stack-note = Три наредени корици, най-скоро четената отпред.
library-preview-latest-note = Корицата на най-скоро четената книга.
library-preview-icon-note = Иконка на папка и брой книги.
library-folders-note = Verso показва книги EPUB, PDF, FB2, комикси, Markdown и текст от папките, включени тук, и техните подпапки. Изключването на папка запазва нейните книги и напредък на четене на { $device }.
library-folders-count =
    { $count ->
        [one] { $count } папка
       *[other] { $count } папки
    }
library-covers-grids = Мрежи от корици
library-covers-stacked = Наредени корици
library-covers-latest = Последни корици
library-covers-icons = Иконки на папки
library-summary-grids = мрежи от корици
library-summary-stacked = наредени корици
library-summary-latest = последни корици
library-summary-icons = иконки на папки
library-covers-stretched = разтегнати
library-covers-series = номера на серии
library-covers-formats = формати
library-koreader-import = Импортиране от KOReader
library-kw-folders = книги, местоположение, добавяне на папка
library-kw-text-files = txt, обикновен текст
library-kw-home = скорошни, статистика, статистика за четене
library-kw-covers = миниатюри, значки, разтягане, съотношение, полета
library-kw-koreader = напредък, позиции, koreader
library-reset-stats = Нулиране на статистиката за четене
library-reset-stats-note = Изтрива времето за четене, страниците и сесиите на всяка книга. Датите на прочитане остават.
library-reset-stats-title = Да се нулира ли цялата статистика за четене?
library-reset-stats-message = Времето за четене, страниците и сесиите на всяка книга ще бъдат изтрити, заедно с вашите поредици и календара. Датите на прочитане и дневната ви цел остават. Това не може да се отмени.
library-kw-reset-stats = статистика, време за четене, поредици, изчистване, изтриване, започване отначало
catalog-none = Няма
catalog-count-one = 1 каталог
catalog-count =
    { $count ->
        [one] { $count } каталог
       *[other] { $count } каталога
    }
catalog-add = Добавяне на каталог
catalog-empty-note = Добавете каталог, за да изтегляте книги от него на това устройство през Wi-Fi.
catalog-save-to = Запазване на книги в
catalog-folder-default = Папка с най-много книги
catalog-folder-default-row = Папка с най-много книги
catalog-folder-auto = Вградено по подразбиране
catalog-preset = Предварителна настройка
catalog-preset-other = Друг
catalog-name = Име
catalog-address = Адрес
catalog-username = Потребителско име
catalog-password = Парола
catalog-login = Вход
catalog-test-connection = Проверка на връзката
catalog-test-idle = Проверява адреса и входа, без да изтегля нищо.
catalog-testing = Проверка на връзката…
catalog-test-ok = Свързано: адресът и входът работят.
catalog-test-error = { $error }.
catalog-test-login = Грешно потребителско име или парола
catalog-test-forbidden = Сървърът отказа този каталог
catalog-test-not-a-catalog = Този адрес не е OPDS каталог
catalog-connected-toast = Свързано: адресът и входът работят.
catalog-enter-password = Въведете парола
catalog-not-set = Не е зададено
catalog-remove = Премахване
catalog-remove-title = Да се премахне ли каталогът?
catalog-remove-message = Да се премахне ли „{ $name }“? Изтеглените книги остават в библиотеката. Това не може да се отмени.
catalog-removed-elsewhere = Този каталог е премахнат другаде.
catalog-save-failed = Каталогът не може да се запази
catalog-http-warning = Този каталог не е шифрован: входът ви може да се прочете в мрежата.
catalog-kw-open = opds, calibre, книги онлайн, изтегляне на книги
catalog-kw-add = нов каталог, opds
catalog-kw-save-to = папка за изтегляния, където отиват книгите
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = име на каталог
catalog-kw-address = opds url, адрес на сървъра
catalog-kw-login = потребителско име, парола
catalog-kw-test = проверка на връзката
catalog-kw-remove = изтриване на каталог
catalog-kw-folder = папка за изтегляния
catalog-kw-folder-default = автоматична папка
settings-what-catalog-folder = където отиват изтеглените книги
catalog-prev = Предишна
catalog-next = Следваща
catalog-loading = Зареждане…
catalog-truncated = Показани са първите { $limit } записа; списъкът продължава на сървъра
catalog-search-failed = Търсенето в този каталог не успя
catalog-search-placeholder = Търсене в този каталог
catalog-download = Изтегляне
catalog-download-format = Изтегляне на { $format }
catalog-sample = Откъс
catalog-not-available = Не е налично във Verso
catalog-in-library = В библиотеката
catalog-book-gone = Тази книга вече не е в библиотеката
catalog-state-waiting = Изчакване
catalog-state-preparing = Подготовка…
catalog-state-downloading = Изтегляне { $percent }%
catalog-state-finishing = Завършване…
catalog-state-downloaded = Изтеглена
catalog-sheet-error = { $error }
catalog-err-login = Грешно потребителско име или парола
catalog-err-wifi-off = Включете Wi-Fi, за да изтеглите тази книга
catalog-err-not-connected = Свързване с Wi-Fi…
catalog-err-no-connection = Не може да се свърже с Wi-Fi
catalog-err-unreachable = Каталогът е недостъпен
catalog-err-timeout = Каталогът се забави твърде много с отговора
catalog-err-busy = Каталогът е зает. Опитайте отново по-късно
catalog-err-status = Сървърът отговори с { $code }
catalog-err-forbidden = Сървърът отказа това изтегляне
catalog-err-not-found = Тази книга вече не е в каталога
catalog-err-too-large = Тази книга е твърде голяма за изтегляне
catalog-err-space = Няма достатъчно място на { $device }
catalog-err-unreadable = Изтеглената книга не може да се прочете
catalog-err-live-edited = Данните на Verso се промениха. Опитайте изтеглянето отново
catalog-err-unsupported = Verso не може да прочете този формат
catalog-err-unknown-catalog = Този каталог вече не е запазен
catalog-err-disk = Книгата не може да се запази
catalog-web-invalid = Проверете името, адреса и входа, после опитайте отново.
catalog-web-not-found = Този каталог вече не е запазен
catalog-web-save-failed = Каталогът не може да се запази.
home-recent-books-summary = скорошни книги
home-reading-stats-summary = статистика за четене
home-continue-only = Само „Продължаване на четенето“
home-recent-books = Скорошни книги
home-recent-books-note = Показва наскоро отваряни книги или неотваряни книги, когато няма нищо в процес на четене.
home-reading-stats = Статистика за четене
home-reading-stats-note = Показва картата „Статистика за четене“ в долната част на Начало. Времето за четене продължава да се записва.
home-kw-recent = започване на четене, рафт, корици
home-kw-stats = статистика, време, поредица, карта
covers-folder-previews = Прегледи на папки
covers-stretch = Разтягане на кориците до запълване
covers-stretch-note = Запълва рамката на корицата без полета.
covers-series-badges = Номера на серии върху кориците
covers-series-badges-note = От метаданните за серията на всяка книга.
covers-kw-previews = миниатюри
covers-kw-stretch = съотношение, полета, рамки, побиране
covers-kw-series = значки
covers-format-tags = Формати върху книгите
covers-format-tags-note = Показва PDF, CBZ, FB2 и други формати върху кориците и в списъчния изглед. EPUB, най-често срещаният формат, не се показва.
covers-kw-formats = pdf, epub, cbz, fb2, файлов тип, разширение, значки
progress-style-solid = Плътна
progress-style-dotted = Пунктирана
progress-by-length = по дължина
progress-style = Стил
progress-style-search = Стил на лентата за напредък
progress-length = Дължината на лентата следва дължината на книгата
progress-length-note = По-дългите книги получават по-дълги ленти.
progress-kw-style = четене, процент, точки
progress-kw-length = размер, страници
folders-add = Добавяне на папка
lookup-dictionaries = Речници
lookup-page-sub = Речници, Изтегляне на речници и Превод
lookup-dictionaries-sub = Набори StarDict, ред и папки
lookup-get-dictionaries = Изтегляне на речници
lookup-get-dictionaries-sub = Безплатни речници за изтегляне
lookup-kw-dictionaries = stardict, справка, дефиниции, думи, езици
lookup-kw-get-dictionaries = изтегляне, инсталиране, wiktionary, тезаурус
text-files-any-size = Всякакъв размер
text-files-over-kb = Над { $kb } КБ
text-files-min-heading = Минимален размер в КБ
text-files-min-placeholder = Размер в КБ
text-files-range-error = Въведете от 0 до 100 000
text-files-show = Показване на текстови файлове
text-files-kb = { $kb } КБ
text-files-min-size = Минимален размер
text-files-note = Verso показва .txt файлове с поне този размер. Файлове с имена като README, LICENSE и подобни винаги са скрити. 0 показва всички размери.
text-files-kw-show = txt, обикновен текст
text-files-kw-min = txt, кб, малки, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Горна и долна лента
page-layout-top = Горна лента
page-layout-bottom = Долна лента
page-layout-progress-only = Само линия на напредъка
page-layout-none = Без ленти
zones-standard = Стандартни
zones-left-handed = За левичари
zones-halves = Половини
zones-standard-note = Докоснете лявата страна, за да се върнете назад, и навсякъде другаде, за да продължите напред.
zones-left-handed-note = Докоснете дясната страна, за да се върнете назад, и навсякъде другаде, за да продължите напред.
zones-halves-note = Докоснете лявата половина, за да се върнете назад, и дясната половина, за да продължите напред.
zones-swipe-tail = Плъзгането наляво или надясно също обръща страниците. Докоснете средата за Меню за четене.
zones-rtl-turned-off = Обръщането отдясно наляво е изключено
zones-summary-corner = докосване на ъгъл за отметка изкл.
zones-summary-mark = знак за четене изкл.
zones-label = Зони за докосване
zones-corner = Докоснете горния десен ъгъл за отметка
zones-reading-mark = Натиснете и задръжте страничното поле, за да отбележите ред
zones-rtl = Обръщане на страниците за книги отдясно наляво
zones-rtl-note = В арабски, иврит и други книги, четени отдясно наляво, докосванията, плъзгането, анимацията на страниците, лентата за напредък и плъзгачът в менюто вървят отдясно наляво.
zones-kw-label = докосване, обръщане на страници, левичари
zones-kw-corner = премахване на отметка
zones-kw-reading-mark = знак за четене, точка, къде спрях
zones-kw-rtl = rtl, арабски, иврит, отдясно наляво, посока
tap-zone-back = Назад
tap-zone-next = Напред
tap-zone-menu = Меню
pages-screen = Екранни страници
pages-book = Страници на книгата
pages-summary-notes-out = бележките са извън напредъка
pages-summary-notes-skipped = бележките се пропускат
pages-numbers = Номера на страници
pages-numbers-note = Използват се в Съдържание, Менюто за четене и списъците с маркировки и резултати от търсене. Страниците на книгата са на издателя, когато книгата ги има.
pages-hide-notes = Изключване на бележките от напредъка
pages-hide-notes-note = За книги, чиито бележки са означени; Съдържанието го задава за една книга.
pages-skip-hidden = Пропускане на скрити раздели при обръщане на страници
pages-skip-hidden-note = Обръщанията от основния текст прескачат бележките, изключени от напредъка.
pages-chars = Знаци на страница
pages-chars-note = Колко знака правят една генерирана страница в книга без номера на страници от издателя.
pages-kw-chars = генерирани, знаци, страница в книгата, стабилни страници
pages-kw-numbers = страница в книгата, издател, реални страници, номерация
pages-kw-hide-notes = бележки под линия, крайни бележки, скрити, нелинейни, процент
pages-kw-skip-hidden = бележки под линия, крайни бележки, бележки, нелинейни, обръщане на страници
reading-summary-zones = зони за докосване: { $zone }
reading-summary-font = { $font } { $size } пт
reading-summary-koreader = проверка на KOReader
reading-summary-sync = синхронизиране на напредъка
reading-swap-buttons = Размяна на бутоните за страници
reading-swap-buttons-note = Всеки бутон обръща в другата посока.
reading-double-tap = Двойно докосване за обръщане на страници
reading-double-tap-note = Докоснете два пъти гърба или страната на Kindle, за да преминете на следващата страница.
reading-koreader = Проверка на напредъка от KOReader
reading-koreader-note = Когато отворите книга, предлага по-новата позиция от KOReader.
reading-kw-sync = bookorbit, сървър, позиция
reading-kw-swap = обратно, клавиши
reading-kw-double-tap = докосване, гръб, рамка, жест, следваща страница
reading-kw-koreader = синхронизиране, позиция, koreader
highlights-style = Стил
highlights-colour = Цвят
highlights-note-colour = „Маркиране“ запазва новите маркировки в този стил и цвят. Избирането на стил или цвят в подробностите на маркировка или чрез задържане на „Маркиране“ също ги променя тук.
highlights-note-mono = „Маркиране“ запазва новите маркировки в този стил. Избирането на стил в подробностите на маркировка или чрез задържане на „Маркиране“ също го променя тук.
highlights-kw-style = подчертаване, зачертаване
highlights-kw-colour = цвят, color
text-summary = { $font } · { $size } пт
text-applies-all-books = Важи за всички книги
text-sample-1 = Морето лежеше плоско и бледо под ранната светлина, а редица чайки бавно кръжеше над стената на пристанището.
text-sample-2 = Тя сгъна писмото два пъти, пъхна го между страниците и тръгна по пътеката над скалите, преди мъглата да се вдигне.

## Settings: Sleep Screen

sleep-show-book-cover = Корица на книгата
sleep-show-pictures = Изображения
sleep-show-cover-while-reading = Корица по време на четене
sleep-order-shuffle = Разбъркано
sleep-order-in-order = По ред
sleep-order-selected = Избрано
sleep-fit-fill = Запълване
sleep-fit-fit = Побиране
sleep-bg-transparent = Прозрачен
sleep-bg-white = Бял
sleep-bg-black = Черен
sleep-cover-note = Корицата на книгата, която четете или сте чели последно. За собствени изображения изберете Изображения.
sleep-summary-cover-fill = запълнена корица
sleep-summary-cover-on-white = бял фон зад нея
sleep-folder-note = Сложете PNG или JPEG изображения в verso/sleep през USB или с Wi-Fi пренос → Файлове → Изображения за заспиване.
sleep-subfolders-note = Изображенията в подпапки на verso/sleep не се използват.
sleep-show = Показване
sleep-show-search = Екранът за заспиване показва
sleep-cover-fill = Запълване на екрана с корицата
sleep-cover-fill-search = Корицата при заспиване запълва екрана
sleep-cover-background = Фон на корицата
sleep-cover-background-search = Фон на корицата при заспиване
sleep-order = Ред
sleep-order-search = Ред на изображенията за заспиване
sleep-picture = Изображение
sleep-none = Няма
# $folder is sleep-folder-note.
sleep-picture-empty = Още няма готови изображения. { $folder }
sleep-fit = Побиране
sleep-fit-search = Побиране на изображението за заспиване
sleep-background = Фон
sleep-background-search = Фон на изображението за заспиване
sleep-background-note = Прозира през прозрачните части на изображенията и лентите при Побиране. „Прозрачен“ показва екрана, който сте напуснали.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] Няма готови изображения: вместо това се показва корицата на книгата
        [one] { $ready } изображение е готово
       *[other] { $ready } изображения са готови
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] Няма готови изображения: вместо това се показва корицата на книгата
        [one] { $ready } изображение е готово
       *[other] { $ready } изображения са готови
    }, пропуснати: { $skipped }. { $folder }
sleep-kw-show = скрийнсейвър, тапет, корица, изображения
sleep-kw-cover-fill = скрийнсейвър, изрязване, мащаб, ленти, побиране
sleep-kw-cover-background = скрийнсейвър, бял, черен, ленти
sleep-kw-order = скрийнсейвър, разбъркване, случаен, единично, фиксирано, едно
sleep-kw-fit = скрийнсейвър, изрязване, мащаб
sleep-kw-background = скрийнсейвър, прозрачен, насложен, бял, черен

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (без ключ)
translate-note-google = Google Translate работи веднага, без настройка.
translate-note-google-with-key = Google Translate е активен. Запазеният ви ключ за DeepL { $tier } се пази, ако превключите обратно.
translate-note-deepl-with-key = Използва се запазеният ви API ключ за DeepL { $tier }. Езиците, които DeepL не поддържа, използват Google Translate.
translate-note-deepl-no-key = Няма запазен API ключ за DeepL — използва се Google Translate, докато не добавите такъв. Поставете го в Wi-Fi пренос → Превод.
translate-enter-key = Въведете API ключ за DeepL
translate-deepl-key = API ключ за DeepL
translate-type-key = Въведете ключ
translate-key-saved = API ключът за DeepL е запазен
translate-enter-api-key = Въведете API ключ
translate-provider = Доставчик
translate-provider-search = Доставчик на превод
translate-remove-key = Премахване на ключа
translate-remove-key-search = Премахване на ключа за DeepL
translate-wifi-transfer = Wi-Fi пренос
translate-key-removed = API ключът за DeepL е премахнат
translate-kw-provider = deepl, google
translate-kw-key = токен
translate-kw-transfer = поставяне, ключ
updates-summary-available = Verso { $version } е наличен
updates-summary-auto = проверява автоматично
updates-summary-manual = проверява при поискване
updates-button = Актуализиране
updates-card-download = { $size } за изтегляне
updates-card-download-skipped = { $size } за изтегляне · Пропусната
updates-card-download-checked = { $size } за изтегляне · Проверено { $when }
updates-dev-on = Режимът за разработчици е включен
updates-dev-off = Режимът за разработчици е изключен
updates-dev-off-restart = Режимът за разработчици е изключен. Рестартирайте { $device }, за да може да заспива.
updates-install-search = Инсталиране на актуализацията
updates-version = Версия
updates-check = Проверка за актуализации
updates-whats-new = Какво е новото
updates-auto-off = Изключено. Verso проверява само при поискване.
updates-auto-dev = Изключено за инсталации за разработка.
updates-auto-every = На всеки { $hours } часа, при стартиране или събуждане, когато Wi-Fi е включен.
updates-auto-check = Автоматична проверка
updates-auto-check-search = Автоматична проверка за актуализации
updates-go-back = Връщане към { $version }
updates-downloads = Изтегляния
updates-installed-version = Инсталирано: Verso { $version }
updates-kw-version = информация, компилация
updates-kw-check = надграждане, нова версия
updates-kw-whats-new = бележки към версията, промени
updates-kw-go-back = понижаване, връщане, предишна версия
wifi-summary-on = вкл.
wifi-summary-off = изкл.
wifi-summary-auto = автоматично
wifi-note-turning-on = Включване…
wifi-note-turning-off = Изключване…
wifi-note-checking = Проверка на Wi-Fi…
wifi-note-manual-until-sleep = Включен, докато { $device } заспи, после Авто.
wifi-note-auto-on = Авто. Включен, докато нещо го изисква.
wifi-note-auto-off = Авто. Изключен, докато нещо го изисква.
wifi-note-on-ssh = Включен. Изключването на Wi-Fi спира и SSH.
wifi-note-on-saved = Включен. Използва мрежите, запазени в настройките на { $device }.
wifi-note-off = Изключен. Включете, за да използвате запазена Wi-Fi мрежа.
wifi-note-unknown = Състоянието на Wi-Fi не може да се прочете. Отворете Настройки отново, за да опитате пак.
wifi-auto-note-available = Включва Wi-Fi, когато нещо го изисква, и го изключва 3 минути по-късно.
wifi-auto-note-later = Започва при следващото отваряне на Verso.
wifi-auto-label = Автоматичен Wi-Fi
wifi-transfer = Wi-Fi пренос
wifi-transfer-code-label = Изискване на код
wifi-transfer-code-note = Когато е изключено, всеки в същата Wi-Fi мрежа може да отвори Wi-Fi пренос. Изключвайте го само в мрежа, на която имате доверие.
wifi-section-developers = За разработчици
wifi-ssh-label = SSH сървър
wifi-kw-wifi = безжична, мрежа, интернет
wifi-kw-auto = безжична, мрежа
wifi-kw-transfer = качване, изпращане, компютър, браузър
wifi-kw-code = код, пин, парола, сдвояване, вход
wifi-kw-ssh = терминал, отдалечен, разработчици
ssh-note-starting = Стартиране…
ssh-note-stopping = Спиране…
ssh-note-port-keys = Порт { $port }, вход само с ключ
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    или root@{ $ip }. Продължава да работи след затваряне на Verso. Изключете го, за да спестите батерия.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Продължава да работи след затваряне на Verso. Изключете го, за да спестите батерия.
ssh-note-waiting-wifi = Включен. Изчакване на свързване на Wi-Fi…
ssh-note-no-wifi-connection = Включен, но Wi-Fi не се е свързал. Проверете мрежата в настройките на { $device }.
ssh-note-no-network = Включен, но няма мрежа. Включете Wi-Fi, за да се свържете.
sync-dir-auto = Автоматично
sync-dir-manual = Ръчно
sync-preset-other = Друг
sync-summary-check-only = { $server } · само проверка
sync-summary-send-only = { $server } · само изпращане
sync-summary-manual = { $server } · Ръчно
sync-ago-just-now = току-що
sync-ago-minutes =
    { $count ->
        [one] преди { $count } мин
       *[other] преди { $count } мин
    }
sync-ago-hours =
    { $count ->
        [one] преди { $count } час
       *[other] преди { $count } часа
    }
sync-ago-earlier = по-рано
sync-note-wrong-login = Грешно потребителско име или парола. Автоматичното синхронизиране изчаква, докато смените данните за вход.
sync-note-synced = Синхронизирано { $when }.
sync-note-unreachable = Сървърът е недостъпен. Опит { $when }.
sync-note-error = { $error }. Опит { $when }.
sync-note-idle = Изпраща позициите, които още не са изпратени, и проверява отворената книга.
sync-now = Синхронизиране сега
sync-label = Синхронизиране
sync-search = Синхронизиране на напредъка
sync-off-note = Продължете оттам, докъдето сте стигнали, на телефон, уеб четец или друг електронен четец чрез сървър за синхронизиране BookOrbit или KOReader.
sync-check-server = Проверка на сървъра
sync-send-position = Изпращане на моята позиция
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Опции за синхронизиране
sync-kw-sync = синхронизиране, позиция, bookorbit, koreader, crosspoint, сървър
sync-kw-check = синхронизиране, автоматично, ръчно, изтегляне
sync-kw-send = синхронизиране, автоматично, ръчно, изпращане
sync-kw-actions = проверка, изпращане
sync-http-warning = Този сървър не е шифрован: данните ви за вход и позициите могат да бъдат прочетени в мрежата.
sync-koreader-note = Публичният сървър на KOReader. Първо създайте акаунта в KOReader.
sync-crosspoint-library-note = Първо създайте акаунт в приложението CrossPoint Sync или на неговия уебсайт. Приложението по подразбиране скрива книги без заглавие или име на файл.
sync-server-login-missing = { $server } · входът не е зададен
sync-username = Потребителско име
sync-password = Парола
sync-test-connection = Проверка на връзката
sync-server-address-heading = Адрес на сървъра
sync-enter-password = Въведете парола
sync-server-search = Сървър за синхронизиране
sync-not-set = Не е зададено
sync-address = Адрес
sync-address-search = Адрес на сървъра за синхронизиране
sync-login = Потребителско име и парола
sync-testing = Проверка на връзката…
sync-test-ok = Свързано: адресът и входът работят.
sync-test-unreachable = Сървърът е недостъпен.
sync-test-error = { $error }.
sync-test-idle = Проверява адреса и входа без синхронизиране.
sync-connected-toast = Свързано
sync-server-kw-preset = bookorbit, koreader, crosspoint, kosync
sync-server-kw-address = сървър, url
sync-server-kw-login = вход, акаунт, потребителско име
sync-server-kw-test = проверка, вход
sync-send-details = Изпращане на подробности за книгата
sync-send-details-note = Изпраща заглавието, автора, езика и името на файла на всяка книга заедно с позицията ѝ, за да може сървърът да я назове.
sync-server-kw-details = синхронизиране, метаданни, заглавие, автор, име на файл
sync-opt-minutes =
    { $count ->
        [one] { $count } мин
       *[other] { $count } мин
    }
sync-opt-never = Никога
sync-opt-always = Винаги
sync-opt-open-only = само при отваряне
sync-opt-wake-only = само при събуждане
sync-opt-checks-off = проверките са изключени
sync-opt-no-reading-send = без изпращане при четене
sync-opt-every-min =
    { $count ->
        [one] на всяка { $count } мин
       *[other] на всеки { $count } мин
    }
sync-opt-wifi-never = Wi-Fi никога
sync-opt-wifi-always = Wi-Fi винаги
sync-opt-default = По подразбиране
sync-opt-check-open = Проверка при отваряне на книга
sync-opt-check-wake = Проверка при събуждане на { $device }
sync-opt-check-manual-note = Използва се само докато „Проверка на сървъра“ е Автоматично.
sync-opt-both-checks-off-note = Когато и двете са изключени, проверката работи като Ръчно (проверява само „Синхронизиране сега“).
sync-opt-send-reading = Изпращане по време на четене
sync-opt-send-every-note = Изпраща при обръщане на страница след това време. Затварянето и заспиването винаги изпращат.
sync-opt-send-manual-note = Използва се само докато „Изпращане на моята позиция“ е Автоматично.
sync-opt-turn-wifi = Включване на Wi-Fi за синхронизиране
sync-opt-wifi-auto-note = При отваряне, събуждане или затваряне на книга, при това ниво на батерията или при зареждане. „Синхронизиране сега“ винаги включва Wi-Fi.
sync-opt-wifi-manual-note = Използва се само с автоматичен Wi-Fi (Настройки → Wi-Fi и пренос).
sync-opt-kw-check-open = синхронизиране, проверка, отваряне, книга
sync-opt-kw-check-wake = синхронизиране, проверка, събуждане, заспиване
sync-opt-kw-send-every = синхронизиране, изпращане, интервал, четене, минути
sync-opt-kw-wifi = синхронизиране, безжична, батерия
sync-opt-match = Съвпадение на книгите по
sync-opt-match-contents = Съдържание на файла
sync-opt-match-filename = Име на файла
sync-opt-match-note = Използвайте същото като на другите си устройства.
sync-opt-by-filename = по име на файл
sync-opt-kw-match = синхронизиране, съвпадение, документ, двоичен, име на файл, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = Настройките на папките за речници не могат да се прочетат, затова се търси само в папката на Verso. { $error }
dicts-warn-folder-absent = { $folder } не е налична.
dicts-warn-folder-limit = { $folder } има твърде много файлове; може да липсват някои речници.
dicts-warn-sets-not-added = Новите речници не могат да се добавят към набори. { $error }
dicts-warn-prefs-unreadable = Предпочитанията за речници не могат да се прочетат, затова всеки речник е включен, в намерения ред. Промяната на речник замества запазените предпочитания. { $error }
dicts-err-forget-present = Може да се забрави само липсващ речник. Първо сканирайте отново.
dicts-err-delete-failed = Речникът не може да се изтрие. { $error }
dicts-err-delete-missing = Този речник вече не е инсталиран.
dicts-err-delete-not-native = Тук може да се изтрие само речник от папката на Verso.
dicts-err-delete-read-detail = Инсталираните речници не могат да се прочетат.
dicts-err-delete-stopped = Услугата за речници спря. Опитайте отново.
dicts-err-prefs-reread = Предпочитанията за речници можаха да се прочетат отново, затова нищо не е променено. Направете промяната пак.
dicts-err-prefs-too-big = Предпочитанията за речници надвишават лимита от 1 МиБ. Първо премахнете неизползваните набори или забравете липсващите речници.
dicts-assigned-to = Зададен на { $name }
dicts-built-in = Вграден
dicts-card-always-bottom = Винаги в долната част
dicts-card-away-from-word = Отваря се встрани от думата
dicts-card-away-sub = Изкл.: малката карта се отваря встрани от думата
dicts-delete = Изтриване
dicts-delete-dictionary = Изтриване…
dicts-delete-dictionary-message = Да се изтрие ли „{ $name }“? Файловете му се премахват от папката за речници на Verso и то се забравя във всеки набор. Това не може да се отмени.
dicts-delete-dictionary-title = Изтриване на речник
dicts-delete-set-message = Да се изтрие ли „{ $name }“? Редът на речниците, изборът вкл./изкл. и езиците му се премахват. Книгите, които са го използвали, преминават към набора за своя език или към По подразбиране.
dicts-delete-set-title = Изтриване на набор
dicts-deleting = Изтриване…
dicts-detail-from-pack = От „Изтегляне на речници“: { $name }.
dicts-detail-read-error = Грешка при четене:
dicts-detail-source = Източник:
dicts-detail-source-path = Път на източника:
dicts-details = Подробности
dicts-details-title = Подробности за речника
dicts-disable = Изключване
dicts-edit-language-codes = Промяна на кодовете
dicts-editor-languages-placeholder = Езикови кодове
dicts-editor-set-placeholder = Име на набора
dicts-enable = Включване
dicts-enter-set-name = Въведете име на набор
dicts-folders = Папки
dicts-forget = Забравяне на речника
dicts-forget-sub = Премахване на предпочитанията му от всеки набор
dicts-get-dictionaries = Изтегляне на речници
dicts-hint-languages = Езикови кодове, разделени със запетаи: en, ru, fr. Празно ги изчиства. Задаването на език го премества от предишния му набор.
dicts-hint-new = Новите набори започват с изключени всички речници. Включете ги в реда, в който искате да се претърсват.
dicts-hint-rename = Изберете име за този набор от речници.
dicts-invalid-language-tag = Невалиден езиков код
dicts-languages = Езици
dicts-loc-needs-preparation = Нужна е подготовка · { $location }
dicts-loc-read-error = Грешка при четене · { $location }
dicts-lookup-card = Карта за справка
dicts-missing = Липсва
dicts-missing-details = Този речник вече не е на диска. Редът му и изборът вкл./изкл. се пазят във всеки набор, докато не го забравите.
dicts-missing-title = Липсващ речник
dicts-move-error = Речникът не може да се премести. Докоснете „Повторно сканиране“ и опитайте отново.
dicts-new-set = Нов набор
dicts-no-read-error = Няма грешка при четене.
dicts-not-installed = Не е инсталиран
dicts-note-card = Картата се отваря в размера, в който сте я оставили последно: бутонът за разширяване до × я превключва. В пейзаж „долу“ означава „отдясно“.
dicts-note-checking = Проверка на речниците…
dicts-note-dictionary-other = Този речник е в друга папка, затова тук може само да се изключи.
dicts-note-dictionary-pack = Този речник е от „Изтегляне на речници“. Премахнете го оттам.
dicts-remove-in-get-dictionaries = Премахване в „Изтегляне на речници“
dicts-note-empty-set = Няма намерени речници. Добавете папка или копирайте файлове StarDict в папката за речници на Verso.
dicts-note-set = Справките пробват номерираните речници по ред. Докоснете кръгче, за да включите или изключите речник.
dicts-note-sets = Промените се запазват веднага. Докоснете ред, за да го управлявате.
dicts-note-warnings = Някои папки или предпочитания имаха проблеми. Докоснете тук за подробности.
dicts-note-wordforms = Използва се за намиране на основни форми, когато речникът няма запис за дума. Докоснете ред за подробности.
dicts-problems-title = Проблеми с речниците
dicts-rename = Преименуване
dicts-rescan = Повторно сканиране
dicts-retry-reading = Повторен опит за четене
dicts-save-prefs-error = Предпочитанията за речници не могат да се запазят: { $error }
dicts-save-setting-error = Настройката не може да се запази
dicts-section-options = Опции
dicts-set-default = По подразбиране
dicts-set-fallback-sub = Резервен за книги без зададен набор
dicts-set-languages-sub = Езици: { $languages }
dicts-set-no-languages = Няма зададени езици
dicts-title = Речници
dicts-title-dictionary = Речник
dicts-title-new-set = Нов набор
dicts-title-rename-set = Преименуване на набор
dicts-title-set = Набор от речници
dicts-title-set-languages = Езици на набора
dicts-unassigned = Незададен
dicts-unavailable = Този речник вече не е наличен
dicts-unreadable-tap = Не може да се прочете · Докоснете за подробности
dicts-wordforms = Словоформи
dicts-wordforms-builtin-detail = Вградени във Verso.
dicts-wordforms-details-title = Словоформи за { $language }
dicts-wordforms-error-detail = Не могат да се прочетат, затова думите на { $language } не получават основни форми. Повторното сканиране опитва отново.
dicts-wordforms-files = Файлове в папката hunspell: { $files }
dicts-wordforms-footer = Когато речникът няма запис за избрана дума на { $language }, Verso търси основните ѝ форми.
dicts-wordforms-hunspell-detail = Източник: речник Hunspell { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } изисква внимание
       *[other] { $count } изискват внимание
    }
dicts-wordforms-none = Няма инсталирани
dicts-wordforms-not-installed-detail = Не е инсталирано. Когато версия го предлага, словоформите за { $language } са в Настройки → Актуализации и изтегляния → Изтегляния.
dicts-wordforms-not-used = Не се използва ({ $why }): { $files }
dicts-wordforms-offer-sub = Не е инсталирано · Изтегляне от { $size }
dicts-wordforms-pack-detail = Източник: { $source }
dicts-wordforms-row-title = Словоформи за { $language }
dicts-wordforms-russian-available = Руски е наличен
dicts-wordforms-unsupported-detail = Речникът Hunspell { $dictionary } използва кодировката { $encoding }, която Verso не може да чете, затова думите на { $language } не получават основни форми. Инсталирайте негово копие в UTF-8 и докоснете „Повторно сканиране“.
dicts-wordforms-unsupported-sub = Неподдържана кодировка { $encoding } · използвайте копие в UTF-8
dicts-wordforms-unused-first = използва се само първият по име
dicts-wordforms-unused-own = { $language } използва собствените си словоформи
lookup-action-extend = Разширяване
lookup-action-highlight = Маркиране
lookup-action-note = Бележка
lookup-action-search = Търсене
lookup-bar-dict = Речн.
lookup-bar-extend = Разшир.
lookup-bar-highlight = Маркир.
lookup-bar-note = Бележка
lookup-bar-search = Търсене
lookup-bar-translate = Превод
lookup-bar-wiki = Уики
lookup-base-forms-of =
    { $count ->
        [one] Основна форма на „{ $query }“
       *[other] Основни форми на „{ $query }“
    }
lookup-char-count =
    { $count ->
        [one] { $count } знак
       *[other] { $count } знака
    }
lookup-choice-chosen = Избран
lookup-choice-this-book = Тази книга
lookup-choose-language = Избор на език
lookup-connecting-wifi = Свързване с Wi-Fi…
lookup-dict-current = Текущ
lookup-download = Изтегляне
lookup-download-size = Изтегляне ({ $size })
lookup-empty-query = Потърсете дума
lookup-entry-count =
    { $count ->
        [one] { $count } запис
       *[other] { $count } записа
    }
lookup-forms-hint = Руските словоформи намират основни форми като читать за читала.
lookup-found-count = { $count } намерени
lookup-layout-error = Този текст не може да се оформи: { $error }
lookup-looking-up = Търсене…
lookup-entry-no-text = Този запис няма поддържано текстово определение.
lookup-entries-omitted = [Следващите записи са пропуснати]
lookup-manage = Управление на речниците
lookup-match-base-form = { $headwords } (основна форма)
lookup-match-current = Текущ
lookup-match-parts = { $headwords } (части)
lookup-msg-disabled = Всички речници са изключени. Отворете Речници, за да включите някой.
lookup-msg-incomplete = Непълно търсене: някои речници не можаха да се прочетат. Отворете „Управление на речниците“ за подробности.
lookup-msg-missing = Няма намерени речници. Добавете речник StarDict в папката dictionaries/ на Verso, след което отворете Речници и докоснете „Повторно сканиране“.
lookup-msg-no-result = Не е намерено определение. Редактирайте думата горе или превключете набора от речници.
lookup-msg-no-result-long = Не е намерено определение. Опитайте друг набор от речници.
lookup-msg-read-error = Този запис не може да се прочете. Отворете „Управление на речниците“ за подробности или изберете друг резултат.
lookup-parts-of = Части на „{ $query }“
lookup-picker-back = Назад
lookup-picker-choose-set = Изберете набор за тази книга
lookup-picker-no-languages = Няма зададени езици
lookup-picker-set-change = Набор: { $set } · Промяна
lookup-preparing = Подготовка…
lookup-provider-deepl-api-key = С вашия API ключ
lookup-provider-deepl-no-from = Не превежда от { $language }, затова отговаря Google
lookup-provider-deepl-no-into = Не превежда на { $language }, затова отговаря Google
lookup-provider-google = Google Translate
lookup-provider-google-sub = Не е нужна настройка
lookup-retry = Повторен опит
lookup-save-prefs-error = Предпочитанията за речници не могат да се запазят
lookup-searching = Търсене…
lookup-submit = Търсене
lookup-tab-dictionary = Речник
lookup-tab-translate = Превод
lookup-tab-wikipedia = Уикипедия
lookup-title-dictionary = Търсене на дума
lookup-title-translate = Превод на текст
lookup-title-wikipedia = Търсене в Уикипедия
lookup-translate-already-in = Това вече е на { $language }
lookup-translate-already-in-body = То е на езика, на който превеждате. Изберете друг за него.
lookup-translate-auto = Авто
lookup-translate-auto-detected = Авто ({ $language })
lookup-translate-detect-auto = Автоматично разпознаване
lookup-translate-fallback-from = { $service } · DeepL не превежда от { $language }
lookup-translate-fallback-into = { $service } · DeepL не превежда на { $language }
lookup-translate-fallback-no-key = { $service } · Няма запазен ключ за DeepL
lookup-translate-into-which = На кой език да се преведе?
lookup-translate-unasked = Редактирайте думите горе, за да ги преведете.
lookup-translate-waiting = Превеждане…
lookup-wiki-empty-article = Тази статия няма текст за показване.
lookup-wiki-no-article-edit = Редактирайте думите горе или изберете друг език.
lookup-wiki-no-exact = Няма точно съвпадение · { $count }
lookup-wiki-opening = Отваряне на „{ $title }“…
lookup-wiki-other-matches = Други съвпадения
lookup-wiki-redirected = Пренасочено от „{ $from }“
lookup-wiki-result-count =
    { $count ->
        [one] { $count } резултат
       *[other] { $count } резултата
    }
lookup-wiki-searching = Търсене в Уикипедия ({ $language })…
lookup-wiki-unasked = Редактирайте думите горе, за да ги потърсите.
lookup-word-placeholder = Дума
online-err-busy = Твърде много заявки от тази мрежа. Изчакайте минута и опитайте отново.
online-err-choose-another-language = Изберете друг език.
online-err-connecting = Опитайте отново след малко.
online-err-no-article = Може да е преместена или изтрита.
online-err-no-connection = Проверете дали има запазена мрежа в обхват и опитайте отново.
online-err-query-too-long = Търсете по няколко думи наведнъж.
online-err-quota = Достигнахте месечния си лимит на знаци. Превключете към Google в Настройки или опитайте по-късно.
online-err-refused = Отговори „{ $code }“. Опитайте отново по-късно.
online-err-status = Отговори с грешка { $code }. Опитайте отново по-късно.
online-err-text-too-long = Изберете до 4000 знака наведнъж.
online-err-timeout = Връзката може да е бавна.
online-err-title-busy = { $service } е зает
online-err-title-connecting = Wi-Fi все още се свързва
online-err-title-language = { $service } няма този език
online-err-title-no-article = Не е намерена статия
online-err-title-no-connection = Не може да се свърже с Wi-Fi
online-err-title-problem = { $service } има проблем
online-err-title-query-too-long = Твърде дълго за търсене
online-err-title-quota = Квотата на { $service } е надвишена
online-err-title-same-language = И двата езика са един и същ
online-err-title-text-too-long = Твърде дълго за превод
online-err-title-timeout = { $service } отговаря твърде дълго
online-err-title-tls = Не може да се установи защитена връзка
online-err-title-unauthorized = { $service } отхвърли API ключа
online-err-title-unreachable = { $service } е недостъпен
online-err-title-wifi-off = Wi-Fi е изключен
online-err-tls = Проверете дали датата и часът на { $device } са верни и опитайте отново.
online-err-too-large = Отговорът е твърде голям, за да се покаже.
online-err-unauthorized = Проверете API ключа си за DeepL в Настройки → Речници и превод → Превод или го поставете в Wi-Fi пренос.
online-err-unreachable = Тази мрежа може да няма достъп до интернет.
online-err-unreadable = Отговорът не може да се прочете.
online-err-wifi-off = Включете го от горния панел или от настройките на { $device } и опитайте отново.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Добре дошли
setup-page-library = Библиотека
setup-page-turning = Обръщане на страници
setup-page-layout = Вашата страница
setup-page-koreader = От KOReader
setup-page-ready = Готово
setup-skip = Пропускане
setup-back = Назад
setup-next = Напред
setup-finish = Започване на четенето
setup-skip-setup = Пропускане на настройката
setup-start = Старт
setup-add-folder = Добавяне на друга папка…
setup-welcome-subtitle = Няколко избора, преди да започнете. Всеки може да се промени по-късно от Настройки.
setup-library-intro = Verso показва книги EPUB, PDF, FB2, комикси, Markdown и текст от папките, включени тук, и от техните подпапки.
setup-turning-hint-portrait = Докоснете страницата отгоре, за да опитате. Плъзгането наляво или надясно също обръща страниците.
setup-turning-hint-landscape = Докоснете страницата вляво, за да опитате. Плъзгането наляво или надясно също обръща страниците.
setup-zone-back = Назад: предишната страница.
setup-zone-next = Напред: следващата страница.
setup-zone-menu = Меню: съдържание, бележки, размер на текста и още.
setup-zone-bookmark = Отметка: отбелязва страницата или премахва отметката ѝ.
setup-corner-note = Докоснете го отново, за да премахнете отметката.
setup-gesture-menu = Докоснете средата на страницата за менюто.
setup-gesture-drawer = Плъзнете надолу от горния ръб за светлина, Wi-Fi и Настройки.
setup-gesture-lookup = Натиснете и задръжте дума, за да я потърсите в речника.
setup-gesture-bookmark = Докоснете горния десен ъгъл, за да отбележите страница с отметка.
setup-updates-every = На всеки { $hours } часа, само когато Wi-Fi вече е включен.
setup-ready-rerun = Стартиране на настройката отново: Настройки → Помощ.
setup-koreader-intro = Пренесете напредъка, маркировките, бележките и отметките от KOReader за всяка книга във вашата библиотека.
setup-waiting-library = Изчакване на сканирането на библиотеката…
setup-page-count = { $current } от { $total }
transfer-stop-title = Спиране на Wi-Fi пренос?
transfer-stop-message = Все още се получава файл. Спирането сега ще го отмени.
transfer-keep-waiting = Продължаване на чакането
transfer-stop-button = Спиране
transfer-restart-title = Рестартирайте Verso, за да се приложат промените
transfer-restart-button = Рестартиране
transfer-exit-button = Изход
transfer-restart-message = Променихте данните на Verso през Wi-Fi. Verso ги чете при стартиране и дотогава може да презапише промените ви. Рестартирайте сега, за да се приложат.
transfer-exit-message = Променихте данните на Verso през Wi-Fi. Излезте от Verso и го отворете отново, за да се приложат промените; дотогава може да ги презапише. „Изход“ не запазва.
transfer-later-toast = Verso може да презапише промените ви, докато не стартира отново.
transfer-restarting = Рестартиране…
transfer-stopping = Спиране…
transfer-start-again = Стартиране отново
transfer-saved-networks = Verso използва мрежите, запазени в настройките на { $device }.
transfer-starting-title = Включване на Wi-Fi…
transfer-waiting-title = Изчакване на свързване на Wi-Fi…
transfer-no-network-title = Wi-Fi не се е свързал
transfer-no-network-note = Проверете мрежата в настройките на { $device } и опитайте отново.
transfer-stopped-title = Wi-Fi преносът е спрян
transfer-stopped-idle-note = Спира след 10 минути без активност, за да пести батерията.
transfer-stopped-slept-note = Спира, докато { $device } спи.
transfer-failed-wifi-title = Wi-Fi не може да се включи
transfer-failed-wifi-note = Опитайте отново или включете Wi-Fi от настройките на { $device }.
transfer-failed-port-title = Порт 80 се използва
transfer-failed-port-note = Друга програма на { $device } го използва.
transfer-failed-server-title = Wi-Fi преносът не може да стартира
transfer-failed-server-note = Опитайте отново. Подробности има в verso.log.
transfer-open-prompt = На телефона или компютъра си отворете
transfer-or-ip = или { $ip }
transfer-code-label = Код
transfer-code-note = Само в същата Wi-Fi мрежа. QR кодът включва кода.
transfer-locked-label = Входът е заключен
transfer-locked-note = Твърде много грешни кодове. Докоснете Готово, след което отворете отново Wi-Fi пренос за нов код.
transfer-no-code-label = Не е нужен код
transfer-no-code-note = Всеки в тази Wi-Fi мрежа може да го отвори. Включете отново кода от Настройки → Wi-Fi и пренос.
transfer-received-label = Получени
transfer-received-empty = Изпратените от вас книги и речници се показват тук.
transfer-activity-receiving = получава се…
transfer-activity-deleted = Изтрит: { $name }
transfer-activity-dictionary = Речник: { $name }
transfer-setting-catalogs-saved = Каталозите са запазени от уеб страницата
transfer-setting-sync-saved = Данните за вход за синхронизиране са запазени
transfer-setting-translate = Превод: { $provider }
downloads-install = Инсталиране
downloads-remove = Премахване
downloads-row-installed = Инсталирано · { $size }
downloads-row-available = { $size } за изтегляне
downloads-row-update-first = { $size } за изтегляне · Първо актуализирайте Verso
downloads-checking = Проверка за изтегляния…
downloads-note = Инсталирането или премахването на шрифтове или словоформи рестартира Verso. Книгите, настройките и позициите ви за четене остават непроменени.
downloads-empty-title = Още няма изтегляния
downloads-empty-note = Допълнителни шрифтове и словоформи се показват тук, когато версия ги предлага.
downloads-update-first = Първо актуализирайте Verso
downloads-update-first-note = Изтеглянията идват от най-новата версия, Verso { $version }. Актуализирайте от Настройки → Актуализации и изтегляния.
module-remove-title = Премахване на { $name }?
module-remove-message = Verso се рестартира към Начало, за да го премахне. Неговите { $size } файлове се изтриват със следващата актуализация или изтегляне.
module-install-message = { $about }{ $download } за изтегляне, { $unpacked } след инсталиране. Verso се рестартира към Начало, за да го инсталира.
module-fonts-reopen-note = Verso трябва да оформи книгите наново. Първото им отваряне може да отнеме повече време.
module-blocked-remove = Стартирайте Verso нормално, за да премахвате изтегляния.
module-blocked-install = Стартирайте Verso нормално, за да инсталирате изтегляния.
get-dicts-heading-books = На езиците на вашите книги
get-dicts-heading-others = Други езици
get-dicts-state-installed = Инсталиран
get-dicts-state-update = Актуализиране
get-dicts-state-waiting = Изчакване
get-dicts-state-preparing = Подготовка…
get-dicts-state-downloading = Изтегляне { $percent }%
get-dicts-state-unpacking = Разархивиране…
get-dicts-state-installing = Инсталиране…
get-dicts-state-removing = Премахване…
get-dicts-thesaurus = Тезаурус за { $language }
get-dicts-licence = Лиценз: { $licence }.
get-dicts-source = Източник: { $url }
get-dicts-search-placeholder = Език или речник
get-dicts-needs-newer = Актуализирайте Verso
get-dicts-failed = Неуспешно
get-dicts-note-fetching = Извлича се списъкът с речници…
get-dicts-note-stale = Показва се списъкът от { $date }. { $error }
get-dicts-note-checking = Проверка за нови речници…
get-dicts-note-ready = Речниците се инсталират на заден план и са готови веднага. Докоснете един за подробности.
get-dicts-toast-removed = Премахнат е { $name }
get-dicts-toast-ready = { $name } е готов
get-dicts-empty-search = Няма съвпадащи речници
get-dicts-empty = Няма речници за показване
pack-sheet-installed = Инсталирано: { $unpacked }.
pack-sheet-removing = Премахват се неговите { $unpacked }.
pack-sheet-large = Голямо изтегляне: { $download }, и { $unpacked } след инсталиране. Първо включете зарядното.
pack-sheet-update = Актуализация: { $download } за изтегляне, { $unpacked } след инсталиране.
pack-sheet-available = { $download } за изтегляне, { $unpacked } след инсталиране.
pack-sheet-needs-newer = Изисква Verso { $version } или по-нов. Актуализирайте Verso от Настройки → Актуализации и изтегляния.
get-dicts-action-update = Актуализиране
get-dicts-action-stop = Спиране

## Weekdays & Reading Stats (#25)

weekday-short-1 = пон
weekday-short-2 = вто
weekday-short-3 = сря
weekday-short-4 = чет
weekday-short-5 = пет
weekday-short-6 = съб
weekday-short-7 = нед
weekday-initial-1 = П
weekday-initial-2 = В
weekday-initial-3 = С
weekday-initial-4 = Ч
weekday-initial-5 = П
weekday-initial-6 = С
weekday-initial-7 = Н
stats-books-count =
    { $count ->
        [one] { $count } книга
       *[other] { $count } книги
    }
stats-books-empty-all = Още не са прочетени книги.
stats-books-empty-finished = Още няма прочетени книги.
stats-books-finished-count =
    { $count ->
        [one] { $count } прочетена
       *[other] { $count } прочетени
    }
stats-calendar-landscape-note = { $duration } · { $days } д
stats-calendar-tap-hint = Докоснете ден за сесиите
stats-cell-hours-min = { $hours }ч{ $minutes }
stats-chart-daily = Четене по дни
stats-chart-days-read = { $days } с четене
stats-chart-days-read-goal = { $days } с четене · цел { $goal }
stats-chart-monthly = Четене по месеци
stats-chart-weekly = Четене по седмици
stats-chart-yearly = Четене по години
stats-chart-pages-goal = { $days } с четене · цел { $goal } страници
stats-compact-min = { $minutes }м
stats-compact-pages = { $pages }с
stats-daily-goal-heading = Дневна цел за четене
stats-daily-goal-label = Дневна цел
stats-day-empty = За този ден няма записано четене.
stats-day-summary = { $duration } · { $pages } · { $sessions }
stats-day-title = { $weekday }, { $date }
stats-days =
    { $count ->
        [one] { $count } ден
       *[other] { $count } дни
    }
stats-days-compact = { $days } д
stats-empty-note = Отворете книга и прочетете няколко страници. Времето за четене, поредиците и историята ви ще се появят тук.
stats-empty-title = Още няма статистика за четене
stats-filter-all = Всички
stats-filter-finished = Прочетени
stats-finished-date = Прочетена: { $date }
stats-finished-on = Прочетена на { $date }
stats-first-read = Първо четене: { $date }
stats-goal-kind-pages = Страници
stats-goal-kind-time = Време
stats-goal-left = остават { $duration }
stats-goal-met = Целта е изпълнена
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } страница
       *[other] { $formatted } страници
    }
stats-goal-pages-left =
    { $count ->
        [one] остава { $formatted } страница
       *[other] остават { $formatted } страници
    }
stats-goal-pages-pill =
    { $count ->
        [one] Цел: { $goal } стр.
       *[other] Цел: { $goal } стр.
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] Днес: { $done } / { $goal } стр.
       *[other] Днес: { $done } / { $goal } стр.
    }
stats-goal-pill = Цел: { $goal }
stats-goal-today-progress = Днес: { $done } / { $goal }
stats-group-by-book = Групиране по книга
stats-kpi-avg-day = На ден с четене
stats-kpi-books-finished = Прочетени книги
stats-kpi-days-read = Дни с четене
stats-kpi-pages-read = Прочетени стр.
stats-kpi-reading-pace = Темп на четене
stats-kpi-time-read = Време за четене
stats-legend-less = По-малко
stats-legend-more = Повече
stats-longest-label = Най-дълга
stats-month-finished =
    { $count ->
        [one] { $count } прочетена
       *[other] { $count } прочетени
    }
stats-no-sessions = Няма сесии
stats-no-time-logged = Няма записано време
stats-pace-wpm = { $wpm } думи/мин
stats-pages =
    { $count ->
        [one] { $formatted } страница
       *[other] { $formatted } страници
    }
stats-period-month = { $month } { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Сесии на четене ({ $count })
stats-removed-from-library = Премахната от библиотеката
stats-removed-tag = Премахната
stats-reset = Нулиране
stats-reset-book = Нулиране
stats-reset-book-title = Да се нулира ли статистиката за четене?
stats-reset-book-message = Времето за четене, прочетените страници и сесиите на { $title } ще бъдат изтрити. Датите ѝ на прочитане остават. Това не може да се отмени.
stats-reset-done = Статистиката за четене е нулирана
stats-reset-error = Статистиката за четене не може да се нулира
stats-save-goal-error = Целта не може да се запази
stats-save-setting-error = Настройката не може да се запази
stats-sessions-count =
    { $count ->
        [one] { $count } сесия
       *[other] { $count } сесии
    }
stats-set-goal = Задаване на цел
stats-short-hours = { $hours }ч
stats-short-hours-min = { $hours }ч { $minutes }м
stats-short-kpages = { $thousands }к
stats-span-all-time = За всичко
stats-span-month = Месец
stats-span-week = Седмица
stats-span-year = Година
stats-status-finished = Прочетена
stats-status-rereading = Препрочита се
stats-streak-label = Поредица
stats-tab-books = Книги
stats-tab-calendar = Календар
stats-tab-overview = Преглед
stats-thousands-sep = { "\u00A0" }
stats-title = Статистика за четене
stats-under-min-short = <1м
stats-untimed-finished = Отбелязана като прочетена. Във Verso няма записано време за четене (импортирана или прочетена по-рано).
stats-untimed-finished-on = Прочетена на { $date }. Във Verso няма записано време за четене (импортирана или прочетена по-рано).
stats-untitled = Без заглавие
stats-zero-mins = 0 мин

## Wi-Fi Transfer Web App (#27)

web-book-added = Добавена е „{ $title }“.
web-book-added-as = Добавена е „{ $title }“ (запазена като { $filename }).
web-book-dnf = недочетена
web-book-dnf-progress = недочетена · { $percent }%
web-book-done = прочетена
web-book-done-rereading = прочетена · препрочита се { $percent }%
web-book-download-title = Изтегляне на { $name }
web-book-finished-title = Прочетена { $date }
web-book-invalid-header = { $name }: Този файл не е валиден { $format }. Използвайте раздела „Файлове“ за други файлове.
web-book-new = нова
web-book-unsupported = { $name }: тук могат да се добавят само книги EPUB, PDF, FB2, комикси (CBZ, CBT), Markdown и текст (TXT). Използвайте раздела „Файлове“ за други файлове.
web-book-word = книга
web-books-drop = Пуснете книги тук или
web-books-empty = В библиотеката още няма книги.
web-books-formats = Приема файлове .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown и .txt.
web-books-group-loose = Книги извън папки
web-books-group-root-loose = { $root } (извън папки)
web-books-readonly = Книгите са само за четене, докато Verso не се рестартира, защото променихте данните му във Файлове. Докоснете Готово на { $device }, после Рестартиране.
web-books-search-empty = Няма книги, съвпадащи с „{ $query }“.
web-cancel = Отказ
web-catalog-add = Добавяне на каталог
web-catalog-address = Адрес
web-catalog-confirm-delete = Това премахва каталога от Verso. Изтеглените книги остават в библиотеката.
web-catalog-delete-failed = Каталогът не може да се премахне.
web-catalog-edit = Редактиране на { $name }
web-catalog-empty = Още няма каталози. Добавете един, за да изтегляте книги от него на { $device } през Wi-Fi.
web-catalog-http-hint = Този каталог не е шифрован: вашият вход може да се прочете в мрежата.
web-catalog-name = Име
web-catalog-password = Парола
web-catalog-password-hint = Паролата никога не се показва отново: оставете я празна, за да остане запазената. Тази страница не е шифрована, така че други в мрежата могат да прочетат вашия вход: въведете го само в мрежа, на която имате доверие.
web-catalog-password-placeholder = Запазена (оставете празно, за да я запазите)
web-catalog-preset = Предварителна настройка
web-catalog-readonly = Каталозите са само за четене, докато Verso не се рестартира, защото сте променили данните му във Файлове. Докоснете Готово на { $device }, след което докоснете Рестартиране.
web-catalog-remove = Премахване
web-catalog-save = Добавяне на каталог
web-catalog-save-edited = Каталогът е запазен.
web-catalog-save-failed = Каталогът не може да се запази.
web-catalog-saved = Добавен е „{ $name }“.
web-catalog-username = Потребителско име
web-choose-dest-first = Първо изберете папка за местоназначение.
web-choose-files = Изберете файлове
web-close = Затваряне
web-confirm-delete-all-title = Да се изтрие ли всичко от „{ $name }“?
web-confirm-delete-book = Това премахва файла на книгата и напредъка ви в четенето от { $device }.
web-confirm-delete-dict = Това премахва речника и кеша на индекса му от папката на Verso.
web-confirm-delete-file = Това премахва файла от { $device }.
web-confirm-delete-folder-fallback = Това премахва папката и всичко в нея.
web-confirm-delete-koreader = KOReader и всичките му настройки, напредък в четенето и маркировки ще изчезнат. Това не може да се отмени.
web-confirm-delete-library = Това е или съдържа папка на библиотеката: всяка книга в нея се изтрива заедно с напредъка ѝ в четенето. Това не може да се отмени.
web-confirm-delete-link = Това премахва връзката от { $device } (целта не се изтрива).
web-confirm-delete-shot = Това премахва екранната снимка от { $device }.
web-confirm-delete-title = Да се изтрие ли „{ $name }“?
web-create = Създаване
web-deepl-key-hint = Безплатните ключове (до 500 000 знака/месец на deepl.com) завършват на :fx; ключовете Pro се разпознават автоматично. Езиците, които DeepL не поддържа, използват Google Translate. Ключът ви се съхранява само на { $device } и е изключен от отчетите за проблеми. Тази страница не е шифрована, затова други в мрежата биха могли да прочетат ключа: поставяйте го само в мрежа, на която имате доверие.
web-deepl-key-label = API ключ за DeepL
web-deepl-key-placeholder = Поставете API ключ за DeepL (безплатните завършват на :fx)
web-deepl-key-removed = API ключът за DeepL е премахнат.
web-deepl-key-saved = API ключът за DeepL е запазен и е избран DeepL.
web-deepl-paste-first = Първо поставете API ключ за DeepL.
web-deepl-remove = Премахване на ключа
web-deepl-save = Запазване на ключа
web-deepl-saved-badge = ✓ Запазен
web-delete = Изтриване
web-delete-book-failed = Книгата не може да се изтрие.
web-delete-dict-failed = Речникът не може да се изтрие.
web-delete-everything = Изтриване на всичко
web-delete-failed = Не може да се изтрие.
web-delete-label = Изтриване на { $name }
web-delete-shot-failed = Екранната снимка не може да се изтрие.
web-deleted-item = Изтрит е „{ $name }“.
web-dict-fallback-name = речник
web-dict-incomplete = Файловете на речника са непълни.
web-dict-installed = Инсталиран е { $name }.
web-dict-start-failed = Качването на речник не може да започне.
web-dict-unpacking = разархивиране…
web-dict-unsupported-archive = { $name }: неподдържан формат на архива. Първо го разархивирайте или го пакетирайте наново като .zip, .tar.gz или .tar.bz2.
web-dict-unsupported-file = { $name }: изпратете архив .zip, .tar.gz или .tar.bz2 или отделни файлове StarDict. Използвайте раздела „Файлове“ за други файлове.
web-dict-upload-cancelled = Качването на речник е отказано.
web-dict-upload-incomplete = Качването на речника не завърши. Опитайте отново.
web-dict-words =
    { $count ->
        [one] { $formatted } дума
       *[other] { $formatted } думи
    }
web-dicts-drop = Пуснете архив StarDict или отделни файлове тук или
web-dicts-empty = Още няма инсталирани речници.
web-dicts-formats = Приема .zip, .tar.gz, .tar.bz2 или отделни файлове .ifo/.idx/.dict/.syn.
web-dicts-installed =
    { $count ->
        [one] { $count } инсталиран речник
       *[other] { $count } инсталирани речника
    }
web-dismiss = Отхвърляне
web-download = Изтегляне
web-download-all-zip = Изтегляне на всичко (.zip)
web-download-label = Изтегляне на { $name }
web-enter-name = Въведете име.
web-files-drop = Пуснете файлове тук или
web-files-files-count =
    { $count ->
        [one] { $count } файл
       *[other] { $count } файла
    }
web-files-folders-count =
    { $count ->
        [one] { $count } папка
       *[other] { $count } папки
    }
web-files-live-note = Verso използва промените оттук след рестартиране: докоснете Готово на { $device }, после Рестартиране. Дотогава разделът „Книги“ е само за четене.
web-restart-first = Първо рестартирайте Verso, за да се приложат редакциите ви: докоснете Готово на { $device }.
web-files-show-hidden = Показване на скритите файлове
web-files-shortcut-books = Книги
web-files-shortcut-fonts = Шрифтове
web-files-shortcut-dictionaries = Речници
web-files-shortcut-exports = Експорти
web-files-shortcut-screenshots = Екранни снимки
web-files-shortcut-sleep = Изображения за заспиване
web-files-shortcut-reports = Отчети
web-files-shortcut-everything = Всичко
web-folder-create-failed = Папката не може да се създаде.
web-folder-created = Създадена е папка „{ $name }“.
web-folder-empty = Тази папка е празна.
web-folder-holds = Тази папка съдържа { $files } и { $folders } ({ $size }). Всичко в нея се изтрива.
web-folder-holds-more = Тази папка съдържа повече от { $files } и { $folders } ({ $size }). Всичко в нея се изтрива.
web-folder-name-placeholder = Име на папка
web-folder-open-failed = Тази папка не може да се отвори.
web-folder-readonly = Тази папка е само за четене.
web-footer-source = Изходен код (AGPLv3)
web-gone-body = Отворете отново Wi-Fi пренос на { $device }, после презаредете тази страница.
web-gone-title = Wi-Fi преносът е спрян
web-hl-books-count =
    { $count ->
        [one] { $count } книга с маркировки
       *[other] { $count } книги с маркировки
    }
web-hl-bookmarks-count =
    { $count ->
        [one] { $count } отметка
       *[other] { $count } отметки
    }
web-hl-color-blue = Синьо
web-hl-color-green = Зелено
web-hl-color-orange = Оранжево
web-hl-color-pink = Розово
web-hl-color-yellow = Жълто
web-hl-count =
    { $count ->
        [one] { $count } маркировка
       *[other] { $count } маркировки
    }
web-hl-download-label = Изтегляне на маркировките за { $name }
web-hl-download-title = Изтегляне на маркировки в Markdown
web-hl-empty = Още няма маркировки.
web-hl-notes-count =
    { $count ->
        [one] { $count } бележка
       *[other] { $count } бележки
    }
web-hl-preview-bookmark = Отметка
web-hl-preview-error = Маркировките на тази книга не могат да се заредят.
web-hl-preview-label = Преглед на маркировките за { $name }
web-hl-preview-loading = Зареждане на маркировките…
web-hl-preview-note = Бележка
web-hl-preview-title = Преглед на маркировките
web-hl-preview-untitled = Без заглавие
web-hl-preview-untitled-chapter = Глава без заглавие
web-hl-search-empty = Няма книги с маркировки, съвпадащи с „{ $query }“.
web-hl-style-highlight = Маркиране
web-hl-style-strikethrough = Зачертаване
web-hl-style-underline = Подчертаване
web-kept-existing = Запазен е файлът, който вече е там: { $name }.
web-login-busy = Изчакайте малко и опитайте отново.
web-login-locked = Твърде много грешни кодове. Входът е заключен: на { $device } докоснете Готово, след което отворете отново Wi-Fi пренос за нов код.
web-login-new-code = Твърде много опити. { $device } вече показва нов код.
web-login-wrong = Този код не работи. Проверете кода на { $device }.
web-more-queued =
    { $count ->
       *[other] още { $count } на опашка
    }
web-move = Преместване
web-move-confirm-title = Да се премести ли „{ $name }“?
web-move-dialog-title = Преместване на „{ $name }“
web-move-failed = Не може да се премести.
web-move-here = Преместване тук
web-move-label = Преместване на { $name }
web-needs-documents-move = { $device } пази книгите си в „documents“: след преместването Начало на { $device } няма да ги намери.
web-needs-documents-rename = { $device } пази книгите си в „documents“: след преименуването Начало на { $device } няма да ги намери.
web-needs-koreader-move = KOReader се нуждае от тази папка: след преместването KOReader няма да стартира.
web-needs-koreader-rename = KOReader се нуждае от тази папка: след преименуването KOReader няма да стартира.
web-needs-library-move = Това е или съдържа една от папките на библиотеката на Verso: след преместването Verso няма да показва книгите ѝ, докато не добавите новото място в Настройки → Библиотека.
web-needs-library-rename = Това е или съдържа една от папките на библиотеката на Verso: след преименуването Verso няма да показва книгите ѝ, докато не добавите новото място в Настройки → Библиотека.
web-new-folder-btn = + Нова папка
web-new-folder-label = Име на новата папка
web-new-name-label = Ново име
web-no-folders-here = Тук няма папки.
web-ok = ОК
web-provider-google = Google Translate
web-readonly = Само за четене
web-rename = Преименуване
web-rename-confirm-title = Да се преименува ли „{ $name }“?
web-rename-dialog-title = Преименуване на „{ $name }“
web-rename-failed = Не може да се преименува.
web-rename-label = Преименуване на { $name }
web-replace = Замяна
web-replace-body = В тази папка вече има файл с това име.
web-replace-title = Да се замени ли „{ $name }“?
web-save = Запазване
web-save-to = Запазване в:
web-search-books-label = Търсене на книги
web-search-books-placeholder = Търсене на книги…
web-search-highlighted-label = Търсене на книги с маркировки
web-settings-catalogs = Каталози
web-settings-sync = Синхронизиране
web-settings-translation = Превод
web-shot-close = Затваряне на прегледа
web-shot-next = Следваща екранна снимка
web-shot-prev = Предишна екранна снимка
web-shot-view = Преглед на { $name }
web-shot-viewer-label = Преглед на екранна снимка — използвайте стрелките наляво и надясно за разглеждане, Escape за затваряне
web-shots-count =
    { $count ->
        [one] { $count } екранна снимка
       *[other] { $count } екранни снимки
    }
web-shots-empty = Още няма екранни снимки. На { $device } докоснете плочката „Екранна снимка“ в горния панел, за да направите снимка след 3 секунди.
web-signin-code-label = Код
web-signin-connect = Свързване
web-signin-prompt = Въведете кода, показан на { $device }.
web-signin-warning = Тази страница не е шифрована: използвайте Wi-Fi пренос само в мрежа, на която имате доверие.
web-size-b = { $value } Б
web-size-gb = { $value } ГБ
web-size-kb = { $value } КБ
web-size-mb = { $value } МБ
web-status-battery = { $percent }% батерия
web-status-battery-charging = { $percent }% батерия, зарежда се
web-status-free = { $size } свободни
web-sync-address = Адрес на сървъра
web-sync-address-needs-password = Въведете отново паролата за новия сървър.
web-sync-enter-password = Първо въведете паролата.
web-sync-http-hint = Този сървър не е шифрован: данните ви за вход и позициите могат да бъдат прочетени в мрежата.
web-sync-koreader-hint = Публичният сървър на KOReader се избира на { $device }, затова адресът не се използва.
web-sync-crosspoint-hint = Хостваният сървър на CrossPoint Sync се избира на { $device }, затова адресът не се използва.
web-sync-login = Данни за вход за синхронизиране на напредъка
web-sync-mode-off = Синхронизирането на напредъка е изключено. Включете го и изберете сървъра на { $device }: Настройки → Четене → Синхронизиране на напредъка.
web-sync-mode-on = Включете или изключете синхронизирането и изберете сървъра на { $device }: Настройки → Четене → Синхронизиране на напредъка.
web-sync-password = Парола
web-sync-password-hint = На { $device } се пази само хеш на паролата и тя никога не се показва отново: оставете полето за парола празно, за да запазите записаната. Тази страница не е шифрована, затова други в мрежата биха могли да прочетат данните за вход: въвеждайте ги само в мрежа, на която имате доверие.
web-sync-password-placeholder = Запазена (оставете празно, за да я запазите)
web-sync-readonly = Настройките за синхронизиране са само за четене, докато Verso не се рестартира, защото променихте данните му във Файлове. Докоснете Готово на { $device }, после Рестартиране.
web-sync-save-failed = Настройките за синхронизиране не могат да се запазят.
sync-web-address-too-long = Адресът е твърде дълъг.
sync-web-address-spaces = Адресът не може да съдържа интервали.
sync-web-address-scheme = Адресът трябва да започва с https:// или http://.
sync-web-address-needs-password = Въведете отново паролата за новия сървър.
sync-web-invalid-username = Невалидно потребителско име.
sync-web-password-empty = Въведете парола.
sync-web-password-too-long = Паролата е твърде дълга.
web-sync-saved = Данните за вход за синхронизиране са запазени. Докоснете „Проверка на връзката“ на { $device }, за да ги проверите.
web-sync-username = Потребителско име
web-tab-books = Книги
web-tab-dictionaries = Речници
web-tab-files = Файлове
web-tab-highlights = Маркировки
web-tab-screenshots = Екранни снимки
web-tab-settings = Настройки
web-translate-hint-deepl = DeepL ({ $tier }) е активен за поддържаните езици; другите езици използват Google Translate.
web-translate-hint-deepl-no-key = Избран е DeepL, но още няма запазен API ключ — използва се Google Translate, докато не поставите такъв по-долу.
web-translate-hint-google = Google Translate е активен. Работи веднага, без API ключ.
web-translate-readonly = Настройките за превод са само за четене, докато Verso не се рестартира, защото променихте данните му във Файлове. Докоснете Готово на { $device }, после Рестартиране.
web-translate-save-failed = Настройките за превод не могат да се запазят.
web-translate-switched-deepl = Превключено към DeepL.
web-translate-switched-google = Превключено към Google Translate.
web-translation-provider = Доставчик на превод
web-upload-cancelled = Отказано: { $name }.
web-upload-failed-status = Качването е неуспешно ({ $status }).
web-upload-incomplete = { $name }: качването не завърши. Опитайте отново.
web-uploaded-file = Качен е { $name }.
web-uploading = Качване

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Текст
text-sheet-tab-format = Формат
text-sheet-font = Шрифт
text-sheet-font-cap = ШРИФТ
text-sheet-size-cap = РАЗМЕР
text-sheet-weight-cap = ДЕБЕЛИНА
text-sheet-line-spacing-cap = МЕЖДУРЕДИЕ
text-sheet-contrast-cap = КОНТРАСТ
text-sheet-word-spacing-cap = РАЗСТОЯНИЕ МЕЖДУ ДУМИТЕ
text-sheet-word-spacing = Разстояние между думите
text-sheet-alignment-cap = ПОДРАВНЯВАНЕ
text-sheet-paragraphs-cap = АБЗАЦИ
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Разстояние
text-sheet-paragraph-spacing-cap = РАЗСТОЯНИЕ МЕЖДУ АБЗАЦИТЕ
text-sheet-hyphenation = Пренасяне
text-sheet-book-styles = Стилове на книгата
text-sheet-book-margins = Полета на книгата
text-sheet-align-book = Книга
text-sheet-align-left = Ляво
text-sheet-align-justify = Двустранно
text-sheet-para-book = Книга
text-sheet-para-indent = Отстъп
text-sheet-para-spaced = С разстояние
text-sheet-para-both = И двете
text-sheet-pt = { $value } пт
font-publisher = Шрифт на издателя
font-inter-default = Inter (по подразбиране)
font-loading = Зареждане на шрифтовете…
font-more = Още шрифтове…
font-more-faces = { $faces } · { $size } за изтегляне
font-more-size = { $size } за изтегляне
reader-menu-contents = Оглавление
reader-menu-notes = Бележки
reader-menu-view = Вид
reader-menu-layout = Макет
layout-title = Оформление на страницата
layout-bar-top = Горна лента
layout-bar-bottom = Долна лента
layout-margin-side = Странично
layout-margin-top = Горно
layout-margin-bottom = Долно
layout-progress-off = Изкл.
layout-progress-top = Горе
layout-progress-bottom = Долу
layout-margin-mm = { $value } мм
layout-picker-nothing = Нищо
layout-bars-cap = ЛЕНТИ
layout-progress-line-cap = ЛИНИЯ НА НАПРЕДЪКА
layout-chapter-marks = Маркери на глави
layout-margins-cap = ПОЛЕТА
layout-margins-mm-cap = ПОЛЕТА (ММ)
layout-reset = Нулиране
layout-tap-slot-hint = Докоснете слот, за да промените какво показва
reader-opening-book = Отваряне на книгата
reader-laying-out = Оформяне…
reader-book-fallback = Книга
reader-save-place-error = Мястото ви не може да се запази
reader-save-text-error = Текстовите настройки не могат да се запазят
reader-open-picture-error = Това изображение не може да се отвори
reader-no-panels-found = На тази страница няма намерени панели
reader-select-text-error = Текстът не може да се избере
reader-highlight-style-error = Стилът на маркиране не може да се запомни
reader-save-dict-set-error = Наборът от речници за тази книга не може да се запази
reader-save-wiki-lang-error = Езикът на Уикипедия за тази книга не може да се запази
reader-save-translate-lang-error = Езикът за превод не може да се запази
reader-save-translate-service-error = Услугата за превод не може да се запази
reader-save-card-size-error = Размерът на картата не може да се запази
reader-back-previous = Обратно към мястото, на което бяхте
reader-back-page = Обратно към стр. { $page }
end-read-in = Прочетена за { $time }
end-read-in-days =
    Прочетена за { $time } в продължение на { $days } { $days ->
        [one] ден
       *[other] дни
    }
end-undo = Отмяна
end-home = Начало
end-next-book = Следваща: { $title }
end-finished = Прочетена
offer-lost = Позицията ви в KOReader не може да се намери. Отворена в началото.
offer-another-device = Друго устройство
offer-card-title = { $device }: стр. { $page } · { $percent }%
offer-ahead = След тази страница
offer-behind = Преди тази страница
offer-ahead-at = { $age } · след тази страница
offer-behind-at = { $age } · преди тази страница
offer-go-there = Отиване там
offer-stay-here = Оставане тук
sync-pill-go-there = { $device }: стр. { $page } · Отиване там
image-fit = Побиране
bookmark-remove-title = Да се премахне ли отметката и бележката към нея?
bookmark-remove-several-message = Тази страница има няколко отметки и една от тях има бележка. Премахването им изтрива и бележката.
bookmark-remove-one-message = Тази отметка има бележка. Премахването на отметката изтрива и бележката.
bookmark-remove-action = Премахване
search-title = Търсене в книгата
search-placeholder = Дума или фраза
search-submit = Търсене
search-return = Назад
search-return-page = Връщане към страница { $page }
search-result-page = { $chapter } · страница { $page }
search-results = Обзор
search-show-bar = Показване на лентата
search-counter = { $current } от { $total }
search-prompt = Въведете дума или фраза
search-error = Тази книга не може да се търси: { $error }
search-searching = Търсене… { $percent }%
search-searching-matches =
    { $count ->
        [one] { $count } съвпадение
       *[other] { $count } съвпадения
    } досега · { $percent }%
search-no-matches = Няма съвпадения за „{ $query }“
search-matches =
    { $count ->
        [one] { $count } съвпадение
       *[other] { $count } съвпадения
    }
search-first-matches =
    { $count ->
        [one] Първо { $count } съвпадение
       *[other] Първите { $count } съвпадения
    }
notes-title = Бележки
notes-note-title = Бележка
notes-bookmark-label = Отметка
notes-not-ready = Маркировките още не са готови за запазване. Опитайте отново след малко.
notes-highlight-missing = Тази маркировка вече я няма.
notes-filter-all = Всички
notes-filter-highlights = Маркировки
notes-filter-bookmarks = Отметки
notes-import-button = Импортиране от KOReader
notes-export = Експортиране
notes-exporting = Експортиране…
notes-exported-to = Експортирано в { $path }
notes-export-error = Не може да се експортира: { $error }
notes-jump-passage = Към пасажа
notes-jump-page = Към страницата
notes-remove = Премахване
notes-add-note = Добавяне на бележка
notes-edit-note = Редактиране на бележка
notes-delete-note = Изтриване на бележка
notes-adjust = Коригиране
notes-retry-saving = Повторен опит за запазване
notes-koreader-path-placeholder = Път до метаданните на KOReader
notes-write-placeholder = Напишете бележка
notes-locating = Намиране…
notes-unresolved = Неразрешена
notes-row-note = Бележка: { $note }
notes-blank-page = Страница без текст
notes-page-short = стр. { $page }
notes-page-with-book = стр. { $screen } (книга { $book })
notes-no-color-highlights = Няма маркировки в цвят: { $color }
notes-empty-highlights = Още няма маркировки
notes-empty-bookmarks = Още няма отметки
notes-empty-all = Още няма маркировки или отметки
notes-loading = Зареждане на бележките…
notes-load-error = Маркировките не могат да се заредят: { $error }
notes-saved = Запазено
notes-saved-after-retry = Запазено след повторен опит
notes-save-error = Маркировките и бележките не могат да се запазят: { $error }
notes-bookmark-error = Страницата не може да се отбележи с отметка: { $error }
notes-limit-note = Една бележка може да съдържа до { $limit } знака.
notes-import-validating = Четене и проверка…
notes-import-error =
    Прегледът на този импорт не може да се направи: { $error }

    Прегледайте отново, за да продължите.
notes-import-path-changed = Пътят се промени. Прегледайте новия файл, за да видите какво съдържа.
notes-import-choose-file = Изберете файл metadata.epub.lua и прегледайте импорта.
notes-import-confirm = Потвърждаване на импорта
notes-import-preview = Преглед на импорта
notes-import-text-changed = Оформлението на текста се промени. Прегледайте импорта отново.
notes-import-highlights-changed = Маркировките се промениха. Прегледайте импорта отново.
notes-import-summary =
    Нови: { $highlights ->
        [one] { $highlights } маркировка
       *[other] { $highlights } маркировки
    }, { $bookmarks ->
        [one] { $bookmarks } отметка
       *[other] { $bookmarks } отметки
    } · вече импортирани: { $duplicates } · неразрешени: { $unresolved } · неподдържани: { $unsupported }
notes-import-unresolved-highlights = Неразрешените маркировки се импортират без страница.
notes-import-unresolved-bookmarks = Неразрешените отметки се пропускат.
notes-import-one-way = Еднопосочен импорт. Файловете на KOReader остават непроменени.
extend-previous = Предишна
extend-next = Следваща
extend-done = Готово
extend-save = Запазване
extend-cancel = Отказ

## Home, Books, Library & Book Details (#31)

common-delete = Изтриване
book-author-unknown = Неизвестен автор
book-details-author = Автор: { $author }
book-details-file = Файл: { $path }
book-details-format = Формат: { $format }
book-details-language = Език: { $language }
book-details-metadata-error = Грешка в метаданните: { $error }
book-details-series = Серия: { $series }
book-details-status = Състояние: { $status }
book-details-status-pinned = Състояние: { $status } (закачена в Начало)
book-details-status-removed = Състояние: { $status } (премахната от Начало)
book-details-title = Подробности
book-stats-days-read = Дни с четене: { $days }
book-stats-first-read = Първо четене: { $date }
book-stats-heading = Статистика за четене
book-stats-pace = Темп на четене: { $pace } думи/мин
book-stats-pages-read = Прочетени страници: { $pages }
book-stats-time-read = Време за четене: { $duration }
book-status-did-not-finish = Недочетена
book-status-finished = Прочетена
book-status-new = Нова
book-status-rereading = препрочита се { $percent }%
home-card-library = Библиотека
home-card-stats = Статистика за четене
home-card-stats-short = Статистика
home-choose-folders = Избор на папки
home-continue-reading = Продължаване на четенето
home-crash-details = Подробности
home-crash-help = Копирайте го през Wi-Fi пренос → Файлове → Отчети (или през USB) и го приложете към доклад за грешка. За пълни данни за устройството използвайте Настройки → Помощ → Създаване на отчет за проблем.
home-crash-notice = Verso се затвори неочаквано. Запазен е отчет.
home-crash-saved-to = Отчет за проблем е запазен в:
home-crash-title = Verso се затвори неочаквано
home-finding-books = Търсене на книгите ви
home-finding-books-ellipsis = Търсене на книгите ви…
home-folder-missing = Verso не може да намери папката на вашата библиотека. Може да е преименувана, преместена или изтрита.
home-no-books = Още няма книги. Verso чете файлове EPUB, PDF, FB2, комикси, Markdown и текст.
home-open-library-prompt = Отворете книга от Библиотека, за да започнете да четете
home-recent-heading = Скорошни книги
home-send-books = Изпращане на книги през Wi-Fi
home-start-reading = Започване на четенето
home-stats-goal-met = Целта е изпълнена · { $amount } днес
home-stats-goal-met-short = Целта е изпълнена днес
home-stats-goal-min = { $done } / { $goal } днес
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } стр.
       *[other] { $done }/{ $goal } стр.
    }
home-stats-goal-pages-today =
    { $count ->
        [one] { $done } / { $goal } страница днес
       *[other] { $done } / { $goal } страници днес
    }
home-stats-none-week = Няма тази седмица
home-stats-none-yet = Още няма четене
home-stats-pages-week = { $amount } тази седмица
home-stats-today = { $duration } днес
home-stats-week = { $duration } тази седмица
home-title = Начало
home-update-action = Актуализиране
home-update-available = Verso { $version } е наличен
library-action-delete = Изтриване
library-action-delete-dots = Изтриване…
library-action-details = Подробности
library-action-folder-details = Подробности
library-action-mark-all-finished = Отбелязване на всички като прочетени
library-action-mark-all-unfinished = Отбелязване на всички като незавършени
library-action-mark-dnf = Отбелязване като недочетена
library-action-mark-finished = Отбелязване като прочетена
library-action-mark-unfinished = Отбелязване като незавършена
library-action-move = Преместване
library-action-new-folder = Нова папка…
library-action-open = Отваряне
library-action-paste = Поставяне
library-action-pin = Закачане в Начало
library-action-remove-home = Премахване от Начало
library-action-rename = Преименуване…
library-action-search-folder = Търсене в тази папка
library-action-search-group = Търсене в тази група
library-action-select = Избиране
library-action-select-all = Избиране на всички
library-action-synopsis = Резюме
library-action-unpin = Откачане от Начало
library-add-books-hint = Добавете книги, след което докоснете Опресняване.
library-clash-apply-all = Прилагане към останалите
library-clash-book = „{ $name }“ или данните ѝ от KOReader вече съществуват тук.
library-clash-file = „{ $name }“ вече съществува тук.
library-clash-folder = Папка с име „{ $name }“ вече съществува тук.
library-clash-keep-both = Запазване и на двете
library-clash-skip = Пропускане
library-clash-title = Името вече е заето
library-count-items =
    { $count ->
        [one] 1 елемент
       *[other] { $count } елемента
    }
library-count-other-files =
    { $count ->
        [one] 1 друг файл
       *[other] { $count } други файла
    }
library-count-results =
    { $count ->
        [one] 1 резултат
       *[other] { $count } резултата
    }
library-counting-folder = Преброяване на съдържанието на папката…
library-counting-selection = Преброяване на избраните елементи…
library-create-button = Създаване
library-delete-book-body = „{ $title }“ и напредъкът ѝ в четенето ще бъдат премахнати от това устройство.
library-delete-book-error = Книгата не може да се изтрие: { $error }
library-delete-book-title = Да се изтрие ли книгата?
library-delete-books-with-progress =
    { $count ->
        [one] 1 книга и напредъкът ѝ в четенето
       *[other] { $count } книги и напредъкът им в четенето
    }
library-delete-folder-body = „{ $name }“ и всичко в нея ще бъдат премахнати от това устройство: { $items }.
library-delete-folder-empty =
    { $count ->
        [0] Празната папка „{ $name }“ ще бъде премахната от това устройство.
        [1] „{ $name }“ и празната папка в нея ще бъдат премахнати от това устройство.
       *[other] „{ $name }“ и { $count } празни папки в нея ще бъдат премахнати от това устройство.
    }
library-delete-folder-partial = { $error }. Преди спирането са премахнати: { $books }.
library-delete-folder-title = Да се изтрие ли папката?
library-delete-selection-body = { $items } ще бъдат премахнати от това устройство.
library-delete-selection-title = Да се изтрие ли изборът?
library-delete-selection-with-folders = Изборът и всичко в неговите папки ще бъдат премахнати от това устройство: { $items }.
library-deleted-book-keep-sidecar = Изтрита е „{ $name }“, но данните ѝ от KOReader не могат да се премахнат
library-deleted-items = Изтрити: { $items }
library-deleted-items-sidecars = Изтрити: { $items } (запазени данни от KOReader за { $books })
library-deleted-name = Изтрита е „{ $name }“
library-deleted-partial-header = Изтрити { $deleted } от { $total }:
library-deleted-sidecars-stayed = Изтрити, но данните им от KOReader останаха:
library-deleting = Изтриване…
library-deleting-items = Изтриване на { $items }…
library-deletion-incomplete-title = Изтриването е непълно
library-empty = Празно
library-empty-books = Още няма книги
library-empty-folder = Тази папка е празна
library-empty-genres = Няма жанрове. Те идват от собствените етикети на книгите: теми на EPUB, етикети на calibre, етикети на Markdown.
library-empty-group = Тази група е празна
library-empty-series = Няма серии. Те идват от метаданните на EPUB, FB2 и calibre.
library-finding-books = Търсене на книги
library-finding-books-ellipsis = Търсене на книги…
library-folder-books-including-subfolders = { $books }, включително подпапките
library-folder-created = Папката е създадена
library-folder-details-title = Подробности за папката
library-folder-name-placeholder = Име на папка
library-folder-path = Път до папката
library-folder-renamed = Папката е преименувана
library-go-to-page = Към страница
library-loading-states = Зареждане на състоянията на четене…
library-mark-confirm-finished = Отбелязване като прочетени
library-mark-confirm-unfinished = Отбелязване като незавършени
library-mark-folder-finished-body =
    { $count ->
        [one] Да се отбележи ли 1 книга в „{ $name }“ и нейните подпапки като прочетена? Позициите за четене се запазват.
       *[other] Да се отбележат ли { $count } книги в „{ $name }“ и нейните подпапки като прочетени? Позициите за четене се запазват.
    }
library-mark-folder-finished-title = Да се отбележи ли папката като прочетена?
library-mark-folder-finished-unknown-body = Да се отбележат ли книгите в „{ $name }“ и нейните подпапки като прочетени? Позициите за четене се запазват.
library-mark-folder-unfinished-body =
    { $count ->
        [one] Да се отбележи ли 1 книга в „{ $name }“ и нейните подпапки като незавършена? Тя се връща там, където сте спрели да четете.
       *[other] Да се отбележат ли { $count } книги в „{ $name }“ и нейните подпапки като незавършени? Те се връщат там, където сте спрели да четете.
    }
library-mark-folder-unfinished-title = Да се отбележи ли папката като незавършена?
library-mark-folder-unfinished-unknown-body = Да се отбележат ли книгите в „{ $name }“ и нейните подпапки като незавършени? Те се връщат там, където сте спрели да четете.
library-mark-group-finished-body =
    { $count ->
        [one] Да се отбележи ли 1 книга в „{ $name }“ като прочетена? Позициите за четене се запазват.
       *[other] Да се отбележат ли { $count } книги в „{ $name }“ като прочетени? Позициите за четене се запазват.
    }
library-mark-group-finished-title = Да се отбележат ли всички като прочетени?
library-mark-group-finished-unknown-body = Да се отбележат ли книгите в „{ $name }“ като прочетени? Позициите за четене се запазват.
library-mark-group-unfinished-body =
    { $count ->
        [one] Да се отбележи ли 1 книга в „{ $name }“ като незавършена? Тя се връща там, където сте спрели да четете.
       *[other] Да се отбележат ли { $count } книги в „{ $name }“ като незавършени? Те се връщат там, където сте спрели да четете.
    }
library-mark-group-unfinished-title = Да се отбележат ли всички като незавършени?
library-mark-group-unfinished-unknown-body = Да се отбележат ли книгите в „{ $name }“ като незавършени? Те се връщат там, където сте спрели да четете.
library-marked-dnf = Отбелязана като недочетена
library-marked-finished = Отбелязана като прочетена
library-marked-group-finished = Отбелязани като прочетени: { $books } в „{ $name }“
library-marked-group-partial = Състоянието на книгата не може да се запази: { $error }. Отбелязани: { $books }.
library-marked-group-unfinished = Отбелязани като незавършени: { $books } в „{ $name }“
library-marked-unfinished = Отбелязана като незавършена
library-marking-progress = Отбелязване на „{ $name }“…
library-missing-folders-line1 =
    { $count ->
        [1] Verso не може да намери папката на библиотеката { $paths }. Може да е преименувана, преместена или изтрита.
       *[other] Verso не може да намери папките на библиотеката { $paths }. Може да са преименувани, преместени или изтрити.
    }
library-missing-folders-line2 =
    { $count ->
        [1] Изберете папките си отново или докоснете Опресняване, ако се е върнала.
       *[other] Изберете папките си отново или докоснете Опресняване, ако са се върнали.
    }
library-move-cancelled =
    { $skipped ->
        [0] Преместени { $moved } от { $total } · останалите са оставени на място
       *[other] Преместени { $moved } от { $total } · пропуснати: { $skipped } · останалите са оставени на място
    }
library-move-failed-header =
    { $skipped ->
        [0] Преместени { $moved } от { $total }, преди да спре.
       *[other] Преместени { $moved } от { $total } (пропуснати: { $skipped }), преди да спре.
    }
library-move-incomplete-title = Преместването е непълно
library-move-partial-toast = Преместени { $moved } от { $total }, преди да спре
library-moved-items =
    { $skipped ->
        [0] Преместени: { $items }
       *[other] Преместени: { $items } · пропуснати: { $skipped }
    }
library-new-folder-title = Нова папка
library-no-books-found-in = Няма намерени книги в { $paths }.
library-no-books-short = Няма книги
library-open-book-removed = Книгата е премахната
library-open-state-unreadable = Запазеното място на тази книга не може да се прочете. Опитайте отново след малко.
library-page-of = Страница { $page } от { $pages }
library-paste-choose-dest = Изберете папка за местоназначение
library-paste-choose-other = Изберете друга папка
library-paste-inside-moving = Не може да се постави в папка, която се премества
library-paste-or-cancel-first = Първо поставете или откажете
library-pin-limit = Могат да се закачат най-много { $max } книги. Първо откачете една.
library-pinned = Закачена в Начало
library-removed-from-home = Премахната от Начало
library-rename-button = Преименуване
library-rename-folder-title = Преименуване на папка
library-row-dnf = Недоч.
library-save-choices-error = Сортирането и изгледът не могат да се запазят: { $error }
library-save-nav-error = Навигацията в библиотеката не може да се запази: { $error }
library-save-status-error = Състоянието на книгата не може да се запази: { $error }
library-scanning = Сканиране…
library-scope-author = Този автор
library-scope-folder = Тази папка
library-scope-genre = Този жанр
library-scope-group = Тази група
library-scope-series = Тази серия
library-search-empty-scope = Няма книги в този обхват.
library-search-no-match = Няма съвпадащи книги. Опитайте друго заглавие, автор или име на файл.
library-search-placeholder = Заглавие, автор, серия или жанр
library-search-title = Търсене
library-selection-changed = Изборът се промени; изберете отново
library-selection-count =
    { $count ->
        [one] 1 избрана
       *[other] { $count } избрани
    }
library-selection-moving = Преместване на { $items }
library-selection-word = избрани
library-starts-with = Започва с { $start }
library-synopsis-empty = Тази книга няма резюме
library-synopsis-empty-sheet = Тази книга няма резюме.
library-synopsis-error = Резюмето не може да се прочете: { $error }
library-synopsis-title = Резюме
library-title = Библиотека
library-unpinned = Откачена от Начало
library-updated = Библиотеката е актуализирана
library-view-label = Изглед
library-view-list = Списък
library-view-tiles = Плочки
