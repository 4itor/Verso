### Localisation française de Verso — traduction partielle
### To add a new language, copy this file to `crates/verso/locales/<code>.ftl`,
### set `locale-name` to its autonym, and translate the messages.
### TRANSLATING.md at the top of the repository explains the details.

## Locale Metadata

locale-name = Français
# Between the whole and the fractional part of a number: 6.1 MB.
decimal-separator = ,

## Common Actions & Switches

action-cancel = Annuler
action-done = OK
action-ok = OK
action-reset-default = Rétablir la valeur par défaut
action-save = Enregistrer
common-cancel = Annuler
common-cancelling = Annulation…
common-close = Fermer
common-details = Détails
common-ok = OK
common-try-again = Réessayer
switch-off = Désactivé
switch-on = Activé

## Shared Formatting: Months & Dates

month-short-1 = janv.
month-short-2 = févr.
month-short-3 = mars
month-short-4 = avr.
month-short-5 = mai
month-short-6 = juin
month-short-7 = juil.
month-short-8 = août
month-short-9 = sept.
month-short-10 = oct.
month-short-11 = nov.
month-short-12 = déc.
month-long-1 = janvier
month-long-2 = février
month-long-3 = mars
month-long-4 = avril
month-long-5 = mai
month-long-6 = juin
month-long-7 = juillet
month-long-8 = août
month-long-9 = septembre
month-long-10 = octobre
month-long-11 = novembre
month-long-12 = décembre
# A month after the day in a full date: 5 May 2026.
month-genitive-1 = janvier
month-genitive-2 = février
month-genitive-3 = mars
month-genitive-4 = avril
month-genitive-5 = mai
month-genitive-6 = juin
month-genitive-7 = juillet
month-genitive-8 = août
month-genitive-9 = septembre
month-genitive-10 = octobre
month-genitive-11 = novembre
month-genitive-12 = décembre
date-release = { $day } { $month } { $year }
clock-date = { $day } { $month } { $year }
clock-date-short = { $day } { $month }
# The 12-hour clock in the reader's bars; $time is the hour and minutes (2:41).
clock-am = { $time } AM
clock-pm = { $time } PM
clock-since-today = aujourd’hui à { $time }
clock-since-yesterday = hier à { $time }
clock-since-month-day = le { $day } { $month }
clock-since-date = le { $day } { $month } { $year }
clock-ago-today = aujourd’hui
clock-ago-yesterday = hier
clock-ago-days =
    { $count ->
        [one] il y a { $count } jour
       *[other] il y a { $count } jours
    }

## Shared Formatting: Durations, Sizes & Domain Labels

duration-under-min = < 1 min
duration-min = { $minutes } min
duration-hours = { $hours } h
duration-hours-min = { $hours } h { $minutes } min
size-gb = { $value } Go
size-mb = { $value } Mo
book-series-number = { $series } · Tome { $number }
browse-folders = Dossiers
browse-all-books = Tous les livres
browse-authors = Auteurs
browse-series = Séries
browse-genres = Genres
browse-status = Statut
browse-count-folders =
    { $count ->
        [one] { $count } dossier
       *[other] { $count } dossiers
    }
browse-count-books =
    { $count ->
        [one] { $count } livre
       *[other] { $count } livres
    }
browse-count-authors =
    { $count ->
        [one] { $count } auteur
       *[other] { $count } auteurs
    }
browse-count-series =
    { $count ->
        [one] { $count } série
       *[other] { $count } séries
    }
browse-count-genres =
    { $count ->
        [one] { $count } genre
       *[other] { $count } genres
    }
browse-count-groups =
    { $count ->
        [one] { $count } groupe
       *[other] { $count } groupes
    }
status-reading = En cours
status-unread = Non lu
status-finished = Terminé
status-did-not-finish = Abandonné
library-unknown-author = Auteur inconnu
library-standalones = Livres hors série
library-count-standalones =
    { $count ->
        [one] { $count } livre hors série
       *[other] { $count } livres hors série
    }
library-language-unknown = Inconnue
library-language-detected = { $language } (détectée)
library-language-detected-tagged = { $language } (détectée ; langue déclarée : { $tagged })
language-name-af = afrikaans
language-name-ak = akan
language-name-sq = albanais
language-name-am = amharique
language-name-ar = arabe
language-name-hy = arménien
language-name-az = azéri
language-name-eu = basque
language-name-be = biélorusse
language-name-bn = bengali
language-name-bs = bosnien
language-name-br = breton
language-name-bg = bulgare
language-name-my = birman
language-name-ca = catalan
language-name-zh = chinois
language-name-hr = croate
language-name-cs = tchèque
language-name-da = danois
language-name-nl = néerlandais
language-name-en = anglais
language-name-eo = espéranto
language-name-et = estonien
language-name-fo = féroïen
language-name-fi = finnois
language-name-fr = français
language-name-fy = frison
language-name-gl = galicien
language-name-ka = géorgien
language-name-de = allemand
language-name-el = grec
language-name-gu = goudjarati
language-name-he = hébreu
language-name-hi = hindi
language-name-hu = hongrois
language-name-is = islandais
language-name-id = indonésien
language-name-ga = irlandais
language-name-it = italien
language-name-ja = japonais
language-name-jv = javanais
language-name-kn = kannada
language-name-kk = kazakh
language-name-km = khmer
language-name-ko = coréen
language-name-ky = kirghize
language-name-lo = lao
language-name-la = latin
language-name-lv = letton
language-name-lt = lituanien
language-name-lb = luxembourgeois
language-name-mk = macédonien
language-name-ms = malais
language-name-ml = malayalam
language-name-mt = maltais
language-name-mr = marathi
language-name-mn = mongol
language-name-ne = népalais
language-name-no = norvégien
language-name-nb = norvégien bokmål
language-name-nn = norvégien nynorsk
language-name-oc = occitan
language-name-or = odia
language-name-fa = persan
language-name-pl = polonais
language-name-pt = portugais
language-name-pa = pendjabi
language-name-ro = roumain
language-name-ru = russe
language-name-gd = gaélique écossais
language-name-sr = serbe
language-name-sn = shona
language-name-si = cinghalais
language-name-sk = slovaque
language-name-sl = slovène
language-name-es = espagnol
language-name-sw = swahili
language-name-sv = suédois
language-name-tl = tagalog
language-name-tg = tadjik
language-name-ta = tamoul
language-name-tt = tatar
language-name-te = télougou
language-name-th = thaï
language-name-tr = turc
language-name-tk = turkmène
language-name-uk = ukrainien
language-name-ur = ourdou
language-name-uz = ouzbek
language-name-vi = vietnamien
language-name-cy = gallois
language-name-yi = yiddish
language-name-zu = zoulou
sort-title = Titre
sort-author = Auteur
sort-series = Série
sort-recently-read = Lus récemment
sort-recently-added = Ajoutés récemment
bar-item-chapter-title = Titre du chapitre
bar-item-chapter-pages-left = Chapitre, p. restantes
bar-item-book-title = Titre du livre
bar-item-author = Auteur
bar-item-pages-left = P. restantes (chap.)
bar-item-page-in-chapter = Page dans le chapitre
bar-item-time-left-chapter = Temps restant (chap.)
bar-item-percent = Pourcentage
bar-item-page-total = Page / total
bar-item-book-page = Page du livre
bar-item-time-left-book = Temps restant du livre
bar-item-clock-24 = Horloge (24 h)
bar-item-clock-12 = Horloge (12 h)
bar-item-battery = Batterie
battery-level = { $percent } %
battery-level-charging = { $percent } % · En charge
reader-bar-pages-left =
    { $count ->
        [one] { $count } page restante
       *[other] { $count } pages restantes
    }
# Pages restantes après le titre du chapitre : garder un libellé court.
reader-bar-chapter-pages-left =
    { $count ->
        [one] Reste { $count } p.
       *[other] Reste { $count } p.
    }
reader-bar-time-left-chapter = { $time } restant dans le chapitre
reader-bar-time-left-book = { $time } restant dans le livre
annotation-style-highlight = Surlignage
annotation-style-underline = Soulignement
annotation-style-strikethrough = Texte barré
color-yellow = Jaune
color-orange = Orange
color-blue = Bleu
color-pink = Rose
color-green = Vert
auto-rotate-off = Désactivée
auto-rotate-portrait = Portrait
auto-rotate-landscape = Paysage
auto-rotate-all = Toutes

## Shared Formatting: Errors (Updates, Dictionaries, Sync, Network, SSH)

update-err-wifi-off = Le Wi-Fi est désactivé. Activez-le pour rechercher les mises à jour.
update-err-not-connected = Le Wi-Fi n’est pas encore connecté à un réseau.
update-err-no-connection = Impossible de se connecter au Wi-Fi. Vérifiez qu’un réseau enregistré est à portée.
update-err-timeout = Le serveur de mises à jour a mis trop de temps à répondre.
update-err-unreachable = Impossible de joindre le serveur de mises à jour. Le réseau est-il connecté à Internet ?
update-err-tls = Impossible d’établir une connexion sécurisée. Vérifiez la date et l’heure sur { $device }.
update-err-not-found = Aucune version n’a été trouvée sur le serveur de mises à jour.
update-err-http-status = Le serveur de mises à jour a rencontré un problème (erreur { $code }).
update-err-too-large = Le serveur de mises à jour a envoyé un fichier anormalement volumineux.
update-err-insecure = L’adresse de mise à jour n’utilise pas le protocole sécurisé HTTPS.
update-err-fetch-other = Impossible de télécharger les informations sur la version.
update-err-no-keys = Cette version ne contient pas les clés nécessaires pour vérifier les mises à jour.
update-err-needs-newer = Cette mise à jour nécessite une version plus récente de Verso. Installez-la manuellement.
update-err-manifest = Les informations sur la version sont endommagées.
update-err-unsigned = Cette version a été ignorée, car elle n’est pas signée par Verso.
update-err-stale = Le serveur a proposé une version antérieure à celle déjà proposée. Elle a été ignorée.
update-err-unread = Impossible de lire l’historique des mises à jour de Verso. Réessayez dans une minute.
update-err-unknown = La dernière vérification a échoué.
update-status-checking = Vérification en cours…
# $error is one of the update-err-* sentences; $tried and $checked are clock-since-* times.
update-status-error-tried = Tentative { $tried } : { $error }
update-status-error-checked = { $error } Dernière vérification { $checked }.
update-status-error-tried-checked = Tentative { $tried } : { $error } Dernière vérification { $checked }.
update-status-available = Verso { $version } est disponible (téléchargement de { $size }).
update-status-available-checked = Verso { $version } est disponible (téléchargement de { $size }). Vérification { $checked }.
update-status-available-skipped = Verso { $version } est disponible (téléchargement de { $size }). Vous avez ignoré cette version.
update-status-available-skipped-checked = Verso { $version } est disponible (téléchargement de { $size }). Vous avez ignoré cette version. Vérification { $checked }.
update-status-from-file = Verso { $version } peut être installé à partir d’un fichier sur { $device }.
update-status-from-file-blocked = Verso { $version } est sur { $device }, mais il manque des fichiers pour l’installation.
update-status-up-to-date = À jour. Vérification { $checked }.
update-status-never-checked = Aucune vérification pour le moment.
update-dl-title-wifi-off = Wi-Fi désactivé
update-dl-title-not-connected = Wi-Fi non connecté
update-dl-title-no-connection = Impossible de se connecter au Wi-Fi
update-dl-title-tls = Impossible d’établir une connexion sécurisée
update-dl-title-server = Impossible de joindre le serveur de mises à jour
update-dl-title-verification = Échec de la vérification de la mise à jour
update-dl-title-refused = Impossible d’installer cette mise à jour
update-dl-title-unread = Impossible de lire l’historique des mises à jour
update-dl-title-low-battery = Batterie faible
update-dl-title-no-space = Espace insuffisant
update-dl-title-up-to-date = Déjà à jour
update-dl-title-newer = Une version plus récente est disponible
update-dl-title-update-first = Mettez d’abord Verso à jour
update-dl-title-already-installed = Déjà installé
update-dl-title-unavailable = Non disponible
update-dl-title-already-removed = Déjà supprimé
update-dl-title-stopped = Téléchargement interrompu
update-dl-title-save = Impossible d’enregistrer la mise à jour
update-dl-title-cancelled = Mise à jour annulée
update-dl-err-wifi-off = Activez le Wi-Fi dans Paramètres → Wi-Fi et transfert, puis réessayez.
update-dl-err-not-connected = Le Wi-Fi est activé, mais il n’est pas encore connecté à un réseau. Réessayez dans un instant.
update-dl-err-manifest = Les informations sur la version étaient endommagées. Aucun fichier n’a été téléchargé. Réessayez plus tard.
update-dl-err-unsigned = La version n’est pas signée par Verso. Aucun fichier n’a été téléchargé.
update-dl-err-low-battery = La batterie est à { $percent } %. Pour lancer la mise à jour, chargez-la jusqu’à { $min } % ou branchez un chargeur.
update-dl-err-no-space = La mise à jour nécessite { $size } d’espace supplémentaire sur { $device }. Supprimez quelques livres, puis réessayez.
update-dl-err-disk-full = L’espace de stockage de { $device } a été saturé pendant le téléchargement. Supprimez quelques livres, puis réessayez.
update-dl-err-up-to-date = Verso est déjà à jour.
update-dl-err-release-changed = Verso { $version } est sorti entre-temps. Relancez la mise à jour pour obtenir cette version.
update-dl-err-module-update-first = Ce téléchargement nécessite la dernière version de Verso. Mettez Verso à jour, puis réessayez.
update-dl-err-module-installed = Ce téléchargement est déjà installé.
update-dl-err-module-unknown = Ce téléchargement n’est plus proposé.
update-dl-err-not-installed = Ce téléchargement n’est pas installé.
update-dl-err-network = Le téléchargement a été interrompu. Réessayez pour le reprendre.
update-dl-err-damaged = La mise à jour téléchargée était endommagée. Aucune modification n’a été apportée. Réessayez plus tard.
update-dl-err-storage = Impossible d’enregistrer la mise à jour dans l’espace de stockage de { $device }.
update-dl-err-cancelled = Mise à jour annulée.
update-dl-title-part-damaged = Un fichier copié est endommagé
update-dl-title-files-changed = Un fichier a été modifié
update-dl-title-blocked = Des fichiers sont manquants
update-dl-err-part-damaged = Le fichier { $file } est endommagé. Aucune modification n’a été apportée. Copiez-le à nouveau.
update-dl-err-files-changed = Le fichier a été modifié ou supprimé. Copiez-le à nouveau sur { $device }.
update-dl-err-blocked = Copiez d’abord { $files } dans le même dossier que la mise à jour.
dict-dl-err-not-found = La liste des dictionnaires est introuvable sur le serveur.
dict-dl-err-http-status = Le serveur de dictionnaires a rencontré un problème (erreur { $code }).
dict-dl-err-unreachable = Impossible de joindre le serveur de dictionnaires. Le réseau est-il connecté à Internet ?
dict-dl-err-catalog-newer = La liste des dictionnaires nécessite une version plus récente de Verso.
dict-dl-err-catalog-damaged = La liste des dictionnaires est endommagée.
dict-dl-err-catalog-unsigned = La liste des dictionnaires a été ignorée, car elle n’est pas signée par Verso.
dict-dl-err-stale = Le serveur a envoyé une liste de dictionnaires plus ancienne. Elle a été ignorée.
dict-dl-err-not-offered = Ce dictionnaire n’est plus proposé.
dict-dl-err-update-verso = Ce dictionnaire nécessite Verso { $version } ou une version ultérieure.
dict-dl-err-low-battery = La batterie est à { $percent } %. Chargez-la jusqu’à { $min } % ou branchez un chargeur.
dict-dl-err-no-space = Il faut { $needed } d’espace libre ; il reste { $free }. Retirez d’abord des livres ou dictionnaires.
dict-dl-err-disk-full = L’espace de stockage est saturé. Libérez de l’espace, puis réessayez.
dict-dl-err-download = Le téléchargement a été interrompu. Réessayez pour le reprendre là où il s’est arrêté.
dict-dl-err-damaged = Le fichier téléchargé était endommagé. Rien n’a été installé. Réessayez.
dict-dl-err-storage = Impossible d’enregistrer le dictionnaire : { $error }
dict-dl-err-not-installed = Ce dictionnaire n’est pas installé.
dict-dl-err-cancelled = Opération annulée.
sync-err-unauthorized = Nom d’utilisateur ou mot de passe incorrect
sync-err-forbidden = Le serveur a refusé l’accès
sync-err-too-many-requests = Le serveur est occupé
sync-err-status = Le serveur a renvoyé le code { $code }
sync-err-network = Impossible de joindre le serveur : { $error }
sync-err-unreadable = Impossible de lire la réponse du serveur
sync-err-conflict = Un autre appareil a enregistré une position de lecture plus récente
sync-err-not-kept = Le serveur n’a pas enregistré la position de lecture : vérifiez l’adresse et le nom d’utilisateur
sync-err-off = La synchronisation de la progression de lecture est désactivée
sync-err-no-login = Les identifiants du serveur ne sont pas configurés
sync-err-storage = Impossible de lire l’état de synchronisation enregistré
sync-addr-spaces = Une adresse ne peut pas contenir d’espaces
sync-addr-scheme = L’adresse doit commencer par https:// ou http://
translate-key-too-long = La clé API est trop longue.
translate-key-invalid = Cette clé ne semble pas être une clé API DeepL.
net-err-wifi-off = Impossible de désactiver le Wi-Fi
net-err-wifi-on = Impossible d’activer le Wi-Fi
net-err-bluetooth-switch = Impossible de modifier l’état du Bluetooth
net-err-bluetooth-on = Impossible d’activer le Bluetooth
net-err-bluetooth-off = Impossible de désactiver le Bluetooth
net-err-wifi-ssh = Impossible de modifier l’état du Wi-Fi ou de SSH
net-err-ssh-stop-wifi-on = Impossible d’arrêter SSH. Le Wi-Fi est resté activé.
net-err-ssh-start = Impossible de démarrer SSH
net-err-ssh-stop = Impossible d’arrêter SSH
ssh-not-installed = Non installé ({ $path } est introuvable)
ssh-no-keys = Aucune clé SSH : ajoutez-en une dans { $path }

## App Shell, Prompts, Sleep, Reports & Screenshots

exit-title = Quitter Verso ?
exit-button = Quitter
exit-message = Vous reviendrez à l’écran d’accueil de { $device }.
exit-ssh-title = SSH est toujours actif
exit-ssh-message = SSH restera actif après la fermeture de Verso. Arrêtez-le pour fermer les connexions à distance, ou quittez Verso sans l’arrêter.
exit-ssh-stopping = Arrêt de SSH…
exit-stop-and-exit = Arrêter et quitter
exit-stop-ssh-failed = Impossible d’arrêter SSH. Réessayez ou choisissez Quitter.
exit-dictionary-busy = Les paramètres des dictionnaires sont encore en cours d’enregistrement. Réessayez dans un instant.
usb-title = USB connecté
usb-message =
    { $device ->
        [Kindle] Vous pouvez continuer à lire dans Verso pendant la recharge. Quittez Verso pour transférer des livres depuis votre ordinateur.
       *[other] Vous pouvez continuer à lire dans Verso pendant la recharge. Quittez Verso pour revenir à { $device }, puis connectez votre appareil à l’ordinateur pour transférer des livres.
    }
usb-exit-button =
    { $device ->
        [Kindle] Quitter pour se connecter à l’ordinateur
       *[other] Quitter et revenir à { $device }
    }
usb-keep-reading = Continuer la lecture
sleep-refused-downloading = Impossible de mettre l’appareil en veille pendant le téléchargement d’une mise à jour
sleep-refused-kept-awake = Impossible de mettre l’appareil en veille tant que le maintien en éveil est activé
sleep-refused-failed = Impossible de mettre { $device } en veille
report-saved = Rapport enregistré : { $name }
report-failed = Impossible de créer un rapport de problème
report-sheet-title = Rapport de problème enregistré
report-sheet-saved =
    Enregistré dans :
    { $path }

    Copiez le rapport via Transfert Wi-Fi → Fichiers → Rapports (ou par USB), puis joignez-le à un signalement de bug. Les titres des livres ont été retirés.
screenshot-countdown =
    { $count ->
        [one] Capture d’écran dans { $count } seconde — touchez pour annuler
       *[other] Capture d’écran dans { $count } secondes — touchez pour annuler
    }
