# Linux-Port: Stand und Protokoll

Arbeitsprotokoll des Linux-Ports von Manta (Branch `linux-port`).
Zielsystem: Linux Mint 22.3, X11, x86-64. Das Programm heißt
weiter Manta.

## Arbeitsweise

- Gebaut und getestet wird nur im Container: `packaging/linux/Dockerfile`,
  Aufruf `scripts/linux-docker.sh <Befehl>`.
- Starttest mit Bildschirmfoto: `scripts/linux-smoke.sh [name] [ordner]`
  (Xvfb, Software-Rendering, Foto nach `target/smoke/`).
- Vor jedem Commit: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, jeweils über `scripts/linux-docker.sh`.
- Linux-Code steht hinter `cfg`; die macOS-Zweige bleiben inhaltlich
  unverändert. **Der macOS-Bau lässt sich hier nicht prüfen** (kein Mac, kein
  Cross-Bau gegen die Apple-SDKs). Jede Änderung an gemeinsamem Code ist
  deshalb nur auf Linux gebaut und getestet.

## Abhakliste

Zustände: `[ ]` offen, `[~]` in Arbeit, `[x]` erledigt und geprüft,
`[n]` nicht prüfbar (mit Grund).

- [x] 1. Grundlage: Änderungen committen, dieses Protokoll, Starttest-Skript
- [x] 2. Schrift: fehlende Kleinbuchstaben (geprüft: `target/smoke/schrift.png`)
- [x] 3. Symbolstil „Standard“ / „Apple“ (geprüft: `target/smoke/stil-*.png`)
- [x] 4. Kern: lokale Ordner, Ansichten, Bereiche und Tabs, Warteschlange,
      Archive, Suche, Terminal; SFTP, FTP/FTPS, S3, SMB, WebDAV gegen
      Testserver; Docker und Kubernetes
  - [x] 4a. Terminal startet auf Linux (bash/zsh/sh), Ordner und Dateien als
        Argumente (`manta ~/Downloads`, `file://`-Adressen)
  - [x] 4b. SFTP, FTP, FTPS, S3 und WebDAV gegen echte Testserver im Container
  - [x] 4c. SMB über GVfs (`gio mount`), Test gegen Samba
  - [x] 4d. Docker gegen echte Container; [n] Kubernetes gegen einen echten
        Cluster (siehe „Nicht prüfbar“)
  - [x] 4e. Suche ohne Spotlight
  - [x] 4f. Durchgang durch die Oberfläche: Ansichten, Bereiche, Tabs,
        Kopieren/Verschieben, Archive (Bildschirmfotos `tour-*.png`,
        `tour2-*.png`)
- [x] 5. Linux-Ersatz für macOS-Funktionen: Papierkorb, Vorschaubilder und
      Schnellansicht, Passwortspeicher, Laufwerke, „Öffnen mit“, Drag & Drop,
      Plugin-Sandbox, Absturzberichte, Live-Aktualisierung; Finder-Tags und
      iCloud ausblenden
  - [x] 5a. Papierkorb nach freedesktop-Spezifikation mit „Zurücklegen“
  - [x] 5b. Passwortspeicher über den Secret Service
  - [x] 5c. Live-Aktualisierung (Watcher), Absturzberichte
  - [x] 5d. Laufwerksliste; [n] Auswerfen (siehe „Nicht prüfbar“)
  - [x] 5e. „Öffnen mit“ über die Desktop-Einträge, Standardprogramm
  - [x] 5f. Vorschaubilder für PDF und Video, Schnellansicht
  - [x] 5g. Plugin-Sandbox (bubblewrap)
  - [x] 5h. Drag & Drop nach außen (X11, lokale Dateien)
  - [x] 5i. macOS-Funktionen ausblenden (Tags, iCloud, Finder-Ersatz, Dock),
        Textdurchsicht (`/Volumes`, „Docker Desktop“, „brew install“, `sips`),
        Systemauslastung aus `/proc`, Schnellaktionen für Linux
- [x] 6. Cloud-Laufwerke: Google Drive (eigene Verbindung), Sync-Ordner von
      Dropbox, OneDrive, Nextcloud; [n] Box und echte Konten (siehe „Nicht
      prüfbar“)
- [x] 7. Updater für Linux (AppImage, Signaturprüfung, eigener Feed)
- [x] 8. (entfällt hier: ein privates Plugin, das nicht zu Manta gehört)
- [x] 9. Paket: AppImage nach `dist/`, Starttest in frischem Ubuntu 24.04 (geprüft:
  `target/smoke/appimage-*.png`)
- [x] 10. Abschluss: README, Handbuch (Kapitel 21 in allen sieben Sprachen), Gesamttest,
  Abschlussbericht (unten)

## Entscheidungen

