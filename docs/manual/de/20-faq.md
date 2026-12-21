# Häufige Fragen {#faq}

Kurze Antworten auf Fragen, die oft gestellt werden. Ausführliches findest du in den verlinkten Kapiteln.

## Allgemein

### Ersetzt Manta den Finder? {#finder-ersetzen}

Nicht ganz. Du kannst Manta als Standard-Dateimanager festlegen; dann öffnen sich „Im Finder anzeigen“ und (bis macOS 15) Ordner aus anderen Apps in Manta. Schreibtisch, Finder-Symbol im Dock und Doppelklicks in Finder-Fenstern bleiben aber immer beim Finder – das erlaubt macOS keiner App. Siehe [Standard-Dateimanager](01-erste-schritte.md#standard-dateimanager).

Unter Linux und Windows läuft Manta neben dem Dateimanager des Systems; die Einstellung **Standard-Dateimanager** gibt es nur auf dem Mac.

### Kostet Manta etwas oder sammelt es Daten? {#daten}

Manta sammelt keine Nutzungsdaten. Ins Netz geht es nur für deine eigenen Verbindungen und die Update-Suche, die nur deine IP-Adresse und die Manta-Version übermittelt. Siehe [Datenschutz](17-updates.md#datenschutz).

Manta ist kostenlos und Open Source unter der MIT-Lizenz: Du darfst es frei benutzen, ändern und weitergeben. Der Quellcode liegt auf [GitHub](https://github.com/web-workers-com/manta) – in der App unter **Hilfe** → **Quellcode auf GitHub …** –, Beiträge sind willkommen. Neuigkeiten, Hilfe und Kontakt findest du auf der Website [manta-filemanager.com](https://manta-filemanager.com/) – in der App unter **Hilfe** → **Manta-Website & Support …** und in den Einstellungen unter [Über Manta](16-einstellungen.md#ueber).

Manta baut auf Open-Source-Komponenten auf. Ihre Lizenzhinweise findest du unter **Hilfe** → **Lizenzen von Drittanbietern** oder [hier](../../third-party-licenses.md).

### Ich habe einen Fehler gefunden oder eine Idee – wo melde ich das? {#feedback}

Auf GitHub: **Hilfe** → **Fehler melden …** öffnet das Formular für Fehlerberichte, Manta- und macOS-Version sind schon eingetragen; **Hilfe** → **Idee vorschlagen …** öffnet das Formular für Ideen. Was in einen guten Fehlerbericht gehört und wo die Protokolldatei liegt, steht unter [Fehler melden](19-fehlerbehebung.md#fehler-melden). Sicherheitslücken meldest du vertraulich, nie in einem öffentlichen Issue – siehe [Sicherheitsrichtlinie](https://github.com/web-workers-com/manta/blob/main/SECURITY.md).

### Gibt es Manta auf Deutsch? {#sprache}

Ja. **Einstellungen** → **Allgemein** → **Sprache**: **System** (Standard, folgt den bevorzugten Sprachen in macOS) oder eine der sieben Sprachen der App: **Deutsch**, **English**, **简体中文**, **Español**, **Français**, **Italiano**, **Русский**. Der Wechsel wirkt sofort. Auch das Handbuch (**⌘?**) erscheint in der Sprache der App; gibt es es in einer Sprache nicht, zeigt Manta die englische Fassung.

### Wie viele Bereiche kann ich öffnen? {#bereiche}

So viele, wie in dein Fenster passen – jeder braucht etwa 280 Punkte Breite. Mindestens einer bleibt immer offen. Siehe [Bereiche & Tabs](02-bereiche-tabs.md).

### Auf welchen Systemen läuft Manta? {#systeme}

Auf macOS 11 oder neuer (Macs mit Apple-Chip), auf Linux (x86_64, glibc 2.36 oder neuer; gebaut und geprüft für Linux Mint 22 und Ubuntu 24.04 mit X11) und auf Windows 10 oder neuer (x64). Für den Mac gibt es ein Disk-Image, für Linux ein AppImage, für Windows ein Installationsprogramm für dein Benutzerkonto. Jedes System hat seinen eigenen Download und seine eigenen Updates. Siehe [Erste Schritte](01-erste-schritte.md), [Manta unter Linux](21-linux.md) und [Manta unter Windows](22-windows.md).

### Das Handbuch zeigt Mac-Kürzel – was drücke ich unter Linux und Windows? {#tasten-systeme}

⌘ ist dort Strg, ⌥ ist Alt, ⇧ ist die Umschalttaste: Aus **⇧⌘P** wird **Strg+Umschalt+P**. Manta selbst zeigt unter Linux und Windows Tastennamen und neutrale Begriffe; **Einstellungen** → **Symbolstil** stellt auf die Symbole des Mac um. Siehe [Manta unter Linux](21-linux.md#tasten-linux) und [Manta unter Windows](22-windows.md#tasten-windows).

## Dateien

### Wo ist der Papierkorb? Kann ich Gelöschtes wiederherstellen? {#papierkorb}

Ja, für Objekte auf deinem Mac: **⌘⌫** legt sie wie im Finder in den Papierkorb von macOS. Direkt danach legt **⌘Z** (**Widerrufen**) sie wieder zurück; später geht es mit **Zurücklegen** im Finder. **⌥⌘⌫** (**Sofort löschen …**) löscht nach Rückfrage endgültig. Server, S3 und Container haben keinen Papierkorb: Dort ist Löschen immer endgültig, und Manta fragt vorher nach. Siehe [Löschen](05-dateien.md#loeschen).

Unter Linux nutzt Manta den Papierkorb des Desktops, unter Windows den Papierkorb von Windows. Dort gibt es **Zurücklegen** in Manta selbst: Es bringt ein Objekt aus dem Papierkorb an seinen alten Platz. Siehe [Manta unter Linux](21-linux.md#anders) und [Manta unter Windows](22-windows.md#anders-windows).

### Wird beim Ziehen kopiert oder bewegt? {#ziehen}

Manta fragt nach und hat **Kopieren** vorausgewählt – auch auf demselben Volume, wo der Finder bewegen würde. So verschwindet nichts versehentlich aus seinem Ordner. Halte beim Loslassen **⌘** gedrückt, um **Bewegen** vorzuwählen; **⌥** wählt **Kopieren**. Der Hinweis am Mauszeiger sagt dir vorher, was vorausgewählt ist. In den [Einstellungen](16-einstellungen.md#kopieren-bewegen) kannst du stattdessen „Immer kopieren“ oder „Immer bewegen“ (ohne Dialog) einstellen. Ziehen auf den Papierkorb legt immer in den Papierkorb. Siehe [Drag & Drop](05-dateien.md#drag-drop).

### Ich habe eine Datei vom Server geöffnet und geändert – wo ist die Änderung? {#server-datei}

In einer temporären Kopie auf deinem Mac. Manta lädt geänderte Dateien nicht automatisch hoch. Kopiere die Datei in einen lokalen Ordner, bearbeite sie dort und kopiere sie mit **F5** zurück. Siehe [Navigation](04-navigation.md#oeffnen).

### Warum sehe ich meine `.env`- oder `.git`-Dateien nicht? {#unsichtbar}

Dateien mit einem Punkt am Anfang sind unsichtbar. Drücke **⇧⌘.**. Siehe [Unsichtbare Dateien](04-navigation.md#unsichtbare-dateien).

### Warum ändert sich ein Ordner nicht, wenn eine andere App Dateien hineinlegt? {#aktualisieren}

Drücke **⌘R**. Manta liest Ordner nach eigenen Aktionen neu ein, aber nicht, wenn andere Apps etwas ändern.

### Kann ich in ZIP-Archiven Dateien ändern? {#archiv-aendern}

Nein, Archive sind schreibgeschützt. Entpacke sie, ändere die Dateien und komprimiere sie neu (**⌥⌘C**). Siehe [Archive](10-archive.md).

### Was passiert mit einer Kopie, wenn das WLAN weg ist oder ich Manta beende? {#unterbrochen}

Nichts geht verloren. Bei einem Netzwerkabbruch wartet die Übertragung und läuft an derselben Stelle weiter, sobald die Verbindung zurück ist. Beendest du Manta (oder stürzt es ab), fragt es beim nächsten Start „Unterbrochene Übertragungen fortsetzen?“. Siehe [Übertragungen pausieren und fortsetzen](05-dateien.md#pausieren).

### Was sind die Dateien `.NAME.manta-part`? {#manta-part}

Unsichtbare Teildateien, in die Manta beim Kopieren schreibt. Erst die fertige Datei bekommt ihren richtigen Namen. Siehe [Teildateien](05-dateien.md#teildateien).

## Verbindungen und Cloud

### Werden meine Server-Passwörter sicher gespeichert? {#passwoerter}

Ja. Mit **Passwort merken** speichert Manta Passwörter, Passphrasen und geheime S3-Schlüssel im macOS-Schlüsselbund, nicht in einer Datei. Ältere, unverschlüsselt gespeicherte Passwörter verschiebt Manta beim Start dorthin. Ohne **Passwort merken** fragt Manta bei jeder Verbindung. Ganz ohne gespeichertes Passwort kommt SFTP mit dem ssh-agent aus. Siehe [Verbindungen](08-verbindungen.md#favoriten).

Unter Linux ist das der Passwortspeicher des Desktops (Secret Service), unter Windows die Anmeldeinformationsverwaltung.

### Kann ich mich direkt bei Google Drive anmelden? {#google}

Nein. Installiere **Google Drive für den Desktop** und melde dich dort an; Manta zeigt dann den Google-Drive-Ordner. Siehe [Cloud-Speicher](09-cloud.md#google-drive).

Unter Linux zeigt Manta ein Google Drive, das der Desktop über seine Online-Konten eingebunden hat; siehe [Manta unter Linux](21-linux.md#anders).

### Unterstützt Manta WebDAV, SMB oder Dropbox ohne App? {#protokolle}

Ja. Direkt verbinden kann Manta mit SFTP, FTP, FTPS, [WebDAV](08-verbindungen.md#webdav), [SMB](08-verbindungen.md#smb), S3 und Containern – mit **⌘K** (**Mit Server verbinden …**). Im Finder eingebundene Freigaben erscheinen außerdem unter **Geräte**. Dropbox, OneDrive & Co. zeigt Manta über die Apps der Anbieter.

Unter Windows verbindet Manta SMB-Freigaben noch nicht selbst: Ein im Explorer verbundenes Netzlaufwerk steht unter **Geräte**.

### Warum steht ein Warnschild am FTP-Chip? {#ftp-warnung}

Dein Netzwerk blockiert verschlüsselte FTP-Datenverbindungen. Manta überträgt Dateien deshalb unverschlüsselt, die Anmeldung bleibt verschlüsselt. Siehe [Datenkanal](08-verbindungen.md#datenkanal).

### Kann Manta Container starten oder stoppen? {#container}

Nein. Manta zeigt und ändert nur Dateien in Containern. Container startest und stoppst du mit Docker Desktop oder im Terminal.

## Erweiterungen

### Kann ich eigene Befehle hinzufügen, ohne ein Plugin zu schreiben? {#eigene-befehle}

Ja, mit **Schnellaktionen**: Ein Eintrag in `actions.json` mit einem Shell-Befehl genügt. Siehe [Schnellaktionen](14-plugins.md#actions-json).

### Sind Plugins sicher? {#plugins-sicher}

Eingebaute Plugins sind Teil von Manta. Externe Plugins laufen in einer macOS-Sandbox und können nur, was ihre Berechtigungen erlauben – installiere trotzdem nur, was du vertraust. Siehe [Eigene Plugins](15-eigene-plugins.md#sicherheit).

Unter Linux ist die Sandbox bubblewrap. Unter Windows kann die Sandbox einem Plugin weder das Lesen deiner Dateien noch das Netzwerk verwehren; siehe [Manta unter Windows](22-windows.md#sandbox-windows).