screenshot-still-saving = La dernière capture d’écran est encore en cours d’enregistrement
screenshot-save-failed = Impossible d’enregistrer la capture d’écran
screenshot-saved = Capture d’écran enregistrée : { $name }
screenshot-no-space = Espace insuffisant pour une capture d’écran
screenshot-frozen = Impossible d’enregistrer la capture pendant le redémarrage de Verso
toast-save-auto-rotate-failed = Impossible d’enregistrer le réglage de la rotation automatique
toast-save-auto-brightness-failed = Impossible d’enregistrer le réglage de la luminosité automatique
toast-save-dark-mode-failed = Impossible d’enregistrer le réglage du mode nuit
toast-save-page-animation-failed = Impossible d’enregistrer le réglage de l’animation de page
toast-save-page-buttons-failed = Impossible d’enregistrer le réglage des boutons de changement de page
toast-save-orientation-failed = Impossible d’enregistrer l’orientation
toast-creating-report = Création du rapport de problème…
toast-sync-setup-first = Configurez d’abord la synchronisation de la progression de lecture dans les Paramètres
toast-syncing = Synchronisation en cours…
toast-synced = Synchronisation terminée
untested-title = Pas encore testé sur cet appareil ({ $device })
untested-message = Verso n’a pas encore été testé sur { $model }. Si vous rencontrez un problème, allez dans Paramètres → Aide → Créer un rapport de problème.
developer-title = Développeur
developer-keep-awake = Maintenir en éveil
developer-keep-awake-note = La mise en veille automatique est désactivée jusqu’au redémarrage de { $device }. D’ici là, le bouton d’alimentation et l’étui de mise en veille ne fonctionnent pas.
developer-keep-awake-error = Impossible de modifier le réglage de maintien en éveil

## Top Drawer & Rotation

tile-dark-mode = Mode nuit
tile-orientation = Orientation
tile-refresh = Actualiser
tile-transfer = Transfert Wi-Fi
tile-transfer-short = Transfert
tile-settings = Paramètres
tile-sleep = Veille
tile-exit = Quitter
tile-report = Rapport
tile-page-animation = Animation de changement de page
tile-swap-page-buttons = Inverser les boutons de changement de page
tile-sync = Synchronisation
tile-screenshot = Capture
tile-about = À propos
drawer-turning-on = Activation…
drawer-turning-off = Désactivation…
drawer-auto = Auto
drawer-on = Activé
drawer-off = Désactivé
drawer-checking = Vérification…
drawer-unknown = Inconnu
drawer-starting = Démarrage…
drawer-stopping = Arrêt…
drawer-unavailable = Indisponible
drawer-locked = Verrouillé
drawer-clear-screen = Effacer l’écran
drawer-web-app = Application web
drawer-books-files = Livres et fichiers
drawer-all-options = Toutes les options
drawer-now = Maintenant
drawer-to-device = Vers { $device }
drawer-problem-report = Rapport de problème
drawer-ram-cpu = RAM et CPU
drawer-tile-animation = Animation
drawer-tile-swap-keys = Inverser
drawer-tile-sync = Synchro
drawer-in-seconds = Dans { $seconds } secondes
drawer-wifi-off = Le Wi-Fi est désactivé
drawer-waiting-wifi = En attente du Wi-Fi…
drawer-light = Éclairage
drawer-auto-brightness = Auto
drawer-warmth = Chaleur
drawer-rotation = Rotation
drawer-problems = Problèmes
orientation-portrait = Portrait
orientation-landscape = Paysage
orientation-flipped = Inversé
orientation-upside-down = À l’envers
orientation-left = Gauche
orientation-landscape-left = Paysage à gauche
orientation-portrait-flipped = Portrait inversé
orientation-landscape-flipped = Paysage inversé
rotation-tap-top = Touchez le côté qui doit se trouver en haut.
rotation-auto-rotate = Rotation auto
keyboard-search = Chercher
pager-counter = { $current } sur { $total }

## Contents, Footnote & Page View

# A note, synopsis or release notes that couldn't be laid out; $error is technical.
paged-text-error = Impossible de mettre ce texte en page : { $error }
contents-title = Table des matières
contents-leave-notes-out = Exclure les notes du calcul de la progression
contents-loading = Chargement de la table des matières…
contents-empty = Ce livre n’a pas de table des matières
contents-count-in = Inclure dans le calcul de la progression
contents-leave-out = Exclure du calcul de la progression
contents-page-position = p. { $label }
footnote-title = Note
footnote-title-numbered = Note { $label }
footnote-go-to = Aller à la note
footnote-empty = Cette note ne contient pas de texte.
page-view-title = Affichage de la page
page-view-view = Affichage
page-view-crop = Rogner les marges
page-view-contrast = Contraste
page-view-page = Page
page-view-width = Largeur
page-view-columns = Colonnes
page-view-grid = Grille
page-view-panels = Cases
page-view-direction = De droite à gauche

## Folders, Folder Choice, Dictionary Folders & KOReader Import

folder-storage = Stockage de { $device }
folder-add-action = Ajouter ce dossier
folder-use-instead = Utiliser ce dossier à la place
folder-overridden = Les dossiers de livres sont définis par VERSO_BOOKS.
folder-library-add-note = Les livres de ce dossier et de ses sous-dossiers apparaîtront dans votre bibliothèque.
folder-library-narrow-note = Votre bibliothèque affichera uniquement ce dossier au lieu de { $outer }.
folder-library-already = Ce dossier figure déjà dans votre bibliothèque.
folder-added = Dossier ajouté : { $name }
folder-library-uses = La bibliothèque utilise désormais { $name }
folder-save-library-error = Impossible d’enregistrer les dossiers de livres
folder-picker-title = Ajouter un dossier
folder-open-error = Impossible d’ouvrir ce dossier.
folder-up-to = Remonter à { $folder }
folder-no-subfolders = Aucun sous-dossier
folder-choice-no-books = Pas encore de livres sur { $device }. Verso lit EPUB, PDF, FB2, TXT, BD et Markdown, mais pas les AZW3, KFX ou MOBI d’Amazon. Envoyez-en par Wi-Fi depuis un ordinateur ou téléphone.
folder-choice-loose-cap = Au moins 1 000 livres sont à la racine de { $device }, hors des dossiers où Verso cherche. Déplacez-les dans un dossier via USB ou depuis Fichiers dans le transfert Wi-Fi.
folder-choice-loose =
    { $count ->
        [one] { $count } livre est à la racine de { $device }, hors des dossiers où Verso cherche. Déplacez-le dans un dossier via USB ou depuis Fichiers dans le transfert Wi-Fi.
       *[other] { $count } livres sont à la racine de { $device }, hors des dossiers où Verso cherche. Déplacez-les dans un dossier via USB ou depuis Fichiers dans le transfert Wi-Fi.
    }
folder-choice-zero-books = Aucun livre
folder-choice-cap-books = 1 000 livres ou plus
folder-choice-books-count =
    { $count ->
        [one] { $count } livre
       *[other] { $count } livres
    }
folder-choice-koreader-home = Dossier principal de KOReader
folder-choice-looking = Recherche de livres sur { $device }…
folder-choice-inside-chosen = Ce dossier se trouve dans { $folder }, qui est déjà sélectionné
folder-choice-keep-one = Conservez au moins un dossier
dict-folder-verso-always = Il s’agit du dossier de dictionnaires de Verso. Il est toujours inclus.
dict-folder-already = Ce dossier figure déjà dans vos dossiers de dictionnaires sous le nom « { $name } ».
dict-folder-max = Verso peut parcourir au maximum { $max } dossiers. Retirez-en d’abord un.
dict-folder-search-note = Verso recherchera les dictionnaires StarDict dans ce dossier et ses sous-dossiers.
dict-folder-already-simple = Ce dossier figure déjà dans vos dossiers de dictionnaires.
dict-folder-save-error = Impossible d’enregistrer les dossiers de dictionnaires
dict-folders-title = Dossiers de dictionnaires
dict-folders-add-koreader = Ajouter le dossier de KOReader
dict-folders-rescan = Relancer la recherche
dict-folders-downloads = Téléchargements
dict-folders-zero = Aucun dictionnaire
dict-folders-count =
    { $count ->
        [one] { $count } dictionnaire
       *[other] { $count } dictionnaires
    }
dict-folders-not-installed = Non installé
dict-folders-not-found = Introuvable
dict-folders-unreadable = Lecture incomplète · { $count }
dict-folders-limit = Trop de fichiers · { $count }
dict-folders-always-included = Toujours inclus · { $status }
dict-folders-limit-detail = Verso a arrêté la recherche dans ce dossier. Certains dictionnaires peuvent manquer.
dict-folders-verso-detail = Verso effectue toujours une recherche dans son propre dossier. Vous pouvez copier vos dictionnaires StarDict ici ou dans un sous-dossier.
dict-folders-downloads-detail = Les dictionnaires obtenus via l’option Obtenir des dictionnaires sont installés ici. Utilisez cette même option pour les supprimer.
dict-folders-list-heading = Dictionnaires :
dict-folders-config-error = Impossible de lire la configuration des dossiers de dictionnaires. La recherche est limitée au dossier de Verso. Ajouter un dossier remplace cette configuration. { $error }
dict-folders-note = Verso parcourt ces dossiers et leurs sous-dossiers. Retirer un dossier de la liste ne supprime aucun fichier. Touchez un dossier pour afficher ses détails.
dict-folder-removed = Dossier retiré : { $name }
ko-import-title = Importer depuis KOReader
ko-import-action = Importer
ko-import-read-failed = Impossible de lire les données de KOReader.
ko-import-failed = Impossible d’importer les données de KOReader.
ko-import-save-failed =
    { $imported }, puis échec de l’enregistrement : { $error }.

    Relancez l’importation pour traiter le reste.
ko-import-scanning = Lecture des données de KOReader…
ko-import-scanning-progress = Lecture des données de KOReader… { $done } sur { $total }
ko-import-importing-progress = Importation de la progression de lecture… { $done } sur { $total }
ko-import-importing-highlights = Importation des surlignages… { $done } sur { $total }
ko-import-done-none = Aucune donnée importée depuis KOReader
ko-import-done-progress =
    { $count ->
        [one] Progression de lecture importée de KOReader pour { $count } livre
       *[other] Progression de lecture importée de KOReader pour { $count } livres
    }
ko-import-done-highlights =
    { $count ->
        [one] Surlignages importés de KOReader pour { $count } livre
       *[other] Surlignages importés de KOReader pour { $count } livres
    }
ko-import-done-both =
    { $progress ->
        [one] Importation depuis KOReader : progression de lecture pour { $progress } livre et surlignages pour { $highlights }
       *[other] Importation depuis KOReader : progression de lecture pour { $progress } livres et surlignages pour { $highlights }
    }
ko-import-partial-progress =
    { $done ->
        [one] Progression importée : { $done } livre sur { $total }
       *[other] Progression importée : { $done } livres sur { $total }
    }
ko-import-partial-highlights =
    { $highlights-done ->
        [one] Surlignages importés : { $highlights-done } livre sur { $highlights-total }
       *[other] Surlignages importés : { $highlights-done } livres sur { $highlights-total }
    }
ko-import-partial-both =
    { $done ->
        [one] Progression importée : { $done } livre sur { $total }
       *[other] Progression importée : { $done } livres sur { $total }
    } ; surlignages : { $highlights-done ->
        [one] { $highlights-done } livre sur { $highlights-total }
       *[other] { $highlights-done } livres sur { $highlights-total }
    }
ko-import-empty = Aucune progression de lecture ni aucun surlignage trouvé dans KOReader.
ko-import-empty-note = KOReader conserve la progression de lecture et les surlignages de chaque livre dans un dossier .sdr à côté du fichier du livre.
ko-import-found-progress =
    { $count ->
        [one] Progression KOReader pour { $count } livre :
       *[other] Progression KOReader pour { $count } livres :
    }
ko-import-not-started =
    { $count ->
        [one] { "    " }{ $count } non commencé dans Verso
       *[other] { "    " }{ $count } non commencés dans Verso
    }
ko-import-newer-ko =
    { $count ->
        [one] { "    " }{ $count } plus récent dans KOReader
       *[other] { "    " }{ $count } plus récents dans KOReader
    }
ko-import-newer-verso =
    { $count ->
        [one] { "    " }{ $count } plus récent dans Verso (conservé)
       *[other] { "    " }{ $count } plus récents dans Verso (conservés)
    }
ko-import-up-to-date =
    { $count ->
        [one] { "    " }{ $count } déjà à jour
       *[other] { "    " }{ $count } déjà à jour
    }
ko-import-open-skipped =
    { $count ->
        [one] { "    " }{ $count } ouvert dans le lecteur (ignoré)
       *[other] { "    " }{ $count } ouverts dans le lecteur (ignorés)
    }
ko-import-finished-only =
    { $count ->
        [one] { "    " }{ $count } livre marqué comme terminé
       *[other] { "    " }{ $count } livres marqués comme terminés
    }
ko-import-dnf-only =
    { $count ->
        [one] { "    " }{ $count } livre marqué comme abandonné
       *[other] { "    " }{ $count } livres marqués comme abandonnés
    }
ko-import-finished-and-dnf = { "    " }Terminés : { $finished } ; abandonnés : { $dnf }
ko-import-hl-count =
    { $count ->
        [one] { $count } surlignage
       *[other] { $count } surlignages
    }
ko-import-note-count =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
ko-import-bm-count =
    { $count ->
        [one] { $count } marque-page
       *[other] { $count } marque-pages
    }
ko-import-with-highlights =
    { $books ->
        [one] Nouveautés dans { $books } livre : { $kinds }
       *[other] Nouveautés dans { $books } livres : { $kinds }
    }
ko-import-unreadable =
    { $count ->
        [one] Impossible de lire { $count } livre : { $names }
       *[other] Impossible de lire { $count } livres : { $names }
    }
ko-import-unreadable-more =
    { $count ->
        [one] { $count } livre illisible : { $names } et { $more } autres
       *[other] { $count } livres illisibles : { $names } et { $more } autres
    }
ko-import-note-up-to-date = Rien à importer : toutes les données sont déjà dans Verso.
ko-import-note-one-way = Import à sens unique : fichiers KOReader inchangés.

## Updates, Rollback & What's New

update-blocked = Démarrez Verso normalement pour installer les mises à jour.
update-action = Mettre à jour
update-later = Plus tard
update-skip = Ignorer cette version
update-no-notes = Aucune note pour cette version.
update-meta-line = Téléchargement de { $size } · publié le { $date }
update-meta-two-lines =
    Téléchargement de { $size }
    Publié le { $date }
update-meta-file-line = Depuis un fichier sur { $device } · publié le { $date }
update-meta-file-two-lines =
    Depuis un fichier sur { $device }
    Publié le { $date }
update-file-parts = Installe aussi : { $names }
update-file-blocked = Copiez d’abord { $files } dans le même dossier que l’archive ZIP, ou supprimez ce téléchargement dans Téléchargements.
update-whats-new = Nouveautés
update-title = Mise à jour
downloads-title = Téléchargements
update-installing-module = Installation de { $name }
update-removing-module = Suppression de { $name }
update-waiting-check = En attente de la fin de la recherche de mises à jour…
update-refused-title = Impossible de redémarrer
update-refused-body = Verso n’a pas pu enregistrer votre position de lecture et est resté ouvert. La mise à jour est déjà téléchargée et s’installera lorsque vous réessayerez.
update-preparing = Préparation…
update-downloading-progress = Téléchargement… { $done } sur { $total }
update-checking-files = Vérification des fichiers téléchargés…
update-updating = Mise à jour en cours…
update-restarting = Redémarrage…
update-restarts-soon = Verso va redémarrer dans un instant.
update-to-version = Mettre à jour vers la version { $version }
update-note-unchanged = Aucun changement : Verso { $version } est toujours installé.
update-note-kept = Vos livres, vos paramètres et vos positions de lecture sont conservés.
update-note-restarts = Verso redémarrera automatiquement à la fin du téléchargement. Vos livres, vos paramètres et vos positions de lecture sont conservés.
go-back-title = Revenir à Verso { $version } ?
go-back-confirm = Revenir en arrière
go-back-message = Verso redémarrera avec la version { $previous } et ne proposera plus la version { $current }. Vos livres, vos paramètres et vos positions de lecture sont conservés.
go-back-going = Retour à la version précédente…
rollback-reason-exit = Une erreur ({ $code }) a interrompu le démarrage.
rollback-reason-abort = Une erreur interne a interrompu le démarrage.
rollback-reason-signal = Le programme a planté au démarrage (signal { $signal }).
rollback-reason-hang = Le programme ne s’est pas ouvert dans les deux minutes.
rollback-reason-interrupted = Le démarrage a été interrompu deux fois, par exemple par un redémarrage.
rollback-reason-install = Impossible de mettre les fichiers en place.
rollback-reason-other = Motif indiqué par le lanceur : « { $reason } ».
rollback-new-version = la nouvelle version
rollback-previous-version = la version précédente
rollback-download-undone = Téléchargement annulé
rollback-module-requested = La modification de vos téléchargements a été annulée à votre demande. La version { $version } est toujours installée.
rollback-module-failed = Verso n’a pas démarré après la modification de vos téléchargements. Cette modification a donc été annulée. La version { $version } est toujours installée.
rollback-title-previous = Retour à la version précédente
rollback-title-version = Retour à Verso { $version }
rollback-summary-requested = Verso est revenu à la version { $version } à votre demande.
rollback-summary-failed = La version { $from } n’a pas démarré. Verso est donc revenu à la version { $to }.
rollback-wont-offer-again = La version { $version } ne sera plus proposée.
whats-new-from = Depuis Verso { $version }
whats-new-updated-title = Mise à jour vers Verso { $version } effectuée
whats-new-title = Nouveautés de Verso { $version }


## Settings: Top-Level, Pages & Shared

settings-title = Paramètres
settings-search-placeholder = Rechercher dans les paramètres
settings-no-match = Aucun paramètre ne correspond
settings-save-failed = Impossible d’enregistrer { $what }
settings-summary-lookup = Traduction : { $translate }
settings-summary-help = Configuration, signalement de problèmes et informations
settings-summary-about = Modèle, mémoire, stockage et processeur
settings-page-about = À propos de { $device }
settings-page-reading = Lecture
settings-page-display = Affichage
settings-page-library = Bibliothèque
settings-page-lookup = Dictionnaires et traduction
settings-page-wifi = Wi-Fi et transfert
settings-page-updates = Mises à jour et téléchargements
settings-page-help = Aide
settings-page-advanced = Paramètres avancés
settings-page-dark-mode = Mode nuit
settings-page-sleep-screen = Écran de veille
settings-page-sleep-options = Images
settings-page-sleep-picture = Image de veille
settings-page-language = Langue
settings-page-translate = Traduction
settings-page-library-folders = Dossiers de livres
settings-page-home = Accueil
settings-page-covers = Couvertures
settings-page-progress-bars = Barre d’avancement
settings-page-top-drawer = Volet supérieur
settings-page-keyboard-layouts = Dispositions du clavier
settings-page-text = Texte
settings-page-page-layout = Mise en page
settings-page-pages = Pages
settings-page-tap-zones = Zones tactiles
settings-page-highlights = Surlignages
settings-page-text-files = Fichiers texte
settings-page-interface = Interface
settings-page-interface-font = Police de l’interface
settings-page-progress-sync = Synchronisation
settings-page-sync-server = Serveur
settings-page-sync-options = Options synchro
settings-page-refresh = Rafraîchissement complet
settings-page-catalogs = Catalogues
settings-page-catalog-one = Catalogue
settings-page-catalog-folder = Dossier d’enregistrement des livres
settings-page-catalog-preset = Préréglage du catalogue
settings-short-lookup = Dictionnaires
settings-short-updates = Mises à jour
settings-short-about = À propos
settings-short-keyboard-layouts = Dispositions du clavier
settings-short-sync-options = Options synchro
settings-kw-display = écran, affichage, orientation
settings-kw-library = livres, emplacement, dossiers
settings-kw-lookup = recherche, définitions, dictionnaires, traduction
settings-kw-wifi = sans fil, réseau, transfert
settings-kw-updates = version, mise à niveau, mises à jour
settings-kw-help = assistance, bug, signalement
settings-kw-dark-mode = nuit, inversion, sombre
settings-kw-sleep-screen = économiseur d’écran, fond d’écran, couverture, veille
settings-kw-sleep-options = économiseur d’écran, fond d’écran, ordre, ajustement, arrière-plan, images, aléatoire, sélection
settings-kw-sleep-picture = économiseur d’écran, fond d’écran, image, photo, sélection, fixe, unique
settings-kw-language = langue, français, anglais, russe, interface
settings-kw-translate = deepl, google, traduire
settings-kw-top-drawer = tuiles, paramètres rapides, volet
settings-kw-home = récents, statistiques, statistiques de lecture, commencer à lire
settings-kw-covers = miniatures, badges, étirement, proportions, marges
settings-kw-progress-bars = lecture, pourcentage, points
settings-kw-keyboard-layouts = saisie, langue, clavier, disposition, azerty
settings-kw-text = police, caractères, taille, graisse, gras, interligne, espacement des mots, contraste, alignement, justification, paragraphes, retrait, césure, styles du livre, css, typographie
settings-kw-page-layout = marges, barres, barre supérieure, barre inférieure, en-tête, pied de page, progression, repères de chapitre, barre d’état
settings-kw-pages = numéros de page, page du livre, éditeur, pages réelles, numérotation, notes de bas de page, notes de fin, notes
settings-kw-tap-zones = tactile, tourner les pages, gaucher, moitiés, marque-page, rtl, arabe, hébreu, droite à gauche
settings-kw-highlights = soulignement, texte barré, surlignages
settings-kw-text-files = txt, texte brut, readme
settings-kw-interface = apparence, langue, interface
settings-kw-interface-font = police, interface, menus, inter
settings-kw-progress-sync = synchronisation, sync, bookorbit, koreader, crosspoint, serveur, kosync, position
settings-kw-sync-server = synchronisation, sync, bookorbit, koreader, crosspoint, kosync, adresse, identifiant, mot de passe, détails, titre, métadonnées
settings-kw-sync-options = synchro, synchronisation, ouverture, sortie de veille, intervalle, wi-fi, batterie, correspondance
settings-kw-refresh = rémanence, flash, rafraîchissement, encre électronique, e-ink
settings-kw-catalogs = opds, calibre, télécharger des livres
settings-kw-catalog-one = catalogue opds
settings-kw-catalog-folder = téléchargements, emplacement des livres
settings-kw-catalog-preset = préréglage, calibre, kavita, komga
settings-kw-about = appareil, système, modèle, mémoire, ram, stockage, processeur, cpu, micrologiciel, temps de fonctionnement, surveillance, version
settings-what-auto-rotate = la rotation automatique
settings-what-auto-wifi = le Wi-Fi automatique
settings-what-corner-tap = le toucher dans un coin
settings-what-reading-mark = le repère de lecture
settings-what-dark-mode = le mode nuit
settings-what-deepl-key = la clé API DeepL
settings-what-drawer-tiles = les tuiles du volet supérieur
settings-what-exit-confirm = la confirmation de fermeture
settings-what-folder-previews = les aperçus des dossiers
settings-what-hanging = la ponctuation suspendue
settings-what-highlight-colour = la couleur de surlignage
settings-what-highlight-style = le style de surlignage
settings-what-home = les paramètres de l’accueil
settings-what-interface-font = la police de l’interface
settings-what-keyboard-layouts = les dispositions du clavier
settings-what-kindle-store = le réglage de la boutique Kindle
settings-what-koreader = la progression de lecture de KOReader
settings-what-language = la langue
settings-what-notes-progress = l’exclusion des notes du calcul de la progression
settings-what-orientation = l’orientation
settings-what-page-animation = l’animation de page
settings-what-page-buttons = les boutons de changement de page
settings-what-double-tap = le double toucher
settings-what-page-layout = la mise en page
settings-what-page-chars = le nombre de caractères par page
settings-what-page-numbers = les numéros de page
settings-what-page-refresh = le rafraîchissement des pages
settings-what-screen-refresh = le rafraîchissement des menus
settings-what-progress-bars = les barres de progrès
settings-what-progress-sync = la synchronisation de la progression
settings-what-provider = le service de traduction
settings-what-rtl-turns = le changement de page de droite à gauche
settings-what-series-numbers = les numéros de série
settings-what-format-tags = les étiquettes de format
settings-what-settings = les paramètres
settings-what-skip-hidden = le réglage d’omission des sections masquées
settings-what-sleep-screen = l’écran de veille
settings-what-stretch-covers = l’étirement des couvertures
settings-what-sync-address = l’adresse de synchronisation
settings-what-sync-options = les options de synchronisation
settings-what-sync-password = le mot de passe de synchronisation
settings-what-sync-server = le serveur de synchronisation
settings-what-sync-username = le nom d’utilisateur de synchronisation
settings-what-tap-zones = les zones tactiles
settings-what-transfer-code = le code de transfert
settings-what-text = les paramètres du texte
settings-what-text-files = les paramètres des fichiers texte
settings-what-prelayout = la préparation de la mise en page en arrière-plan
settings-what-text-shaping = la composition du texte
settings-what-font-hinting = l’ajustement des glyphes à la grille de pixels
settings-what-update-checks = la recherche de mises à jour


