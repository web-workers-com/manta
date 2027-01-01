# Manta sous Linux {#linux}

Manta existe aussi pour Linux : sous forme d’AppImage pour les ordinateurs à processeur Intel/AMD 64 bits (x86_64) avec glibc 2.36 ou ultérieure, compilée et vérifiée pour Linux Mint 22 et Ubuntu 24.04 avec X11. Ce chapitre explique comment y lancer Manta et ce qui diffère du Mac. Tous les autres chapitres restent valables ; lorsqu’ils citent une touche ou un terme du Mac, le [tableau des touches](#tasten-linux) vous aide.

## Installer et lancer {#installieren-linux}

Il y a deux possibilités : comme **paquet** depuis la source de paquets de Manta, et les nouvelles versions arrivent alors avec les mises à jour du système ; ou comme **AppImage**, un seul fichier qui se met à jour lui-même.

### Comme paquet {#paket-linux}

Debian 12 ou ultérieur, Ubuntu 24.04 ou ultérieur, Linux Mint 22 ou ultérieur :

```sh
sudo wget -O /etc/apt/sources.list.d/manta-filemanager.sources https://manta-filemanager.com/packages/manta-filemanager.sources
sudo apt update
sudo apt install manta-filemanager
```

Fedora :

```sh
sudo curl -fsSLo /etc/yum.repos.d/manta-filemanager.repo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo dnf install manta-filemanager
```

openSUSE Tumbleweed :

```sh
sudo zypper addrepo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo zypper install manta-filemanager
```

Manta se trouve ensuite dans le menu des applications. Dans un terminal, la commande est `manta-filemanager` ; elle accepte des dossiers et des fichiers en arguments. La source de paquets est signée et votre système vérifie la signature à chaque installation et à chaque mise à jour. openSUSE demande la première fois s’il faut faire confiance à la clé.

### Comme AppImage {#appimage-linux}

L’AppImage est un seul fichier. Rien n’est installé.

1. Placez `Manta-<version>-x86_64.AppImage` dans un dossier qui vous appartient, par exemple `~/Applications`.
2. Rendez le fichier exécutable : dans le gestionnaire de fichiers, depuis les propriétés du fichier (permissions), ou avec `chmod +x Manta-*.AppImage` dans un terminal.
3. Double-cliquez dessus.

Manta accepte des dossiers et des fichiers en arguments : `./Manta-<version>-x86_64.AppImage ~/Documents` ouvre le dossier ; un fichier est affiché dans son dossier.

L’AppImage ne contient aucune bibliothèque : Manta charge X11, xkbcommon et OpenGL depuis le système, comme tout programme de bureau. Elle ne fonctionne pas sur les systèmes dont la glibc est antérieure à la 2.36 (Ubuntu 22.04, par exemple). Certaines fonctions utilisent des programmes du système lorsqu’ils sont présents ; voir [Ce que Manta utilise du système](#voraussetzungen-linux).

> [!IMPORTANT]
> Laissez l’AppImage dans un dossier où vous avez le droit d’écrire. C’est la condition pour que Manta puisse se mettre à jour lui-même ([Mises à jour](#updates-linux)).

## Style des symboles : Standard ou Apple {#symbolstil}

Sous Linux, Manta affiche les raccourcis avec les noms des touches (**Ctrl+Maj+P**) et des termes neutres (« gestionnaire de fichiers », « Cet ordinateur », « gestionnaire de mots de passe »). C’est le style des symboles **Standard**.

Pour un affichage comme sur le Mac, passez à **Apple** : ⌘ ⇧ ⌥ ⌃ et des termes comme « Finder » et « Trousseau » apparaissent alors.

- **Réglages** → **Style des symboles**, ou
- palette de commandes → **Style des symboles : Standard** / **Style des symboles : Apple**.

Le changement est immédiat et survit à un redémarrage. Il ne modifie que l’affichage : sous Linux, les raccourcis eux-mêmes sont sur **Ctrl** dans les deux styles.

## Touches {#tasten-linux}

Les symboles du Mac correspondent à ces touches sous Linux :

| Sur Mac | Sous Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maj |
| ⌥ | Alt |
| ⇧⌘P (palette de commandes) | Ctrl+Maj+P |
| ⌃⌘T (**Ajouter le dossier aux Favoris**) | Ctrl+Alt+B |

⌘ et ⌃ sont la même touche sous Linux. C’est pourquoi **Ajouter le dossier aux Favoris** a son propre raccourci ; sinon il aurait masqué **Nouvel onglet**.

Sous Linux, Manta n’a pas de barre des menus. Les commandes que ce manuel situe dans un menu (par exemple **Aide** → **Signaler un problème…** ou **Manta** → **Rechercher les mises à jour…**) se trouvent dans la palette de commandes (**Ctrl+Maj+P**).

## Ce qui fonctionne autrement {#anders}

| Sur le Mac | Sous Linux |
|---|---|
| Corbeille du Finder | La corbeille du bureau, la même que dans Nemo, Nautilus, Dolphin ou Thunar : ce que Manta y place peut y être restauré, et inversement. Dans la corbeille, **Remettre** replace un élément à son ancien emplacement ; si l’emplacement est occupé, l’élément reste dans la corbeille et rien n’est remplacé. La barre latérale affiche la corbeille de votre dossier de départ ; les corbeilles des autres disques se vident dans le gestionnaire de fichiers du bureau. |
| Trousseau | Le gestionnaire de mots de passe du bureau, via le Secret Service (GNOME Keyring ou KWallet, par exemple). Si aucun n’est en cours d’exécution, Manta n’enregistre rien et demande le mot de passe à chaque connexion. |
| Coup d’œil (Quick Look) | L’aperçu intégré de Manta. Pour les PDF, vidéos et documents locaux, il montre l’image produite par le générateur de vignettes du bureau (la première page ou une image fixe), s’il y en a un. Il ne permet ni de feuilleter ni de lire ; pour cela, Entrée ouvre le programme par défaut. |
| Volumes sous `/Volumes` | **Appareils** liste les partages réseau, tout ce qui est monté sous `/media`, `/run/media` et `/mnt`, et les autres partitions. Les supports amovibles ont **Éjecter**. |
| **Ouvrir avec** | Les programmes que le bureau connaît pour ce type de fichier (entrées de bureau, interrogées via `gio`). |
| SMB via `/Volumes` | SMB via GVfs (`gio mount`), comme dans le gestionnaire de fichiers du bureau. Manta utilise un partage qui y est déjà monté ; un partage monté par Manta est démonté lorsque vous vous déconnectez. |
| Spotlight (« Ce Mac ») | **Cet ordinateur** interroge la base `locate` (plocate ou mlocate) : les noms seulement, pas le contenu, et seulement aussi à jour que cette base. Sans `locate`, Manta parcourt le dossier de départ. |
| Tags | Les tags sont conservés avec le fichier, dans le même attribut étendu que sur le Mac (sous Linux, dans l’espace de noms `user.`). Les systèmes de fichiers sans attributs étendus (FAT, exFAT) ne conservent pas les tags. La barre latérale affiche les tags que Manta a vus sur des fichiers. La recherche d’un tag dans **Cet ordinateur** parcourt le dossier de départ. Voir [Tags](05-dateien.md#tags). |
| Copier et coller des fichiers (⌘C, ⌘V) | Entre Manta et les autres programmes, les fichiers voyagent sous forme de texte : Manta place leurs chemins dans le presse-papiers, et un texte qui désigne des fichiers existants (chemins ou adresses `file://`) est collé comme ces fichiers. |
| Glisser vers d’autres programmes | Fonctionne sous X11, pour les fichiers et dossiers locaux : copier, ou déplacer en maintenant Maj. Dans une session Wayland, le glissement reste dans la fenêtre de Manta. |
| Bac à sable macOS des plug-ins | bubblewrap (`bwrap`). S’il manque ou ne fonctionne pas, les plug-ins s’exécutent sans bac à sable, et les réglages le disent. |
| La fenêtre de mot de passe de macOS pour **Ouvrir en tant qu’administrateur** | polkit : le bureau demande le mot de passe dans sa propre fenêtre (`pkexec`). Si polkit manque, Manta le dit. Voir [Ouvrir en tant qu’administrateur](04-navigation.md#administrator). |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Sous **Cloud**, Manta affiche les dossiers des programmes de synchronisation configurés sur votre ordinateur : Dropbox (le client officiel), OneDrive (le client libre `onedrive`), Nextcloud et un Google Drive que le bureau a monté via ses comptes en ligne. |
| Charge du système | Processeur et mémoire ; pas de charge GPU. |
| Journal et rapports de plantage dans `~/Library/Logs/Manta` | `~/.local/share/Manta/logs` |
| Réglages dans `~/Library/Application Support/Manta` | `~/.config/Manta` |

## Ce qui n’existe pas sous Linux {#fehlt}

Ces fonctions dépendent de macOS ou ne sont pas encore réalisées pour Linux :

- iCloud Drive et Box (il n’existe pas de client Box pour Linux)
- l’état de synchronisation de chaque fichier cloud (les pastilles, « uniquement dans le cloud »), **Télécharger maintenant** et **Supprimer le téléchargement**
- Coup d’œil d’Apple et, avec lui, le réglage de ce qu’ouvre la touche Espace ; l’aperçu intégré ne feuillette pas les PDF et ne lit pas les vidéos
- dans la fenêtre d’informations : **Verrouillé**, **Masqué** et le commentaire Spotlight
- le plug-in **Outils d’image** (les actions rapides fournies redimensionnent et convertissent avec ImageMagick)
- les icônes de fichiers du système : les fichiers affichent les symboles propres à Manta
- le réglage **Gestionnaire de fichiers par défaut** et la question correspondante au lancement
- la charge GPU dans Charge du système
- un presse-papiers de fichiers dans les formats des gestionnaires de fichiers (aujourd’hui, les chemins voyagent sous forme de texte)
- le glissement de fichiers d’un serveur hors de la fenêtre vers d’autres programmes
- une barre des menus

## Mises à jour {#updates-linux}

Si vous avez installé Manta comme [paquet](#paket-linux), les nouvelles versions arrivent avec les mises à jour du système et Manta ne les cherche pas lui-même. La suite de cette section concerne l’AppImage.

Sous Linux aussi, Manta reçoit ses mises à jour de manta-filemanager.com, depuis une liste propre à Linux. La façon dont vous êtes informé d’une mise à jour et dont vous l’installez est décrite dans [Mises à jour](17-updates.md). Lors de l’installation, Manta télécharge la nouvelle AppImage, vérifie sa taille, sa somme de contrôle et sa signature, puis remplace le fichier depuis lequel il a été lancé. Il place l’ancien fichier dans la corbeille (ou le supprime si ce n’est pas possible). Puis il redémarre.

Cela ne fonctionne que si Manta s’exécute comme AppImage et peut écrire dans le dossier du fichier ; Manta ne demande jamais de mot de passe pour cela. Si l’AppImage se trouve dans un dossier en lecture seule, placez-la dans un dossier qui vous appartient (par exemple `~/Applications`) et lancez-la depuis cet endroit. Une mise à jour destinée à un autre système n’est jamais installée.

Si vous compilez Manta vous-même, vous pouvez indiquer votre propre source avec sa clé publique dans `~/.config/Manta/update-feed.json` ; elle remplace alors la source intégrée :

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

La mise en place d’une telle source est décrite dans `docs/updates.md` dans le code source.

## Ce que Manta utilise du système {#voraussetzungen-linux}

S’il manque l’un de ces programmes, seule la fonction indiquée manque.

| Programme | Pour quoi |
|---|---|
| `gio` et GVfs avec ses parties SMB et FUSE (`gvfs-backends`, `gvfs-fuse`) | partages SMB, **Ouvrir avec**, la corbeille depuis les plug-ins et pour l’ancienne AppImage après une mise à jour |
| `udisksctl` (UDisks), sinon `gio` ou `umount` | éjection |
| un Secret Service (p. ex. `gnome-keyring`) | enregistrer les mots de passe |
| les générateurs de vignettes du bureau, sinon `pdftoppm` (poppler-utils) et `ffmpegthumbnailer` | vignettes et aperçu des PDF et des vidéos |
| `bwrap` (bubblewrap) | bac à sable des plug-ins |
| `pkexec` (polkit) et la fenêtre de mot de passe du bureau (un agent polkit) | **Ouvrir en tant qu’administrateur** |
| `locate` (plocate ou mlocate) | la recherche **Cet ordinateur** |
| `docker`, `kubectl` | conteneurs et pods dans la barre latérale |
| ImageMagick, `zip`, `unzip`, `xclip` (`wl-copy` sous Wayland) | les actions rapides fournies |
