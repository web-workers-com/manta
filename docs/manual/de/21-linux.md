# Manta unter Linux {#linux}

Manta gibt es auch für Linux: als AppImage für Rechner mit 64-Bit-Intel/AMD-Prozessor (x86_64) und glibc 2.36 oder neuer, gebaut und geprüft für Linux Mint 22 und Ubuntu 24.04 mit X11. Dieses Kapitel sagt, wie du Manta dort startest und was anders ist als auf dem Mac. Alle anderen Kapitel gelten weiter; wo sie eine Mac-Taste oder einen Mac-Begriff nennen, hilft die [Tabelle der Tasten](#tasten-linux).

## Installieren und starten {#installieren-linux}

Es gibt zwei Wege: als **Paket** aus der Paketquelle von Manta, dann kommen neue Versionen mit den Updates deines Systems; oder als **AppImage**, eine einzelne Datei, die sich selbst aktualisiert.

### Als Paket {#paket-linux}

Debian ab 12, Ubuntu ab 24.04, Linux Mint ab 22:

```sh
sudo wget -O /etc/apt/sources.list.d/manta-filemanager.sources https://manta-filemanager.com/packages/manta-filemanager.sources
sudo apt update
sudo apt install manta-filemanager
```

Fedora:

```sh
sudo curl -fsSLo /etc/yum.repos.d/manta-filemanager.repo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo dnf install manta-filemanager
```

openSUSE Tumbleweed:

```sh
sudo zypper addrepo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo zypper install manta-filemanager
```

Danach steht Manta im Anwendungsmenü. Im Terminal heißt der Befehl `manta-filemanager`; er nimmt Ordner und Dateien als Argument. Die Paketquelle ist signiert, dein System prüft die Signatur bei jeder Installation und jedem Update. openSUSE fragt beim ersten Mal, ob es dem Schlüssel vertrauen soll.

### Als AppImage {#appimage-linux}

Das AppImage ist eine einzelne Datei. Installiert wird nichts.

1. Lege `Manta-<Version>-x86_64.AppImage` in einen Ordner, der dir gehört, zum Beispiel `~/Applications`.
2. Mache die Datei ausführbar: im Dateimanager über die Eigenschaften der Datei (Zugriffsrechte) oder im Terminal mit `chmod +x Manta-*.AppImage`.
3. Starte sie mit einem Doppelklick.

Als Argument nimmt Manta Ordner und Dateien: `./Manta-<Version>-x86_64.AppImage ~/Dokumente` öffnet den Ordner, eine Datei wird in ihrem Ordner gezeigt.

Das AppImage bringt keine Bibliotheken mit: X11, xkbcommon und OpenGL lädt Manta vom System, wie jedes Desktop-Programm. Auf Systemen mit einer glibc älter als 2.36 (zum Beispiel Ubuntu 22.04) läuft es nicht. Einige Funktionen nutzen Programme des Systems, wenn sie da sind; siehe [Was Manta vom System nutzt](#voraussetzungen-linux).

> [!IMPORTANT]
> Lass das AppImage in einem Ordner liegen, in dem du schreiben darfst. Nur dann kann Manta sich selbst aktualisieren ([Updates](#updates-linux)).

## Symbolstil: Standard oder Apple {#symbolstil}

Unter Linux zeigt Manta Tastenkürzel mit Tastennamen (**Strg+Umschalt+P**) und neutrale Begriffe („Dateimanager“, „Dieser Computer“, „Passwortspeicher“). Das ist der Symbolstil **Standard**.

Wer es wie auf dem Mac sehen möchte, stellt auf **Apple** um: Dann erscheinen ⌘ ⇧ ⌥ ⌃ und Begriffe wie „Finder“ und „Schlüsselbund“.

- **Einstellungen** → **Symbolstil**, oder
- Befehlspalette → **Symbolstil: Standard** / **Symbolstil: Apple**.

Die Umstellung wirkt sofort und bleibt nach einem Neustart erhalten. Sie ändert nur die Anzeige: Die Kürzel selbst liegen unter Linux in beiden Stilen auf **Strg**.

## Tasten {#tasten-linux}

Die Symbole des Mac stehen unter Linux für diese Tasten:

| Auf dem Mac | Unter Linux |
|---|---|
| ⌘ | Strg |
| ⌃ | Strg |
| ⇧ | Umschalt |
| ⌥ | Alt |
| ⇧⌘P (Befehlspalette) | Strg+Umschalt+P |
| ⌃⌘T (**Ordner zu Favoriten hinzufügen**) | Strg+Alt+B |

⌘ und ⌃ sind unter Linux dieselbe Taste. Darum liegt **Ordner zu Favoriten hinzufügen** auf einem eigenen Kürzel; sonst hätte es **Neuer Tab** verdeckt.

Eine Menüleiste hat Manta unter Linux nicht. Befehle, die dieses Handbuch in einem Menü nennt (zum Beispiel **Hilfe** → **Fehler melden …** oder **Manta** → **Nach Updates suchen …**), findest du in der Befehlspalette (**Strg+Umschalt+P**).

## Was anders gelöst ist {#anders}

| Auf dem Mac | Unter Linux |
|---|---|
| Papierkorb des Finders | Der Papierkorb des Desktops, derselbe wie in Nemo, Nautilus, Dolphin oder Thunar: Was Manta hineinlegt, lässt sich dort wiederherstellen und umgekehrt. Im Papierkorb bringt **Zurücklegen** ein Objekt an seinen alten Platz; ist der Platz belegt, bleibt es im Papierkorb, ersetzt wird nichts. Die Seitenleiste zeigt den Papierkorb deines Benutzerordners; die Papierkörbe anderer Laufwerke leert der Dateimanager des Desktops. |
| Schlüsselbund | Der Passwortspeicher des Desktops über den Secret Service (zum Beispiel GNOME-Schlüsselbund oder KWallet). Läuft keiner, speichert Manta nichts und fragt bei jeder Verbindung nach dem Passwort. |
| Quick Look | Mantas integrierte Vorschau. Von lokalen PDFs, Videos und Dokumenten zeigt sie das Bild, das der Thumbnailer des Desktops liefert (erste Seite oder Standbild), wenn es einen gibt. Blättern und Abspielen kann sie nicht; dafür öffnet die Eingabetaste das Standardprogramm. |
| Laufwerke unter `/Volumes` | Unter **Geräte** stehen Netzwerkfreigaben, alles, was unter `/media`, `/run/media` und `/mnt` eingehängt ist, und weitere Partitionen. Wechselmedien haben **Auswerfen**. |
| **Öffnen mit** | Die Programme, die der Desktop für den Dateityp kennt (Desktop-Einträge, abgefragt über `gio`). |
| SMB über `/Volumes` | SMB über GVfs (`gio mount`), wie im Dateimanager des Desktops. Eine dort schon eingebundene Freigabe nutzt Manta mit; eine von Manta eingebundene hängt es beim Trennen wieder aus. |
| Spotlight („Dieser Mac“) | **Dieser Computer** fragt die `locate`-Datenbank (plocate oder mlocate): nur Namen, keine Inhalte, und nur so aktuell wie diese Datenbank. Ohne `locate` durchsucht Manta den Benutzerordner. |
| Tags | Tags liegen an der Datei, im selben erweiterten Attribut wie auf dem Mac (unter Linux im Namensraum `user.`). Dateisysteme ohne erweiterte Attribute (FAT, exFAT) behalten keine Tags. Die Seitenleiste zeigt die Tags, die Manta an Dateien gesehen hat. Die Suche nach einem Tag auf **Dieser Computer** durchsucht den Benutzerordner. Siehe [Tags](05-dateien.md#tags). |
| Dateien kopieren und einsetzen (⌘C, ⌘V) | Zwischen Manta und anderen Programmen reisen Dateien als Text: Manta legt die Pfade in die Zwischenablage, und Text, der vorhandene Dateien nennt (Pfade oder `file://`-Adressen), setzt es als diese Dateien ein. |
| Ziehen in andere Programme | Geht unter X11, für lokale Dateien und Ordner: Kopieren, mit gehaltener Umschalttaste Verschieben. In einer Wayland-Sitzung bleibt das Ziehen in Mantas Fenster. |
| Plugin-Sandbox von macOS | bubblewrap (`bwrap`). Fehlt es oder funktioniert es nicht, laufen Plugins ohne Sandbox, und die Einstellungen sagen das. |
| Passwortdialog von macOS bei **Als Administrator öffnen** | polkit: Der Desktop fragt in seinem eigenen Dialog nach dem Passwort (`pkexec`). Fehlt polkit, sagt Manta das. Siehe [Als Administrator öffnen](04-navigation.md#administrator). |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Unter **Cloud** zeigt Manta die Ordner der Sync-Programme, die auf deinem Rechner eingerichtet sind: Dropbox (das offizielle Programm), OneDrive (das freie Programm `onedrive`), Nextcloud und ein Google Drive, das der Desktop über seine Online-Konten eingebunden hat. |
| Systemauslastung | CPU und Arbeitsspeicher; die GPU-Last gibt es nicht. |
| Protokoll und Absturzberichte in `~/Library/Logs/Manta` | `~/.local/share/Manta/logs` |
| Einstellungen in `~/Library/Application Support/Manta` | `~/.config/Manta` |

## Was es unter Linux nicht gibt {#fehlt}

Diese Funktionen hängen an macOS oder sind für Linux noch nicht gebaut:

- iCloud Drive und Box (für Box gibt es kein Linux-Programm)
- der Sync-Zustand einzelner Cloud-Dateien (die Abzeichen, „nur in der Cloud“), **Jetzt laden** und **Download entfernen**
- Apples Quick Look und damit die Einstellung, was die Leertaste öffnet; die integrierte Vorschau blättert nicht in PDFs und spielt keine Videos ab
- im Info-Fenster: **Geschützt**, **Unsichtbar** und der Spotlight-Kommentar
- das Plugin **Bildwerkzeuge** (Verkleinern und Umwandeln leisten die mitgelieferten Schnellaktionen mit ImageMagick)
- Dateisymbole vom System: Dateien zeigen Mantas eigene Symbole
- die Einstellung **Standard-Dateimanager** und die Frage danach beim Start
- die GPU-Last in der Systemauslastung
- eine Dateizwischenablage in den Formaten der Dateimanager (heute reisen Dateipfade als Text)
- das Ziehen von Server-Dateien aus dem Fenster in andere Programme
- eine Menüleiste

## Updates {#updates-linux}

Hast du Manta als [Paket](#paket-linux) installiert, kommen neue Versionen mit den Updates deines Systems; Manta sucht dann nicht selbst danach. Alles Weitere in diesem Abschnitt gilt für das AppImage.

Auch unter Linux bekommt Manta seine Updates von manta-filemanager.com, aus einer eigenen Liste für Linux. Wie du von einem Update erfährst und es installierst, steht im Kapitel [Updates](17-updates.md). Beim Installieren lädt Manta das neue AppImage, prüft Größe, Prüfsumme und Signatur und tauscht die Datei aus, von der es gestartet wurde. Die alte Datei legt es in den Papierkorb (geht das nicht, löscht es sie). Dann startet es neu.

Das geht nur, wenn Manta als AppImage läuft und im Ordner der Datei schreiben darf; nach einem Passwort fragt Manta dafür nie. Liegt das AppImage in einem schreibgeschützten Ordner, lege es in einen Ordner, der dir gehört (zum Beispiel `~/Applications`), und starte es von dort. Ein Update für ein anderes System wird nie installiert.

Wenn du Manta selbst baust, kannst du in `~/.config/Manta/update-feed.json` eine eigene Quelle mit ihrem öffentlichen Schlüssel eintragen; sie ersetzt dann die eingebaute:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Wie man eine solche Quelle betreibt, steht in `docs/updates.md` im Quelltext.

## Was Manta vom System nutzt {#voraussetzungen-linux}

Fehlt eines dieser Programme, fehlt nur die Funktion daneben.

| Programm | Wofür |
|---|---|
| `gio` und GVfs mit SMB- und FUSE-Teil (`gvfs-backends`, `gvfs-fuse`) | SMB-Freigaben, **Öffnen mit**, Papierkorb aus Plugins und für das alte AppImage nach einem Update |
| `udisksctl` (UDisks), sonst `gio` oder `umount` | Auswerfen |
| ein Secret Service (z. B. `gnome-keyring`) | Passwörter speichern |
| die Thumbnailer des Desktops, sonst `pdftoppm` (poppler-utils) und `ffmpegthumbnailer` | Vorschaubilder und integrierte Vorschau für PDF und Video |
| `bwrap` (bubblewrap) | Sandbox für Plugins |
| `pkexec` (polkit) und der Passwortdialog des Desktops (ein polkit-Agent) | **Als Administrator öffnen** |
| `locate` (plocate oder mlocate) | Suche **Dieser Computer** |
| `docker`, `kubectl` | Container und Pods in der Seitenleiste |
| ImageMagick, `zip`, `unzip`, `xclip` (unter Wayland `wl-copy`) | mitgelieferte Schnellaktionen |