## Settings: About

about-note-off = Les mesures sont relevées à l’ouverture de la page.
about-note-3s = Les mesures sont actualisées toutes les 3 secondes. Elles tiennent compte des ressources utilisées pour les effectuer.
about-interval-3s = 3 s
about-model = Modèle
about-firmware = Micrologiciel
about-uptime = Temps de fonctionnement
about-ram-pair = { $avail } / { $total } Mo
about-ram-pair-est = { $avail } / { $total } Mo (estimation)
about-ram-free-total = RAM libre / totale
about-verso-ram = RAM utilisée par Verso
about-storage-free-total = Stockage libre / total
about-system-cpu = Utilisation du processeur par le système
about-verso-cpu = Utilisation du processeur par Verso
about-load = Charge
about-mib = { $value } Mo
about-with-share = { $value } · { $percent } %
about-uptime-under-min = < 1 min
about-uptime-min = { $minutes } min
about-uptime-hours-min = { $hours } h { $minutes } min
about-uptime-days-hours = { $days } j { $hours } h
about-storage-gb = { $free } / { $total } Go
about-storage-mb = { $free } / { $total } Mo
about-device = Appareil
about-resources = Ressources
about-auto-refresh = Actualisation automatique
about-refresh = Actualiser
about-refresh-search = Actualiser les informations système
about-kw-device = modèle, micrologiciel, version, temps de fonctionnement
about-kw-resources = mémoire, ram, stockage, processeur, cpu, charge
about-kw-interval = temps réel, intervalle, fréquence
about-kw-refresh = actualiser, mettre à jour, relire


## Settings: Advanced

advanced-shaping-full = Complète
advanced-shaping-light = Allégée
advanced-shaping-full-note = HarfBuzz avec ligatures, ex. « fi », « Th », et prise en charge complète d’écritures comme l’arabe ou l’hindi. Le plus lent à mettre en page.
advanced-shaping-light-note = HarfBuzz avec crénage, sans ligatures. Mise en page 10 à 30 % plus rapide. Pour l’arabe, l’hébreu et les autres écritures complexes, le complet s’applique. Mode par défaut.
advanced-shaping-freetype-note = Composition la plus simple. Livres mis en page environ trois fois plus vite, sans ligatures ; espacement et coupures de mots parfois moins soignés.
advanced-summary-shaping = Composition du texte : { $shaping }
advanced-summary-hanging = ponctuation suspendue
advanced-summary-confirm-exit = confirmation avant de quitter
advanced-summary-kindle-store-kept = boutique Kindle maintenue en fonctionnement
advanced-summary-developer = mode développeur
advanced-shaping = Composition du texte
advanced-hanging = Ponctuation suspendue
advanced-hanging-note = La ponctuation en fin de ligne déborde dans la marge.
advanced-next-book = Les deux s’appliquent dès le prochain livre ouvert.
advanced-prelayout = Préparation de la mise en page en arrière-plan
advanced-prelayout-auto = Automatique
advanced-prelayout-charging = En charge seulement
advanced-prelayout-note = Prépare les livres au repos pour les ouvrir plus vite.
advanced-kw-prelayout = batterie, charge, préparation des livres, cache, performances
advanced-confirm-exit = Confirmer avant de quitter
advanced-confirm-exit-note = Demande avant de fermer Verso et d’arrêter SSH s’il tourne.
advanced-kindle-store = Arrêter la boutique Kindle
advanced-kindle-store-note = Libère environ 10 Mo pendant l’utilisation de Verso. Prend effet au prochain démarrage de Verso.
advanced-developer = Développeur
advanced-kw-shaping = ligatures, écritures, polices
advanced-kw-hanging = typographie, marge
advanced-kw-confirm-exit = quitter, fermer, ssh
advanced-kw-kindle-store = mémoire, ram, amazon, boutique, services
advanced-kw-developer = débogage, debug


## Settings: Dark Mode & Display & Interface

dark-preset-fewer-flashes = Clignote moins
dark-preset-fewer-flashes-note = L’écran ne clignote jamais en mode nuit. Les traces résiduelles s’accumulent au fil des pages et des images.
dark-preset-balanced = Équilibré
dark-preset-balanced-note = L’écran clignote aussi souvent qu’en mode clair. Pour les images, seules les zones modifiées clignotent. C’est le réglage par défaut.
dark-preset-less-ghosting = Moins de traces
dark-preset-less-ghosting-note = L’écran clignote toutes les 12 pages, au début des chapitres et à l’affichage des images. Ce réglage laisse le moins de traces résiduelles.
dark-preset-custom = Personnalisé
dark-preset-custom-note = Combinez les options à votre guise. Touchez un préréglage pour repartir de ses réglages.
dark-use = Activer le mode nuit
dark-preset = Préréglage
dark-preset-search = Préréglage du mode nuit
dark-full-refresh = Rafraîchissement complet
dark-refresh-as-light = Mode clair
dark-refresh-every-6 = Toutes les 6
dark-refresh-every-12 = Toutes les 12
dark-refresh-every-24 = Toutes les 24
dark-refresh-never = Jamais
dark-full-refresh-search = Rafraîchissement complet en mode nuit
dark-chapter-flash = Rafraîchir au début des chapitres
dark-chapter-flash-search = Rafraîchir au début des chapitres en mode nuit
dark-pictures = Images et couvertures
dark-pictures-no-flash = Sans clignotement
dark-pictures-changed = Zone modifiée
dark-pictures-full = Clignotement plein écran
dark-pictures-search = Images et couvertures en mode nuit
dark-kw-use = nuit
dark-kw-refresh = rémanence, clignotement
dark-kw-pictures = clignotement, images
display-auto-rotate-portrait = Rotation automatique en mode portrait
display-auto-rotate-landscape = Rotation automatique en mode paysage
display-summary-no-refresh = pas de rafraîchissement complet
display-summary-refresh-every-page = rafraîchissement complet à chaque page
display-summary-refresh-every-pages =
    { $count ->
        [one] rafraîchissement complet à chaque page
       *[other] rafraîchissement complet toutes les { $count } pages
    }
display-summary-dark = mode nuit
display-orientation = Orientation
display-auto-rotate-note = Les modes portrait et paysage conservent leur orientation : seule une rotation de 180° est possible.
display-refresh-every-page = À chaque page
display-full-refresh-note = Efface les traces résiduelles. L’écran clignote toujours au début des chapitres et à l’affichage des images.
refresh-pages = Pages du livre
refresh-pages-search = Rafraîchissement complet des pages du livre
refresh-screens = Menus et bibliothèque
refresh-screens-search = Rafraîchissement complet des menus et de la bibliothèque
refresh-screens-note = Chaque ouverture ou fermeture d’écran et chaque page d’une liste comptent. Les couvertures de la bibliothèque déclenchent déjà un clignotement.
refresh-every-screen = À chaque écran
refresh-every-3 = Tous les 3 écrans
refresh-summary-screens =
    { $count ->
        [one] menus : à chaque écran
       *[other] menus : tous les { $count } écrans
    }
display-page-animation = Animation de page
display-page-animation-note = Balayage de la page quand elle tourne.
display-hinting = Hinting de la police
display-hinting-note = Dessine les lettres avec le hinting intégré à la police.
display-kw-hinting = netteté, pixels, grille, glyphes
display-kw-orientation = rotation, paysage, portrait
display-kw-auto-rotate = capteur, orientation, portrait, paysage, verrouillage
display-kw-flash = rémanence, clignotement
display-kw-animation = animation, balayage, changement de page
interface-font-not-found = Police { $font } introuvable ; Inter est utilisée à la place
interface-page-sub = Police, mode nuit, volet supérieur, dispositions du clavier et langue
interface-kw-keyboard = langue, saisie, français, russe, danois
keyboard-kw-layout = clavier, disposition, langue
keyboard-layouts-note = Si plusieurs dispositions sont activées, la touche Globe du clavier permet de passer de l’une à l’autre.


## Settings: Drawer, Help, Library, Lookup & Text Files

drawer-tile-wifi-note = Activer ou désactiver le Wi-Fi
drawer-tile-bluetooth-note = Activer ou désactiver le Bluetooth
drawer-tile-ssh-note = Accès développeur par Wi-Fi
drawer-tile-dark-note = Activer ou désactiver le mode nuit
drawer-tile-orientation-note = Faire pivoter l’écran
drawer-tile-refresh-note = Effacer les traces résiduelles
drawer-tile-transfer-note = Transférer des livres et des fichiers depuis un navigateur
drawer-tile-settings-note = Toutes les options
drawer-tile-sleep-note = Comme le bouton d’alimentation
drawer-tile-exit-note = Revenir à l’accueil de { $device }
drawer-tile-report-note = Enregistrer un rapport de problème
drawer-tile-page-animation-note = Activer ou désactiver l’animation
drawer-tile-swap-buttons-note = Chaque bouton tourne les pages dans le sens inverse
drawer-tile-sync-note = Synchroniser maintenant votre position de lecture
drawer-tile-screenshot-note =
    { $count ->
        [one] Touchez pour prendre une capture après { $count } seconde
       *[other] Touchez pour prendre une capture après { $count } secondes
    }
drawer-tile-about-note = Appareil, mémoire, stockage et processeur
drawer-tiles-count =
    { $count ->
        [one] { $count } tuile
       *[other] { $count } tuiles
    }
drawer-shown-count = { $shown } sur { $max }
drawer-shown = Tuiles affichées
drawer-more-tiles = Autres tuiles
drawer-always-last = Toujours en dernier
drawer-full = 12 tuiles au maximum. Désactivez-en une d’abord.
help-create-report = Créer un rapport de problème
help-creating-report = Création du rapport…
help-open-guide = Guide d’utilisation
help-open-guide-note = Manuel en anglais pour cette version de Verso : installation, lecture, bibliothèque, dictionnaires et paramètres.
help-kw-guide = manuel, guide, instructions
help-run-setup = Relancer la configuration
help-run-setup-note = Affiche à nouveau les écrans de configuration initiale : dossiers de livres, changement de page, mise en page et KOReader.
help-create-report-note = Fichier texte destiné au signalement d’un bug. Il contient la version, les paramètres et le journal récent, mais pas les titres des livres.
help-kw-setup = première utilisation, bienvenue
help-kw-report = bug, journal, commentaires, assistance
# The user guide's title in the reader. The guide is in English, so this one is never translated.
user-guide-title = Verso User Guide
library-preview-stack = Pile
library-preview-latest = Dernière lecture
library-preview-icon = Icône
library-preview-covers-note = Quatre couvertures en grille, de la lecture la plus récente à la plus ancienne.
library-preview-stack-note = Trois couvertures empilées, la lecture la plus récente au premier plan.
library-preview-latest-note = Couverture du dernier livre lu.
library-preview-icon-note = Icône du dossier et nombre de livres.
library-folders-note = Verso affiche les livres EPUB, PDF, FB2, les bandes dessinées et les livres au format Markdown ou texte des dossiers activés ici et de leurs sous-dossiers. Désactiver un dossier conserve ses livres et leur progression de lecture sur { $device }.
library-folders-count =
    { $count ->
        [one] { $count } dossier
       *[other] { $count } dossiers
    }
library-covers-grids = Grilles de couvertures
library-covers-stacked = Piles de couvertures
library-covers-latest = Couvertures des dernières lectures
library-covers-icons = Icônes de dossiers
library-summary-grids = grilles de couvertures
library-summary-stacked = piles de couvertures
library-summary-latest = couvertures des dernières lectures
library-summary-icons = icônes de dossiers
library-covers-stretched = étirées
library-covers-series = numéros de série
library-covers-formats = formats
library-koreader-import = Importation depuis KOReader
library-kw-folders = livres, emplacement, ajouter un dossier
library-kw-text-files = txt, texte brut
library-kw-home = récents, statistiques, statistiques de lecture
library-kw-covers = miniatures, badges, étirement, proportions, marges
library-kw-koreader = progression, positions, koreader
library-reset-stats = Réinitialiser les statistiques de lecture
library-reset-stats-note = Supprime le temps de lecture, les pages lues et les sessions de tous les livres. Les dates de fin de lecture sont conservées.
library-reset-stats-title = Réinitialiser toutes les statistiques de lecture ?
library-reset-stats-message = Le temps de lecture, les pages lues et les sessions de tous les livres seront supprimés, ainsi que vos séries de jours consécutifs et votre calendrier. Les dates de fin de lecture et votre objectif quotidien sont conservés. Cette action est irréversible.
library-kw-reset-stats = statistiques, temps de lecture, jours consécutifs, effacer, supprimer, recommencer
catalog-none = Aucun
catalog-count-one = 1 catalogue
catalog-count =
    { $count ->
        [one] { $count } catalogue
       *[other] { $count } catalogues
    }
catalog-add = Ajouter un catalogue
catalog-empty-note = Ajoutez un catalogue pour en télécharger des livres sur cet appareil via le Wi-Fi.
catalog-save-to = Enregistrer les livres dans
catalog-folder-default = Dossier contenant le plus de livres
catalog-folder-default-row = Dossier avec le plus de livres
catalog-folder-auto = Dossier par défaut
catalog-preset = Préréglage
catalog-preset-other = Autre
catalog-name = Nom
catalog-address = Adresse
catalog-username = Nom d’utilisateur
catalog-password = Mot de passe
catalog-login = Identifiants
catalog-test-connection = Tester la connexion
catalog-test-idle = Vérifie l’adresse et les identifiants sans rien télécharger.
catalog-testing = Test de la connexion…
catalog-test-ok = Connexion réussie : l’adresse et les identifiants sont valides.
catalog-test-error = { $error }.
catalog-test-login = Nom d’utilisateur ou mot de passe incorrect
catalog-test-forbidden = Le serveur a refusé l’accès à ce catalogue
catalog-test-not-a-catalog = Cette adresse ne correspond pas à un catalogue OPDS
catalog-connected-toast = Connexion réussie : l’adresse et les identifiants sont valides.
catalog-enter-password = Saisissez un mot de passe
catalog-not-set = Non défini
catalog-remove = Retirer
catalog-remove-title = Retirer le catalogue ?
catalog-remove-message = Retirer « { $name } » ? Les livres téléchargés restent dans la bibliothèque. Cette action est irréversible.
catalog-removed-elsewhere = Ce catalogue a été retiré ailleurs.
catalog-save-failed = Impossible d’enregistrer le catalogue
catalog-http-warning = La connexion à ce catalogue n’est pas chiffrée : vos identifiants peuvent être lus sur le réseau.
catalog-kw-open = opds, calibre, livres en ligne, télécharger des livres
catalog-kw-add = nouveau catalogue, opds
catalog-kw-save-to = dossier de téléchargement, emplacement des livres
catalog-kw-preset = calibre, calibre-web, cops, kavita, komga, gutenberg, standard ebooks
catalog-kw-name = nom du catalogue
catalog-kw-address = url opds, adresse du serveur
catalog-kw-login = nom d’utilisateur, mot de passe
catalog-kw-test = vérifier la connexion
catalog-kw-remove = supprimer le catalogue
catalog-kw-folder = dossier de téléchargement
catalog-kw-folder-default = dossier automatique
settings-what-catalog-folder = le dossier des livres téléchargés
catalog-prev = Précédent
catalog-next = Suivant
catalog-loading = Chargement…
catalog-truncated = Affichage des { $limit } premières entrées ; la liste se poursuit sur le serveur
catalog-search-failed = Impossible de récupérer la recherche de ce catalogue
catalog-search-placeholder = Rechercher dans ce catalogue
catalog-download = Télécharger
catalog-download-format = Télécharger au format { $format }
catalog-sample = Extrait
catalog-not-available = Non disponible dans Verso
catalog-in-library = Dans la bibliothèque
catalog-book-gone = Ce livre ne se trouve plus dans la bibliothèque
catalog-state-waiting = En attente
catalog-state-preparing = Préparation…
catalog-state-downloading = Téléchargement : { $percent } %
catalog-state-finishing = Finalisation…
catalog-state-downloaded = Téléchargé
catalog-sheet-error = { $error }
catalog-err-login = Nom d’utilisateur ou mot de passe incorrect
catalog-err-wifi-off = Activez le Wi-Fi pour télécharger ce livre
catalog-err-not-connected = Connexion au Wi-Fi…
catalog-err-no-connection = Impossible de se connecter au Wi-Fi
catalog-err-unreachable = Impossible de joindre le catalogue
catalog-err-timeout = Le catalogue a mis trop de temps à répondre
catalog-err-busy = Le catalogue est occupé. Réessayez plus tard
catalog-err-status = Le serveur a répondu avec le code { $code }
catalog-err-forbidden = Le serveur a refusé ce téléchargement
catalog-err-not-found = Ce livre ne figure plus dans le catalogue
catalog-err-too-large = Ce livre est trop volumineux pour être téléchargé
catalog-err-space = Espace insuffisant sur { $device }
catalog-err-unreadable = Impossible de lire le livre téléchargé
catalog-err-live-edited = Les données ont changé. Relancez le téléchargement
catalog-err-unsupported = Verso ne peut pas lire ce format
catalog-err-unknown-catalog = Ce catalogue n’est plus enregistré
catalog-err-disk = Impossible d’enregistrer le livre
catalog-web-invalid = Vérifiez le nom, l’adresse et les identifiants, puis réessayez.
catalog-web-not-found = Ce catalogue n’est plus enregistré
catalog-web-save-failed = Impossible d’enregistrer le catalogue.
home-recent-books-summary = livres récents
home-reading-stats-summary = statistiques de lecture
home-continue-only = Lectures en cours uniquement
home-recent-books = Livres récents
home-recent-books-note = Affiche les livres ouverts récemment ou, si aucune lecture n’est en cours, les livres qui n’ont pas encore été ouverts.
home-reading-stats = Statistiques de lecture
home-reading-stats-note = Affiche la carte Statistiques de lecture en bas de l’accueil. Le temps de lecture est enregistré même si la carte est masquée.
home-kw-recent = commencer à lire, étagère, couvertures
home-kw-stats = statistiques, temps, jours consécutifs, carte
covers-folder-previews = Aperçus des dossiers
covers-stretch = Étirer les couvertures
covers-stretch-note = Remplit le cadre sans marges.
covers-series-badges = Numéros de série
covers-series-badges-note = Depuis les métadonnées de série.
covers-kw-previews = miniatures
covers-kw-stretch = proportions, marges, bordures, ajustement
covers-kw-series = badges
covers-format-tags = Formats des livres
covers-format-tags-note = Affiche PDF, CBZ, FB2 et autres formats sur couvertures et en vue Liste. EPUB, le plus courant, est masqué.
covers-kw-formats = pdf, epub, cbz, fb2, type de fichier, extension, badges
progress-style-solid = Continue
progress-style-dotted = Pointillée
progress-by-length = selon la longueur
progress-style = Style
progress-style-search = Style de la barre de progression
progress-length = Barre proportionnelle à la longueur du livre
progress-length-note = Les livres plus longs ont des barres plus longues.
progress-kw-style = lecture, pourcentage, points
progress-kw-length = taille, pages
folders-add = Ajouter un dossier
lookup-dictionaries = Dictionnaires
lookup-page-sub = Dictionnaires, obtenir des dictionnaires et traduction
lookup-dictionaries-sub = Dictionnaires StarDict, ordre et dossiers
lookup-get-dictionaries = Obtenir des dictionnaires
lookup-get-dictionaries-sub = Dictionnaires gratuits à télécharger
lookup-kw-dictionaries = stardict, recherche, définitions, mots, langues
lookup-kw-get-dictionaries = télécharger, installer, wiktionnaire, synonymes
text-files-any-size = Toutes les tailles
text-files-over-kb = Plus de { $kb } Ko
text-files-min-heading = Taille minimale en Ko
text-files-min-placeholder = Taille en Ko
text-files-range-error = Saisissez une valeur de 0 à 100 000
text-files-show = Afficher les fichiers texte
text-files-kb = { $kb } Ko
text-files-min-size = Taille minimale
text-files-note = Verso affiche les fichiers .txt qui atteignent cette taille minimale. Les fichiers nommés README, LICENSE ou de nom similaire restent toujours masqués. Saisissez 0 pour afficher les fichiers de toute taille.
text-files-kw-show = txt, texte brut
text-files-kw-min = txt, ko, petit, readme