| Nr. | Entscheidung | Begründung |
|---|---|---|
| E1 | Bauumgebung ist `rust:1-bookworm` (glibc 2.36). | Älter als das Zielsystem (Mint 22.3, glibc 2.39), damit das Programm auch dort und auf Ubuntu 24.04 läuft. |
| E2 | `is_read_only` nutzt außerhalb von macOS `statvfs`/`ST_RDONLY`, `rename_swap` auf Linux `renameat2(RENAME_EXCHANGE)`. | Gleiche Bedeutung wie `statfs`/`MNT_RDONLY` und `renamex_np(RENAME_SWAP)`; der macOS-Zweig bleibt wörtlich erhalten. |
| E3 | `info::set_flag` meldet außerhalb von macOS `Unsupported`. | BSD-Dateiflags (`lchflags`) gibt es auf Linux nicht; `flags()` liefert dort schon 0. |
| E4 | Der Starttest läuft mit eigenem `HOME` unter `/tmp` im Container. | Kein Test hinterlässt Einstellungen; jeder Lauf beginnt wie eine Erstinstallation. |
| E5 | Der Container-Benutzer bekommt einen `/etc/passwd`-Eintrag (`manta`), der Container läuft mit `--init`, `XDG_RUNTIME_DIR` ist gesetzt. | `ssh -G`, bash und die Terminal-Tests brauchen Name und Home zur Kennung; ohne init bleiben beendete Kindprozesse als Zombies stehen und Tests zählen sie als laufend. |
| E6 | Module mit reinem macOS-Code (`native_drag`, `app_menu`, `crash`, `finder_ux_tests`, `info`, `default_viewer`, `trash`, `tags`, `secrets`, `feedback`) erlauben auf Linux ungenutzten Code per `cfg_attr(not(macos), allow(dead_code, …))`. | Sonst scheitert `clippy -D warnings` an rund 60 Stellen, die erst Paket 5 mit Linux-Gegenstücken füllt. Die Erlaubnis wird dort je Modul wieder entfernt, sobald der Code genutzt oder ersetzt ist. |
| E7 | Tests, die macOS-Werkzeuge voraussetzen, sind auf macOS beschränkt statt gelöscht: `crates/updater/tests/integration.rs` (codesign, App-Bundle), einzelne Prüfungen mit `chflags`, `sw_vers` und „sh startet bash“. | Sie prüfen Verhalten, das es auf Linux nicht gibt. Der Linux-Updater bekommt in Paket 7 eigene Tests. |
| E8 | Textschrift auf Linux: die Sans-Serif- und Monospace-Schrift des Desktops (fontconfig, über `fontique`), in drei Stärken; ohne Systemschrift die in egui eingebaute. | Folgt dem eingestellten Desktop-Design, kostet keine zusätzliche Schriftdatei im Paket und nutzt eine Bibliothek, die über egui ohnehin schon mitgebaut wird. |
| E9 | Der Symbolstil setzt an der Textausgabe an (`crates/plugin/src/symbol_style.rs`): Alle Texte bleiben in Mac-Schreibweise im Katalog, „Standard“ schreibt sie beim Nachschlagen um. | Die Tastensymbole stehen an 773 Stellen, die Mac-Begriffe in rund 80 Texten mal 7 Sprachen. Eine Umschreibung an einer Stelle hält den Katalog und damit die macOS-Fassung unverändert und erfasst auch die eingebauten Plugins. |
| E10 | Mac-Begriffe werden je Sprache über eine Phrasentabelle ersetzt (Finder → Dateimanager, „dieser Mac“ → „dieser Computer“, Schlüsselbund → Passwortspeicher, Quick Look → Schnellansicht, „Macintosh HD“ → Dateisystem, macOS → System). | Eigene Katalogfassungen für jeden Text wären rund 500 neue Übersetzungen gewesen. Die Tabelle trägt Artikel und Präposition mit, damit die Grammatik stimmt. Grenzen: seltene Formulierungen können holprig werden; Texte reiner macOS-Funktionen (Dock, Festplattenvollzugriff) bleiben, bis Paket 5 sie auf Linux ausblendet. |
| E11 | „Zu Favoriten hinzufügen“ liegt außerhalb von macOS auf Strg+Alt+B statt ⌃⌘T. | ⌃ und ⌘ sind auf Linux dieselbe Taste (Strg): ⌃⌘T wäre Strg+T und hätte „Neuer Tab“ verdeckt. Strg+Umschalt+T ist das alte Kürzel für „Neuer Tab“, Strg+Umschalt+B gehört dem Git-Panel, Strg+Alt+T öffnet auf Mint das Terminal. |
| E12 | Tests laufen mit dem Apple-Stil (`MANTA_SYMBOL_STYLE=apple` in `.cargo/config.toml`), der Standard-Stil wird in eigenen Tests geprüft. | Hunderte bestehende Tests vergleichen mit den Katalogtexten in Mac-Schreibweise; so bleiben sie auf beiden Systemen dieselben. Die Variable gilt nur für das, was cargo startet, nicht für das gebaute Programm. |
| E13 | Im Standard-Stil zeigt die Befehlspalette eine Lupe statt des ⌘-Zeichens. | Das einzige Apple-eigene Symbol unter den Icons; alle anderen (Phosphor) sind neutral. |
| E14 | Ohne `$SHELL` nimmt das Terminal außerhalb von macOS die erste vorhandene von bash, zsh, sh (macOS weiter `/bin/zsh`). | `/bin/zsh` ist nur auf dem Mac sicher da; Mint bringt bash mit. |
| E15 | Auf Linux nimmt Manta Ordner und Dateien als Argumente: Ordner werden geöffnet, Dateien in ihrem Ordner gezeigt. | Ersatz für die Apple Events des Mac; Voraussetzung für den Desktop-Eintrag (`Exec=manta %U`) und „Im Dateimanager zeigen“ anderer Programme. |
| E16 | S3-Testserver ist RustFS hinter einem `minio`-Skript (`packaging/linux/minio-shim.sh`). | MinIO wird nicht mehr öffentlich ausgeliefert (Download 410, Images entfernt). Die Tests suchen ein Programm namens `minio`; so bleiben sie unverändert. |
| E17 | Der Test `bash_echo_and_cd_keep_order` wartet 0,4 s, bevor er das laufende `read` beendet. | Kein Linux-Fehler in Manta: bash 5 verwirft ein Return, das eintrifft, während es das Terminal noch von der Zeilenbearbeitung auf das Programm umstellt. Von Hand tippt niemand so schnell. Der Test ist wieder eingeschaltet. |
| E18 | SMB auf Linux läuft über GVfs: `gio mount` bindet die Freigabe ein, Manta arbeitet im FUSE-Ordner `$XDG_RUNTIME_DIR/gvfs` (`crates/vfs/src/smb/linux.rs`). | Dasselbe Muster wie auf dem Mac (dort NetFS und `/Volumes`), dieselbe Schnittstelle `Mounter`, und der Weg, den Nemo auf Mint geht: von dort eingebundene Freigaben werden mitbenutzt. Kein Root, keine neue Bibliothek. Braucht `gio`, `gvfs-backends`, `gvfs-fuse` (auf einem Mint-Desktop vorhanden); fehlen sie, sagt die Fehlermeldung, welche Pakete. Eine reine Rust-SMB-Bibliothek wäre unabhängig vom Desktop, aber deutlich mehr eigener Code auf einer jungen Bibliothek. |
| E19 | Das Passwort geht über die Standardeingabe an `gio`, nie über die Kommandozeile; `gio` läuft mit `LC_ALL=C`. | In `ps` darf kein Passwort stehen. Englische Meldungen, weil Manta daran Fehlerarten erkennt (falsches Passwort, fehlende Freigabe, Server nicht erreichbar). |
| E20 | FUSE und der Docker-Socket werden dem Build-Container nur auf Wunsch durchgereicht (`LINUX_FUSE=1`, `LINUX_DOCKER_SOCKET=1`); `scripts/linux-check.sh` setzt beides für den vollen Prüflauf. | FUSE verlangt im Container `CAP_SYS_ADMIN`, der Socket gibt Zugriff auf den Docker-Dienst des Rechners: beides nur für die Tests, die es brauchen. Die Docker-Tests starten und löschen eigene Container auf dem Rechner. |
| E21 | Kein Kubernetes-Cluster für die Tests. | Ein Cluster (kind) hieße ein rund 1 GB großes Image und einen dauerhaft laufenden Knoten auf dem Rechner. Die Kubernetes-Anbindung nutzt denselben Code wie Docker (`ContainerFs` über das Kommandozeilenprogramm); der ist gegen echte Container geprüft, die `kubectl`-Seite mit nachgestelltem Programm. |
| E22 | Die Suche „Dieser Mac“ (im Standard-Stil „Dieser Computer“) fragt auf Linux die `locate`-Datenbank (plocate oder mlocate); ohne sie durchsucht sie den Home-Ordner. Nur Namen, keine Inhalte. | Spotlight gibt es nicht, und Cinnamon bringt keinen Inhaltsindex mit. `locate` kennt alle Dateinamen des Rechners und antwortet sofort; seine Datenbank ist höchstens einen Tag alt, verschwundene Treffer fallen beim Nachsehen heraus. Die Treffer werden wie im Ordner noch einmal nach Namen geprüft, damit die Suche überall gleich findet. |
| E23 | Der Papierkorb folgt der freedesktop-Spezifikation 1.0 (`crates/app/src/trash_xdg.rs`): `~/.local/share/Trash` mit `files/` und `info/*.trashinfo`, auf anderen Laufwerken `<Laufwerk>/.Trash/<uid>` oder `.Trash-<uid>`. | Derselbe Papierkorb wie in Nemo, Nautilus, Dolphin: Was Manta löscht, lässt sich dort wiederherstellen und umgekehrt. Über Laufwerksgrenzen wird nie kopiert. |
| E24 | Neu auf Linux: der Befehl „Zurücklegen“ im Papierkorb (Kontextmenü, Palette). Er ersetzt nichts: Ist der alte Platz belegt, bleibt das Objekt im Papierkorb und Manta sagt warum. | Die Info-Datei nennt den Ursprungspfad; auf dem Mac hält der Finder ihn unter Verschluss, deshalb gibt es den Befehl dort nur ausgegraut. Der Menüeintrag steht auch im macOS-Menü, weil ein Test dort jeden Befehl verlangt. |
| E25 | Plugins und das Terminal-Echo nutzen auf Linux `gio trash` (Duplikate, Bildwerkzeuge; das Echo zeigt `gio trash 'x'` statt `mv 'x' ~/.Trash/`). | Die Plugins haben keinen Zugriff auf den Papierkorb der App; `gio trash` schreibt denselben freedesktop-Papierkorb. |
| E26 | Die Seitenleiste zeigt nur den Papierkorb des Home-Laufwerks; „Papierkorb entleeren“ leert nur ihn. | So verhält sich die Mac-Fassung ohne Finder-Hilfe auch. Die Papierkörbe anderer Laufwerke leert der Dateimanager des Desktops. |
| E27 | Der Passwortspeicher auf Linux ist der Secret Service (GNOME Keyring, KWallet, KeePassXC), direkt über D-Bus mit `zbus` angesprochen (`crates/vfs/src/secret_service.rs`). Server-Passwörter und die Google-Drive-Anmeldung liegen dort unter denselben Dienst- und Kontonamen wie im macOS-Schlüsselbund. | Der Standard der Linux-Desktops, mit dem Anmeldepasswort verschlüsselt. `zbus` wird über die Dateidialoge ohnehin mitgebaut, also keine neue Bibliothek. Die Attribute `service` und `account` passen zu `secret-tool`. |
| E28 | Läuft kein Secret Service, speichert Manta Passwörter nirgends: Lesen findet nichts (Manta fragt nach), Speichern meldet den Grund. | Der „saubere Rückfall“: keine Klartextdatei, keine eigene Verschlüsselung mit einem Schlüssel, der daneben läge. |
| E29 | Die Sitzung zum Secret Service nutzt das Verfahren `plain`. | Das Geheimnis läuft unverschlüsselt über den Sitzungsbus des Benutzers, wie bei `secret-tool`; der Bus ist lokal und nur für den Benutzer. Das verschlüsselte Verfahren hätte eine Krypto-Bibliothek für einen Schlüsseltausch gebraucht, der gegen andere Prozesse desselben Benutzers nichts schützt. |
| E30 | Absturzberichte und Rückmeldungen nennen auf Linux die Distribution aus `/etc/os-release` und die Architektur beim eigenen Namen; die Zeile heißt dort „System:“ statt „macOS:“. | „linux“ und „Intel (x86_64)“ sagen auf einem AMD-Rechner mit Mint nichts Richtiges. |
| E31 | Laufwerke kommen auf Linux aus `/proc/self/mountinfo`. Gezeigt werden Netzwerkfreigaben, alles unter `/media`, `/run/media` und `/mnt`, und weitere Partitionen echter Platten außerhalb der Systemordner (etwa `/data`), nicht aber `/` selbst (das ist „Dateisystem“), `/boot`, Snaps und Pseudo-Dateisysteme. | Es gibt kein `/Volumes`. Die Auswahl entspricht dem, was Nemo unter „Geräte“ zeigt, plus fest eingehängte Datenpartitionen. |
| E32 | Auswerfbar ist, was unter `/media` oder `/run/media` hängt oder auf einem Gerät liegt, das der Kernel als wechselbar meldet. Ausgeworfen wird über `udisksctl unmount` (danach `power-off` bei Wechselmedien), sonst `gio mount -u`, zuletzt `umount`. | UDisks ist der Weg des Desktops und braucht kein Root; die Reihenfolge deckt auch Systeme ohne UDisks ab. |
| E33 | „Öffnen mit“ fragt die Programme über `gio` ab (`gio info` für den Dateityp, `gio mime` für Standard- und weitere Programme) und zeigt die Namen aus den Desktop-Einträgen in der Sprache der Oberfläche. Gestartet wird mit `gio launch <Eintrag> <Dateien>`, „Andere …“ wählt einen Desktop-Eintrag aus `/usr/share/applications`. | Dieselbe Quelle wie der Dateimanager des Desktops (MIME-Datenbank, `mimeapps.list`), ohne die Regeln nachzubauen. `gio launch` wertet die `Exec`-Zeile samt Platzhaltern aus. |
| E34 | Die übrigen `open`-Aufrufe der App werden auf Linux übersetzt (`desktop_command`): Datei, Ordner oder Adresse gehen an `xdg-open`; Mac-Programme nach Bundle-Kennung haben keine Entsprechung. | Die Aufrufer sprechen die Sprache von `/usr/bin/open`; eine Übersetzungsstelle lässt sie und damit den macOS-Zweig unverändert. |
| E35 | Vorschaubilder für PDF, Video und Dokumente macht auf Linux der Thumbnailer, den der Desktop für den Dateityp registriert hat (`*.thumbnailer` in den XDG-Datenordnern); ohne Eintrag springen `pdftoppm` und `ffmpegthumbnailer` ein (`crates/app/src/desktop_thumbs.rs`). Der Dateityp kommt aus den Namensmustern der MIME-Datenbank. | Dieselben Programme wie in Nemo, also dieselben Formate wie auf dem Desktop, ohne eigene PDF- oder Videobibliothek. Bilder dekodiert Manta weiter selbst. |
| E36 | Manta nutzt nur seinen eigenen Vorschaubild-Zwischenspeicher, nicht den gemeinsamen unter `~/.cache/thumbnails`. | Der gemeinsame Speicher verlangt MD5 über die Datei-Adresse und Prüfung der PNG-Metadaten; der eigene ist schon da und kennt Mantas Größen. Preis: Ein Bild, das Nemo schon hat, wird einmal neu erzeugt. |
| E37 | Die Schnellansicht (Leertaste) ist auf Linux Mantas eingebaute Vorschau; für PDF, Video und Dokumente zeigt sie das große Bild des Thumbnailers (erste Seite, Standbild). | Quick Look gibt es nicht. Blättern im PDF und Abspielen leistet das nicht; dafür öffnet Eingabe das Standardprogramm. |
| E38 | Icons für Programme und Dateitypen „wie im Finder“ gibt es auf Linux nicht; es bleiben Mantas eigene Symbole. | Das war ein Dienst von Quick Look. Die Einstellung dazu wird in 5i ausgeblendet. |
| E39 | Die Plugin-Sandbox auf Linux ist bubblewrap (`bwrap`, das Werkzeug unter Flatpak; `sandbox::bwrap` in `crates/plugin/src/sandbox.rs`). Ohne Rechte sieht ein Plugin nur die Systemprogramme und -bibliotheken (lesend), seinen Ordner (lesend), seinen Datenordner (schreibend), ein eigenes `/tmp` und ein leeres Netzwerk. `read_files` zeigt das ganze Dateisystem lesend, `write_files` schreibend, `network` das Netzwerk des Rechners. | Unprivilegiert, auf Mint vorhanden, und dieselbe Zusage wie auf dem Mac: Die erklärten Rechte werden vom Kernel durchgesetzt, nicht von Manta erbeten. |
| E40 | Unterschied zu macOS: `run_programs` lässt sich mit bubblewrap nicht durchsetzen. Ein Plugin ohne dieses Recht kann die Systemprogramme starten, die es sieht; sie laufen in derselben Sandbox. | bubblewrap regelt Sichtbarkeit, nicht Ausführbarkeit einzelner Pfade. Der Schaden bleibt begrenzt: kein Home, kein Netz. Die zwei Prüfungen dazu in den Tests gelten nur auf macOS. |
| E41 | Funktioniert bubblewrap nicht (nicht installiert, Namensräume gesperrt), laufen Plugins ohne Sandbox, und die Einstellungen sagen das, mit Grund. | So verhält sich die Mac-Fassung ohne `sandbox-exec` auch; die Probe startet einmal je Programmlauf ein Nichts in der engsten Sandbox. |
| E42 | Ziehen nach außen läuft auf X11 als XDND-Quelle (Version 5) in `crates/app/src/native_drag/x11.rs`, auf eigener Verbindung zum X-Server und eigenem Thread. Die Zeigerposition kommt aus `QueryPointer`, nicht aus Ereignissen. | winit kann keine Ziehquelle sein. Die gedrückte Maustaste hält die Zeigerereignisse bei Mantas Fenster; Abfragen im 12-ms-Takt brauchen weder einen Zeigergriff noch einen Eingriff in winit. |
| E43 | Nach außen gezogen werden nur lokale Dateien und Ordner. | XDND kennt keine Dateizusagen wie AppKit: Ein Objekt auf einem Server müsste geladen sein, bevor feststeht, wo es landet. Innerhalb von Manta geht das Ziehen von Servern weiter wie bisher. |
| E44 | Angeboten wird Kopieren, mit gehaltener Umschalttaste Verschieben. Manta löscht wegen eines Drops nie etwas; nach „Verschieben“ liest es nur den Quellordner neu. | Die Konvention der Linux-Dateimanager; das Nichtlöschen ist dieselbe Zusage wie auf dem Mac. |
| E45 | Unter Wayland bleibt das Ziehen im Fenster. | XDND gilt für X11-Fenster. Zielsystem ist Mint mit X11; Wayland bräuchte eine eigene Quelle über winit, die es dort nicht gibt. |
| E46 | Auf Linux ausgeblendet, weil es dort nichts dahinter gibt: Finder-Tags (Menü, Punkte, Seitenleiste, Info-Fenster), „Gesperrt“/„Unsichtbar“ und der Spotlight-Kommentar im Info-Fenster, der Abschnitt „Standard-Dateimanager“ (Finder-Ersatz), „Im Finder öffnen“ am Papierkorb. iCloud, „Datei-Icons von macOS“ und die Wahl „Leertaste öffnet Quick Look“ waren schon an macOS gebunden. | Tote Knöpfe wären schlechter als fehlende. Standard-Dateimanager wird Manta auf Linux über seinen Desktop-Eintrag (Paket 9). |
| E47 | „Fehler melden“, „Idee vorschlagen“ und „Auf GitHub melden“ im Absturzhinweis gibt es nur auf macOS. | Die Formulare gehören zum Projekt des Manta-Autors. Fehler dieses Linux-Ports sollen dort nicht landen; er hat ihn weder gebaut noch zugesagt. Der Absturzbericht bleibt lokal und lässt sich ansehen. |
| E48 | Das Plugin „Bildwerkzeuge“ fehlt auf Linux ganz. | Es ist um `sips` und `mdls` von macOS gebaut (Verkleinern, Umwandeln, Metadaten). Eine Fassung mit ImageMagick wäre ein eigenes Vorhaben; die Schnellaktionen decken Verkleinern und Umwandeln ab (E50). |
| E49 | Die Systemauslastung liest auf Linux `/proc/stat`, `/proc/meminfo` und `/proc/pressure/memory` (`crates/plugin-sysstats/src/linux.rs`); GPU-Last gibt es nicht. Ein Klick öffnet `gnome-system-monitor`. | Die Zähler gibt es auf jedem Linux; für GPU-Last gibt es keinen gemeinsamen. „Belegt“ ist `MemTotal − MemAvailable`, die Schätzung des Kernels. |
| E50 | Die mitgelieferten Schnellaktionen haben eine Linux-Fassung (`defaults.linux.jsonc`): ImageMagick statt `sips`, `zip`/`unzip` statt `ditto`, das Terminal des Desktops, `xdg-open`, `sha256sum`, Zwischenablage über `xclip`, `xsel` oder `wl-copy`. | Gleiche Aktionen, gleiche Kennungen und Titel (die Übersetzungen passen weiter), andere Werkzeuge. Fehlt eines, sagt die Aktion, welches. |
| E51 | Sätze, die beschreiben, wie macOS etwas tut, haben im Standard-Stil eine eigene Fassung in der Begriffstabelle (SMB-Hinweis: GVfs statt `/Volumes`; „Neue Tabs“ ohne Dock-Menü; „Docker“ statt „Docker Desktop“; „Systemüberwachung“ statt „Aktivitätsanzeige“; „Terminal“ statt „Terminal.app“). | Kein neuer Katalogschlüssel und damit keine Änderung für macOS. Ein Test prüft in allen sieben Sprachen, dass die Tabelle noch zum Katalogtext passt. |
| E52 | OneDrive, Dropbox und Box sind in Manta keine eigenen Anbindungen, sondern die Sync-Ordner der Programme dieser Anbieter (auf dem Mac unter `~/Library/CloudStorage`). Auf Linux findet Manta die Ordner über die Einstellungen der dort vorhandenen Clients: Dropbox (`~/.dropbox/info.json`), OneDrive (der quelloffene `onedrive`-Client, `~/.config/onedrive/config`), ein vom Desktop eingebundenes Google Drive (GVfs) und zusätzlich Nextcloud (`~/.config/Nextcloud/nextcloud.cfg`). | So ist die Funktion gebaut; eine eigene OneDrive-, Dropbox- oder Box-Schnittstelle wäre ein neues Backend je Anbieter und nicht Teil der Portierung. Nextcloud ist auf Linux der häufigste Fall. |
| E53 | Box erscheint auf Linux nicht. | Box hat keinen Linux-Client, also keinen Sync-Ordner. |
| E54 | Den Sync-Zustand je Datei („nur in der Cloud“, „wird geladen“) und „Jetzt laden“ / „Download entfernen“ gibt es auf Linux nicht. | Das sind Dienste des File Providers von macOS; die Linux-Clients haben keinen gemeinsamen Weg dafür. Die Ordner sind gewöhnliche lokale Ordner. |
| E55 | Auf Linux gibt es keinen eingebauten Update-Feed. Updates sind aus, bis `~/.config/Manta/update-feed.json` eine Adresse und den öffentlichen Schlüssel dazu nennt (`crates/updater/src/linux.rs`). | Der Feed des Manta-Autors enthält App-Bundles für den Mac, signiert mit seinem Schlüssel. Vorher fragte die Linux-Fassung ihn bei jedem Start ab. Feed und Schlüssel gehören zusammen: Wer den Feed betreibt, signiert ihn. |
| E56 | Der Linux-Feed trägt die Kennung `com.manta-filemanager.manta.linux`. | Sie geht in jede Signatur ein. Ein Eintrag aus dem Mac-Feed besteht die Prüfung damit auch dann nicht, wenn jemand denselben Schlüssel benutzt. |
| E57 | Ein Update ist eine AppImage-Datei. Nach Größe, SHA-256 und Ed25519-Signatur muss sie auch ihrem Dateikopf nach ein AppImage sein; dann wird die Datei, auf die `$APPIMAGE` zeigt, in ihrem Ordner ausgetauscht (erst beiseite, dann die neue an ihren Platz, bei Fehler zurück). Die alte geht in den Papierkorb (`gio trash`), sonst wird sie gelöscht. | Kein Entpacken, kein `codesign`: Die Signatur des Feeds ist die Prüfung. Der Tausch im selben Ordner ist ein Umbenennen und damit unteilbar. |
| E58 | Kein Administrator-Dialog auf Linux: Liegt das AppImage in einem Ordner ohne Schreibrecht, sagt Manta das und aktualisiert nicht. | Ein AppImage gehört in einen Ordner des Benutzers; `pkexec` für einen Dateitausch wäre mehr Angriffsfläche als Nutzen. |
| E59 | Der Hinweis „Google Drive verbinden …“ (Seitenleiste, Einstellungen) erscheint nur auf macOS. | Er rät, „Google Drive für den Desktop“ zu installieren; das gibt es für Linux nicht. Die Verbindung über Googles Schnittstelle (eigener OAuth-Client) bleibt in den Einstellungen. |
| E67 | Das AppImage wird ohne `appimagetool` gebaut: `mksquashfs` packt den Inhalt, davor steht das statische Startprogramm des AppImage-Projekts (`type2-runtime`), das das Bau-Image einmal herunterlädt (`scripts/linux-appimage.sh`). | `appimagetool` ist selbst ein AppImage und bräuchte FUSE im Bau-Container; es tut nichts anderes als diese zwei Schritte. Das Startprogramm kommt aus der Veröffentlichung „continuous“ des Projekts, eine feste Version bietet es nicht an; das Bauskript gibt deshalb dessen SHA-256 aus. |
| E68 | Im AppImage stecken nur Manta, der Desktop-Eintrag, das Icon (16 bis 512 Pixel) und die Lizenz. Keine Bibliotheken. | Manta ist bis auf glibc, libm, libgcc und zlib statisch gebunden; X11, xkbcommon und OpenGL lädt es zur Laufzeit vom System, wie jedes Desktop-Programm. Mitgelieferte Grafikbibliotheken passen oft nicht zum Treiber des Rechners. Gebaut wird gegen glibc 2.36 (Debian 12): läuft auf Mint 22, Ubuntu 24.04, Debian 12 und neuer, nicht auf Ubuntu 22.04 (glibc 2.35). |
| E69 | Der Desktop-Eintrag meldet Manta für `inode/directory` an (`Exec=manta %U`), trägt sich aber nirgends selbst ein. | Ein AppImage installiert nichts. Wer Manta im Menü oder als Dateimanager haben will, kopiert den Eintrag nach `~/.local/share/applications` (siehe „Am Desktop einrichten“) oder nutzt ein Werkzeug wie AppImageLauncher. |
| E70 | Das Handbuch bekommt ein eigenes Kapitel „Manta unter Linux“ (Nr. 21) in allen sieben Sprachen statt Einschüben in den 20 bestehenden Kapiteln. | Ein Test verlangt jedes Kapitel in jeder Sprache mit denselben Ankern; ein neues Kapitel lässt die Mac-Texte unberührt. Die übrigen Kapitel schreiben Kürzel weiter mit Mac-Symbolen; das Linux-Kapitel hat dafür eine Tabelle. |
| E71 | Der Linux-Abschnitt im README steht auf Englisch. | Das README gibt es nur auf Englisch; die deutsche Fassung ist das Handbuchkapitel und dieses Protokoll. |
| E72 | Ist eine Nerd-Schrift oder Powerline-Schrift installiert (Name enthält „Nerd“, „NF“ oder „Powerline“ und sie hat das Zeichen U+E0B0), steht sie in der Monospace-Kette zwischen der Monospace-Schrift des Desktops und Mantas Icon-Schrift. | Prompts wie powerlevel10k und starship zeichnen mit Zeichen aus dem privaten Unicode-Bereich. Die Monospace-Schrift des Desktops hat sie nicht, und Mantas Icon-Schrift (Phosphor) belegt dieselben Stellen mit anderen Bildern: Im Terminal standen Koffer und Kästchen statt der Pfeile. Ohne eine solche Schrift bleibt alles wie vorher. Nebenwirkung: Ein Phosphor-Icon in Monospace-Text würde dort jetzt das Zeichen der Nerd-Schrift zeigen; die Oberfläche setzt Icons in der Icon-Schrift oder in Fließtext, nicht in Monospace. |
| E73 | Das Terminal bekommt eigene Farben (Schrift, Hintergrund, Einfügemarke, 16 Farben, „Fett ist hell“, Farbe für fette Schrift) in den Einstellungen des Terminal-Plugins, gespeichert als `colors` in dessen `settings.json`. Die Einstellung gilt auf allen Systemen, die Vorgabe (aus) lässt alles wie bisher. Der Knopf „Aus GNOME Terminal übernehmen“ steht nur außerhalb von macOS (`gnome.rs` hinter `cfg`); er liest das Standardprofil über `gsettings`, ersatzweise `dconf`, und ändert dort nichts. | Prompts wie powerlevel10k nehmen die 16 Grundfarben, und die legt das Terminal fest; mit Mantas fester Palette sah ein gewohnter Prompt fremd aus. Farben von Hand sind auch auf dem Mac sinnvoll, deshalb kein `cfg` um die Einstellung selbst; ohne Häkchen ändert sich dort nichts am Bild. `gsettings` kennt die Vorgaben nicht gesetzter Schlüssel, `dconf` geht auch ohne installiertes Schema. Was ein Profil dem Desktop-Thema überlässt (`use-theme-colors`), bleibt in Manta unverändert, weil sich diese Farben nicht abfragen lassen. |

