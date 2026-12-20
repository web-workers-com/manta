# Manta unter Linux {#linux}

Manta läuft auch unter Linux (gebaut und geprüft für Linux Mint 22 und Ubuntu 24.04 mit X11, 64-Bit-Intel/AMD). Dieses Kapitel sagt, wie du es dort startest und was anders ist als auf dem Mac. Alle anderen Kapitel gelten weiter; wo sie eine Mac-Taste oder einen Mac-Begriff nennen, hilft die [Tabelle der Tasten](#tasten-linux).

> [!NOTE]
> Die Linux-Fassung ist ein eigener Port und stammt nicht vom Autor von Manta. Fehler darin bitte nicht beim ursprünglichen Projekt melden.

## Installieren und starten {#installieren-linux}

Manta für Linux ist eine einzelne Datei, ein **AppImage**.

1. Lege `Manta-…-x86_64.AppImage` in einen Ordner, der dir gehört, zum Beispiel `~/Programme`.
2. Mache die Datei ausführbar: Rechtsklick → **Eigenschaften** → **Zugriffsrechte** → **Datei als Programm ausführen**, oder im Terminal `chmod +x Manta-*.AppImage`.
3. Starte sie mit einem Doppelklick.

Als Argument nimmt Manta Ordner und Dateien: `./Manta-….AppImage ~/Dokumente` öffnet den Ordner, eine Datei wird in ihrem Ordner gezeigt.

Manta braucht nichts weiter als das, was ein Desktop ohnehin mitbringt (X11, OpenGL, eine Schrift). Einige Funktionen nutzen Programme des Systems, wenn sie da sind; siehe [Was Manta vom System nutzt](#voraussetzungen-linux).

## Symbolstil: Standard oder Apple {#symbolstil}

Unter Linux zeigt Manta Tastenkürzel mit Tastennamen (**Strg+Umschalt+P**) und neutrale Begriffe („Dateimanager“, „Dieser Computer“, „Passwortspeicher“). Das ist der Symbolstil **Standard**.

Wer es wie auf dem Mac sehen möchte, stellt auf **Apple** um: Dann erscheinen ⌘ ⇧ ⌥ ⌃ und Begriffe wie „Finder“ und „Schlüsselbund“.

- **Einstellungen** → **Symbolstil**, oder
- Befehlspalette → **Symbolstil: Standard** / **Symbolstil: Apple**.

Die Umstellung wirkt sofort und bleibt nach einem Neustart erhalten. Sie ändert nur die Anzeige: Die Kürzel selbst liegen unter Linux in beiden Stilen auf **Strg**.

## Tasten {#tasten-linux}

Dieses Handbuch schreibt Kürzel mit den Symbolen des Mac. Unter Linux gilt:

| Im Handbuch | Unter Linux |
|---|---|
| ⌘ | Strg |
| ⌃ | Strg |
| ⇧ | Umschalt |
| ⌥ | Alt |
| ⇧⌘P (Befehlspalette) | Strg+Umschalt+P |
| ⌃⌘T (Zu Favoriten hinzufügen) | Strg+Alt+B |

⌘ und ⌃ sind unter Linux dieselbe Taste. Darum liegt **Zu Favoriten hinzufügen** auf einem eigenen Kürzel; sonst hätte es **Neuer Tab** verdeckt.

## Was anders gelöst ist {#anders}

| Auf dem Mac | Unter Linux |
|---|---|
| Papierkorb des Finders | Der Papierkorb des Desktops (derselbe wie in Nemo oder Nautilus). Neu: **Zurücklegen** bringt ein Objekt an seinen alten Platz. Ist der Platz belegt, bleibt es im Papierkorb. |
| Schlüsselbund | Der Passwortspeicher des Desktops (GNOME-Schlüsselbund, KWallet, KeePassXC). Läuft keiner, fragt Manta bei jeder Verbindung nach dem Passwort und speichert nichts. |
| Quick Look | Mantas eigene Schnellansicht. Von PDF, Video und Dokumenten zeigt sie die erste Seite oder ein Standbild; zum Blättern und Abspielen öffnet die Eingabetaste das Standardprogramm. |
| Laufwerke unter `/Volumes` | Eingehängte Laufwerke, Datenpartitionen und Netzwerkfreigaben unter **Geräte**, mit **Auswerfen** für Wechselmedien. |
| **Öffnen mit** | Die Programme, die der Desktop für den Dateityp kennt. |
| SMB über `/Volumes` | SMB über GVfs, wie im Dateimanager des Desktops. Dort eingebundene Freigaben nutzt Manta mit. |
| Spotlight („Dieser Mac“) | **Dieser Computer** fragt die `locate`-Datenbank: nur Namen, höchstens einen Tag alt. Ohne `locate` durchsucht Manta den Benutzerordner. |
| Plugin-Sandbox von macOS | bubblewrap (`bwrap`). Fehlt es, laufen Plugins ohne Sandbox, und die Einstellungen sagen das. |
| Ziehen in andere Programme | Geht unter X11: Kopieren, mit gehaltener Umschalttaste Verschieben. |
| OneDrive, Dropbox, Google Drive | Manta zeigt die Ordner der Sync-Programme, die auf deinem Rechner eingerichtet sind (Dropbox, `onedrive`, Nextcloud, ein vom Desktop eingebundenes Google Drive). |
| Systemauslastung | CPU und Arbeitsspeicher; die GPU-Last gibt es nicht. |

## Was es unter Linux nicht gibt {#fehlt}

Diese Funktionen hängen an macOS und sind unter Linux ausgeblendet:

- Finder-Tags, iCloud Drive und Box
- **Gesperrt**, **Unsichtbar** und der Spotlight-Kommentar im Info-Fenster
- der Sync-Zustand einzelner Cloud-Dateien („nur in der Cloud“) und **Jetzt laden**
- das Plugin **Bildwerkzeuge** (Verkleinern und Umwandeln leisten die Schnellaktionen mit ImageMagick)
- **Fehler melden** und **Idee vorschlagen** (die Formulare gehören zum ursprünglichen Projekt)
- Datei-Icons von macOS

## Updates {#updates-linux}

Auch unter Linux bekommt Manta seine Updates von manta-filemanager.com: Es lädt das neue AppImage, prüft Größe, Prüfsumme und Signatur und tauscht die Datei aus, von der es gestartet wurde. Das geht nur, wenn Manta als AppImage läuft und im Ordner schreiben darf. Ein Update für den Mac wird nie geladen.

Wenn du Manta selbst baust, kannst du in `~/.config/Manta/update-feed.json` eine eigene Quelle eintragen; sie ersetzt dann die eingebaute:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Wie man eine solche Quelle betreibt, steht in `docs/updates.md` im Quelltext.

## Was Manta vom System nutzt {#voraussetzungen-linux}

Fehlt eines dieser Programme, fehlt nur die Funktion daneben; Manta sagt dann, was fehlt.

| Programm | Wofür |
|---|---|
| `gio`, `gvfs-backends`, `gvfs-fuse` | SMB-Freigaben, Auswerfen, Papierkorb aus Plugins |
| ein Secret Service (z. B. `gnome-keyring`) | Passwörter speichern |
| `pdftoppm` (poppler-utils), `ffmpegthumbnailer` | Vorschaubilder für PDF und Video |
| `bwrap` (bubblewrap) | Sandbox für Plugins |
| `locate` (plocate) | Suche **Dieser Computer** |
| `docker`, `kubectl` | Container und Pods in der Seitenleiste |
| ImageMagick, `zip`, `unzip`, `xclip` | mitgelieferte Schnellaktionen |

Auf Linux Mint sind die meisten davon schon installiert.