## Settings: Reading, Page Layout, Text, Tap Zones, Highlights

page-layout-top-bottom = Barres supérieure et inférieure
page-layout-top = Barre supérieure
page-layout-bottom = Barre inférieure
page-layout-progress-only = Ligne de progression uniquement
page-layout-none = Aucune barre
zones-standard = Standard
zones-left-handed = Pour gauchers
zones-halves = Moitiés
zones-standard-note = Touchez le bord gauche pour revenir en arrière et le reste de l’écran pour avancer.
zones-left-handed-note = Touchez le bord droit pour revenir en arrière et le reste de l’écran pour avancer.
zones-halves-note = Touchez la moitié gauche pour revenir en arrière et la moitié droite pour avancer.
zones-swipe-tail = Balayez aussi vers la gauche ou la droite pour tourner les pages. Touchez le centre pour afficher le menu de lecture.
zones-rtl-turned-off = changement de page de droite à gauche désactivé
zones-summary-corner = ajout de marque-page par le coin désactivé
zones-summary-mark = repère de lecture désactivé
zones-label = Zones tactiles
zones-corner = Toucher le coin supérieur droit pour ajouter un marque-page
zones-reading-mark = Maintenir le doigt sur une marge latérale pour marquer une ligne
zones-rtl = Inverser le sens de changement de page pour les livres de droite à gauche
zones-rtl-note = Pour les livres en arabe, en hébreu ou dans une autre écriture de droite à gauche, les zones tactiles, les balayages, l’animation de changement de page, la barre de progression et le curseur du menu suivent ce sens.
zones-kw-label = tactile, tourner les pages, gaucher
zones-kw-corner = retirer un marque-page
zones-kw-reading-mark = repère de lecture, point, où je me suis arrêté
zones-kw-rtl = rtl, arabe, hébreu, droite à gauche, sens
tap-zone-back = Retour
tap-zone-next = Suivant
tap-zone-menu = Menu
pages-screen = Pages à l’écran
pages-book = Pages du livre
pages-summary-notes-out = notes exclues du calcul de la progression
pages-summary-notes-skipped = notes ignorées
pages-numbers = Numéros de page
pages-numbers-note = Utilisés dans la table des matières, le menu de lecture, la liste des surlignages et les résultats de recherche. Les pages du livre suivent la numérotation de l’éditeur lorsqu’elle est disponible.
pages-hide-notes = Exclure les notes du calcul de la progression
pages-hide-notes-note = S’applique aux livres dont les notes sont balisées. La table des matières permet de régler cette option pour un seul livre.
pages-skip-hidden = Ignorer les sections masquées en tournant les pages
pages-skip-hidden-note = Lorsque vous tournez une page du texte principal, les notes exclues du calcul de la progression sont sautées.
pages-chars = Caractères par page
pages-chars-note = Nombre de caractères par page générée quand le livre n’a pas de numérotation fournie par l’éditeur.
pages-kw-chars = pages générées, caractères, pages du livre, pagination stable
pages-kw-numbers = pages du livre, éditeur, pages réelles, numérotation
pages-kw-hide-notes = notes de bas de page, notes de fin, masqué, non linéaire, pourcentage
pages-kw-skip-hidden = notes de bas de page, notes de fin, notes, non linéaire, changement de page
reading-summary-zones = Zones tactiles : { $zone }
reading-summary-font = { $font } { $size } pt
reading-summary-koreader = vérification dans KOReader
reading-summary-sync = synchronisation
reading-swap-buttons = Inverser les boutons de changement de page
reading-swap-buttons-note = Chaque bouton tourne les pages dans le sens inverse.
reading-double-tap = Toucher deux fois pour tourner les pages
reading-double-tap-note = Touchez deux fois le dos ou le côté du Kindle pour passer à la page suivante.
reading-koreader = Vérifier la progression dans KOReader
reading-koreader-note = À l’ouverture d’un livre, Verso propose de reprendre à la position de KOReader si elle est plus récente.
reading-kw-sync = bookorbit, serveur, position
reading-kw-swap = inverser, touches
reading-kw-double-tap = toucher, dos, bord, geste, page suivante
reading-kw-koreader = synchronisation, position, koreader
highlights-style = Style
highlights-colour = Couleur
highlights-note-colour = L’action Surligner utilise ce style et cette couleur pour les nouveaux surlignages. Toute modification du style ou de la couleur dans les détails d’un surlignage ou par un appui prolongé sur Surligner est aussi répercutée ici.
highlights-note-mono = L’action Surligner utilise ce style pour les nouveaux surlignages. Toute modification du style dans les détails d’un surlignage ou par un appui prolongé sur Surligner est aussi répercutée ici.
highlights-kw-style = soulignement, texte barré
highlights-kw-colour = couleur
text-summary = { $font } · { $size } pt
text-applies-all-books = S’applique à tous les livres
text-sample-1 = La mer, étale et pâle dans la lumière du matin, s’étendait sous une file de mouettes qui viraient lentement au-dessus de la digue.
text-sample-2 = Elle plia la lettre deux fois, la glissa entre les pages et emprunta le sentier de la falaise avant que la brume se lève.

## Settings: Sleep Screen

sleep-show-book-cover = Couverture du livre
sleep-show-pictures = Images
sleep-show-cover-while-reading = Couverture en lecture
sleep-order-shuffle = Aléatoire
sleep-order-in-order = Dans l’ordre
sleep-order-selected = Image sélectionnée
sleep-fit-fill = Remplir
sleep-fit-fit = Ajuster
sleep-bg-transparent = Transparent
sleep-bg-white = Blanc
sleep-bg-black = Noir
sleep-cover-note = Affiche la couverture du livre en cours ou du dernier livre lu. Pour utiliser vos propres images, choisissez Images.
sleep-summary-cover-fill = couverture en plein écran
sleep-summary-cover-on-white = fond blanc
sleep-folder-note = Placez vos images PNG ou JPEG dans verso/sleep via USB ou via Transfert Wi-Fi → Fichiers → Images de veille.
sleep-subfolders-note = Les images placées dans les sous-dossiers de verso/sleep ne sont pas utilisées.
sleep-show = Afficher
sleep-show-search = Contenu de l’écran de veille
sleep-cover-fill = Remplir l’écran avec la couverture
sleep-cover-fill-search = Couverture de veille en plein écran
sleep-cover-background = Fond derrière la couverture
sleep-cover-background-search = Fond de la couverture de veille
sleep-order = Ordre
sleep-order-search = Ordre des images de veille
sleep-picture = Image
sleep-none = Aucune
# $folder is sleep-folder-note.
sleep-picture-empty = Aucune image disponible pour l’instant. { $folder }
sleep-fit = Ajustement
sleep-fit-search = Ajustement de l’image de veille
sleep-background = Arrière-plan
sleep-background-search = Arrière-plan de l’image de veille
sleep-background-note = Visible dans les zones transparentes des images et dans les bandes ajoutées par l’option Ajuster. L’option Transparent laisse apparaître l’écran précédent.
# $folder is sleep-folder-note.
sleep-pictures-note =
    { $ready ->
        [0] Aucune image disponible : la couverture du livre s’affiche à la place
        [one] { $ready } image disponible
       *[other] { $ready } images disponibles
    }. { $folder }
sleep-pictures-note-skipped =
    { $ready ->
        [0] Aucune image disponible : la couverture du livre s’affiche à la place
        [one] { $ready } image disponible
       *[other] { $ready } images disponibles
    }, { $skipped } de côté. { $folder }
sleep-kw-show = économiseur d’écran, fond d’écran, couverture, images
sleep-kw-cover-fill = économiseur d’écran, recadrage, zoom, échelle, bandes, ajustement
sleep-kw-cover-background = économiseur d’écran, blanc, noir, bandes
sleep-kw-order = économiseur d’écran, mélange, aléatoire, unique, fixe
sleep-kw-fit = économiseur d’écran, recadrage, échelle
sleep-kw-background = économiseur d’écran, transparent, superposition, blanc, noir

## Settings: Translate, Updates, Wi-Fi & Progress Sync

translate-summary-deepl-tier = DeepL ({ $tier })
translate-summary-deepl-no-key = DeepL (sans clé)
translate-note-google = Google Traduction fonctionne sans configuration.
translate-note-google-with-key = Google Traduction est actif. Votre clé DeepL { $tier } reste enregistrée si vous revenez à DeepL.
translate-note-deepl-with-key = Utilise votre clé API DeepL { $tier } enregistrée. Google Traduction prend le relais pour les langues non prises en charge par DeepL.
translate-note-deepl-no-key = Aucune clé API DeepL enregistrée. Google Traduction est utilisé en attendant. Collez votre clé dans Transfert Wi-Fi → Traduction.
translate-enter-key = Saisir une clé API DeepL
translate-deepl-key = Clé API DeepL
translate-type-key = Saisir la clé
translate-key-saved = Clé API DeepL enregistrée
translate-enter-api-key = Saisissez une clé API
translate-provider = Service
translate-provider-search = Service de traduction
translate-remove-key = Supprimer la clé
translate-remove-key-search = Supprimer la clé DeepL
translate-wifi-transfer = Transfert Wi-Fi
translate-key-removed = Clé API DeepL supprimée
translate-kw-provider = deepl, google
translate-kw-key = jeton
translate-kw-transfer = coller, clé
updates-summary-available = Verso { $version } disponible
updates-summary-auto = recherche automatique
updates-summary-manual = recherche sur demande
updates-button = Mettre à jour
updates-card-download = { $size } à télécharger
updates-card-download-skipped = { $size } à télécharger · Ignoré
updates-card-download-checked = { $size } à télécharger · Vérification : { $when }
updates-card-from-file = Prêt à installer depuis un fichier sur { $device }
updates-card-from-file-blocked = Sur { $device }, en attente de fichiers supplémentaires
updates-refused-older = { $name } est destiné à une version antérieure de Verso.
updates-refused-not-release = { $name } n’est pas une archive ZIP de Verso 0.6.0 ou d’une version ultérieure.
updates-refused-needs-newer = { $name } nécessite une version plus récente de Verso.
updates-refused-not-signed = { $name } a été ignoré, car il ne porte pas la signature de Verso.
updates-refused-damaged = { $name } est endommagé.
updates-dev-on = Mode développeur activé
updates-dev-off = Mode développeur désactivé
updates-dev-off-restart = Mode développeur désactivé. Redémarrez { $device } pour rétablir la mise en veille.
updates-install-search = Installer la mise à jour
updates-version = Version
updates-check = Rechercher des mises à jour
updates-whats-new = Nouveautés
updates-auto-off = Désactivée. Verso recherche les mises à jour uniquement sur demande.
updates-auto-dev = Désactivée pour les installations de développement.
updates-auto-every = Toutes les { $hours } h, au démarrage ou à la sortie de veille, Wi-Fi activé.
updates-auto-check = Vérifier automatiquement
updates-auto-check-search = Vérifier automatiquement les mises à jour
updates-go-back = Revenir à la version { $version }
updates-downloads = Téléchargements
updates-installed-version = Version installée : Verso { $version }
updates-kw-version = à propos, build, compilation
updates-kw-check = mise à niveau, nouvelle version
updates-kw-whats-new = notes de version, changements
updates-kw-go-back = retour en arrière, version précédente
wifi-summary-on = activé
wifi-summary-off = désactivé
wifi-summary-auto = automatique
wifi-note-turning-on = Activation…
wifi-note-turning-off = Désactivation…
wifi-note-checking = Vérification du Wi-Fi…
wifi-note-manual-until-sleep = Activé jusqu’à la mise en veille de { $device }, puis retour au mode automatique.
wifi-note-auto-on = Automatique. Activé tant qu’une fonction en a besoin.
wifi-note-auto-off = Automatique. Désactivé jusqu’à ce qu’une fonction en ait besoin.
wifi-note-on-ssh = Activé. Désactiver le Wi-Fi arrête aussi le serveur SSH.
wifi-note-on-saved = Activé. Utilise les réseaux enregistrés dans les paramètres de { $device }.
wifi-note-off = Désactivé. Activez le Wi-Fi pour utiliser un réseau enregistré.
wifi-note-unknown = Impossible de lire l’état du Wi-Fi. Rouvrez les paramètres pour réessayer.
wifi-auto-note-90s = Active le Wi-Fi lorsqu’une fonction en a besoin et le désactive 90 secondes plus tard.
wifi-auto-note-later = Prend effet à la prochaine ouverture de Verso.
wifi-auto-label = Wi-Fi automatique
wifi-transfer = Transfert Wi-Fi
wifi-transfer-code-label = Exiger un code
wifi-transfer-code-note = Si cette option est désactivée, toute personne sur le même réseau Wi-Fi peut accéder au transfert Wi-Fi. Ne la désactivez que sur un réseau de confiance.
wifi-section-developers = Pour les développeurs
wifi-ssh-label = Serveur SSH
wifi-kw-wifi = sans fil, réseau, internet
wifi-kw-auto = sans fil, réseau
wifi-kw-transfer = téléverser, envoyer, ordinateur, navigateur
wifi-kw-code = code, pin, mot de passe, appairage, connexion
wifi-kw-ssh = terminal, accès à distance, développeurs
ssh-note-starting = Démarrage…
ssh-note-stopping = Arrêt…
ssh-note-port-keys = Port { $port }, authentification par clé uniquement
ssh-note-host-ip =
    ssh -p { $port } root@{ $host }.local
    ou root@{ $ip }. Le serveur reste actif après la fermeture de Verso. Arrêtez-le pour économiser la batterie.
ssh-note-ip =
    ssh -p { $port } root@{ $ip }
    Le serveur reste actif après la fermeture de Verso. Arrêtez-le pour économiser la batterie.
ssh-note-waiting-wifi = Activé. En attente de la connexion Wi-Fi…
ssh-note-no-wifi-connection = Activé, mais le Wi-Fi n’est pas connecté. Vérifiez le réseau dans les paramètres de { $device }.
ssh-note-no-network = Activé, mais aucun réseau n’est disponible. Activez le Wi-Fi pour vous connecter.
sync-dir-auto = Automatique
sync-dir-manual = Manuel
sync-preset-other = Autre
sync-summary-check-only = { $server } · vérification uniquement
sync-summary-send-only = { $server } · envoi uniquement
sync-summary-manual = { $server } · manuel
sync-ago-just-now = à l’instant
sync-ago-minutes =
    { $count ->
        [one] il y a { $count } min
       *[other] il y a { $count } min
    }
sync-ago-hours =
    { $count ->
        [one] il y a { $count } heure
       *[other] il y a { $count } heures
    }
sync-ago-earlier = plus tôt
sync-note-wrong-login = Nom d’utilisateur ou mot de passe incorrect. La synchronisation automatique est suspendue jusqu’à ce que vous modifiiez les identifiants.
sync-note-synced = Synchronisation : { $when }.
sync-note-unreachable = Impossible de joindre le serveur. Dernière tentative : { $when }.
sync-note-error = { $error }. Dernière tentative : { $when }.
sync-note-idle = Envoie les positions qui ne l’ont pas encore été et vérifie celle du livre ouvert.
sync-now = Synchroniser maintenant
sync-label = Synchroniser
sync-search = Synchronisation de la progression
sync-off-note = Reprenez votre lecture sur un téléphone, un lecteur Web ou une autre liseuse via un serveur de synchronisation BookOrbit ou KOReader.
sync-check-server = Consulter le serveur
sync-send-position = Envoyer ma position
# The row on Progress sync that opens Sync options; a short form of its title.
sync-options-row = Options synchro
sync-kw-sync = synchronisation, position, bookorbit, koreader, crosspoint, serveur
sync-kw-check = synchronisation, automatique, manuel, récupérer
sync-kw-send = synchronisation, automatique, manuel, transmettre
sync-kw-actions = vérifier, envoyer
sync-http-warning = La connexion à ce serveur n’est pas chiffrée : vos identifiants et vos positions de lecture peuvent être lus sur le réseau.
sync-koreader-note = Serveur public de KOReader. Créez d’abord votre compte dans KOReader.
sync-crosspoint-library-note = Créez d’abord un compte dans l’application CrossPoint Sync ou sur son site Web. Par défaut, l’application masque les livres sans titre ni nom de fichier.
sync-server-login-missing = { $server } · identifiants non renseignés
sync-username = Nom d’utilisateur
sync-password = Mot de passe
sync-test-connection = Tester la connexion
sync-server-address-heading = Adresse du serveur
sync-enter-password = Saisissez un mot de passe
sync-server-search = Serveur de synchronisation
sync-not-set = Non défini
sync-address = Adresse
sync-address-search = Adresse du serveur de synchronisation
sync-login = Nom d’utilisateur et mot de passe
sync-testing = Test de la connexion…
sync-test-ok = Connexion réussie : l’adresse et les identifiants sont valides.
sync-test-unreachable = Impossible de joindre le serveur.
sync-test-error = { $error }.
sync-test-idle = Vérifie l’adresse et les identifiants sans synchroniser.
sync-connected-toast = Connecté
sync-server-kw-preset = bookorbit, koreader, crosspoint, kosync
sync-server-kw-address = serveur, url
sync-server-kw-login = connexion, compte, nom d’utilisateur
sync-server-kw-test = vérifier, identifiants
sync-send-details = Envoyer les informations des livres
sync-send-details-note = Envoie le titre, l’auteur, la langue et le nom de fichier de chaque livre avec sa position de lecture pour que le serveur puisse le nommer.
sync-server-kw-details = synchronisation, métadonnées, titre, auteur, nom de fichier
sync-opt-minutes =
    { $count ->
        [one] { $count } min
       *[other] { $count } min
    }
sync-opt-never = Jamais
sync-opt-always = Toujours
sync-opt-open-only = à l’ouverture uniquement
sync-opt-wake-only = à la sortie de veille uniquement
sync-opt-checks-off = vérifications désactivées
sync-opt-no-reading-send = aucun envoi pendant la lecture
sync-opt-every-min =
    { $count ->
        [one] toutes les { $count } min
       *[other] toutes les { $count } min
    }
