# Manta unter Windows {#windows}

Manta gibt es auch für Windows: für Windows 10 und Windows 11 auf Rechnern mit 64-Bit-Intel/AMD-Prozessor (x64). Dieses Kapitel sagt, wie du Manta dort installierst und was anders ist als auf dem Mac. Alle anderen Kapitel gelten weiter; wo sie eine Mac-Taste oder einen Mac-Begriff nennen, hilft die [Tabelle der Tasten](#tasten-windows).

> [!NOTE]
> Die Windows-Fassung ist eine erste Version. Was ihr noch fehlt, steht unter [Was es unter Windows nicht gibt](#fehlt-windows).

## Installieren und starten {#installieren-windows}

Manta für Windows kommt als Installationsprogramm, `Manta-<Version>-x64-setup.exe`.

1. Starte das Installationsprogramm mit einem Doppelklick.
2. Das Installationsprogramm ist nicht signiert. Windows SmartScreen kann deshalb melden: „Der Computer wurde durch Windows geschützt“. Klicke auf **Weitere Informationen** und dann auf **Trotzdem ausführen**.
3. Folge dem Installationsprogramm. Es installiert Manta nur für dein Benutzerkonto (nach `%LOCALAPPDATA%\Programs\Manta`) und fragt deshalb nicht nach einem Administrator. Eine Verknüpfung auf dem Desktop legt es nur an, wenn du das ankreuzt.
4. Starte Manta aus dem Startmenü – oder lass auf der letzten Seite das Häkchen zum Starten von Manta stehen.

Das Installationsprogramm gibt es auf Deutsch, Englisch, Spanisch, Französisch, Italienisch und Russisch. Manta selbst spricht alle sieben Sprachen ([Einstellungen](16-einstellungen.md#sprache)).

Entfernen kannst du Manta über die Windows-Einstellungen bei den installierten Apps (Eintrag „Manta“). Deine Einstellungen in `%APPDATA%\Manta` bleiben dabei liegen.

> [!IMPORTANT]
> Nur ein mit dem Installationsprogramm installiertes Manta kann sich selbst aktualisieren ([Updates](#updates-windows)). Ein kopierter Programmordner kann das nicht.

## Symbolstil: Standard oder Apple {#symbolstil-windows}

Unter Windows zeigt Manta Tastenkürzel mit Tastennamen (**Strg+Umschalt+P**) und neutrale Begriffe („Dateimanager“, „Dieser Computer“, „Passwortspeicher“). Das ist der Symbolstil **Standard**.

Wer es wie auf dem Mac sehen möchte, stellt auf **Apple** um: Dann erscheinen ⌘ ⇧ ⌥ ⌃ und Begriffe wie „Finder“ und „Schlüsselbund“.

- **Einstellungen** → **Symbolstil**, oder
- Befehlspalette → **Symbolstil: Standard** / **Symbolstil: Apple**.

Die Umstellung wirkt sofort und bleibt nach einem Neustart erhalten. Sie ändert nur die Anzeige: Die Kürzel selbst liegen unter Windows in beiden Stilen auf **Strg**.

## Tasten {#tasten-windows}

Die Symbole des Mac stehen unter Windows für diese Tasten:

| Auf dem Mac | Unter Windows |
|---|---|
| ⌘ | Strg |
| ⌃ | Strg |
| ⇧ | Umschalt |
| ⌥ | Alt |
| ⇧⌘P (Befehlspalette) | Strg+Umschalt+P |
| ⌃⌘T (**Ordner zu Favoriten hinzufügen**) | Strg+Alt+B |

⌘ und ⌃ sind unter Windows dieselbe Taste. Darum liegt **Ordner zu Favoriten hinzufügen** auf einem eigenen Kürzel; sonst hätte es **Neuer Tab** verdeckt.

Eine Menüleiste hat Manta unter Windows nicht. Befehle, die dieses Handbuch in einem Menü nennt (zum Beispiel **Hilfe** → **Fehler melden …** oder **Manta** → **Nach Updates suchen …**), findest du in der Befehlspalette (**Strg+Umschalt+P**).

## Pfade {#pfade-windows}

In den Bereichen schreibt Manta Pfade auf jedem System mit Schrägstrichen: `C:\Users\anna` steht dort als `/C:/Users/anna`. Die oberste Ebene `/` listet die Laufwerke dieses PCs.

**Gehe zum Pfad …** nimmt beide Schreibweisen an, also auch `C:\Users\anna`, wie der Explorer und das Terminal sie schreiben.

## Was anders gelöst ist {#anders-windows}

| Auf dem Mac | Unter Windows |
|---|---|
| Papierkorb des Finders | Der Papierkorb von Windows, derselbe wie im Explorer: Was Manta hineinlegt, lässt sich dort wiederherstellen und umgekehrt. Im Papierkorb bringt **Zurücklegen** ein Objekt an seinen alten Platz; ist der Platz belegt, bleibt es im Papierkorb, ersetzt wird nichts. Die Seitenleiste zeigt den Papierkorb des Systemlaufwerks; die Papierkörbe anderer Laufwerke leert der Explorer. Netzlaufwerke haben keinen Papierkorb: Dort bietet Manta an, stattdessen zu löschen, wie auf einem Server. |
| Schlüsselbund | Die Anmeldeinformationsverwaltung von Windows. Mantas Einträge stehen in der Systemsteuerung unter „Windows-Anmeldeinformationen“. |
| Quick Look | Mantas integrierte Vorschau: Sie zeigt Textdateien und Bilder. Bei anderen Dateien (PDFs, Videos) sagt sie, was die Datei ist; die Eingabetaste öffnet das Standardprogramm. Siehe [Integrierte Vorschau](06-schnellansicht.md#integrierte-vorschau). |
| Vorschaubilder und Dateisymbole | Kommen von Windows und sind dieselben wie im Explorer. PDFs, Videos und Dokumente haben ein Vorschaubild, wenn auf dem Rechner ein Programm installiert ist, das Windows eines für diesen Typ liefert. |
| Laufwerke unter `/Volumes` | Unter **Geräte** steht jedes Laufwerk mit seinem Buchstaben, benannt wie im Explorer, zum Beispiel `Daten (D:)`; Netzlaufwerke stehen dort auch. USB-Sticks, Speicherkarten und Discs haben **Auswerfen**; bei einem Netzlaufwerk trennt derselbe Knopf die Verbindung. Windows verweigert das Auswerfen, solange ein Programm auf dem Laufwerk noch eine Datei geöffnet hat. |
| **Öffnen mit** | Die Programme, die auch das „Öffnen mit“ des Explorers für die Datei anbietet, Apps aus dem Microsoft Store eingeschlossen. |
| SMB über `/Volumes` | SMB-Freigaben verbindet Manta unter Windows noch nicht selbst. Verbinde die Freigabe im Explorer als Netzlaufwerk; sie steht dann unter **Geräte**. |
| Spotlight („Dieser Mac“) | **Dieser Computer** fragt den Index der Windows-Suche, in dem auch das Startmenü und der Explorer suchen: nur Namen, keine Inhalte. Lässt sich der Index nicht fragen (der Dienst ist aus), durchsucht Manta den Benutzerordner. |
| Tags | Tags liegen an der Datei, mit demselben Inhalt wie auf dem Mac, in einem benannten Datenstrom von NTFS. Laufwerke ohne solche Datenströme (FAT, exFAT) behalten keine Tags. Die Seitenleiste zeigt die Tags, die Manta an Dateien gesehen hat. Die Suche nach einem Tag auf **Dieser Computer** durchsucht den Benutzerordner. Siehe [Tags](05-dateien.md#tags). |
| Dateien kopieren und einsetzen (⌘C, ⌘X, ⌘V) | Die Zwischenablage teilt Manta mit dem Explorer: Was du in Manta kopierst oder ausschneidest, kannst du im Explorer einsetzen und umgekehrt. |
| Ziehen in andere Programme | Geht für lokale Dateien und Ordner, in den Explorer, auf den Desktop oder in ein Mail-Fenster. Ob kopiert oder verschoben wird, entscheidet das Ziel wie bei einem Ziehen aus dem Explorer: Verschieben auf demselben Laufwerk, Kopieren auf ein anderes; Strg und Umschalt ändern das. |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Unter **Cloud** zeigt Manta die Ordner der Sync-Programme, die auf deinem Rechner eingerichtet sind: OneDrive (privat und geschäftlich), Dropbox, Google Drive für den Desktop (sein Laufwerk mit dem Namen „Google Drive“), iCloud für Windows (der Ordner `iCloudDrive` in deinem Benutzerordner), Box Drive (der Ordner `Box` dort) und Nextcloud. |
| Terminal mit deiner Login-Shell | PowerShell: PowerShell 7 (`pwsh`), wenn es installiert ist, sonst die Windows PowerShell, die jedes Windows mitbringt. |
| Schnellaktionen mit `/bin/sh` | Schnellaktionen laufen mit der Windows PowerShell. Die mitgelieferten Aktionen nutzen, was Windows mitbringt; eigene Befehle in `actions.json` schreibst du für die PowerShell. Siehe [Schnellaktionen](14-plugins.md#schnellaktionen). |
| Plugin-Sandbox von macOS | Ein eigener Schutz mit den Mitteln von Windows; siehe [Die Plugin-Sandbox unter Windows](#sandbox-windows). |
| Passwortdialog von macOS bei **Als Administrator öffnen** | Die Benutzerkontensteuerung von Windows fragt, ob Manta Änderungen am Gerät vornehmen darf. Bei einem Konto ohne Administratorrechte fragt sie nach den Anmeldedaten eines Administrators. Siehe [Als Administrator öffnen](04-navigation.md#administrator). |
| Systemauslastung | CPU und Arbeitsspeicher; die GPU-Last gibt es nicht. |
| Protokoll und Absturzberichte in `~/Library/Logs/Manta` | `%LOCALAPPDATA%\Manta\logs` |
| Einstellungen in `~/Library/Application Support/Manta` | `%APPDATA%\Manta` |

## Die Plugin-Sandbox unter Windows {#sandbox-windows}

Externe Plugins laufen auch unter Windows eingeschränkt, aber anders als auf dem Mac und unter Linux (siehe [Sicherheit](15-eigene-plugins.md#sicherheit)):

- **Immer:** Das Plugin läuft in einem eigenen Job. Es endet, wenn Manta endet, und erreicht weder die Zwischenablage noch den Desktop noch die Fenster anderer Programme.
- **Ohne das Recht, Dateien zu ändern:** Das Plugin läuft mit niedriger Integritätsstufe. Windows verweigert ihm dann jedes Schreiben in deine Dateien und Einstellungen; schreiben kann es nur in seinen eigenen Datenordner.
- **Ohne das Recht, andere Programme zu starten:** Der Job erlaubt nur einen Prozess; das Plugin kann kein weiteres Programm starten.

> [!WARNING]
> Zwei Dinge kann Windows einem Plugin nicht verwehren: Auch ohne das Recht, deine Dateien zu lesen, kann ein Plugin alle Dateien lesen, die du lesen kannst. Und auch ohne das Recht, das Netzwerk zu nutzen, erreicht es das Netzwerk. Die Einstellungen und das Protokoll des Plugins sagen das. Installiere unter Windows erst recht nur Plugins, denen du vertraust.

Plugins für Node und Python und Skripte für die Eingabeaufforderung laufen so. Die Windows PowerShell startet weder mit niedriger Integritätsstufe noch mit nur einem Prozess: Ein Plugin, das in ihr geschrieben ist, muss die Rechte `write_files` und `run_programs` anmelden.

## Was es unter Windows nicht gibt {#fehlt-windows}

Diese Funktionen hängen an macOS oder sind für Windows noch nicht gebaut:

- Apples Quick Look und damit die Einstellung, was die Leertaste öffnet; die integrierte Vorschau blättert nicht in PDFs und spielt keine Videos ab
- das Verbinden von SMB-Freigaben in Manta, auch nicht über einen UNC-Pfad wie `\\server\freigabe`
- der Sync-Zustand einzelner Cloud-Dateien (die Abzeichen, „nur in der Cloud“), **Jetzt laden** und **Download entfernen**
- im Info-Fenster: **Geschützt**, **Unsichtbar** und der Spotlight-Kommentar
- das Plugin **Bildwerkzeuge** (Verkleinern und Umwandeln leisten die mitgelieferten Schnellaktionen)
- die Einstellung **Standard-Dateimanager** und die Frage danach beim Start
- die GPU-Last in der Systemauslastung
- im Plugin **Ordnergrößen**: die belegte Größe auf dem Datenträger und das einmalige Zählen von Hardlinks
- **Auswerfen** für externe Festplatten
- im Terminal mit PowerShell: die Anzeige der Dateiaktionen ([Dateiaktionen im Terminal](11-terminal.md#dateiaktionen)) und das Aufbewahren einer Shell, während der Bereich an einem anderen Ort ist
- das Ziehen von Server-Dateien aus dem Fenster in andere Programme
- eine Menüleiste
- eine Signatur des Installationsprogramms (daher die Meldung von SmartScreen)

## Updates {#updates-windows}

Auch unter Windows bekommt Manta seine Updates von manta-filemanager.com, aus einer eigenen Liste für Windows. Wie du von einem Update erfährst und es installierst, steht im Kapitel [Updates](17-updates.md). Beim Installieren lädt Manta das neue Installationsprogramm und prüft Größe, Prüfsumme und Signatur. Dann beendet es sich; das Installationsprogramm läuft ohne Fenster, ersetzt die Dateien im Installationsordner und startet Manta wieder. Nach einem Administrator fragt es nicht. Danach wird das geladene Installationsprogramm gelöscht.

Schlägt das Installationsprogramm fehl, startet wieder das Manta, das noch installiert ist. Ein Update für ein anderes System wird nie installiert.

Das geht nur mit einem Manta, das mit dem Installationsprogramm installiert wurde. Ein kopierter Programmordner oder ein selbst gebautes Manta aktualisiert sich nicht: Lade dann das Installationsprogramm von der Website.

## Was Manta vom System nutzt {#system-windows}

| Teil von Windows oder Programm | Wofür |
|---|---|
| Windows PowerShell (Teil von Windows) | Terminal, Schnellaktionen, die Suche **Dieser Computer**, Updates installieren |
| Windows-Suche (der Indexdienst) | Suche **Dieser Computer** |
| Anmeldeinformationsverwaltung | Passwörter speichern |
| Benutzerkontensteuerung | **Als Administrator öffnen** |
| Papierkorb | **In den Papierkorb legen**, **Zurücklegen**, **Papierkorb entleeren …** |
| die Shell von Windows (wie im Explorer) | Vorschaubilder, Dateisymbole, **Öffnen mit**, Ziehen in andere Programme |
| `docker`, `kubectl` | Container und Pods in der Seitenleiste |
