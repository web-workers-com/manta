# Manta sous Windows {#windows}

Manta existe aussi pour Windows : pour Windows 10 et Windows 11 sur les ordinateurs à processeur Intel/AMD 64 bits (x64). Ce chapitre explique comment y installer Manta et ce qui diffère du Mac. Tous les autres chapitres restent valables ; lorsqu’ils citent une touche ou un terme du Mac, le [tableau des touches](#tasten-windows) vous aide.

> [!NOTE]
> La version Windows est une première version. Ce qui lui manque encore figure sous [Ce qui n’existe pas sous Windows](#fehlt-windows).

## Installer et lancer {#installieren-windows}

Manta pour Windows est fourni sous forme de programme d’installation, `Manta-<version>-x64-setup.exe`.

1. Double-cliquez sur le programme d’installation.
2. Le programme d’installation n’est pas signé. Windows SmartScreen peut donc afficher « Windows a protégé votre ordinateur ». Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Suivez le programme d’installation. Il installe Manta uniquement pour votre compte d’utilisateur (dans `%LOCALAPPDATA%\Programs\Manta`) et ne demande donc pas d’administrateur. Il ne crée un raccourci sur le bureau que si vous cochez la case.
4. Lancez Manta depuis le menu Démarrer, ou laissez cochée, sur la dernière page, la case qui lance Manta.

Le programme d’installation existe en anglais, allemand, espagnol, français, italien et russe. Manta lui-même parle les sept langues ([Réglages](16-einstellungen.md#sprache)).

Pour supprimer Manta, passez par les paramètres de Windows, dans les applications installées (entrée « Manta »). Vos réglages dans `%APPDATA%\Manta` restent en place.

> [!IMPORTANT]
> Seul un Manta installé avec le programme d’installation peut se mettre à jour lui-même ([Mises à jour](#updates-windows)). Un dossier du programme copié ne le peut pas.

## Style des symboles : Standard ou Apple {#symbolstil-windows}

Sous Windows, Manta affiche les raccourcis avec les noms des touches (**Ctrl+Maj+P**) et des termes neutres (« gestionnaire de fichiers », « Cet ordinateur », « gestionnaire de mots de passe »). C’est le style des symboles **Standard**.

Pour un affichage comme sur le Mac, passez à **Apple** : ⌘ ⇧ ⌥ ⌃ et des termes comme « Finder » et « Trousseau » apparaissent alors.

- **Réglages** → **Style des symboles**, ou
- palette de commandes → **Style des symboles : Standard** / **Style des symboles : Apple**.

Le changement est immédiat et survit à un redémarrage. Il ne modifie que l’affichage : sous Windows, les raccourcis eux-mêmes sont sur **Ctrl** dans les deux styles.

## Touches {#tasten-windows}

Les symboles du Mac correspondent à ces touches sous Windows :

| Sur Mac | Sous Windows |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maj |
| ⌥ | Alt |
| ⇧⌘P (palette de commandes) | Ctrl+Maj+P |
| ⌃⌘T (**Ajouter le dossier aux Favoris**) | Ctrl+Alt+B |

⌘ et ⌃ sont la même touche sous Windows. C’est pourquoi **Ajouter le dossier aux Favoris** a son propre raccourci ; sinon il aurait masqué **Nouvel onglet**.

Sous Windows, Manta n’a pas de barre des menus. Les commandes que ce manuel situe dans un menu (par exemple **Aide** → **Signaler un problème…** ou **Manta** → **Rechercher les mises à jour…**) se trouvent dans la palette de commandes (**Ctrl+Maj+P**).

## Chemins {#pfade-windows}

Dans les sous-fenêtres, Manta écrit les chemins avec des barres obliques sur tous les systèmes : `C:\Users\anna` y apparaît sous la forme `/C:/Users/anna`. Le niveau supérieur `/` liste les lecteurs de ce PC.

**Aller au chemin…** accepte les deux écritures, donc aussi `C:\Users\anna`, comme l’écrivent l’Explorateur de fichiers et le terminal.

## Ce qui fonctionne autrement {#anders-windows}

| Sur le Mac | Sous Windows |
|---|---|
| Corbeille du Finder | La Corbeille de Windows, la même que dans l’Explorateur de fichiers : ce que Manta y place peut y être restauré, et inversement. Dans la **Corbeille** de Manta, **Remettre** replace un élément à son ancien emplacement ; si l’emplacement est occupé, l’élément reste dans la corbeille et rien n’est remplacé. **Corbeille** dans la barre latérale affiche la Corbeille du lecteur système ; celles des autres lecteurs se vident dans l’Explorateur. Les lecteurs réseau n’ont pas de Corbeille : Manta y propose de supprimer à la place, comme sur un serveur. |
| Trousseau | Le Gestionnaire d’informations d’identification de Windows. Les entrées de Manta figurent dans le Panneau de configuration, sous « Informations d’identification Windows ». |
| Coup d’œil (Quick Look) | L’aperçu intégré de Manta : il affiche les fichiers texte et les images. Pour les autres fichiers (PDF, vidéos), il indique de quoi il s’agit ; Entrée ouvre le programme par défaut. Voir [Aperçu intégré](06-schnellansicht.md#integrierte-vorschau). |
| Vignettes et icônes de fichiers | Elles viennent de Windows et sont les mêmes que dans l’Explorateur. Les PDF, vidéos et documents ont une vignette lorsqu’un programme installé en fournit une à Windows pour ce type. |
| Volumes sous `/Volumes` | **Appareils** liste chaque lecteur avec sa lettre, nommé comme dans l’Explorateur, par exemple `Données (D:)` ; les lecteurs réseau y figurent aussi. Les clés USB, les cartes mémoire et les disques optiques ont **Éjecter** ; pour un lecteur réseau, le même bouton le déconnecte. Windows refuse l’éjection tant qu’un programme a encore un fichier ouvert sur le lecteur. |
| **Ouvrir avec** | Les programmes que propose le « Ouvrir avec » de l’Explorateur pour le fichier, y compris les apps du Microsoft Store. |
| SMB via `/Volumes` | Sous Windows, Manta ne connecte pas encore lui-même les partages SMB. Connectez le partage comme lecteur réseau dans l’Explorateur ; il apparaît alors sous **Appareils**. |
| Spotlight (« Ce Mac ») | **Cet ordinateur** interroge l’index de Recherche Windows, celui dans lequel cherchent le menu Démarrer et l’Explorateur : les noms seulement, pas le contenu. Si l’index ne peut pas être interrogé (le service est désactivé), Manta parcourt le dossier de départ. |
| Tags | Les tags sont conservés avec le fichier, avec le même contenu que sur le Mac, dans un flux de données nommé de NTFS. Les lecteurs sans flux de ce genre (FAT, exFAT) ne conservent pas les tags. La barre latérale affiche les tags que Manta a vus sur des fichiers. La recherche d’un tag dans **Cet ordinateur** parcourt le dossier de départ. Voir [Tags](05-dateien.md#tags). |
| Copier et coller des fichiers (⌘C, ⌘X, ⌘V) | Manta partage le presse-papiers avec l’Explorateur : ce que vous copiez ou coupez dans Manta peut être collé dans l’Explorateur, et inversement. |
| Glisser vers d’autres programmes | Fonctionne pour les fichiers et dossiers locaux : vers l’Explorateur, sur le bureau ou dans une fenêtre de messagerie. C’est la cible qui décide entre copie et déplacement, comme pour un glissement depuis l’Explorateur : déplacer sur le même lecteur, copier vers un autre ; Ctrl et Maj changent ce choix. |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Sous **Cloud**, Manta affiche les dossiers des programmes de synchronisation configurés sur votre ordinateur : OneDrive (personnel et professionnel), Dropbox, Google Drive pour ordinateur (son lecteur nommé « Google Drive »), iCloud pour Windows (le dossier `iCloudDrive` de votre dossier d’utilisateur), Box Drive (le dossier `Box` au même endroit) et Nextcloud. |
| Terminal avec votre shell de connexion | PowerShell : PowerShell 7 (`pwsh`) s’il est installé, sinon le Windows PowerShell présent dans tout Windows. |
| Actions rapides avec `/bin/sh` | Les actions rapides s’exécutent avec Windows PowerShell. Les actions fournies utilisent ce que Windows apporte ; vos propres commandes dans `actions.json` s’écrivent pour PowerShell. Voir [Actions rapides](14-plugins.md#schnellaktionen). |
| Bac à sable macOS des plug-ins | Une protection propre, avec les moyens de Windows ; voir [Le bac à sable des plug-ins sous Windows](#sandbox-windows). |
| La fenêtre de mot de passe de macOS pour **Ouvrir en tant qu’administrateur** | Le Contrôle de compte d’utilisateur de Windows demande si Manta peut apporter des modifications à l’appareil. Avec un compte sans droits d’administrateur, il demande les identifiants d’un administrateur. Voir [Ouvrir en tant qu’administrateur](04-navigation.md#administrator). |
| Charge du système | Processeur et mémoire ; pas de charge GPU. |
| Journal et rapports de plantage dans `~/Library/Logs/Manta` | `%LOCALAPPDATA%\Manta\logs` |
| Réglages dans `~/Library/Application Support/Manta` | `%APPDATA%\Manta` |

## Le bac à sable des plug-ins sous Windows {#sandbox-windows}

Les plug-ins externes s’exécutent aussi de façon restreinte sous Windows, mais autrement que sur le Mac et sous Linux (voir [Sécurité](15-eigene-plugins.md#sicherheit)) :

- **Toujours :** le plug-in s’exécute dans un job (objet de traitement) qui lui est propre. Il se termine quand Manta se termine, et il n’atteint ni le presse-papiers, ni le bureau, ni les fenêtres des autres programmes.
- **Sans l’autorisation de modifier des fichiers :** le plug-in s’exécute avec un niveau d’intégrité faible. Windows lui refuse alors toute écriture dans vos fichiers et vos réglages ; il ne peut écrire que dans son propre dossier de données.
- **Sans l’autorisation d’exécuter d’autres programmes :** le job n’autorise qu’un seul processus ; le plug-in ne peut lancer aucun autre programme.

> [!WARNING]
> Windows ne peut pas empêcher un plug-in de faire deux choses : même sans l’autorisation de lire vos fichiers, un plug-in peut lire tous les fichiers que vous pouvez lire. Et même sans l’autorisation d’utiliser le réseau, il atteint le réseau. Les réglages et le journal du plug-in le disent. Sous Windows plus encore, n’installez que des plug-ins en lesquels vous avez confiance.

Les plug-ins pour Node et Python et les scripts pour l’invite de commandes s’exécutent ainsi. Windows PowerShell ne démarre ni avec un niveau d’intégrité faible ni avec un seul processus : un plug-in écrit dans ce langage doit déclarer les autorisations `write_files` et `run_programs`.

## Ce qui n’existe pas sous Windows {#fehlt-windows}

Ces fonctions dépendent de macOS ou ne sont pas encore réalisées pour Windows :

- Coup d’œil d’Apple et, avec lui, le réglage de ce qu’ouvre la touche Espace ; l’aperçu intégré ne feuillette pas les PDF et ne lit pas les vidéos
- la connexion de partages SMB dans Manta, pas non plus par un chemin UNC tel que `\\serveur\partage`
- l’état de synchronisation de chaque fichier cloud (les pastilles, « uniquement dans le cloud »), **Télécharger maintenant** et **Supprimer le téléchargement**
- dans la fenêtre d’informations : **Verrouillé**, **Masqué** et le commentaire Spotlight
- le plug-in **Outils d’image** (les actions rapides fournies redimensionnent et convertissent)
- le réglage **Gestionnaire de fichiers par défaut** et la question correspondante au lancement
- la charge GPU dans Charge du système
- dans le plug-in **Tailles des dossiers** : la taille occupée sur le disque et le fait de ne compter les liens physiques qu’une fois
- **Éjecter** pour les disques durs externes
- dans le terminal avec PowerShell : l’affichage des actions sur fichier ([Actions sur fichier dans le terminal](11-terminal.md#dateiaktionen)) et la conservation d’un shell pendant que la sous-fenêtre est à un autre emplacement
- le glissement de fichiers d’un serveur hors de la fenêtre vers d’autres programmes
- une barre des menus
- une signature de code du programme d’installation (d’où le message de SmartScreen)

## Mises à jour {#updates-windows}

Sous Windows aussi, Manta reçoit ses mises à jour de manta-filemanager.com, depuis une liste propre à Windows. La façon dont vous êtes informé d’une mise à jour et dont vous l’installez est décrite dans [Mises à jour](17-updates.md). Lors de l’installation, Manta télécharge le nouveau programme d’installation et vérifie sa taille, sa somme de contrôle et sa signature. Puis il se ferme ; le programme d’installation s’exécute sans fenêtre, remplace les fichiers du dossier d’installation et relance Manta. Il ne demande pas d’administrateur. Ensuite, le programme d’installation téléchargé est supprimé.

Si le programme d’installation échoue, c’est le Manta encore installé qui redémarre. Une mise à jour destinée à un autre système n’est jamais installée.

Cela ne fonctionne qu’avec un Manta installé avec le programme d’installation. Un dossier du programme copié ou un Manta que vous avez compilé vous-même ne se met pas à jour : téléchargez alors le programme d’installation depuis le site web.

## Ce que Manta utilise du système {#system-windows}

| Composant de Windows ou programme | Pour quoi |
|---|---|
| Windows PowerShell (fourni avec Windows) | le terminal, les actions rapides, la recherche **Cet ordinateur**, l’installation des mises à jour |
| Recherche Windows (le service d’indexation) | la recherche **Cet ordinateur** |
| Gestionnaire d’informations d’identification | enregistrer les mots de passe |
| Contrôle de compte d’utilisateur | **Ouvrir en tant qu’administrateur** |
| Corbeille | **Placer dans la corbeille**, **Remettre**, **Vider la corbeille…** |
| le shell de Windows (comme dans l’Explorateur) | vignettes, icônes de fichiers, **Ouvrir avec**, glisser vers d’autres programmes |
| `docker`, `kubectl` | conteneurs et pods dans la barre latérale |