sync-opt-wifi-never = ne jamais activer le Wi-Fi
sync-opt-wifi-always = toujours activer le Wi-Fi
sync-opt-default = Par défaut
sync-opt-check-open = Vérifier à l’ouverture d’un livre
sync-opt-check-wake = Vérifier à la sortie de veille de { $device }
sync-opt-check-manual-note = S’applique uniquement si Consulter le serveur est réglé sur Automatique.
sync-opt-both-checks-off-note = Les deux désactivées : vérification manuelle uniquement.
sync-opt-send-reading = Envoyer pendant la lecture
sync-opt-send-every-note = La position part au premier changement de page après ce délai, et à chaque fermeture ou mise en veille.
sync-opt-send-manual-note = S’applique uniquement si Envoyer ma position est réglé sur Automatique.
sync-opt-turn-wifi = Activer le Wi-Fi pour synchroniser
sync-opt-wifi-auto-note = Active le Wi-Fi à l’ouverture ou à la fermeture d’un livre, ou à la sortie de veille, si le niveau de batterie atteint ce seuil ou si l’appareil est en charge. Synchroniser maintenant active toujours le Wi-Fi.
sync-opt-wifi-manual-note = S’applique uniquement si le Wi-Fi automatique est activé (Paramètres → Wi-Fi et transfert).
sync-opt-kw-check-open = synchronisation, vérifier, ouvrir, livre
sync-opt-kw-check-wake = synchronisation, vérifier, réveil, veille
sync-opt-kw-send-every = synchronisation, envoyer, intervalle, lecture, minutes
sync-opt-kw-wifi = synchronisation, sans fil, batterie
sync-opt-match = Identifier les livres par
sync-opt-match-contents = Contenu du fichier
sync-opt-match-filename = Nom de fichier
sync-opt-match-note = Choisissez la même option que sur vos autres appareils.
sync-opt-by-filename = par nom de fichier
sync-opt-kw-match = synchronisation, correspondance, document, binaire, nom de fichier, calibre

## Dictionaries & Lookup (#19)

# $error is a technical reason; $folder a path.
dicts-warn-folder-settings = Impossible de lire les paramètres des dossiers de dictionnaires. La recherche est limitée au dossier de Verso. { $error }
dicts-warn-folder-absent = { $folder } n’est pas disponible.
dicts-warn-folder-limit = { $folder } contient trop de fichiers ; certains dictionnaires peuvent manquer.
dicts-warn-sets-not-added = Impossible d’ajouter les nouveaux dictionnaires aux groupes. { $error }
dicts-warn-prefs-unreadable = Impossible de lire les préférences des dictionnaires. Tous les dictionnaires sont donc activés dans leur ordre de détection. Modifier un dictionnaire remplace les préférences enregistrées. { $error }
dicts-err-forget-present = Seul un dictionnaire manquant peut être oublié. Relancez d’abord la recherche.
dicts-err-delete-failed = Impossible de supprimer le dictionnaire. { $error }
dicts-err-delete-missing = Ce dictionnaire n’est plus installé.
dicts-err-delete-not-native = Seul un dictionnaire du dossier de Verso peut être supprimé ici.
dicts-err-delete-read-detail = Impossible de lire les dictionnaires installés.
dicts-err-delete-stopped = Le service de dictionnaires s’est arrêté. Réessayez.
dicts-err-prefs-reread = Les préférences des dictionnaires sont de nouveau lisibles. Rien n’a été modifié. Refaites la modification.
dicts-err-prefs-too-big = Les préférences des dictionnaires dépassent la limite de 1 Mio. Supprimez d’abord les groupes inutilisés ou oubliez les dictionnaires manquants.
dicts-assigned-to = Attribué à { $name }
dicts-built-in = Intégré
dicts-card-always-bottom = Toujours en bas
dicts-card-away-from-word = S’ouvre à l’écart du mot
dicts-card-away-sub = Désactivé : la petite fiche s’ouvre à l’écart du mot
dicts-delete = Supprimer
dicts-delete-dictionary = Supprimer…
dicts-delete-dictionary-message = Supprimer « { $name } » ? Ses fichiers seront supprimés du dossier de dictionnaires de Verso et il sera oublié dans tous les groupes. Cette action est irréversible.
dicts-delete-dictionary-title = Supprimer le dictionnaire
dicts-delete-set-message = Supprimer « { $name } » ? L’ordre, l’état d’activation et les langues de ce groupe seront supprimés. Les livres qui l’utilisaient passeront au groupe de leur langue ou au groupe Par défaut.
dicts-delete-set-title = Supprimer le groupe
dicts-deleting = Suppression…
dicts-detail-from-pack = Téléchargé via Obtenir des dictionnaires : { $name }.
dicts-detail-read-error = Erreur de lecture :
dicts-detail-source = Source :
dicts-detail-source-path = Chemin source :
dicts-details = Détails
dicts-details-title = Détails du dictionnaire
dicts-disable = Désactiver
dicts-edit-language-codes = Modifier les codes de langue
dicts-editor-languages-placeholder = Codes de langue
dicts-editor-set-placeholder = Nom du groupe
dicts-enable = Activer
dicts-enter-set-name = Saisissez un nom de groupe
dicts-folders = Dossiers
dicts-forget = Oublier le dictionnaire
dicts-forget-sub = Retirer ses préférences de tous les groupes
dicts-get-dictionaries = Obtenir des dictionnaires
dicts-hint-languages = Séparez les codes de langue par des virgules : en, ru, fr. Laissez le champ vide pour les effacer. Si une langue appartient déjà à un autre groupe, elle en est retirée.
dicts-hint-new = Dans un nouveau groupe, tous les dictionnaires sont désactivés. Activez-les dans l’ordre où vous souhaitez les consulter.
dicts-hint-rename = Choisissez un nom pour ce groupe de dictionnaires.
dicts-invalid-language-tag = Code de langue non valide
dicts-languages = Langues
dicts-loc-needs-preparation = Préparation nécessaire · { $location }
dicts-loc-read-error = Erreur de lecture · { $location }
dicts-lookup-card = Fiche de recherche
dicts-missing = Manquant
dicts-missing-details = Ce dictionnaire n’est plus sur le disque. Sa position et son état d’activation sont conservés dans chaque groupe jusqu’à ce que vous l’oubliiez.
dicts-missing-title = Dictionnaire manquant
dicts-move-error = Impossible de déplacer ce dictionnaire. Touchez Relancer la recherche, puis réessayez.
dicts-new-set = Nouveau groupe
dicts-no-read-error = Aucune erreur de lecture.
dicts-not-installed = Non installé
dicts-note-card = La fiche s’ouvre à la dernière taille utilisée. Le bouton d’agrandissement à côté de × permet de changer de taille. En mode paysage, la fiche du bas s’affiche à droite.
dicts-note-checking = Vérification des dictionnaires…
dicts-note-dictionary-other = Ce dictionnaire se trouve dans un autre dossier. Vous pouvez seulement le désactiver ici.
dicts-note-dictionary-pack = Ce dictionnaire provient de Obtenir des dictionnaires. Supprimez-le depuis cette option.
dicts-remove-in-get-dictionaries = Supprimer depuis Obtenir des dictionnaires
dicts-note-empty-set = Aucun dictionnaire trouvé. Ajoutez un dossier ou copiez des fichiers StarDict dans le dossier de dictionnaires de Verso.
dicts-note-set = Les dictionnaires numérotés sont consultés dans l’ordre. Touchez un cercle pour activer ou désactiver le dictionnaire correspondant.
dicts-note-sets = Les modifications sont enregistrées immédiatement. Touchez une ligne pour gérer le groupe correspondant.
dicts-note-warnings = Certains dossiers ou certaines préférences posent problème. Touchez ici pour afficher les détails.
dicts-note-wordforms = Permet de retrouver la forme de base d’un mot qui ne figure pas dans un dictionnaire. Touchez une ligne pour afficher les détails.
dicts-problems-title = Problèmes de dictionnaires
dicts-rename = Renommer
dicts-rescan = Relancer la recherche
dicts-retry-reading = Réessayer la lecture
dicts-save-prefs-error = Impossible d’enregistrer les préférences des dictionnaires : { $error }
dicts-save-setting-error = Impossible d’enregistrer le paramètre
dicts-section-options = Options
dicts-set-default = Par défaut
dicts-set-fallback-sub = Groupe utilisé pour les livres sans groupe attribué
dicts-set-languages-sub = Langues : { $languages }
dicts-set-no-languages = Aucune langue attribuée
dicts-title = Dictionnaires
dicts-title-dictionary = Dictionnaire
dicts-title-new-set = Nouveau groupe
dicts-title-rename-set = Renommer le groupe
dicts-title-set = Groupe de dictionnaires
dicts-title-set-languages = Langues du groupe
dicts-unassigned = Non attribué
dicts-unavailable = Ce dictionnaire n’est plus disponible
dicts-unreadable-tap = Lecture impossible · Touchez pour afficher les détails
dicts-wordforms = Formes des mots
dicts-wordforms-builtin-detail = Intégré à Verso.
dicts-wordforms-details-title = Formes des mots ({ $language })
dicts-wordforms-error-detail = Lecture impossible : les formes de base ne sont pas disponibles pour cette langue ({ $language }). Relancez la recherche pour réessayer.
dicts-wordforms-files = Fichiers du dossier hunspell : { $files }
dicts-wordforms-footer = Si un dictionnaire ne contient pas le mot sélectionné ({ $language }), Verso recherche ses formes de base.
dicts-wordforms-hunspell-detail = Source : dictionnaire Hunspell { $dictionary } ({ $encoding }).
dicts-wordforms-need-attention =
    { $count ->
        [one] { $count } élément à vérifier
       *[other] { $count } éléments à vérifier
    }
dicts-wordforms-none = Aucune installée
dicts-wordforms-not-installed-detail = Non installé. Si elles sont proposées pour cette version, les formes des mots ({ $language }) sont disponibles dans Paramètres → Mises à jour et téléchargements → Téléchargements.
dicts-wordforms-not-used = Non utilisé ({ $why }) : { $files }
dicts-wordforms-offer-sub = Non installé · Téléchargement de { $size }
dicts-wordforms-pack-detail = Source : { $source }
dicts-wordforms-row-title = Formes des mots ({ $language })
dicts-wordforms-russian-available = Russe disponible
dicts-wordforms-unsupported-detail = Le dictionnaire Hunspell { $dictionary } utilise l’encodage { $encoding }, que Verso ne peut pas lire. Les formes de base ne sont donc pas disponibles pour cette langue ({ $language }). Installez une copie en UTF-8 et touchez Relancer la recherche.
dicts-wordforms-unsupported-sub = Encodage { $encoding } non pris en charge · Utilisez une copie en UTF-8
dicts-wordforms-unused-first = seul le premier par ordre alphabétique est utilisé
dicts-wordforms-unused-own = formes propres à la langue ({ $language })
lookup-action-extend = Étendre
lookup-action-highlight = Surligner
lookup-action-note = Note
lookup-action-search = Chercher
lookup-bar-dict = Dict.
lookup-bar-extend = Étendre
lookup-bar-highlight = Surligner
lookup-bar-note = Note
lookup-bar-search = Chercher
lookup-bar-translate = Traduire
lookup-bar-wiki = Wiki
lookup-base-forms-of =
    { $count ->
        [one] Forme de base de « { $query } »
       *[other] Formes de base de « { $query } »
    }
lookup-char-count =
    { $count ->
        [one] { $count } caractère
       *[other] { $count } caractères
    }
lookup-choice-chosen = Sélectionné
lookup-choice-this-book = Ce livre
lookup-choose-language = Choisir une langue
lookup-connecting-wifi = Connexion au Wi-Fi…
lookup-dict-current = Actuel
lookup-download = Télécharger
lookup-download-size = Télécharger ({ $size })
lookup-empty-query = Chercher un mot
lookup-entry-count =
    { $count ->
        [one] { $count } entrée
       *[other] { $count } entrées
    }
lookup-forms-hint = Les formes des mots russes permettent de retrouver des formes de base, par exemple читать à partir de читала.
lookup-found-count = Résultats trouvés : { $count }
lookup-layout-error = Impossible de mettre ce texte en page : { $error }
lookup-looking-up = Recherche…
lookup-entry-no-text = Cette entrée ne contient pas de définition dans un format texte pris en charge.
lookup-entries-omitted = [Autres entrées non affichées]
lookup-manage = Gérer les dictionnaires
lookup-match-base-form = { $headwords } (forme de base)
lookup-match-current = Actuel
lookup-match-parts = { $headwords } (parties)
lookup-msg-disabled = Tous les dictionnaires sont désactivés. Ouvrez Dictionnaires pour en activer un.
lookup-msg-incomplete = Recherche incomplète : certains dictionnaires n’ont pas pu être lus. Ouvrez Gérer les dictionnaires pour afficher les détails.
lookup-msg-missing = Aucun dictionnaire trouvé. Ajoutez un dictionnaire StarDict au dossier dictionaries/ de Verso, puis ouvrez Dictionnaires et touchez Relancer la recherche.
lookup-msg-no-result = Aucune définition trouvée. Modifiez le mot ci-dessus ou changez de groupe de dictionnaires.
lookup-msg-no-result-long = Aucune définition trouvée. Essayez un autre groupe de dictionnaires.
lookup-msg-read-error = Impossible de lire cette entrée. Ouvrez Gérer les dictionnaires pour afficher les détails ou choisissez un autre résultat.
lookup-parts-of = Parties de « { $query } »
lookup-picker-back = Retour
lookup-picker-choose-set = Choisir un groupe pour ce livre
lookup-picker-no-languages = Aucune langue attribuée
lookup-picker-set-change = Groupe : { $set } · Modifier
lookup-preparing = Préparation…
lookup-provider-deepl-api-key = Avec votre clé API
lookup-provider-deepl-no-from = Langue source non prise en charge ({ $language }) : Google prend le relais
lookup-provider-deepl-no-into = Langue cible non prise en charge ({ $language }) : Google prend le relais
lookup-provider-google = Google Traduction
lookup-provider-google-sub = Aucune configuration nécessaire
lookup-retry = Réessayer
lookup-save-prefs-error = Impossible d’enregistrer les préférences des dictionnaires
lookup-searching = Recherche…
lookup-submit = Chercher
lookup-tab-dictionary = Dictionnaire
lookup-tab-translate = Traduire
lookup-tab-wikipedia = Wikipédia
lookup-title-dictionary = Chercher un mot
lookup-title-translate = Traduire le texte
lookup-title-wikipedia = Rechercher dans Wikipédia
lookup-translate-already-in = Le texte est déjà dans cette langue ({ $language })
lookup-translate-already-in-body = La langue du texte et la langue cible sont identiques. Choisissez une autre langue cible.
lookup-translate-auto = Auto
lookup-translate-auto-detected = Auto ({ $language })
lookup-translate-detect-auto = Détecter automatiquement
lookup-translate-fallback-from = { $service } · Langue source non prise en charge par DeepL ({ $language })
lookup-translate-fallback-into = { $service } · Langue cible non prise en charge par DeepL ({ $language })
lookup-translate-fallback-no-key = { $service } · Aucune clé DeepL enregistrée
lookup-translate-into-which = Vers quelle langue traduire ?
lookup-translate-unasked = Modifiez le texte ci-dessus pour le traduire.
lookup-translate-waiting = Traduction…
lookup-wiki-empty-article = Cet article ne contient aucun texte à afficher.
lookup-wiki-no-article-edit = Modifiez les mots ci-dessus ou choisissez une autre langue.
lookup-wiki-no-exact = Aucune correspondance exacte · { $count }
lookup-wiki-opening = Ouverture de « { $title } »…
lookup-wiki-other-matches = Autres correspondances
lookup-wiki-redirected = Redirection depuis « { $from } »
lookup-wiki-result-count =
    { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }
lookup-wiki-searching = Recherche dans Wikipédia ({ $language })…
lookup-wiki-unasked = Modifiez les mots ci-dessus pour lancer une recherche.
lookup-word-placeholder = Mot
online-err-busy = Trop de requêtes depuis ce réseau. Attendez une minute, puis réessayez.
online-err-choose-another-language = Choisissez une autre langue.
online-err-connecting = Réessayez dans un instant.
online-err-no-article = Il a peut-être été déplacé ou supprimé.
online-err-no-connection = Vérifiez qu’un réseau enregistré est à portée, puis réessayez.
online-err-query-too-long = Recherchez quelques mots à la fois.
online-err-quota = Vous avez atteint votre limite mensuelle de caractères. Passez à Google dans les paramètres ou réessayez plus tard.
online-err-refused = Le service a répondu « { $code } ». Réessayez plus tard.
online-err-status = Le service a renvoyé l’erreur { $code }. Réessayez plus tard.
online-err-text-too-long = Sélectionnez jusqu’à 4 000 caractères à la fois.
online-err-timeout = La connexion est peut-être lente.
online-err-title-busy = { $service } est occupé
online-err-title-connecting = Connexion au Wi-Fi encore en cours
online-err-title-language = { $service } ne prend pas en charge cette langue
online-err-title-no-article = Aucun article trouvé
online-err-title-no-connection = Impossible de se connecter au Wi-Fi
online-err-title-problem = Un problème est survenu avec { $service }
online-err-title-query-too-long = Recherche trop longue
online-err-title-quota = Quota de { $service } dépassé
online-err-title-same-language = Les deux langues sont identiques
online-err-title-text-too-long = Texte trop long à traduire
online-err-title-timeout = { $service } a mis trop de temps à répondre
online-err-title-tls = Impossible d’établir une connexion sécurisée
online-err-title-unauthorized = { $service } a rejeté la clé API
online-err-title-unreachable = Impossible de joindre { $service }
online-err-title-wifi-off = Le Wi-Fi est désactivé
online-err-tls = Vérifiez la date et l’heure de { $device }, puis réessayez.
online-err-too-large = La réponse est trop volumineuse pour être affichée.
online-err-unauthorized = Vérifiez votre clé API DeepL dans Paramètres → Dictionnaires et traduction → Traduction, ou collez-la dans Transfert Wi-Fi.
online-err-unreachable = Ce réseau n’a peut-être pas accès à Internet.
online-err-unreadable = Impossible de lire la réponse.
online-err-wifi-off = Activez le Wi-Fi depuis le volet supérieur ou les paramètres de { $device }, puis réessayez.

## Setup, Wi-Fi Transfer, Downloads & Get Dictionaries (#20)