## Protokoll

### Paket 1: Grundlage

- Ausgangslage: `cargo check --workspace` scheiterte auf Linux an fünf
  Fehlern in zwei Dateien (`crates/updater/src/install.rs`,
  `crates/app/src/info.rs`), siehe E2 und E3. Danach bauen alle 18 Crates.
- Erster Start im Container: Fenster, Seitenleiste, zwei Bereiche und Symbole
  werden gezeichnet. Vom Text erscheinen nur Großbuchstaben und Ziffern
  (Paket 2). Im unteren Panel steht eine rote, nicht lesbare Meldung.

### Paket 2: Schrift

- Ursache: Die Textschrift war nur für macOS festgelegt (SF aus
  `/System/Library/Fonts`). Fehlt sie, stand die Icon-Schrift Phosphor an
  erster Stelle der Schriftkette. Phosphor enthält leere Zeichen für a–z
  (für seine Ligaturnamen); die verdeckten jeden Kleinbuchstaben der
  Ersatzschrift.
- Lösung (E8): `desktop_fonts()` in `crates/app/src/theme.rs`, nur außerhalb
  von macOS. Der macOS-Zweig ist unverändert.
- Geprüft: `target/smoke/schrift.png`, Text vollständig lesbar (im Container
  mit DejaVu Sans). Schriftstärken mit einer variablen Schrift wie auf Mint
  (Ubuntu, Noto) sind im Container nicht geprüft.

