# Manta sous Linux {#linux}

Manta fonctionne aussi sous Linux (compilé et vérifié pour Linux Mint 22 et Ubuntu 24.04 avec X11, Intel/AMD 64 bits). Ce chapitre explique comment le lancer et ce qui diffère du Mac. Tous les autres chapitres restent valables ; lorsqu’ils citent une touche ou un terme du Mac, le [tableau des touches](#tasten-linux) vous aide.

> [!NOTE]
> La version Linux est un portage distinct et ne vient pas de l’auteur de Manta. Merci de ne pas signaler ses bogues au projet d’origine.

## Installer et lancer {#installieren-linux}

Manta pour Linux est un seul fichier, une **AppImage**.

1. Placez `Manta-…-x86_64.AppImage` dans un dossier qui vous appartient, par exemple `~/Applications`.
2. Rendez le fichier exécutable : clic droit → **Propriétés** → **Permissions** → autoriser l’exécution comme programme, ou `chmod +x Manta-*.AppImage` dans un terminal.
3. Double-cliquez dessus.

Manta accepte des dossiers et des fichiers en arguments : `./Manta-….AppImage ~/Documents` ouvre le dossier ; un fichier est affiché dans son dossier.

Manta n’a besoin de rien d’autre que ce qu’un bureau fournit déjà (X11, OpenGL, une police). Certaines fonctions utilisent des programmes du système lorsqu’ils sont présents ; voir [Ce que Manta utilise du système](#voraussetzungen-linux).

## Style des symboles : Standard ou Apple {#symbolstil}

Sous Linux, Manta affiche les raccourcis avec les noms des touches (**Ctrl+Maj+P**) et des termes neutres (« gestionnaire de fichiers », « Cet ordinateur », « gestionnaire de mots de passe »). C’est le style des symboles **Standard**.

Pour un affichage comme sur le Mac, passez à **Apple** : ⌘ ⇧ ⌥ ⌃ et des termes comme « Finder » et « Trousseau » apparaissent alors.

- **Réglages** → **Style des symboles**, ou
- palette de commandes → **Style des symboles : Standard** / **Style des symboles : Apple**.

Le changement est immédiat et survit à un redémarrage. Il ne modifie que l’affichage : sous Linux, les raccourcis eux-mêmes sont sur **Ctrl** dans les deux styles.

## Touches {#tasten-linux}

Ce manuel écrit les raccourcis avec les symboles du Mac. Sous Linux :

| Dans le manuel | Sous Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maj |
| ⌥ | Alt |
| ⇧⌘P (palette de commandes) | Ctrl+Maj+P |
| ⌃⌘T (ajouter aux favoris) | Ctrl+Alt+B |

⌘ et ⌃ sont la même touche sous Linux. C’est pourquoi l’ajout aux favoris a son propre raccourci ; sinon il aurait masqué le nouvel onglet.

## Ce qui fonctionne autrement {#anders}

| Sur le Mac | Sous Linux |
|---|---|
| Corbeille du Finder | La corbeille du bureau (la même que dans Nemo ou Nautilus). Nouveau : **Remettre** replace un élément à son ancien emplacement. Si l’emplacement est occupé, il reste dans la corbeille. |
| Trousseau | Le gestionnaire de mots de passe du bureau (GNOME Keyring, KWallet, KeePassXC). S’il n’y en a pas, Manta demande le mot de passe à chaque connexion et n’enregistre rien. |
| Quick Look | L’aperçu rapide propre à Manta. Pour les PDF, vidéos et documents, il montre la première page ou une image fixe ; pour feuilleter ou lire, Entrée ouvre le programme par défaut. |
| Volumes sous `/Volumes` | Disques montés, partitions de données et partages réseau sous **Appareils**, avec **Éjecter** pour les supports amovibles. |
| **Ouvrir avec** | Les programmes que le bureau connaît pour ce type de fichier. |
| SMB via `/Volumes` | SMB via GVfs, comme dans le gestionnaire de fichiers du bureau. Manta utilise aussi les partages qui y sont montés. |
| Spotlight (« Ce Mac ») | **Cet ordinateur** interroge la base `locate` : noms seulement, vieille d’un jour au plus. Sans `locate`, Manta parcourt le dossier personnel. |
| Bac à sable macOS des plug-ins | bubblewrap (`bwrap`). Sans lui, les plug-ins s’exécutent sans bac à sable, et les réglages le disent. |
| Glisser vers d’autres programmes | Fonctionne sous X11 : copier, ou déplacer en maintenant Maj. |
| OneDrive, Dropbox, Google Drive | Manta affiche les dossiers des programmes de synchronisation configurés sur votre ordinateur (Dropbox, `onedrive`, Nextcloud, un Google Drive monté par le bureau). |
| Charge du système | Processeur et mémoire ; pas de charge GPU. |

## Ce qui n’existe pas sous Linux {#fehlt}

Ces fonctions dépendent de macOS et sont masquées sous Linux :

- les tags du Finder, iCloud Drive et Box
- **Verrouillé**, **Invisible** et le commentaire Spotlight dans la fenêtre d’informations
- l’état de synchronisation de chaque fichier cloud (« uniquement dans le cloud ») et le téléchargement immédiat
- le plug-in d’outils d’image (les actions rapides redimensionnent et convertissent avec ImageMagick)
- le signalement de bogues et les suggestions (les formulaires appartiennent au projet d’origine)
- les icônes de fichiers de macOS

## Mises à jour {#updates-linux}

Sous Linux aussi, Manta reçoit ses mises à jour de manta-filemanager.com : il télécharge la nouvelle AppImage, vérifie sa taille, sa somme de contrôle et sa signature, puis remplace le fichier depuis lequel il a été lancé. Cela ne fonctionne que si Manta s’exécute comme AppImage et peut écrire dans son dossier. Une mise à jour pour le Mac n’est jamais téléchargée.

Si vous compilez Manta vous-même, vous pouvez indiquer votre propre source dans `~/.config/Manta/update-feed.json` ; elle remplace alors la source intégrée :

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

La mise en place d’une telle source est décrite dans `docs/updates.md` dans le code source.

## Ce que Manta utilise du système {#voraussetzungen-linux}

S’il manque l’un de ces programmes, seule la fonction indiquée manque ; Manta dit alors ce qui manque.

| Programme | Pour quoi |
|---|---|
| `gio`, `gvfs-backends`, `gvfs-fuse` | partages SMB, éjection, corbeille depuis les plug-ins |
| un Secret Service (p. ex. `gnome-keyring`) | enregistrer les mots de passe |
| `pdftoppm` (poppler-utils), `ffmpegthumbnailer` | vignettes des PDF et des vidéos |
| `bwrap` (bubblewrap) | bac à sable des plug-ins |
| `locate` (plocate) | la recherche **Cet ordinateur** |
| `docker`, `kubectl` | conteneurs et pods dans la barre latérale |
| ImageMagick, `zip`, `unzip`, `xclip` | les actions rapides fournies |

La plupart sont déjà installés sur Linux Mint.