setup-page-welcome = Bienvenue
setup-page-library = Bibliothèque
setup-page-turning = Tourner les pages
setup-page-layout = Votre mise en page
setup-page-koreader = Depuis KOReader
setup-page-ready = Tout est prêt
setup-skip = Passer
setup-back = Retour
setup-next = Suivant
setup-finish = Commencer à lire
setup-skip-setup = Ignorer la configuration
setup-start = Démarrer
setup-add-folder = Ajouter un autre dossier…
setup-welcome-subtitle = Quelques choix avant de commencer. Vous pourrez les modifier plus tard dans les paramètres.
setup-library-intro = Verso affiche les livres EPUB, PDF et FB2, les bandes dessinées et les livres au format Markdown ou texte des dossiers activés ici et de leurs sous-dossiers.
setup-turning-hint-portrait = Touchez la page ci-dessus pour essayer. Vous pouvez aussi balayer vers la gauche ou la droite pour tourner les pages.
setup-turning-hint-landscape = Touchez la page à gauche pour essayer. Vous pouvez aussi balayer vers la gauche ou la droite pour tourner les pages.
setup-zone-back = Retour : affiche la page précédente.
setup-zone-next = Suivant : affiche la page suivante.
setup-zone-menu = Menu : table des matières, notes, taille du texte et plus encore.
setup-zone-bookmark = Marque-page : marque ou démarque la page.
setup-corner-note = Touchez de nouveau ce coin pour retirer le marque-page.
setup-gesture-menu = Touchez le centre d’une page pour ouvrir le menu.
setup-gesture-drawer = Balayez depuis le haut de l’écran vers le bas pour accéder à l’éclairage, au Wi-Fi et aux paramètres.
setup-gesture-lookup = Maintenez le doigt sur un mot pour le chercher dans le dictionnaire.
setup-gesture-bookmark = Touchez le coin supérieur droit pour ajouter un marque-page.
setup-updates-every = Toutes les { $hours } heures, uniquement si le Wi-Fi est déjà activé.
setup-ready-rerun = Pour relancer la configuration : Paramètres → Aide.
setup-koreader-intro = Importez depuis KOReader la progression de lecture, les surlignages, les notes et les marque-pages de tous les livres de votre bibliothèque.
setup-waiting-library = En attente de l’analyse de la bibliothèque…
setup-page-count = { $current } sur { $total }
transfer-stop-title = Arrêter le transfert Wi-Fi ?
transfer-stop-message = Un fichier est encore en cours de réception. Si vous arrêtez maintenant, le transfert sera annulé.
transfer-keep-waiting = Continuer à attendre
transfer-stop-button = Arrêter
transfer-restart-title = Redémarrer Verso pour appliquer les modifications
transfer-restart-button = Redémarrer
transfer-exit-button = Quitter
transfer-restart-message = Vous avez modifié les données de Verso via le Wi-Fi. Verso les lit au démarrage et risque d’écraser vos modifications d’ici là. Redémarrez maintenant pour les appliquer.
transfer-exit-message = Vous avez modifié les données de Verso via le Wi-Fi. Quittez Verso et rouvrez-le pour appliquer vos modifications. D’ici là, Verso risque de les écraser. En quittant, Verso n’enregistre rien.
transfer-later-toast = Verso risque d’écraser vos modifications avant son prochain démarrage.
transfer-restarting = Redémarrage…
transfer-stopping = Arrêt…
transfer-start-again = Relancer
transfer-saved-networks = Verso utilise les réseaux enregistrés dans les paramètres de { $device }.
transfer-starting-title = Activation du Wi-Fi…
transfer-waiting-title = En attente de la connexion Wi-Fi…
transfer-no-network-title = Le Wi-Fi ne s’est pas connecté
transfer-no-network-note = Vérifiez le réseau dans les paramètres de { $device }, puis réessayez.
transfer-stopped-title = Transfert Wi-Fi arrêté
transfer-stopped-idle-note = Le transfert s’arrête après 10 minutes d’inactivité pour économiser la batterie.
transfer-stopped-slept-note = Le transfert s’arrête quand { $device } se met en veille.
transfer-failed-wifi-title = Impossible d’activer le Wi-Fi
transfer-failed-wifi-note = Réessayez ou activez le Wi-Fi dans les paramètres de { $device }.
transfer-failed-port-title = Le port 80 est déjà utilisé
transfer-failed-port-note = Un autre programme sur { $device } utilise ce port.
transfer-failed-server-title = Impossible de démarrer le transfert Wi-Fi
transfer-failed-server-note = Réessayez. Consultez verso.log pour plus de détails.
transfer-open-prompt = Sur votre téléphone ou votre ordinateur, ouvrez
transfer-or-ip = ou { $ip }
transfer-code-label = Code
transfer-code-note = Sur le même réseau Wi-Fi uniquement. Le code est inclus dans le code QR.
transfer-locked-label = Connexion verrouillée
transfer-locked-note = Trop de codes incorrects. Touchez Terminé, puis rouvrez le transfert Wi-Fi pour obtenir un nouveau code.
transfer-no-code-label = Aucun code requis
transfer-no-code-note = Toute personne sur ce réseau Wi-Fi peut y accéder. Réactivez le code dans Paramètres → Wi-Fi et transfert.
transfer-received-label = Reçus
transfer-received-empty = Les livres et dictionnaires que vous envoyez s’affichent ici.
transfer-activity-receiving = réception…
transfer-activity-deleted = Supprimé : { $name }
transfer-activity-dictionary = Dictionnaire : { $name }
transfer-setting-catalogs-saved = Catalogues enregistrés depuis la page Web
transfer-setting-sync-saved = Identifiants de synchronisation enregistrés
transfer-setting-translate = Traduction : { $provider }
downloads-install = Installer
downloads-remove = Retirer
downloads-row-installed = Installé · { $size }
downloads-row-available = Téléchargement de { $size }
downloads-row-from-file = Depuis un fichier sur { $device } · { $size }
downloads-row-update-first = Téléchargement de { $size } · Mettez d’abord Verso à jour
downloads-checking = Recherche des téléchargements disponibles…
downloads-note = L’installation ou le retrait de polices ou de formes de mots redémarre Verso. Vos livres, vos paramètres et vos positions de lecture sont conservés.
downloads-empty-title = Aucun téléchargement pour l’instant
downloads-empty-note = Les polices et formes de mots facultatives s’affichent ici lorsqu’une version les propose.
downloads-update-first = Mettre d’abord Verso à jour
downloads-update-first-note = Les téléchargements proviennent de la dernière version, Verso { $version }. Mettez Verso à jour dans Paramètres → Mises à jour et téléchargements.
module-remove-title = Retirer { $name } ?
module-remove-message = Verso redémarre à l’accueil pour le retirer. Ses fichiers ({ $size }) seront supprimés à la prochaine mise à jour ou au prochain téléchargement.
module-install-message = { $about }Téléchargement de { $download }, { $unpacked } après installation. Verso redémarre à l’accueil pour l’installer.
module-install-from-file-message = { $about }Depuis le fichier de { $size } sur { $device }, sans téléchargement. { $unpacked } après installation. Verso redémarre à l’accueil pour l’installer.
module-fonts-reopen-note = Verso doit refaire la mise en page des livres. Leur première ouverture peut être plus longue.
module-blocked-remove = Démarrez Verso normalement pour retirer les téléchargements.
module-blocked-install = Démarrez Verso normalement pour installer les téléchargements.
get-dicts-heading-books = Dans les langues de vos livres
get-dicts-heading-others = Autres langues
get-dicts-state-installed = Installé
get-dicts-state-update = Mettre à jour
get-dicts-state-waiting = En attente
get-dicts-state-preparing = Préparation…
get-dicts-state-downloading = Téléchargement : { $percent } %
get-dicts-state-unpacking = Décompression…
get-dicts-state-installing = Installation…
get-dicts-state-removing = Suppression…
get-dicts-thesaurus = Dictionnaire de synonymes ({ $language })
get-dicts-licence = Licence : { $licence }.
get-dicts-source = Source : { $url }
get-dicts-search-placeholder = Langue ou dictionnaire
get-dicts-needs-newer = Mettre Verso à jour
get-dicts-failed = Échec
get-dicts-note-fetching = Récupération de la liste des dictionnaires…
get-dicts-note-stale = Affichage de la liste du { $date }. { $error }
get-dicts-note-checking = Recherche de nouveaux dictionnaires…
get-dicts-note-ready = Les dictionnaires s’installent en arrière-plan et sont utilisables dès la fin de l’installation. Touchez un dictionnaire pour afficher ses détails.
get-dicts-toast-removed = Dictionnaire retiré : { $name }
get-dicts-toast-ready = { $name } est prêt
get-dicts-empty-search = Aucun dictionnaire ne correspond
get-dicts-empty = Aucun dictionnaire à afficher
pack-sheet-installed = Taille installée : { $unpacked }.
pack-sheet-removing = Suppression des fichiers : { $unpacked }.
pack-sheet-large = Gros téléchargement : { $download }, { $unpacked } après installation. Branchez d’abord le chargeur.
pack-sheet-update = Mise à jour : téléchargement de { $download }, puis { $unpacked } après installation.
pack-sheet-available = Téléchargement de { $download }, puis { $unpacked } après installation.
pack-sheet-needs-newer = Nécessite Verso { $version } ou une version ultérieure. Mettez Verso à jour dans Paramètres → Mises à jour et téléchargements.
get-dicts-action-update = Mettre à jour
get-dicts-action-stop = Arrêter

## Weekdays & Reading Stats (#25)

weekday-short-1 = lun.
weekday-short-2 = mar.
weekday-short-3 = mer.
weekday-short-4 = jeu.
weekday-short-5 = ven.
weekday-short-6 = sam.
weekday-short-7 = dim.
weekday-initial-1 = L
weekday-initial-2 = M
weekday-initial-3 = M
weekday-initial-4 = J
weekday-initial-5 = V
weekday-initial-6 = S
weekday-initial-7 = D
stats-books-count =
    { $count ->
        [one] { $count } livre
       *[other] { $count } livres
    }
stats-books-empty-all = Aucun livre lu pour l’instant.
stats-books-empty-finished = Aucun livre terminé pour l’instant.
stats-books-finished-count =
    { $count ->
        [one] { $count } terminé
       *[other] { $count } terminés
    }
stats-calendar-landscape-note = { $duration } · { $days } j
stats-calendar-tap-hint = Touchez un jour pour afficher les sessions
stats-cell-hours-min = { $hours } h { $minutes }
stats-chart-daily = Lecture par jour
stats-chart-days-read = { $days } de lecture
stats-chart-days-read-goal = { $days } de lecture · objectif : { $goal }
stats-chart-monthly = Lecture par mois
stats-chart-weekly = Lecture par semaine
stats-chart-yearly = Lecture par an
stats-chart-pages-goal = { $days } de lecture · objectif : { $goal } p.
stats-compact-min = { $minutes } min
stats-compact-pages = { $pages } p.
stats-daily-goal-heading = Objectif de lecture quotidien
stats-daily-goal-label = Objectif quotidien
stats-day-empty = Aucune lecture enregistrée ce jour-là.
stats-day-summary = { $duration } · { $pages } · { $sessions }
stats-day-title = { $weekday } { $date }
stats-days =
    { $count ->
        [one] { $count } jour
       *[other] { $count } jours
    }
stats-days-compact = { $days } j
stats-empty-note = Ouvrez un livre et lisez quelques pages. Votre temps de lecture, vos séries de jours consécutifs et votre historique s’afficheront ici.
stats-empty-title = Aucune statistique de lecture pour l’instant
stats-filter-all = Tous
stats-filter-finished = Terminés
stats-finished-date = Terminé : { $date }
stats-finished-on = Terminé le { $date }
stats-first-read = Première lecture : { $date }
stats-goal-kind-pages = Pages
stats-goal-kind-time = Temps
stats-goal-left = Il reste { $duration }
stats-goal-met = Objectif atteint
stats-goal-pages-label =
    { $count ->
        [one] { $formatted } page
       *[other] { $formatted } pages
    }
stats-goal-pages-left =
    { $count ->
        [one] Il reste { $formatted } page
       *[other] Il reste { $formatted } pages
    }
stats-goal-pages-pill =
    { $count ->
        [one] Objectif { $goal } p.
       *[other] Objectif { $goal } p.
    }
stats-goal-pages-today-progress =
    { $count ->
        [one] { $done }/{ $goal } page du jour
       *[other] { $done }/{ $goal } pages du jour
    }
stats-goal-pill = Objectif : { $goal }
stats-goal-today-progress = { $done }/{ $goal } du jour
stats-group-by-book = Regrouper par livre
stats-kpi-avg-day = Moyenne par jour
stats-kpi-books-finished = Livres terminés
stats-kpi-days-read = Jours de lecture
stats-kpi-pages-read = Pages lues
stats-kpi-reading-pace = Vitesse de lecture
stats-kpi-time-read = Temps de lecture
stats-legend-less = Moins
stats-legend-more = Plus
stats-longest-label = Record
stats-month-finished =
    { $count ->
        [one] { $count } terminé
       *[other] { $count } terminés
    }
stats-no-sessions = Aucune session
stats-no-time-logged = Aucun temps enregistré
stats-pace-wpm = { $wpm } mots/min
stats-pages =
    { $count ->
        [one] { $formatted } page
       *[other] { $formatted } pages
    }
stats-period-month = { $month } { $year }
stats-period-range = { $y1 } – { $y2 }
stats-period-week = { $d1 } { $m1 } – { $d2 } { $m2 } { $year }
stats-reading-sessions = Sessions de lecture ({ $count })
stats-removed-from-library = Retiré de la bibliothèque
stats-removed-tag = Retiré
stats-reset = Réinitialiser
stats-reset-book = Réinitialiser
stats-reset-book-title = Réinitialiser les statistiques de lecture ?
stats-reset-book-message = Le temps de lecture, les pages lues et les sessions de « { $title } » seront supprimés. Les dates de fin de lecture sont conservées. Cette action est irréversible.
stats-reset-done = Statistiques de lecture réinitialisées
stats-reset-error = Impossible de réinitialiser les statistiques de lecture
stats-save-goal-error = Impossible d’enregistrer l’objectif
stats-save-setting-error = Impossible d’enregistrer le paramètre
stats-sessions-count =
    { $count ->
        [one] { $count } session
       *[other] { $count } sessions
    }
stats-set-goal = Fixer un objectif
stats-short-hours = { $hours }h
stats-short-hours-min = { $hours }h{ $minutes }
stats-short-kpages = { $thousands } k
stats-span-all-time = Depuis le début
stats-span-month = Mois
stats-span-week = Semaine
stats-span-year = Année
stats-status-finished = Terminé
stats-status-rereading = En relecture
stats-streak-label = Jours consécutifs
stats-tab-books = Livres
stats-tab-calendar = Calendrier
stats-tab-overview = Vue d’ensemble
stats-thousands-sep = { " " }
stats-title = Statistiques de lecture
stats-under-min-short = < 1 min
stats-untimed-finished = Marqué comme terminé. Aucun temps de lecture n’a été enregistré dans Verso : le statut a été importé ou le livre a été terminé auparavant.
stats-untimed-finished-on = Terminé le { $date }, sans temps de lecture enregistré dans Verso (importé ou terminé auparavant).
stats-untitled = Sans titre
stats-zero-mins = 0 min

## Wi-Fi Transfer Web App (#27)

web-book-added = « { $title } » ajouté.
web-book-added-as = « { $title } » ajouté (enregistré sous { $filename }).
web-book-dnf = abandonné
web-book-dnf-progress = abandonné · { $percent } %
web-book-done = terminé
web-book-done-rereading = terminé · relecture : { $percent } %
web-book-download-title = Télécharger { $name }
web-book-finished-title = Terminé le { $date }
web-book-invalid-header = { $name } : ce fichier n’est pas un fichier { $format } valide. Pour les autres fichiers, utilisez l’onglet Fichiers.
web-book-new = nouveau
web-book-unsupported = { $name } : seuls les livres EPUB, PDF, FB2, les bandes dessinées (CBZ, CBT) et les livres Markdown ou texte (TXT) peuvent être ajoutés ici. Pour les autres fichiers, utilisez l’onglet Fichiers.
web-book-word = livre
web-books-drop = Déposez des livres ici ou
web-books-empty = La bibliothèque ne contient encore aucun livre.
web-books-formats = Formats acceptés : .epub, .pdf, .fb2, .fbz, .fb2.zip, .cbz, .cbt, .md, .markdown et .txt.
web-books-group-loose = Livres hors dossier
web-books-group-root-loose = { $root } (hors dossier)
web-books-readonly = Les livres sont en lecture seule jusqu’au redémarrage de Verso, car vous avez modifié ses données dans Fichiers. Sur { $device }, touchez OK, puis Redémarrer.
web-books-search-empty = Aucun livre ne correspond à « { $query } ».
web-cancel = Annuler
web-catalog-add = Ajouter un catalogue
web-catalog-address = Adresse
web-catalog-confirm-delete = Le catalogue sera retiré de Verso. Les livres téléchargés restent dans la bibliothèque.
web-catalog-delete-failed = Impossible de retirer le catalogue.
web-catalog-edit = Modifier { $name }
web-catalog-empty = Aucun catalogue pour l’instant. Ajoutez-en un pour télécharger des livres sur { $device } via le Wi-Fi.
web-catalog-http-hint = La connexion à ce catalogue n’est pas chiffrée : vos identifiants peuvent être lus sur le réseau.
web-catalog-name = Nom
web-catalog-password = Mot de passe
web-catalog-password-hint = Le mot de passe n’est plus affiché après son enregistrement. Laissez le champ vide pour le conserver. Cette page n’est pas chiffrée : d’autres personnes sur le réseau pourraient lire vos identifiants. Ne les saisissez que sur un réseau de confiance.
web-catalog-password-placeholder = Enregistré (laissez vide pour le conserver)
web-catalog-preset = Préréglage
web-catalog-readonly = Les catalogues sont en lecture seule jusqu’au redémarrage de Verso, car vous avez modifié ses données dans Fichiers. Sur { $device }, touchez OK, puis Redémarrer.
web-catalog-remove = Retirer
web-catalog-save = Ajouter un catalogue
web-catalog-save-edited = Catalogue enregistré.
web-catalog-save-failed = Impossible d’enregistrer le catalogue.
web-catalog-saved = « { $name } » ajouté.
web-catalog-username = Nom d’utilisateur
web-choose-dest-first = Choisissez d’abord un dossier de destination.
web-choose-files = Choisir des fichiers
web-close = Fermer
web-confirm-delete-all-title = Supprimer tout le contenu de « { $name } » ?
web-confirm-delete-book = Le fichier du livre et votre progression de lecture seront supprimés de { $device }.
web-confirm-delete-dict = Le dictionnaire et son cache d’index seront supprimés du dossier de Verso.
web-confirm-delete-file = Le fichier sera supprimé de { $device }.
web-confirm-delete-folder-fallback = Le dossier et tout son contenu seront supprimés.
web-confirm-delete-koreader = KOReader, ses paramètres, votre progression de lecture et vos surlignages seront supprimés. Cette action est irréversible.
web-confirm-delete-library = Ce dossier est un dossier de bibliothèque ou en contient un. Tous ses livres et leur progression de lecture seront supprimés. Cette action est irréversible.
web-confirm-delete-link = Le lien sera supprimé de { $device }, mais pas sa cible.
web-confirm-delete-shot = La capture d’écran sera supprimée de { $device }.
web-confirm-delete-title = Supprimer « { $name } » ?
web-create = Créer
web-deepl-key-hint = Les clés gratuites (jusqu’à 500 000 caractères par mois sur deepl.com) se terminent par :fx. Les clés Pro sont détectées automatiquement. Google Traduction prend le relais pour les langues non prises en charge par DeepL. Votre clé est stockée uniquement sur { $device } et ne figure pas dans les rapports de problème. Cette page n’est pas chiffrée : d’autres personnes sur le réseau pourraient lire la clé. Ne la collez que sur un réseau de confiance.
web-deepl-key-label = Clé API DeepL
web-deepl-key-placeholder = Collez la clé API DeepL (les clés gratuites se terminent par :fx)
web-deepl-key-removed = Clé API DeepL supprimée.
web-deepl-key-saved = Clé API DeepL enregistrée. DeepL est maintenant actif.
web-deepl-paste-first = Collez d’abord une clé API DeepL.
web-deepl-remove = Supprimer la clé
web-deepl-save = Enregistrer la clé
web-deepl-saved-badge = ✓ Enregistrée
web-delete = Supprimer
web-delete-book-failed = Impossible de supprimer le livre.
web-delete-dict-failed = Impossible de supprimer le dictionnaire.
web-delete-everything = Tout supprimer
web-delete-failed = Impossible de supprimer cet élément.
web-delete-label = Supprimer { $name }
web-delete-shot-failed = Impossible de supprimer la capture d’écran.
web-deleted-item = « { $name } » supprimé.
web-dict-fallback-name = dictionnaire
web-dict-incomplete = Les fichiers du dictionnaire sont incomplets.
web-dict-installed = { $name } installé.
web-dict-start-failed = Impossible de démarrer l’envoi du dictionnaire.
web-dict-unpacking = décompression…
web-dict-unsupported-archive = { $name } : format d’archive non pris en charge. Décompressez l’archive ou recréez-la au format .zip, .tar.gz ou .tar.bz2.
web-dict-unsupported-file = { $name } : envoyez une archive .zip, .tar.gz ou .tar.bz2, ou des fichiers StarDict séparés. Pour les autres fichiers, utilisez l’onglet Fichiers.
web-dict-upload-cancelled = Envoi du dictionnaire annulé.
web-dict-upload-incomplete = L’envoi du dictionnaire n’a pas abouti. Réessayez.
web-dict-words =
    { $count ->
        [one] { $formatted } mot
       *[other] { $formatted } mots
    }
web-dicts-drop = Déposez une archive StarDict ou des fichiers séparés ici ou
web-dicts-empty = Aucun dictionnaire installé pour l’instant.
web-dicts-formats = Formats acceptés : archives .zip, .tar.gz et .tar.bz2, ou fichiers .ifo, .idx, .dict et .syn séparés.
web-dicts-installed =
    { $count ->
        [one] { $count } dictionnaire installé
       *[other] { $count } dictionnaires installés
    }
web-dismiss = Fermer
web-download = Télécharger
web-download-all-zip = Tout télécharger (.zip)
web-download-label = Télécharger { $name }
web-enter-name = Saisissez un nom.
web-files-drop = Déposez des fichiers ici ou
web-files-files-count =
    { $count ->
        [one] { $count } fichier
       *[other] { $count } fichiers
    }
web-files-folders-count =
    { $count ->
        [one] { $count } dossier
       *[other] { $count } dossiers
    }
web-files-live-note = Verso applique ces modifications après son redémarrage. Sur { $device }, touchez OK, puis Redémarrer. D’ici là, l’onglet Livres est en lecture seule.
web-restart-first = Redémarrez d’abord Verso pour appliquer vos modifications : sur { $device }, touchez OK.
web-files-show-hidden = Afficher les fichiers masqués
web-files-shortcut-books = Livres
web-files-shortcut-fonts = Polices
web-files-shortcut-dictionaries = Dictionnaires
web-files-shortcut-exports = Exports
web-files-shortcut-screenshots = Captures d’écran
web-files-shortcut-sleep = Images de veille
web-files-shortcut-reports = Rapports
web-files-shortcut-everything = Tout
web-folder-create-failed = Impossible de créer le dossier.
web-folder-created = Dossier « { $name } » créé.
web-folder-empty = Ce dossier est vide.
web-folder-holds = Ce dossier contient { $files } et { $folders } ({ $size }). Tout son contenu sera supprimé.
web-folder-holds-more = Ce dossier contient plus de { $files } et { $folders } ({ $size }). Tout son contenu sera supprimé.
web-folder-name-placeholder = Nom du dossier
web-folder-open-failed = Impossible d’ouvrir ce dossier.
web-folder-readonly = Ce dossier est en lecture seule.
web-footer-source = Code source (AGPLv3)
web-gone-body = Rouvrez le transfert Wi-Fi sur { $device }, puis rechargez cette page.
web-gone-title = Le transfert Wi-Fi est arrêté
web-hl-all = Tous les surlignages
web-hl-all-error = Impossible de charger les surlignages.
web-hl-all-filter-empty = Aucun surlignage ne correspond à ces filtres.
web-hl-all-results =
    { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }
web-hl-all-search-label = Rechercher dans tous les surlignages
web-hl-all-search-placeholder = Rechercher dans tous les surlignages…
web-hl-books-count =
    { $count ->
        [one] { $count } livre avec des surlignages
       *[other] { $count } livres avec des surlignages
    }