### Paket 3: Symbolstil

- Neue Einstellung „Symbolstil“ (Einstellungen › Allgemein › Erscheinungsbild)
  mit „Standard“ und „Apple“, dazu zwei Befehle in der Palette
  („Symbolstil: Standard“, „Symbolstil: Apple“). Voreinstellung: Standard
  außerhalb von macOS, Apple auf macOS. Gespeichert als `symbol_style` in
  `settings.json`.
- Standard: Tastennamen statt ⌘ ⇧ ⌥ ⌃ (de: Strg, Umschalt, Alt, Rücktaste,
  Eingabe …; alle sieben Sprachen), neutrale Begriffe (E10), Lupe statt ⌘
  an der Palette. Apple: alles wie auf dem Mac, auch auf Linux
  („Macintosh HD“, ⇧⌘P).
- Die Kürzel selbst sind in beiden Stilen gleich (auf Linux Strg). Einzige
  Abweichung zum Mac: Favoriten (E11).
- Plugin-Kürzel mit ⌃ und ⌘ zugleich fallen auf Linux auf Strg zusammen.
- Geprüft per Bildschirmfoto (deutsche Oberfläche): `stil-standard-de.png`,
  `stil-apple-de.png`, `stil-einstellungen.png`, `stil-palette.png`,
  `stil-umgeschaltet.png` (Umschalten über die Palette wirkt sofort und steht
  danach in `settings.json`). Tests: `symbol_style::tests` (Umschreibung in
  allen Sprachen), `symbol_style_is_chosen_in_settings_and_by_command`,
  `symbol_style_defaults_to_the_platform_and_is_kept`.
- Nicht geprüft: der Standard-Stil auf macOS (dort heißen die Tasten dann
  Cmd, Ctrl, Option), mangels Mac.
- Prüflauf: fmt und clippy sauber, `cargo test --workspace` 1464 grün, 0 rot,
  10 übersprungen.
- Für den Starttest gelernt: Ohne Fenstermanager braucht das Fenster erst
  den Fokus (`xdotool windowfocus`), sonst kommen Tasten nicht an.

### Paket 4a und 4b: Terminal, Argumente, Netzwerk gegen Testserver