web-hl-bookmarks-count =
    { $count ->
        [one] { $count } marque-page
       *[other] { $count } marque-pages
    }
web-hl-by-book = Par livre
web-hl-chip-bookmarks = Marque-pages
web-hl-chip-notes = Notes
web-hl-color-blue = Bleu
web-hl-color-green = Vert
web-hl-color-orange = Orange
web-hl-color-pink = Rose
web-hl-color-yellow = Jaune
web-hl-count =
    { $count ->
        [one] { $count } surlignage
       *[other] { $count } surlignages
    }
web-hl-copy = Copier
web-hl-copied = Copié
web-hl-download-label = Télécharger les surlignages de { $name }
web-hl-download-title = Télécharger les surlignages en Markdown
web-hl-empty = Aucun surlignage pour l’instant.
web-hl-filter-label = Filtrer les surlignages
web-hl-notes-count =
    { $count ->
        [one] { $count } note
       *[other] { $count } notes
    }
web-hl-preview-bookmark = Marque-page
web-hl-preview-error = Impossible de charger les surlignages de ce livre.
web-hl-preview-label = Aperçu des surlignages de { $name }
web-hl-preview-loading = Chargement des surlignages…
web-hl-preview-note = Note
web-hl-preview-search-empty = Aucun surlignage ne correspond à « { $query } ».
web-hl-preview-search-label = Rechercher dans les surlignages de ce livre
web-hl-preview-search-placeholder = Rechercher dans les surlignages…
web-hl-preview-title = Aperçu des surlignages
web-hl-preview-untitled = Sans titre
web-hl-preview-untitled-chapter = Chapitre sans titre
web-hl-search-empty = Aucun livre avec surlignages ne correspond à « { $query } ».
web-hl-show-more = Afficher la suite ({ $count } à afficher)
web-hl-style-highlight = Surlignage
web-hl-style-strikethrough = Texte barré
web-hl-style-underline = Soulignement
web-hl-view-label = Affichage des surlignages
web-kept-existing = Fichier existant conservé : { $name }.
web-loading = Chargement…
web-login-busy = Patientez un instant, puis réessayez.
web-login-locked = Trop de codes incorrects. La connexion est verrouillée. Sur { $device }, touchez OK, puis rouvrez le transfert Wi-Fi pour obtenir un nouveau code.
web-login-new-code = Trop de tentatives. Un nouveau code s’affiche sur { $device }.
web-login-wrong = Code incorrect. Vérifiez le code affiché sur { $device }.
web-more-queued =
    { $count ->
       *[other] { $count } de plus en attente
    }
web-move = Déplacer
web-move-confirm-title = Déplacer « { $name } » ?
web-move-dialog-title = Déplacer « { $name } »
web-move-failed = Impossible de déplacer cet élément.
web-move-here = Déplacer ici
web-move-label = Déplacer { $name }
web-needs-documents-move = Les livres de { $device } sont stockés dans « documents ». Si vous déplacez ce dossier, ils n’apparaîtront plus sur l’accueil de { $device }.
web-needs-documents-rename = Les livres de { $device } sont stockés dans « documents ». Si vous renommez ce dossier, ils n’apparaîtront plus sur l’accueil de { $device }.
web-needs-koreader-move = KOReader a besoin de ce dossier. Si vous le déplacez, KOReader ne démarrera plus.
web-needs-koreader-rename = KOReader a besoin de ce dossier. Si vous le renommez, KOReader ne démarrera plus.
web-needs-library-move = Ce dossier est un dossier de bibliothèque de Verso ou en contient un. Si vous le déplacez, Verso n’affichera plus ses livres tant que vous n’aurez pas ajouté le nouvel emplacement dans Paramètres → Bibliothèque.
web-needs-library-rename = Ce dossier est un dossier de bibliothèque de Verso ou en contient un. Si vous le renommez, Verso n’affichera plus ses livres tant que vous n’aurez pas ajouté le nouvel emplacement dans Paramètres → Bibliothèque.
web-new-folder-btn = + Nouveau dossier
web-new-folder-label = Nom du nouveau dossier
web-new-name-label = Nouveau nom
web-no-folders-here = Aucun dossier ici.
web-ok = OK
web-provider-google = Google Traduction
web-rename = Renommer
web-rename-confirm-title = Renommer « { $name } » ?
web-rename-dialog-title = Renommer « { $name } »
web-rename-failed = Impossible de renommer cet élément.
web-rename-label = Renommer { $name }
web-replace = Remplacer
web-replace-body = Un fichier portant ce nom existe déjà dans ce dossier.
web-replace-title = Remplacer « { $name } » ?
web-save = Enregistrer
web-save-to = Enregistrer dans :
web-search-books-label = Rechercher des livres
web-search-books-placeholder = Rechercher des livres…
web-search-highlighted-label = Rechercher des livres avec des surlignages
web-settings-catalogs = Catalogues
web-settings-sync = Synchronisation
web-settings-translation = Traduction
web-shot-close = Fermer l’aperçu
web-shot-next = Capture suivante
web-shot-prev = Capture précédente
web-shot-view = Afficher { $name }
web-shot-viewer-label = Aperçu de la capture d’écran : utilisez les flèches gauche et droite pour naviguer, et Échap pour fermer
web-shots-count =
    { $count ->
        [one] { $count } capture d’écran
       *[other] { $count } captures d’écran
    }
web-shots-empty = Aucune capture d’écran pour l’instant. Sur { $device }, touchez la tuile Capture dans le volet supérieur pour effectuer une capture après 3 secondes.
web-shots-newest = Les plus récentes
web-shots-oldest = Les plus anciennes
web-shots-sort-label = Trier les captures d’écran
web-signin-code-label = Code
web-signin-connect = Se connecter
web-signin-prompt = Saisissez le code affiché sur { $device }.
web-signin-warning = Cette page n’est pas chiffrée : utilisez le transfert Wi-Fi uniquement sur un réseau de confiance.
web-size-b = { $value } o
web-size-gb = { $value } Go
web-size-kb = { $value } Ko
web-size-mb = { $value } Mo
web-status-battery = Batterie : { $percent } %
web-status-battery-charging = Batterie : { $percent } % (en charge)
web-status-free = { $size } libres
web-sync-address = Adresse du serveur
web-sync-address-needs-password = Saisissez de nouveau le mot de passe pour le nouveau serveur.
web-sync-enter-password = Saisissez d’abord le mot de passe.
web-sync-http-hint = La connexion à ce serveur n’est pas chiffrée : vos identifiants et vos positions de lecture peuvent être lus sur le réseau.
web-sync-koreader-hint = Le serveur public de KOReader est sélectionné sur { $device } : cette adresse n’est donc pas utilisée.
web-sync-crosspoint-hint = Le serveur hébergé par CrossPoint Sync est sélectionné sur { $device } : cette adresse n’est donc pas utilisée.
web-sync-login = Identifiants de synchronisation de la progression
web-sync-mode-off = La synchronisation de la progression est désactivée. Activez-la et choisissez un serveur sur { $device } dans Paramètres → Lecture → Synchronisation.
web-sync-mode-on = Activez ou désactivez la synchronisation et choisissez le serveur sur { $device } dans Paramètres → Lecture → Synchronisation.
web-sync-password = Mot de passe
web-sync-password-hint = Seule une empreinte du mot de passe est conservée sur { $device }. Le mot de passe n’est plus affiché : laissez le champ vide pour conserver celui déjà enregistré. Cette page n’est pas chiffrée : d’autres personnes sur le réseau pourraient lire vos identifiants. Ne les saisissez que sur un réseau de confiance.
web-sync-password-placeholder = Enregistré (laissez vide pour le conserver)
web-sync-readonly = Les paramètres de synchronisation sont en lecture seule jusqu’au redémarrage de Verso, car vous avez modifié ses données dans Fichiers. Sur { $device }, touchez OK, puis Redémarrer.
web-sync-save-failed = Impossible d’enregistrer les paramètres de synchronisation.
sync-web-address-too-long = L’adresse est trop longue.
sync-web-address-spaces = L’adresse ne peut pas contenir d’espaces.
sync-web-address-scheme = L’adresse doit commencer par https:// ou http://.
sync-web-address-needs-password = Saisissez de nouveau le mot de passe pour le nouveau serveur.
sync-web-invalid-username = Nom d’utilisateur non valide.
sync-web-password-empty = Saisissez un mot de passe.
sync-web-password-too-long = Le mot de passe est trop long.
web-sync-saved = Identifiants de synchronisation enregistrés. Sur { $device }, touchez Tester la connexion pour les vérifier.
web-sync-username = Nom d’utilisateur
web-tab-books = Livres
web-tab-dictionaries = Dictionnaires
web-tab-files = Fichiers
web-tab-highlights = Surlignages
web-tab-screenshots = Captures d’écran
web-tab-settings = Paramètres
web-translate-hint-deepl = DeepL ({ $tier }) est actif pour les langues prises en charge. Google Traduction prend le relais pour les autres langues.
web-translate-hint-deepl-no-key = DeepL est sélectionné, mais aucune clé API n’est enregistrée. Google Traduction est utilisé jusqu’à ce que vous colliez une clé ci-dessous.
web-translate-hint-google = Google Traduction est actif et fonctionne sans configuration ni clé API.
web-translate-readonly = Les paramètres de traduction sont en lecture seule jusqu’au redémarrage de Verso, car vous avez modifié ses données dans Fichiers. Sur { $device }, touchez OK, puis Redémarrer.
web-translate-save-failed = Impossible d’enregistrer les paramètres de traduction.
web-translate-switched-deepl = DeepL est maintenant actif.
web-translate-switched-google = Google Traduction est maintenant actif.
web-translation-provider = Service de traduction
web-upload-cancelled = Envoi de { $name } annulé.
web-upload-failed-status = Échec de l’envoi ({ $status }).
web-upload-incomplete = { $name } : l’envoi n’a pas abouti. Réessayez.
web-uploaded-file = { $name } envoyé.
web-uploading = Envoi en cours

## Text Sheet, Reader Menu, Layout, Reader, Search & Notes (#29)

text-sheet-tab-text = Texte
text-sheet-tab-format = Format
text-sheet-font = Police
text-sheet-font-cap = POLICE
text-sheet-size-cap = TAILLE
text-sheet-weight-cap = GRAISSE
text-sheet-line-spacing-cap = INTERLIGNE
text-sheet-contrast-cap = CONTRASTE
text-sheet-word-spacing-cap = ESPACEMENT DES MOTS
text-sheet-word-spacing = Espacement des mots
text-sheet-alignment-cap = ALIGNEMENT
text-sheet-paragraphs-cap = PARAGRAPHES
# Under Paragraphs: the gap between paragraphs with Spaced or Both.
text-sheet-paragraph-spacing = Espacement
text-sheet-paragraph-spacing-cap = ESPACEMENT DES PARAGRAPHES
text-sheet-hyphenation = Césure
text-sheet-book-styles = Styles du livre
text-sheet-book-margins = Marges du livre
text-sheet-align-book = Du livre
text-sheet-align-left = À gauche
text-sheet-align-justify = Justifié
text-sheet-para-book = Du livre
text-sheet-para-indent = Retrait
text-sheet-para-spaced = Espacé
text-sheet-para-both = Les deux
text-sheet-pt = { $value } pt
font-publisher = Police de l’éditeur
font-inter-default = Inter (par défaut)
font-loading = Chargement des polices…
font-more = Plus de polices…
font-more-faces = { $faces } · Téléchargement de { $size }
font-more-size = Téléchargement de { $size }
reader-menu-contents = Sommaire
reader-menu-notes = Notes
reader-menu-view = Vue
reader-menu-layout = Page
layout-title = Mise en page
layout-bar-top = Barre supérieure
layout-bar-bottom = Barre inférieure
layout-margin-side = Latérales
layout-margin-top = Haut
layout-margin-bottom = Bas
layout-progress-off = Désactivée
layout-progress-top = En haut
layout-progress-bottom = En bas
layout-margin-mm = { $value } mm
layout-picker-nothing = Aucun
layout-bars-cap = BARRES
layout-progress-line-cap = LIGNE DE PROGRESSION
layout-chapter-marks = Repères de chapitre
layout-margins-cap = MARGES
layout-margins-mm-cap = MARGES (MM)
layout-reset = Réinitialiser
layout-tap-slot-hint = Touchez un emplacement pour modifier son contenu
reader-opening-book = Ouverture du livre
reader-laying-out = Mise en page…
reader-book-fallback = Livre
reader-save-place-error = Impossible d’enregistrer votre position de lecture
reader-save-text-error = Impossible d’enregistrer les paramètres du texte
reader-open-picture-error = Impossible d’ouvrir cette image
reader-no-panels-found = Aucune case détectée sur cette page
reader-select-text-error = Impossible de sélectionner le texte
reader-highlight-style-error = Impossible de mémoriser le style de surlignage
reader-save-dict-set-error = Impossible d’enregistrer le groupe de dictionnaires pour ce livre
reader-save-wiki-lang-error = Impossible d’enregistrer la langue de Wikipédia pour ce livre
reader-save-translate-lang-error = Impossible d’enregistrer la langue de traduction
reader-save-translate-service-error = Impossible d’enregistrer le service de traduction
reader-save-card-size-error = Impossible d’enregistrer la taille de la fiche
reader-back-previous = Revenir à la position précédente
reader-back-page = Revenir à la p. { $page }
end-read-in = Lu en { $time }
end-read-in-days =
    Lu en { $time } sur { $days } { $days ->
        [one] jour
       *[other] jours
    }
end-undo = Annuler
end-home = Accueil
end-next-book = Suivant : { $title }
end-finished = Terminé
offer-lost = Position de lecture KOReader introuvable. Le livre s’est ouvert au début.
offer-another-device = Autre appareil
offer-card-title = { $device } : p. { $page } · { $percent } %
offer-ahead = Plus loin dans le livre
offer-behind = Plus tôt dans le livre
offer-ahead-at = { $age } · plus loin dans le livre
offer-behind-at = { $age } · plus tôt dans le livre
offer-go-there = Aller à cette page
offer-stay-here = Rester ici
sync-pill-go-there = { $device } : p. { $page } · Aller à cette page
image-fit = Ajuster
bookmark-remove-title = Retirer le marque-page et sa note ?
bookmark-remove-several-message = Cette page contient plusieurs marque-pages, dont un avec une note. Retirer les marque-pages supprimera aussi la note.
bookmark-remove-one-message = Ce marque-page contient une note. Retirer le marque-page supprimera aussi la note.
bookmark-remove-action = Retirer
search-title = Rechercher dans le livre
search-placeholder = Mot ou expression
search-submit = Chercher
search-return = Retour
search-return-page = Revenir à la page { $page }
search-result-page = { $chapter } · page { $page }
search-results = Liste
search-show-bar = Afficher la barre
search-counter = { $current } sur { $total }
search-prompt = Saisissez un mot ou une expression
search-error = Impossible d’effectuer une recherche dans ce livre : { $error }
search-searching = Recherche… { $percent } %
search-searching-matches =
    { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    } pour l’instant · { $percent } %
search-no-matches = Aucun résultat pour « { $query } »
search-matches =
    { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }
search-first-matches =
    { $count ->
        [one] Premier résultat ({ $count })
       *[other] { $count } premiers résultats
    }
notes-title = Notes
notes-note-title = Note
notes-bookmark-label = Marque-page
notes-not-ready = Les surlignages ne sont pas encore prêts à être enregistrés. Réessayez dans un instant.
notes-highlight-missing = Ce surlignage n’est plus disponible.
notes-filter-all = Tous
notes-filter-highlights = Surlignages
notes-filter-bookmarks = Marque-pages
notes-import-button = Importer depuis KOReader
notes-export = Exporter
notes-exporting = Exportation…
notes-exported-to = Exporté vers { $path }
notes-export-error = Impossible d’exporter : { $error }
notes-jump-passage = Aller au passage
notes-jump-page = Aller à la page
notes-remove = Retirer
notes-add-note = Ajouter une note
notes-edit-note = Modifier la note
notes-delete-note = Supprimer la note
notes-adjust = Ajuster
notes-retry-saving = Réessayer l’enregistrement
notes-koreader-path-placeholder = Chemin des métadonnées KOReader
notes-write-placeholder = Écrire une note
notes-locating = Recherche de l’emplacement…
notes-unresolved = Non localisé
notes-row-note = Note : { $note }
notes-blank-page = Page sans texte
notes-page-short = p. { $page }
notes-page-with-book = p. { $screen } (livre : { $book })
notes-no-color-highlights = Aucun surlignage de cette couleur ({ $color })
notes-empty-highlights = Aucun surlignage pour l’instant
notes-empty-bookmarks = Aucun marque-page pour l’instant
notes-empty-all = Aucun surlignage ni marque-page pour l’instant
notes-loading = Chargement des notes…
notes-load-error = Impossible de charger les surlignages : { $error }
notes-saved = Enregistré
notes-saved-after-retry = Enregistré après une nouvelle tentative
notes-save-error = Impossible d’enregistrer les surlignages et les notes : { $error }
notes-bookmark-error = Impossible de marquer cette page : { $error }
notes-limit-note = Une note peut contenir jusqu’à { $limit } caractères.
notes-import-validating = Lecture et validation…
notes-import-error =
    Impossible de prévisualiser cette importation : { $error }

    Relancez l’aperçu pour continuer.
notes-import-path-changed = Le chemin a changé. Affichez l’aperçu du nouveau fichier pour voir son contenu.
notes-import-choose-file = Choisissez un fichier metadata.epub.lua et affichez l’aperçu de l’importation.
notes-import-confirm = Confirmer l’importation
notes-import-preview = Prévisualiser l’importation
notes-import-text-changed = La mise en page a changé. Relancez l’aperçu de l’importation.
notes-import-highlights-changed = Les surlignages ont changé. Relancez l’aperçu de l’importation.
notes-import-summary =
    Nouveaux éléments : { $highlights ->
        [one] { $highlights } surlignage
       *[other] { $highlights } surlignages
    }, { $bookmarks ->
        [one] { $bookmarks } marque-page
       *[other] { $bookmarks } marque-pages
    } · { $duplicates ->
        [one] { $duplicates } déjà importé
       *[other] { $duplicates } déjà importés
    } · { $unresolved ->
        [one] { $unresolved } non localisé
       *[other] { $unresolved } non localisés
    } · { $unsupported } non pris en charge
notes-import-unresolved-highlights = Les surlignages non localisés sont importés sans numéro de page.
notes-import-unresolved-bookmarks = Les marque-pages non localisés ne sont pas importés.
notes-import-one-way = Importation à sens unique. Les fichiers de KOReader ne sont pas modifiés.
extend-previous = Précédent
extend-next = Suivant
extend-done = Terminé
extend-save = Enregistrer
extend-cancel = Annuler

## Home, Books, Library & Book Details (#31)

common-delete = Supprimer
book-author-unknown = Auteur inconnu
book-details-author = Auteur : { $author }
book-details-file = Fichier : { $path }
book-details-format = Format : { $format }
book-details-language = Langue : { $language }
book-details-metadata-error = Erreur de métadonnées : { $error }
book-details-series = Série : { $series }
book-details-status = Statut : { $status }
book-details-status-pinned = Statut : { $status } (épinglé à l’accueil)
book-details-status-removed = Statut : { $status } (retiré de l’accueil)
book-details-title = Détails
book-stats-days-read = Jours de lecture : { $days }
book-stats-first-read = Première lecture : { $date }
book-stats-heading = Statistiques de lecture
book-stats-pace = Vitesse de lecture : { $pace } mots/min
book-stats-pages-read = Pages lues : { $pages }
book-stats-time-read = Temps de lecture : { $duration }
book-status-did-not-finish = Abandonné
book-status-finished = Terminé
book-status-new = Nouveau
book-status-rereading = relecture : { $percent } %
home-card-library = Bibliothèque
home-card-stats = Stats de lecture
home-card-stats-short = Stats
home-choose-folders = Choisir les dossiers
home-continue-reading = Reprendre la lecture
home-crash-details = Détails
home-crash-help = Copiez le rapport via Transfert Wi-Fi → Fichiers → Rapports, ou via USB, puis joignez-le à un signalement de bug. Pour inclure les détails de l’appareil, utilisez Paramètres → Aide → Créer un rapport de problème.
home-crash-notice = Verso s’est fermé de manière inattendue. Un rapport a été enregistré.
home-crash-saved-to = Un rapport de problème a été enregistré dans :
home-crash-title = Verso s’est fermé de manière inattendue
home-finding-books = Recherche de vos livres
home-finding-books-ellipsis = Recherche de vos livres…
home-folder-missing = Verso ne trouve pas le dossier de votre bibliothèque. Il a peut-être été renommé, déplacé ou supprimé.
home-no-books = Aucun livre pour l’instant. Verso lit les fichiers EPUB, PDF, FB2, les bandes dessinées et les fichiers Markdown et texte.
home-open-library-prompt = Ouvrez un livre dans la bibliothèque pour commencer à lire
home-recent-heading = Livres récents
home-send-books = Envoyer des livres par Wi-Fi
home-start-reading = Commencer à lire
home-stats-goal-met = Objectif atteint · { $amount }
home-stats-goal-met-short = Objectif atteint
home-stats-goal-min = { $done } / { $goal } aujourd’hui
home-stats-goal-min-short = { $done }/{ $goal }
home-stats-goal-pages-short =
    { $count ->
        [one] { $done }/{ $goal } page
       *[other] { $done }/{ $goal } pages
    }
home-stats-goal-pages-today =
    { $count ->
        [one] { $done } / { $goal } page aujourd’hui
       *[other] { $done } / { $goal } pages aujourd’hui
    }
home-stats-none-week = Rien lu cette semaine
home-stats-none-yet = Rien lu pour l’instant
home-stats-pages-week = Semaine : { $amount }
home-stats-today = { $duration } aujourd’hui
home-stats-week = { $duration } cette semaine
home-title = Accueil
home-update-action = Mettre à jour
home-update-available = Verso { $version } est disponible
home-update-from-file = Verso { $version } (fichier)
library-action-delete = Effacer
library-action-delete-dots = Supprimer…
library-action-details = Détails
library-action-folder-details = Détails
library-action-mark-all-finished = Tout marquer comme terminé
library-action-mark-all-unfinished = Tout marquer comme non terminé
library-action-mark-dnf = Marquer comme abandonné
library-action-mark-finished = Marquer comme terminé
library-action-mark-unfinished = Marquer comme non terminé
library-action-move = Placer
library-action-new-folder = Nouveau dossier…
library-action-open = Ouvrir
library-action-paste = Coller
library-action-pin = Épingler à l’accueil
library-action-remove-home = Retirer de l’accueil
library-action-rename = Renommer…
library-action-search-folder = Rechercher dans ce dossier
library-action-search-group = Rechercher dans ce groupe
library-action-select = Sélectionner
library-action-select-all = Tout
library-action-synopsis = Résumé
library-action-unpin = Désépingler de l’accueil
library-add-books-hint = Ajoutez des livres, puis touchez Actualiser.
library-clash-apply-all = Appliquer au reste
library-clash-book = « { $name } » ou ses données KOReader existent déjà ici.
library-clash-file = « { $name } » existe déjà ici.
library-clash-folder = Un dossier nommé « { $name } » existe déjà ici.
library-clash-keep-both = Garder les deux
library-clash-skip = Ignorer
library-clash-title = Nom déjà utilisé
library-count-items =
    { $count ->
        [one] { $count } élément
       *[other] { $count } éléments
    }
library-count-other-files =
    { $count ->
        [one] { $count } autre fichier
       *[other] { $count } autres fichiers
    }
library-count-results =
    { $count ->
        [one] { $count } résultat
       *[other] { $count } résultats
    }
library-counting-folder = Comptage du contenu du dossier…
library-counting-selection = Comptage des éléments sélectionnés…
library-create-button = Créer
library-delete-book-body = « { $title } » et sa progression de lecture seront supprimés de cet appareil.
library-delete-book-error = Impossible de supprimer le livre : { $error }
library-delete-book-title = Supprimer le livre ?
library-delete-books-with-progress =
    { $count ->
        [one] { $count } livre et sa progression de lecture
       *[other] { $count } livres et leur progression de lecture
    }
library-delete-folder-body = « { $name } » et tout son contenu seront supprimés de cet appareil : { $items }.
library-delete-folder-empty =
    { $count ->
        [0] Le dossier vide « { $name } » sera supprimé de cet appareil.
        [1] « { $name } » et le dossier vide qu’il contient seront supprimés de cet appareil.
       *[other] « { $name } » et les { $count } dossiers vides qu’il contient seront supprimés de cet appareil.
    }
library-delete-folder-partial = { $error }. Éléments supprimés avant l’arrêt : { $books }.
library-delete-folder-title = Supprimer le dossier ?
library-delete-selection-body = Les éléments suivants seront supprimés de cet appareil : { $items }.
library-delete-selection-title = Supprimer la sélection ?
library-delete-selection-with-folders = La sélection et tout le contenu des dossiers sélectionnés seront supprimés de cet appareil : { $items }.
library-deleted-book-keep-sidecar = « { $name } » a été supprimé, mais pas ses données KOReader
library-deleted-items = Éléments supprimés : { $items }
library-deleted-items-sidecars = Éléments supprimés : { $items } (données KOReader conservées pour { $books })
library-deleted-name = « { $name } » supprimé
library-deleted-partial-header = Éléments supprimés : { $deleted } sur { $total } :
library-deleted-sidecars-stayed = Livres supprimés dont les données KOReader sont encore présentes :
library-deleting = Suppression…
library-deleting-items = Suppression : { $items }…
library-deletion-incomplete-title = Suppression incomplète
library-empty = Vide
library-empty-books = Aucun livre pour l’instant
library-empty-folder = Ce dossier est vide
library-empty-genres = Aucun genre. Les genres proviennent des étiquettes des livres : sujets EPUB, étiquettes calibre et Markdown.
library-empty-group = Ce groupe est vide
library-empty-series = Aucune série. Les séries proviennent des métadonnées EPUB, FB2 et calibre.
library-finding-books = Recherche de livres
library-finding-books-ellipsis = Recherche de livres…
library-folder-books-including-subfolders = { $books }, sous-dossiers compris
library-folder-created = Dossier créé
library-folder-details-title = Détails du dossier
library-folder-name-placeholder = Nom du dossier
library-folder-path = Chemin du dossier
library-folder-renamed = Dossier renommé
library-go-to-page = Aller à la page
library-loading-states = Chargement des statuts de lecture…
library-mark-confirm-finished = Marquer comme terminé
library-mark-confirm-unfinished = Marquer comme non terminé
library-mark-folder-finished-body =
    { $count ->
        [one] Marquer comme terminé le livre dans « { $name } » et ses sous-dossiers ? Sa position de lecture sera conservée.
       *[other] Marquer comme terminés les { $count } livres dans « { $name } » et ses sous-dossiers ? Leurs positions de lecture seront conservées.
    }
library-mark-folder-finished-title = Marquer les livres du dossier comme terminés ?
library-mark-folder-finished-unknown-body = Marquer comme terminés les livres dans « { $name } » et ses sous-dossiers ? Leurs positions de lecture seront conservées.
library-mark-folder-unfinished-body =
    { $count ->
        [one] Marquer comme non terminé le livre dans « { $name } » et ses sous-dossiers ? Vous pourrez le reprendre là où vous vous êtes arrêté.
       *[other] Marquer comme non terminés les { $count } livres dans « { $name } » et ses sous-dossiers ? Vous pourrez les reprendre là où vous vous êtes arrêté.
    }
library-mark-folder-unfinished-title = Marquer les livres du dossier comme non terminés ?
library-mark-folder-unfinished-unknown-body = Marquer comme non terminés les livres dans « { $name } » et ses sous-dossiers ? Vous pourrez les reprendre là où vous vous êtes arrêté.
library-mark-group-finished-body =
    { $count ->
        [one] Marquer comme terminé le livre dans « { $name } » ? Sa position de lecture sera conservée.
       *[other] Marquer comme terminés les { $count } livres dans « { $name } » ? Leurs positions de lecture seront conservées.
    }
library-mark-group-finished-title = Tout marquer comme terminé ?
library-mark-group-finished-unknown-body = Marquer comme terminés les livres dans « { $name } » ? Leurs positions de lecture seront conservées.
library-mark-group-unfinished-body =
    { $count ->
        [one] Marquer comme non terminé le livre dans « { $name } » ? Vous pourrez le reprendre là où vous vous êtes arrêté.
       *[other] Marquer comme non terminés les { $count } livres dans « { $name } » ? Vous pourrez les reprendre là où vous vous êtes arrêté.
    }
library-mark-group-unfinished-title = Tout marquer comme non terminé ?
library-mark-group-unfinished-unknown-body = Marquer comme non terminés les livres dans « { $name } » ? Vous pourrez les reprendre là où vous vous êtes arrêté.
library-marked-dnf = Marqué comme abandonné
library-marked-finished = Marqué comme terminé
library-marked-group-finished = { $books } dans « { $name } » avec le statut Terminé
library-marked-group-partial = Impossible d’enregistrer le statut du livre : { $error }. Statut modifié pour { $books }.
library-marked-group-unfinished = { $books } dans « { $name } » avec le statut Non terminé
library-marked-unfinished = Marqué comme non terminé
library-marking-progress = Mise à jour des statuts dans « { $name } »…
library-missing-folders-line1 =
    { $count ->
        [1] Verso ne trouve pas le dossier de bibliothèque { $paths }. Il a peut-être été renommé, déplacé ou supprimé.
       *[other] Verso ne trouve pas les dossiers de bibliothèque { $paths }. Ils ont peut-être été renommés, déplacés ou supprimés.
    }
library-missing-folders-line2 =
    { $count ->
        [1] Choisissez de nouveau vos dossiers ou touchez Actualiser si le dossier est de nouveau accessible.
       *[other] Choisissez de nouveau vos dossiers ou touchez Actualiser s’ils sont de nouveau accessibles.
    }
library-move-cancelled =
    { $skipped ->
        [0] Déplacement : { $moved } sur { $total } · le reste est resté en place
        [one] Déplacement : { $moved } sur { $total } · { $skipped } ignoré · le reste est resté en place
       *[other] Déplacement : { $moved } sur { $total } · { $skipped } ignorés · le reste est resté en place
    }
library-move-failed-header =
    { $skipped ->
        [0] Éléments déplacés avant l’arrêt : { $moved } sur { $total }.
        [one] Éléments déplacés avant l’arrêt : { $moved } sur { $total } ({ $skipped } ignoré).
       *[other] Éléments déplacés avant l’arrêt : { $moved } sur { $total } ({ $skipped } ignorés).
    }
library-move-incomplete-title = Déplacement incomplet
library-move-partial-toast = Éléments déplacés avant l’arrêt : { $moved } sur { $total }
library-moved-items =
    { $skipped ->
        [0] Éléments déplacés : { $items }
        [one] Éléments déplacés : { $items } · { $skipped } ignoré
       *[other] Éléments déplacés : { $items } · { $skipped } ignorés
    }
library-new-folder-title = Nouveau dossier
library-no-books-found-in = Aucun livre trouvé dans { $paths }.
library-no-books-short = Aucun livre
library-open-book-removed = Le livre a été retiré
library-open-state-unreadable = Impossible de lire la position enregistrée pour ce livre. Réessayez dans un instant.
library-page-of = Page { $page } sur { $pages }
library-paste-choose-dest = Choisissez un dossier de destination
library-paste-choose-other = Choisissez un autre dossier
library-paste-inside-moving = Impossible de coller dans un dossier en cours de déplacement
library-paste-or-cancel-first = Collez ou annulez d’abord
library-pin-limit = Vous pouvez épingler jusqu’à { $max } livres. Désépinglez-en d’abord un.
library-pinned = Épinglé à l’accueil
library-removed-from-home = Retiré de l’accueil
library-rename-button = Renommer
library-rename-folder-title = Renommer le dossier
library-row-dnf = Aband.
library-save-choices-error = Impossible d’enregistrer le tri et l’affichage : { $error }
library-save-nav-error = Impossible d’enregistrer la navigation dans la bibliothèque : { $error }
library-save-status-error = Impossible d’enregistrer le statut du livre : { $error }
library-scanning = Analyse…
library-scope-author = Cet auteur
library-scope-folder = Ce dossier
library-scope-genre = Ce genre
library-scope-group = Ce groupe
library-scope-series = Cette série
library-search-empty-scope = Aucun livre dans ce périmètre de recherche.
library-search-no-match = Aucun livre ne correspond. Essayez un autre titre, auteur ou nom de fichier.
library-search-placeholder = Titre, auteur, série ou genre
library-search-title = Trouver
library-selection-changed = La sélection a changé. Sélectionnez de nouveau les éléments.
library-selection-count =
    { $count ->
        [one] { $count } élément sélectionné
       *[other] { $count } éléments sélectionnés
    }
library-selection-moving = Déplacement : { $items }
library-selection-word = sélectionné(s)
library-starts-with = Commence par { $start }
library-synopsis-empty = Ce livre n’a pas de résumé
library-synopsis-empty-sheet = Ce livre n’a pas de résumé.
library-synopsis-error = Impossible de lire le résumé : { $error }
library-synopsis-title = Résumé
library-title = Bibliothèque
library-unpinned = Désépinglé de l’accueil
library-updated = Bibliothèque actualisée
library-view-label = Affichage
library-view-list = Liste
library-view-tiles = Vignettes
sync-err-not-sync-server = Le serveur à cette adresse a répondu, mais ce n’est pas un serveur de synchronisation. Vérifiez l’adresse.
toast-auto-brightness-refused = Le Kindle n’a pas activé la luminosité automatique
tile-calibre = Calibre
drawer-calibre-sub = Récupérer des livres
settings-page-calibre = Calibre
settings-page-calibre-folder = Envoyer les livres vers
settings-kw-calibre = calibre, appareil sans fil, envoyer vers un appareil, ordinateur
settings-kw-calibre-folder = calibre, dossier de destination des livres
about-ip-address = Adresse IP
about-not-connected = Non connecté
drawer-tile-calibre-note = Livres de Calibre sur votre ordinateur
library-kw-calibre = calibre, appareil sans fil, envoyer vers un appareil
settings-what-calibre-address = l’adresse de calibre
settings-what-calibre-password = le mot de passe de calibre
settings-what-calibre-folder = le dossier de destination des livres envoyés par calibre
sync-http-warning-highlights = La connexion à ce serveur n’est pas chiffrée : vos identifiants, vos positions de lecture et vos surlignages peuvent être lus sur le réseau.
sync-test-bookorbit-login = Nom d’utilisateur ou mot de passe incorrect. Utilisez les identifiants indiqués dans « Paramètres → KOReader » dans BookOrbit, et non ceux de votre compte BookOrbit.
sync-readest-note = Seules les positions de lecture des EPUB sont synchronisées. Readest les applique à la prochaine ouverture du livre.
sync-readest-sign-in = Se connecter avec Readest
sync-readest-sign-in-again = Se reconnecter
sync-readest-account = Connecté en tant que { $username }
sync-readest-test-idle = Vérifie la connexion au compte sans lancer de synchronisation.
sync-readest-getting-code = Obtention d’un code…
sync-readest-open = Scannez le code QR ou ouvrez { $link } et saisissez ce code :
sync-readest-waiting = En attente de confirmation…
sync-readest-sign-out = Se déconnecter
sync-readest-signing-out = Déconnexion…
sync-readest-sign-out-anyway = Se déconnecter quand même
sync-readest-signed-out = Readest a fermé la session sur l’appareil { $device }
sync-readest-note-signed-out = Readest a fermé la session sur l’appareil { $device }. La synchronisation automatique reprendra lorsque vous vous reconnecterez.
sync-readest-err-expired = Le code de connexion a expiré
sync-readest-err-refused = Readest a refusé la connexion
sync-readest-err-network = Impossible de joindre Readest : { $error }
sync-readest-err-status = Readest a renvoyé le code { $code }
sync-readest-err-unreadable = Impossible de lire la réponse de Readest
sync-readest-err-storage = Impossible d’enregistrer les données de connexion à Readest
sync-readest-err-key-id = L’identifiant de la clé Readest enregistrée est invalide
sync-send-highlights = Envoyer les surlignages
sync-send-highlights-note = Envoie vos surlignages et les notes associées au serveur. Aucune donnée n’est reçue en retour, et le serveur peut les transmettre aux services qui y sont connectés.
sync-send-highlights-readest-note = Les notes, les couleurs et les modifications ne sont pas transférées.
sync-send-highlights-unsupported = Le serveur ne prend pas en charge les surlignages.
sync-server-kw-highlights = synchronisation, surlignages, notes, extraits
calibre-title = Calibre
calibre-disconnect = Se déconnecter
calibre-slept-title = Déconnecté
calibre-slept-note = La connexion est interrompue lorsque l’appareil { $device } se met en veille.
calibre-searching-title = Recherche de Calibre…
calibre-start-note = Dans Calibre, cliquez sur « Connecter/partager », puis sur « Démarrer la connexion sans fil à un appareil ».
calibre-connecting-title = Connexion à { $host }…
calibre-connected-title = Connecté à « { $library } »
calibre-connected-note = Sur { $host }. Les livres envoyés depuis Calibre apparaissent dans votre bibliothèque.
calibre-not-found-title = Calibre introuvable
calibre-not-found-note = Dans Calibre, cliquez sur « Connecter/partager », puis sur « Démarrer la connexion sans fil à un appareil ». Votre ordinateur doit être sur le même réseau Wi-Fi. Si Calibre reste introuvable, saisissez son adresse dans « Paramètres → Bibliothèque → Calibre ».
calibre-failed-address-title = L’adresse de Calibre est invalide
calibre-failed-address-note = Vérifiez l’adresse dans « Paramètres → Bibliothèque → Calibre ». Exemple : 192.168.1.20:9090.
calibre-failed-connect-title = Impossible de se connecter à { $host }
calibre-failed-connect-note = Vérifiez que la connexion sans fil à un appareil est toujours activée dans Calibre, puis réessayez.
calibre-failed-connect-typed-note = Vérifiez l’adresse dans « Paramètres → Bibliothèque → Calibre » et assurez-vous que la connexion sans fil à un appareil est activée dans Calibre.
calibre-failed-library-title = Impossible de recevoir des livres
calibre-failed-lost-title = Connexion perdue
calibre-failed-lost-note = Calibre ou le réseau Wi-Fi ne répond plus.
calibre-ended-title = Connexion à Calibre fermée
calibre-ended-note = Calibre a mis fin à la connexion.
calibre-wrong-password-title = Mot de passe incorrect
calibre-wrong-password-note = Calibre demande un mot de passe. Vérifiez-le dans « Paramètres → Bibliothèque → Calibre ».
calibre-busy-title = Calibre est occupé
calibre-busy-note = Calibre est connecté à { $device }. Déconnectez l’appareil, puis réessayez.
calibre-busy-another = un autre appareil
calibre-received-label = Livres reçus
calibre-received-empty = Les livres que vous envoyez depuis Calibre apparaissent ici.
calibre-receiving = Réception de « { $title } »
calibre-receiving-count = { $this } sur { $total }
calibre-received =
    { $count ->
        [one] { $count } livre reçu
       *[other] { $count } livres reçus
    }
calibre-deleted =
    { $count ->
        [one] { $count } livre supprimé
       *[other] { $count } livres supprimés
    }
calibre-not-received = non reçu
calibre-connect = Se connecter à Calibre
calibre-connect-note = Dans Calibre, cliquez d’abord sur « Connecter/partager », puis sur « Démarrer la connexion sans fil à un appareil ».
calibre-kw-connect = calibre, sans fil, envoyer vers un appareil
calibre-address = Adresse de Calibre
calibre-address-automatic = Automatique
calibre-address-note = Le mode automatique recherche Calibre sur votre réseau Wi-Fi. S’il ne le trouve pas, saisissez l’adresse affichée par Calibre, par exemple 192.168.1.20:9090.
calibre-kw-address = ip, hôte, port, serveur
calibre-address-invalid = Saisissez une adresse au format 192.168.1.20:9090.
calibre-password = Mot de passe
calibre-password-none = Aucun
calibre-kw-password = mot de passe
calibre-folder-default = Dans le premier dossier de la bibliothèque
calibre-folder-default-sub = Dans { $folder }
calibre-err-no-library-folder = Ajoutez d’abord un dossier à la bibliothèque.
calibre-err-records-read = Impossible de lire la liste des livres envoyée par Calibre.
calibre-err-records-save = Impossible d’enregistrer la liste des livres envoyée par Calibre : { $error }
calibre-err-file-name = Impossible de choisir un nom de fichier : { $error }
calibre-err-make-folder = Impossible de créer le dossier { $folder }.
calibre-err-folder = Impossible d’envoyer les livres vers { $folder } : { $error }.
calibre-err-restart-first = Redémarrez d’abord Verso sur l’appareil { $device }.
calibre-err-name-taken = Un autre livre envoyé par Calibre porte déjà ce nom sur l’appareil { $device }.
calibre-err-format = Verso ne peut pas lire ce format de livre.
calibre-err-write = Impossible d’écrire le fichier du livre : { $error }
calibre-err-save-book = Impossible d’enregistrer le livre : { $error }
calibre-err-delete = Impossible de supprimer { $name } : { $error }
web-files-locked = Lecture seule : cet élément doit rester inchangé pour Verso ou le jailbreak. Pour le modifier, activez le mode développeur : sur l’appareil { $device }, touchez cinq fois la ligne de version dans « Paramètres → Mises à jour et téléchargements ».
web-files-locked-system = Lecture seule, même en mode développeur : le système de l’appareil { $device } a besoin de cet élément tel quel.
web-files-protected = Vous pouvez ouvrir ce dossier et y ajouter des fichiers, mais pas le renommer, le déplacer ni le supprimer : Verso ou l’appareil { $device } en a besoin à cet emplacement.
web-sync-readest-hint = Connectez-vous à Readest sur l’appareil { $device } dans « Paramètres → Lecture → Synchronisation ».
web-sync-readest-signed-in-hint = La session Readest est ouverte. Pour vous connecter ou vous déconnecter, utilisez « Paramètres → Lecture → Synchronisation » sur l’appareil { $device }.
layout-two-pages = Deux pages en mode paysage