- Terminal: startet mit bash und folgt dem Bereich (`kern-start.png`: `cd`
  in den geöffneten Ordner). zsh ist jetzt im Image, die zsh-Tests laufen mit.
- Argumente: `manta /work/examples/plugins` öffnet den Ordner im linken
  Bereich (`kern-start.png`), mit Git-Chip, Projektinfo-Chip, Ordnergrößen.
- Netzwerk, jeweils gegen einen echten Server im Container, unprivilegiert
  auf 127.0.0.1:
  - SFTP gegen `sshd` (`crates/vfs/tests/sftp_local.rs`, 3 Tests): Anmeldung
    mit Schlüssel, Host-Schlüssel-Prüfung, Wiederaufnahme, neues Anmelden.
  - S3 gegen RustFS (`s3_minio.rs`, 2 Tests), siehe E16.
  - WebDAV gegen Apache `mod_dav` (`webdav_apache.rs`): Digest und Basic,
    Hochladen, Bereichslesen, MOVE, COPY, DELETE. Der Test kannte nur die
    Pfade von macOS; er findet jetzt auch Apache unter Debian/Ubuntu.
  - FTP und FTPS gegen `vsftpd` (**neu**: `ftp_vsftpd.rs`): Auflisten, Hoch-
    und Herunterladen, Lesen ab Versatz, Umbenennen, Löschen. FTPS einmal mit
    TLS 1.2 und erzwungener Sitzungswiederverwendung, einmal mit TLS 1.3;
    das Zertifikat wird gegen den Zertifikatsspeicher des Systems geprüft.
- Zwei Fallen der Testumgebung, beide behoben: `procps`-`kill` deutet
  `-<pgid>` ohne `--` als Option und beendete den Testlauf; vsftpd kann
  unprivilegiert weder Passwörter prüfen noch den Ordner einsperren.
- Prüflauf: fmt und clippy sauber, 1467 Tests grün, 0 rot, 9 übersprungen
  (alle schon im Original übersprungen), kein Servertest ausgelassen.

### Paket 4c und 4d: SMB, Docker

- SMB (E18, E19), Test `crates/vfs/tests/smb_samba.rs` gegen einen echten
  `smbd` im Container, in einer eigenen D-Bus-Sitzung: Freigabeliste (ohne
  `IPC$`), Einbinden mit Benutzer und Passwort, Auflisten, Hoch- und
  Herunterladen (3 MB), Umbenennen, Löschen, zweite Verbindung auf dieselbe
  Freigabe, Freigabe mit Leerzeichen im Namen, Aushängen (danach ist der
  GVfs-Ordner leer), falsches Passwort (Anmeldefehler), fehlende Freigabe
  (nicht gefunden), kein Server (Verbindungsfehler).
- Nicht geprüft bei SMB: Kerberos, Domänenanmeldung (`DOMÄNE\\Benutzer` ist
  eingebaut, aber ohne Domäne nicht testbar), Gastzugang gegen einen Server,
  der Gäste zulässt.
- Docker: `crates/vfs/tests/docker.rs` (4 Tests) gegen echte Container des
  Docker-Dienstes auf dem Rechner: Ende-zu-Ende, gestoppter Container nur
  lesbar, Wiederaufnahme, fehlender Container.
- Die Docker-Tests laufen im Prüfskript für sich: `MANTA_TEST_CONTAINERS=1`
  für den ganzen Lauf ließ zwei Oberflächentests der App (`containers_ux`),
  die mit nachgestellten Containern arbeiten, den echten Docker-Dienst
  fragen und scheitern. Ohne die Variable laufen beide durch.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber; 1470 Tests
  grün, die zwei genannten rot nur wegen der Variable und danach einzeln
  grün, dazu 4 Docker-Tests grün.
- Offen für die Textdurchsicht in Paket 5: Der SMB-Hinweis im Verbinden-
  Dialog nennt `/Volumes`; Fehlertexte nennen „Docker Desktop“ und
  „brew install“; die Bildwerkzeuge setzen `sips` voraus.

### Paket 4e und 4f: Suche, Durchgang durch die Oberfläche

- Suche (E22): `LocateSearch` in `crates/app/src/search.rs`, Tests
  `this_computer_goes_through_locate` (nachgestelltes `locate`) und
  `this_computer_walks_home_without_locate`. „Dieser Ordner“ und
  „Unterordner“ liefen auf Linux schon. Die Tag-Suche gehört zu den
  Finder-Tags und liefert auf Linux nichts (Paket 5 blendet sie aus).
- Nicht geprüft: die Suche gegen ein echtes `plocate` mit gefüllter
  Datenbank (im Container gibt es keine).
- Durchgang im Container, deutsche Oberfläche, mit Testdaten (Bilder,
  Texte, eine 3-MB-Datei, ein tar.gz):
  - Vier Ansichten: `tour-liste.png`, `tour-symbole.png`,
    `tour-spalten.png`, `tour-galerie.png`. Vorschaubilder für PNG und JPEG
    erscheinen in Symbol- und Galerieansicht.
  - Kopieren mit F5 und Verschieben mit F6 samt Rückfrage:
    `tour2-kopiert.png`, `tour2-verschoben.png`; auf der Platte liegt
    danach `gross.bin` an beiden Orten und `src` nur noch im Ziel. Die
    Übertragungsliste zeigt beide als fertig, das Terminal schreibt die
    Befehle mit.
  - Archiv als Ordner (Doppelklick auf `archiv.tar.gz`): `tour2-archiv.png`.
  - Neuer Tab (Strg+T), Bereich teilen (Strg+D), Filter (Strg+F) mit der
    Auswahl „Dieser Ordner / Unterordner“: `tour2-tabs.png`,
    `tour2-filter.png`.
- Prüflauf (`scripts/linux-check.sh`, mit SMB und Docker): fmt und clippy
  sauber, 1478 Tests grün, 0 rot, 9 übersprungen.
- Aufgefallen: Ist das `docker`-Programm da, der Dienst aber nicht
  erreichbar, steht in der Seitenleiste unter „Container“ die rohe Meldung
  „not found: docker“ (Textdurchsicht Paket 5).

### Paket 5a: Papierkorb

- `XdgTrash` (E23) hinter der vorhandenen Schnittstelle `Trasher`; die
  macOS-Fassung ist unverändert. Fünf Tests in `trash_xdg.rs`: Info-Datei
  (Pfad nach Spezifikation maskiert, Datum), gleiche Namen bekommen
  Nummern, Ordner als Ganzes, Zurücklegen und Aufräumen der Info-Dateien,
  Verweigern von Fehlendem und schon Gelöschtem, Pfade eines
  Laufwerks-Papierkorbs.
- Im Starttest (deutsche Oberfläche): Strg+Rücktaste legt `gross.bin` in den
  Papierkorb (`papierkorb-gelegt.png`; auf der Platte `files/gross.bin` und
  `info/gross.bin.trashinfo` mit `Path=/tmp/smoke-home/demo/gross.bin`).
  Die Seitenleiste zeigt „Papierkorb“, die Pfadleiste nennt den Ordner so,
  das Kontextmenü bietet „Zurücklegen“ (`papierkorb-menue.png`). Nach
  „Zurücklegen“ liegt die Datei wieder in `demo`, `files/` und `info/` sind
  leer.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, 1483 Tests
  grün, 0 rot, 9 übersprungen.
- Nicht geprüft: der Papierkorb eines zweiten Laufwerks beim Löschen (im
  Container gibt es nur ein Dateisystem; nur das Lesen eines solchen
  Papierkorbs ist getestet) und das Zusammenspiel mit Nemo auf dem Desktop.

### Paket 5b und 5c: Passwortspeicher, Absturzberichte, Live-Aktualisierung

- Passwortspeicher (E27 bis E29): Test
  `crates/vfs/tests/secret_service_keyring.rs` gegen einen echten GNOME
  Keyring in einer eigenen D-Bus-Sitzung: ohne Bus „nicht verfügbar“,
  Speichern, Lesen (mit Umlauten), zweites Konto, Ersetzen, Gegenprobe mit
  `secret-tool lookup`, Löschen, Löschen von Fehlendem.
- Beim ersten vollen Lauf scheiterte der Test einmal: Der Dienst antwortet
  kurz nach dem Start, bevor der Anmelde-Schlüsselbund offen ist. Manta
  wartet jetzt bis zu 2 s darauf und legt sonst einen Schlüsselbund an
  (der Dienst fragt dann nach dessen Passwort). Danach sechs Läufe grün.
- Nicht geprüft: ein gesperrter Schlüsselbund mit Entsperr-Dialog und das
  Anlegen des ersten Schlüsselbunds (beides braucht den Dialog des
  Desktops), KWallet und KeePassXC, und das Speichern aus dem
  Verbinden-Dialog der Oberfläche heraus.
- Absturzberichte: liefen auf Linux schon (Tests `crash::tests`, Berichte
  unter `~/.local/share/Manta/logs`); neu ist die Systemangabe (E30).
- Live-Aktualisierung: Die Watcher der Ordneransicht und der Ordnergrößen
  verwerfen Lesezugriffe bereits (anders als der Git-Watcher aus Paket 1).
  Im Starttest erscheinen eine neue Datei und ein neuer Ordner sofort, eine
  gelöschte Datei verschwindet, die Größe des Elternordners im anderen
  Bereich passt sich an (`live-nachher.png`).
- Risiko, nicht geprüft: Das Ordnergrößen-Plugin beobachtet Bäume
  rekursiv; bei sehr großen Bäumen kann das Limit `fs.inotify.max_user_watches`
  erreicht werden (dann meldet das Protokoll „can't watch“).
- Prüflauf: fmt und clippy sauber; im vollen Lauf 1483 Tests grün und der
  Keyring-Test rot (siehe oben), nach der Korrektur einzeln sechsmal grün.

### Paket 5d und 5e: Laufwerke, „Öffnen mit“

- Laufwerke (E31, E32): Test `mountinfo_and_the_volumes_a_user_sees`
  (Auswahl, maskierte Leerzeichen, doppelte Einträge, Platte zu einer
  Partition). Im Starttest mit zwei eingehängten Ordnern zeigt die
  Seitenleiste unter „Geräte“ `nas-fotos` und unter „Auswerfbar“ `USB-STICK`
  mit Auswurf-Knopf (`laufwerke.png`).
- „Öffnen mit“ (E33, E34): Tests `desktop_entries_answer_open_with` und
  `open_arguments_without_open`. Im Starttest mit zwei nachgestellten
  Desktop-Einträgen zeigt das Untermenü „Textbearbeitung (Standard)“,
  „Notizblock“, „Andere …“ (`oeffnen-mit.png`); der Klick auf „Notizblock“
  hat dessen Programm mit `bericht.txt` gestartet.
- Nicht geprüft: die echten Programme eines Mint-Desktops, der Dialog
  „Andere …“, und das einfache Öffnen einer Datei (Eingabe, Doppelklick),
  das `xdg-open` aufruft; im Container gibt es kein `xdg-utils`.
- Der Keyring-Test aus 5b war noch wackelig (zwei von vier Läufen rot):
  Fragt man den Bus, bevor der gestartete Dienst da ist, startet der Bus
  selbst einen zweiten Schlüsselbund-Dienst ohne Passwort. Der Test wartet
  jetzt auf den Steuer-Socket des richtigen Dienstes; neun Läufe in Folge
  grün. An Manta selbst war nichts falsch.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, 1486 Tests
  grün, dazu der Keyring-Test nach der Korrektur.

### Paket 5f: Vorschaubilder, Schnellansicht

- Tests in `desktop_thumbs.rs`: Namensmuster, Thumbnailer-Einträge,
  Ausfüllen der `Exec`-Zeile, und `real_thumbnailers_draw_pdfs_and_videos`
  mit den echten Programmen im Container: Eine PDF-Seite wird ein 256 × 128
  großes Bild mit dem grauen Kasten an der richtigen Stelle, ein Video
  (mit ffmpeg erzeugt) ein Standbild des Testmusters; für unbekannte Typen
  wird nichts gestartet.
- Im Starttest: Symbolansicht mit Vorschaubildern für PDF, Video und Bild
  (`vorschau-symbole.png`); Leertaste zeigt die PDF-Seite
  (`vorschau-schnellansicht-pdf.png`) und das Standbild
  (`vorschau-schnellansicht-video.png`).
- Nicht geprüft: die Thumbnailer eines Mint-Desktops (xreader, totem,
  Office, HEIC), nur `pdftoppm` und `ffmpegthumbnailer`.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, 1491 Tests
  grün, 0 rot, 9 übersprungen.

### Paket 5g: Plugin-Sandbox

- Die vorhandenen Probe-Tests (`sandbox/tests.rs`) laufen mit echtem
  bubblewrap: Ohne Rechte sind Lesen und Schreiben im Home und das
  Netzwerk verweigert (kein Verbindungsversuch erreicht den Lauscher), der
  eigene Ordner, der Datenordner und Hier-Dokumente gehen; mit allen
  Rechten geht alles; `read_files` und `network` geben je nur sich selbst.
  Auch die Beispiel-Plugins laufen in der Sandbox
  (`examples_run_in_the_sandbox`).
- Im Container braucht bubblewrap gelockerte Docker-Profile (AppArmor,
  seccomp, maskierte Systempfade): `LINUX_FUSE=1`, vom Prüfskript gesetzt.
  Ohne sie melden die Tests „no sandbox here“ und überspringen.
- Nicht geprüft: bubblewrap auf Mint selbst. Ubuntu 24.04 und Mint 22
  beschränken Namensräume für unprivilegierte Programme per AppArmor;
  `bwrap` hat dort ein eigenes Profil. Ob die Probe auf deinem Rechner
  besteht, zeigen die Einstellungen › Plugins (sonst greift E41).
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, 1491 Tests
  grün, 0 rot, 9 übersprungen.

### Paket 5h: Drag & Drop nach außen

- Im Container mit einem echten Ziel geprüft: Neben Manta läuft der
  Dateimanager pcmanfm (GTK) mit dem Ordner `ziel`. `gross.bin` wird in
  Manta gegriffen, über den Fensterrand hinaus in das pcmanfm-Fenster
  gezogen und losgelassen. Danach liegt `gross.bin` in `ziel` (und weiter
  in `demo`), Mantas Protokoll meldet `Started`, dann
  `Ended { op: Copy }` (`ziehen-ueber-ziel.png`, `ziehen-nachher.png`).
- Tests: `lists_for_the_target` (Adressliste), `only_local_items_go_out`.
- Nicht geprüft: Verschieben mit Umschalttaste, andere Ziele (Nemo, der
  Schreibtisch, Thunderbird, Qt-Programme), Mauszeiger-Rückmeldung
  während des Ziehens (es gibt keine eigene), Abbruch mit Esc (gibt es
  nicht: loslassen außerhalb eines Ziels bricht ab), und das Ziehen aus
  anderen Programmen in Manta hinein (das nimmt winit entgegen).
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, alle Tests
  grün.

### Paket 5i: Ausblenden, Systemauslastung, Schnellaktionen, Texte

- Ausgeblendet nach E46 bis E48. Fünf Tests, die genau diese Funktionen
  prüfen, laufen nur noch auf macOS (`ignore` mit Grund):
  `a_report_shows_the_notice_once_and_reports_on_github`,
  `sidebar_tag_searches_this_mac_with_spotlight`,
  `palette_report_issue_opens_the_prefilled_bug_form`,
  `palette_suggest_idea_opens_the_feature_form`,
  `settings_about_feedback_row`.
- Systemauslastung (E49): Tests in `linux.rs` (Ticks je Kern, Speicher,
  Druck, Prozessorname, und einmal die echten Dateien des Rechners). Im
  Starttest zeigt die Statusleiste „CPU 11 %  RAM 7,9 / 60,5 GB“.
- Schnellaktionen (E50): Die Befehle für Verkleinern, Umwandeln, ZIP,
  Entpacken und Prüfsumme liefen im Container mit einem Dateinamen mit
  Leerzeichen durch. Nicht geprüft: VS Code, Terminal, Zwischenablage,
  „Im Dateimanager zeigen“ (brauchen einen Desktop).
- Texte (E51): Test `standard_style_rewords_the_mac_sentences_in_every_language`.
- Im Starttest: Das Kontextmenü hat kein „Tags“ mehr
  (`ausblenden-menue.png`), die Plugin-Liste keine Bildwerkzeuge
  (`ausblenden-plugins.png`).
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, 1493 Tests
  grün, 0 rot, 14 übersprungen (9 aus dem Original, 5 nach E46/E47).
- Offen geblieben: In der Seitenleiste steht unter „Container“ die rohe
  Meldung „not found: docker“, wenn das Programm da ist, der Dienst aber
  nicht (im Container so; auf einem Rechner mit laufendem Docker nicht).

### Paket 6: Cloud-Laufwerke

- Google Drive, Mantas eigene Verbindung über die Google-Schnittstelle:
  Der Code ist plattformneutral; seine 13 Tests gegen einen nachgebauten
  Server (`crates/vfs/src/gdrive/tests.rs`) und die Oberflächentests
  (`cloud_ux_tests.rs`) laufen auf Linux. Die Anmeldung öffnet den Browser
  über `xdg-open`; das Token liegt im Secret Service (im Keyring-Test über
  `KeychainStore` gespeichert, gelesen, gelöscht und mit dem Dienstnamen
  `manta-gdrive` wiedergefunden).
- Sync-Ordner (E52): Test `sync_folders_of_the_linux_clients` mit
  nachgestellten Einstellungsdateien. Im Starttest zeigt die Seitenleiste
  unter „Cloud“ Dropbox, Nextcloud, OneDrive und „Google Drive verbinden …“
  (`cloud.png`).
- Nicht geprüft: die Anmeldung bei Google (braucht ein echtes Konto und
  deinen eigenen OAuth-Client, wie auf dem Mac), echte installierte
  Sync-Clients.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber, alle Tests
  grün.

### Paket 7: Updater

- Vorher: Beim Start fragte die Linux-Fassung den macOS-Feed ab
  („updates: checking at launch“). Jetzt meldet das Protokoll beim Start
  „Updates are disabled: no update feed configured (update-feed.json)“,
  und die Einstellungen sagen es auf Deutsch (`updater-einstellungen.png`).
- Tests im Modul (`linux::tests`): Einstellungsdatei, Erkennen eines
  AppImage am Dateikopf, Austausch mit erhaltenen Rechten, Abweisen von
  Nicht-AppImages.
- Ende-zu-Ende gegen einen lokalen Feed mit Testschlüssel
  (`crates/updater/tests/linux_appimage.rs`, über die Fassade `Updater`):
  - Update gefunden, geladen, geprüft, eingetauscht; danach liegt nur das
    neue AppImage im Ordner, ausführbar; erneute Prüfung: aktuell.
  - Ein Feed mit der Mac-Kennung wird schon beim Prüfen abgewiesen, nichts
    wird geladen.
  - Eine richtig signierte Datei, die kein AppImage ist, wird nicht
    installiert.
  - Ein manipulierter Download und ein Feed mit fremdem Schlüssel werden
    abgewiesen. In allen Fällen bleibt das alte AppImage unverändert.
  - Ohne Einstellungsdatei: aus; mit ihr: dieser Feed, dieser Schlüssel.
- Neue Texte in sieben Sprachen: kein Feed eingerichtet, läuft nicht als
  AppImage, Ordner nicht beschreibbar, „Wird installiert …“ ohne den Satz
  zum Passwort.
- Nicht geprüft: der Neustart nach dem Update (ein Hilfsprozess wartet auf
  das Ende des alten und startet das neue AppImage) und das Update eines
  echten, laufenden AppImage über die Oberfläche. Die Tests arbeiten mit
  einer Datei, die nur den Kopf eines AppImage hat.
- Prüflauf (`scripts/linux-check.sh`): fmt und clippy sauber; 1502 Tests
  grün und einer rot, `google_drive_hint_explains_and_can_be_dismissed`:
  Er prüft den Hinweis, der nach E59 nur noch auf macOS erscheint, und
  läuft jetzt nur dort. Danach die App-Tests erneut, alle grün.

#### Eigenen Update-Feed einrichten

Ein Feed ist ein Ordner auf einem Webserver (HTTPS): `update.json`,
`update.json.sig` und je Version die AppImage-Datei. Die Werkzeuge baut das
Projekt selbst; `docs/updates.md` beschreibt das Format.

1. Einmal ein Schlüsselpaar erzeugen, mit eigenen Pfaden (ohne sie
   schriebe das Programm den öffentlichen Schlüssel nach
   `packaging/update-public-key.txt` und ersetzte dort den des
   Manta-Autors):

   ```sh
   scripts/linux-docker.sh cargo run -p manta-updater --bin manta-update-keygen -- \
       --private-key target/feed/geheim --public-key target/feed/oeffentlich.txt
   ```

   `target/feed/geheim` (Dateirechte 0600) danach an einen sicheren Ort
   außerhalb des Repos verschieben und sichern: Wer ihn hat, kann Updates
   unterschreiben. `target/` ist von git ausgenommen.

2. Je Version den Feed schreiben und signieren (die Option heißt wegen des
   Mac-Formats `--zip`, nimmt aber jede Datei):

   ```sh
   scripts/linux-docker.sh cargo run -p manta-updater --bin manta-update-sign -- manifest \
       --key <geheimer Schlüssel> --zip dist/Manta-0.5.0-x86_64.AppImage \
       --version 0.5.0 --notes-en notes.en.md --notes-de notes.de.md \
       --app-id com.manta-filemanager.manta.linux \
       --url Manta-0.5.0-x86_64.AppImage \
       --existing feed/update.json --out feed/
   ```

   Beim ersten Mal ohne `--existing`. Prüfen lässt sich das Ergebnis mit
   `manta-update-sign verify --pubkey oeffentlich.txt --manifest
   feed/update.json --zip <AppImage>`. Danach `feed/update.json`,
   `feed/update.json.sig` und das AppImage in denselben Ordner des
   Webservers laden.

3. Auf jedem Rechner, der Updates bekommen soll,
   `~/.config/Manta/update-feed.json` anlegen:

   ```json
   {
     "feed_url": "https://<dein Server>/manta-linux/update.json",
     "public_key": "<die Schlüsselzeile aus oeffentlich.txt>"
   }
   ```

   Danach prüft Manta beim Start und über „Nach Updates suchen“.

Schritt 1 und 2 sind im Container ausgeführt worden (Schlüsselpaar,
Feed mit einer Version, `verify` meldet „manifest and 1 release
signature(s) verified“, die Kennung im Feed ist die Linux-Kennung);
`packaging/update-public-key.txt` blieb unverändert. Schritt 3 gegen
einen echten Webserver nicht.

### Paket 9: AppImage

- `scripts/linux-appimage.sh` baut im Container `cargo build --release -p manta`
  (Profil des Projekts: `opt-level 3`, fat LTO, eine Codegen-Einheit, ohne
  Symbole) und daraus `dist/Manta-0.4.16-x86_64.AppImage` (rund 35 MB; die Bilder des Handbuchs
  sind als WebP eingebettet, dafür steht `cwebp` im Bau-Image und der Bau
  verlangt es mit `MANTA_REQUIRE_CWEBP=1`) samt
  `.sha256`. Inhalt: `usr/bin/manta`, `packaging/linux/manta.desktop`
  (mit `desktop-file-validate` geprüft), das Icon aus
  `crates/app/assets/app-icon.png` in sieben Größen, `AppRun`, Lizenz.
- `scripts/linux-appimage-test.sh` startet das AppImage in einem frischen
  `ubuntu:24.04`. Dazu kommen nur Laufzeitpakete (X11, Mesa, xkbcommon, eine
  Schrift) und Xvfb, xdotool, ImageMagick für das Foto; die Zählung der
  Entwicklerpakete (gcc, rustc, cargo, make, `*-dev`) ergibt 0. Manta läuft
  als gewöhnlicher Benutzer.
- Gesehen: `appimage-de.png`, `appimage-de-palette.png` (Befehlspalette mit
  „Strg+I“, „Strg+Umschalt+P“, „Leertaste“, keine Apple-Symbole),
  `appimage-en.png` („Ctrl+Shift+P“). Text vollständig lesbar, Terminal läuft,
  Einstellungen landen in `~/.config/Manta`.
- Beide Startarten geprüft: selbst entpackt (`APPIMAGE_EXTRACT_AND_RUN=1`,
  ohne FUSE) und über FUSE eingehängt (`SMOKE_FUSE=1`, mit `fuse3`; das Skript
  zählt den Eintrag in `/proc/mounts`).

#### Am Desktop einrichten (nicht im Container prüfbar)

```sh
mkdir -p ~/Programme ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
cp dist/Manta-0.4.16-x86_64.AppImage ~/Programme/Manta.AppImage
chmod +x ~/Programme/Manta.AppImage
cd /tmp && ~/Programme/Manta.AppImage --appimage-extract usr/share/applications/manta.desktop \
  && ~/Programme/Manta.AppImage --appimage-extract usr/share/icons/hicolor/256x256/apps/manta.png
sed "s|^Exec=manta|Exec=$HOME/Programme/Manta.AppImage|" squashfs-root/usr/share/applications/manta.desktop \
  > ~/.local/share/applications/manta.desktop
cp squashfs-root/usr/share/icons/hicolor/256x256/apps/manta.png \
  ~/.local/share/icons/hicolor/256x256/apps/
update-desktop-database ~/.local/share/applications
# Nur wenn Manta der Standard-Dateimanager werden soll:
xdg-mime default manta.desktop inode/directory
```

Mint 22 braucht für AppImages `libfuse2t64` oder `fuse3` (eines davon ist
üblicherweise da); ohne startet `APPIMAGE_EXTRACT_AND_RUN=1 ./Manta.AppImage`.

### Paket 10: Abschluss

- README: Abschnitt „Linux“ (Bauen, Prüfen, Unterschiede, Verweise).
- Handbuch: Kapitel 21 „Manta unter Linux“ in de, en, zh-Hans, es, fr, it, ru
  mit Eintrag in `index.json` und `i18n/*.json` (E70). Im Hilfefenster
  gesehen: `target/smoke/schluss-handbuch-linux.png`.
- Gesamttest vom Endstand: `scripts/linux-check.sh` (fmt, clippy, alle Tests
  mit allen Testservern, Docker-Tests) ohne Fehler, Zahlen im
  Abschlussbericht. Dazu noch einmal von Hand im Container: Start auf Deutsch
  im Standard-Stil, Umschalten auf Apple (`schluss-apple.png`),
  AppImage neu gebaut und in Ubuntu 24.04 gestartet.
- Dabei aufgefallen: `target/debug/manta` war älter als das Handbuchkapitel
  (`cargo test` baut das Programm nicht neu). Vor den Schlussfotos mit
  `cargo build -p manta` neu gebaut.

### Beim Starttest aufgefallen (gehört zu späteren Paketen)

- Einstellungen nennen das „Dock-Menü“ (reine macOS-Funktion, Paket 5).
- Erledigt in Paket 4a: Terminal ohne `$SHELL`, Ordner von der
  Kommandozeile, Test `bash_echo_and_cd_keep_order` (E17).

### Paket 1 und 2: Prüflauf

- Erster Testlauf auf Linux: 1445 grün, 20 rot. Davon:
  - 9 Updater-Integrationstests, `os_versions`, `list_parts_match_per_file_stat`,
    `finds_programs_and_their_interpreters`: setzen macOS-Werkzeuge voraus
    (E7), angepasst oder auf macOS beschränkt.
  - `a_panic_writes_a_scrubbed_report`: Der Test suchte den Bericht unter
    `~/Library/Logs`; auf Linux liegt er unter `~/.local/share/Manta/logs`.
  - `drag_onto_a_path_bar_folder`, `failed_check_buttons_are_centred`:
    Folge der fehlenden Schrift, mit Paket 2 grün.
  - `resolve_with_ssh_g`, `two_jobs_at_a_time_and_cancel_kills_the_group`:
    lagen am Container (kein passwd-Eintrag, kein init), siehe E5.
  - `burst_of_changes_is_coalesced`, `ignored_build_output_does_not_trigger_status`:
    **echter Linux-Fehler** im Git-Plugin. inotify meldet auch Lesezugriffe;
    jedes `git status` liest `.git/index` und löste damit das nächste aus,
    endlos. Der Watcher verwirft jetzt reine Lesezugriffe
    (`crates/plugin-git/src/worker.rs`). Dieselbe Prüfung steht für die
    beiden anderen Watcher (`live_refresh.rs`, Ordnergrößen) in Paket 5 an.
- Stand nach den Korrekturen: `cargo fmt --all --check` sauber, `cargo clippy
  --workspace --all-targets -- -D warnings` sauber, `cargo test --workspace`:
  1455 grün, 0 rot, 10 übersprungen (9 schon im Original, 1 neu: siehe oben).
- Paket 1 und 2 stehen in einem gemeinsamen Commit: Zwei Tests hängen an
  der Schrift, einzeln wäre keiner der beiden Stände grün gewesen.

### Nach dem Abschluss: Prompt-Zeichen im Terminal

Am echten Desktop aufgefallen (powerlevel10k mit „MesloLGS NF“): Der Prompt
im eingebauten Terminal zeigte falsche Symbole. Ursache und Korrektur: E72
(`desktop_fonts` in `crates/app/src/theme.rs`, nur außerhalb von macOS).
Geprüft im Container mit derselben Schriftdatei und einer Zeile mit den
Zeichen eines solchen Prompts: `target/smoke/prompt-vorher.png` (Koffer und
Kästchen), `prompt-nachher.png` (Pfeile und Zweig-Zeichen richtig); das
Protokoll meldet „terminal prompt glyphs: MesloLGS NF“. Nicht geprüft: der
echte powerlevel10k-Prompt mit farbigen Segmenten; die Pfeile sind im Foto
etwas niedriger als die Zeile, zwischen Segmenten kann ein Spalt bleiben.

### Nach dem Abschluss: Farben des Terminals

Wunsch vom echten Desktop: Der gewohnte zsh-Prompt soll im eingebauten
Terminal dieselben Farben haben wie im GNOME-Terminal (Profil „Dracula“).
Umsetzung: E73 (`settings.rs`, `gnome.rs`, `palette.rs`, `view.rs`,
`lib.rs` im Terminal-Plugin; Texte in allen sieben Sprachen).

- Tests: `settings::tests` (Farbschreibweisen, Speichern und Laden, von
  Hand geänderte Datei), `gnome::tests` (Profil mit eigenen Farben,
  `rgb(…)`-Schreibweise, Thema-Farben, nichts zu holen, keine fremde
  Profilkennung in der Abfrage).
- Im Container mit einem nachgebauten `gsettings`, das die Werte eines
  Dracula-Profils liefert (`target/smoke-fonts/farben-pre.sh`):
  `farben-1-vorher.png` (Mantas Palette), `farben-2-einstellungen.png`
  (Abschnitt „Farben“), `farben-3-uebernommen.png` (nach dem Knopf: Farbfelder
  gefüllt, „Farben von „Dracula“ übernommen.“, Terminal dahinter sofort
  umgefärbt), `farben-4-nachher.png` (nach einem Neustart mit der
  gespeicherten Datei: Hintergrund, Palette, fette Schrift in der eigenen
  Farbe, fettes Rot nicht aufgehellt).
- Nicht geprüft: das echte `gsettings` mit dem echten Profil (im Container
  gibt es kein GNOME-Terminal), der Farbwähler hinter den Farbfeldern, der
  macOS-Bau. Die Abfrage läuft beim Klick im Oberflächen-Thread (zehn kurze
  Aufrufe).

## Nicht prüfbar

- **macOS-Bau und -Verhalten**: kein Mac, kein Cross-Bau gegen die Apple-SDKs.
- **Kubernetes gegen einen echten Cluster** (E21): nur mit nachgestelltem
  `kubectl` geprüft.
- **SMB mit Kerberos oder Domäne**: kein solcher Server im Container.
- **Anmeldung bei Google Drive und echte Sync-Clients**: braucht ein
  Konto und installierte Programme; geprüft ist alles bis zur Anmeldung
  gegen nachgebaute Antworten.
- **Box**: kein Linux-Client (E53).
- **Auswerfen eines Laufwerks**: Im Container gibt es weder UDisks noch
  ein echtes Wechselmedium; nur die Auswahl der Befehle ist nachlesbar.
  Am Desktop mit einem USB-Stick ausprobieren.
- **AppImage am echten Desktop**: Doppelklick, Menüeintrag, Icon in der
  Fensterleiste, Standard-Dateimanager über `xdg-mime`, echte Grafikkarte
  (im Container rechnet Mesa in Software), HiDPI, Wayland.
- **Gesperrter Schlüsselbund, KWallet, KeePassXC**: Der Entsperr-Dialog
  gehört dem Desktop; im Container läuft nur ein entsperrter GNOME Keyring.

## Abschlussbericht

Stand: 14.12.2026, Branch `linux-port`. Alle zehn Pakete sind
abgehakt; was sich im Container nicht prüfen ließ, steht unter „Nicht
prüfbar“.

### Prüfbefehle (im Container, Endstand)

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets -- -D warnings` | sauber |
| `cargo test --workspace` (mit SFTP, FTP/FTPS, S3, SMB, WebDAV, Secret Service, Docker) | 1502 grün, 0 rot, 15 übersprungen |
| `scripts/linux-appimage-test.sh` (Ubuntu 24.04, entpackt und über FUSE) | startet, Oberfläche lesbar, Standard-Stil |

Die 15 übersprungenen: 9 waren es schon im Original (Benchmark, Tests von
Hand, der echte Schlüsselbund, echte Cloud-Ordner, der Release-Server des
Autors), 6 prüfen
Funktionen, die auf Linux ausgeblendet sind (E46, E59), und laufen auf macOS
weiter.

### Was funktioniert und geprüft ist

- **Start und Schrift**: vollständig lesbarer Text mit der Schrift des
  Desktops; Terminal in beiden Bereichen.
- **Symbolstil**: Standard als Voreinstellung auf Linux (Strg, Umschalt, Alt,
  neutrale Begriffe), Apple umschaltbar in Einstellungen und Befehlspalette,
  wirkt sofort, übersteht den Neustart. Kürzel in beiden Stilen auf Strg.
- **Kern**: lokale Ordner, vier Ansichten, Bereiche, Tabs, Kopieren und
  Verschieben mit Warteschlange, Archive, Suche, Terminal.
- **Netzwerk gegen echte Server im Container**: SFTP (sshd), FTP und FTPS
  (vsftpd), S3 (RustFS), SMB (Samba über GVfs), WebDAV (Apache); Docker gegen
  echte Container.
- **Linux-Ersatz**: Papierkorb mit Zurücklegen, Secret Service (GNOME
  Keyring) mit Rückfall ohne Dienst, Laufwerksliste, „Öffnen mit“,
  Vorschaubilder und Schnellansicht für Bild, PDF, Video, Drag & Drop nach
  außen unter X11 (in pcmanfm angekommen), bubblewrap-Sandbox, Absturzberichte,
  Live-Aktualisierung, Systemauslastung, Schnellaktionen. macOS-Funktionen ohne
  Entsprechung sind ausgeblendet.
- **Cloud**: Ordner der Sync-Clients (Dropbox, onedrive, Nextcloud, GVfs),
  Google-Drive-Tokens im Secret Service, Schnittstelle gegen nachgebaute
  Antworten.
- **Updater**: ohne eigenen Feed aus; mit Feed Laden, Prüfen (Größe, SHA-256,
  Ed25519, Linux-Kennung, AppImage-Kopf) und Austausch, Ende-zu-Ende gegen
  einen lokalen Feed mit Testschlüssel. Ein Mac-Feed wird abgewiesen.
- **AppImage**: 35 MB, startet in frischem Ubuntu 24.04 ohne Entwicklerpakete.

### Was ungeprüft blieb

Siehe „Nicht prüfbar“. Das Wichtigste: der macOS-Bau (alle Änderungen stehen
hinter `cfg`, gebaut wurde aber nur auf Linux), der echte Desktop (Mint,
Cinnamon, Nemo, echte Grafikkarte, HiDPI), echte Cloud-Konten, Auswerfen,
der Neustart nach einem Update.

### Bekannte Schwächen

- Ist das Programm `docker` vorhanden, der Dienst aber nicht erreichbar, steht
  in der Seitenleiste die rohe Meldung „not found: docker“.
- Das Handbuch schreibt Kürzel außerhalb von Kapitel 21 mit Mac-Symbolen und
  zeigt Bildschirmfotos vom Mac.
- Seltene Sätze können im Standard-Stil holprig klingen (Begriffstabelle, E10).
- Die Schnellansicht blättert nicht in PDFs und spielt keine Videos ab (E37).
- Drag & Drop nach außen nur unter X11, nicht unter Wayland.
- Das Plugin „Bildwerkzeuge“ fehlt auf Linux (E48).
- Läuft nicht auf Systemen mit glibc älter als 2.36 (E68).

### Am echten Desktop selbst ausprobieren

1. AppImage einrichten wie unter „Paket 9 › Am Desktop einrichten“, per
   Doppelklick und aus dem Menü starten. Stimmen Schrift, Schärfe und Icon?
2. Symbolstil in den Einstellungen umschalten, Manta neu starten.
3. Eine Datei in den Papierkorb legen, in Nemo nachsehen, in Manta
   zurücklegen.
4. Eine SMB-Freigabe des NAS verbinden; das Passwort speichern lassen und
   nach einem Neustart prüfen, dass nicht noch einmal gefragt wird
   (Schlüsselbund von Cinnamon, auch im gesperrten Zustand nach dem Anmelden).
5. USB-Stick einstecken: erscheint er unter „Geräte“, klappt „Auswerfen“?
6. Eine Datei aus Manta nach Nemo und in ein anderes Programm ziehen, und
   umgekehrt eine Datei in Manta hineinziehen.
7. „Öffnen mit“ an einem Bild und einem PDF; Leertaste für die Schnellansicht.
8. Einstellungen › Plugins: Steht bei einem externen Plugin „Sandbox“?
9. Wer Google Drive, Dropbox oder Nextcloud nutzt: Erscheinen die Ordner in
   der Seitenleiste?
