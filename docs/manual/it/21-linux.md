# Manta su Linux {#linux}

Manta è disponibile anche per Linux: come AppImage per computer con processore Intel/AMD a 64 bit (x86_64) e glibc 2.36 o successiva, compilata e verificata per Linux Mint 22 e Ubuntu 24.04 con X11. Questo capitolo spiega come avviare Manta su Linux e che cosa cambia rispetto al Mac. Tutti gli altri capitoli restano validi; dove citano un tasto o un termine del Mac, aiuta la [tabella dei tasti](#tasten-linux).

## Installare e avviare {#installieren-linux}

Ci sono due modi: come **pacchetto** dalla sorgente dei pacchetti di Manta, e allora le nuove versioni arrivano con gli aggiornamenti del sistema; oppure come **AppImage**, un singolo file che si aggiorna da sé.

### Come pacchetto {#paket-linux}

Debian 12 o successivo, Ubuntu 24.04 o successivo, Linux Mint 22 o successivo:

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

Manta si trova poi nel menu delle applicazioni. In un terminale il comando è `manta-filemanager`; accetta cartelle e file come argomenti. La sorgente dei pacchetti è firmata e il sistema verifica la firma a ogni installazione e aggiornamento. openSUSE chiede la prima volta se considerare attendibile la chiave.

### Come AppImage {#appimage-linux}

L’AppImage è un singolo file. Non viene installato nulla.

1. Metti `Manta-<versione>-x86_64.AppImage` in una cartella tua, per esempio `~/Applications`.
2. Rendi il file eseguibile: nel gestore file, dalle proprietà del file (permessi), oppure con `chmod +x Manta-*.AppImage` in un terminale.
3. Fai doppio clic.

Manta accetta cartelle e file come argomenti: `./Manta-<versione>-x86_64.AppImage ~/Documenti` apre la cartella; un file viene mostrato nella sua cartella.

L’AppImage non contiene librerie: Manta carica X11, xkbcommon e OpenGL dal sistema, come ogni programma desktop. Non funziona sui sistemi con una glibc precedente alla 2.36 (per esempio Ubuntu 22.04). Alcune funzioni usano programmi del sistema, se presenti; vedi [Che cosa usa Manta del sistema](#voraussetzungen-linux).

> [!IMPORTANT]
> Lascia l’AppImage in una cartella in cui puoi scrivere. Solo così Manta può aggiornarsi da solo ([Aggiornamenti](#updates-linux)).

## Stile dei simboli: Standard o Apple {#symbolstil}

Su Linux Manta mostra le abbreviazioni con i nomi dei tasti (**Ctrl+Maiusc+P**) e termini neutri («gestore file», «Questo computer», «archivio password»). È lo stile dei simboli **Standard**.

Se preferisci l’aspetto del Mac, passa ad **Apple**: compaiono ⌘ ⇧ ⌥ ⌃ e termini come «Finder» e «Portachiavi».

- **Impostazioni** → **Stile dei simboli**, oppure
- palette dei comandi → **Stile dei simboli: Standard** / **Stile dei simboli: Apple**.

La modifica ha effetto subito e resta dopo il riavvio. Cambia solo ciò che viene mostrato: su Linux le abbreviazioni sono su **Ctrl** in entrambi gli stili.

## Tasti {#tasten-linux}

I simboli del Mac corrispondono a questi tasti su Linux:

| Sul Mac | Su Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maiusc |
| ⌥ | Alt |
| ⇧⌘P (palette dei comandi) | Ctrl+Maiusc+P |
| ⌃⌘T (**Aggiungi cartella ai Preferiti**) | Ctrl+Alt+B |

⌘ e ⌃ su Linux sono lo stesso tasto. Per questo **Aggiungi cartella ai Preferiti** ha un’abbreviazione propria; altrimenti avrebbe coperto **Nuova scheda**.

Su Linux Manta non ha una barra dei menu. I comandi che questo manuale indica in un menu (per esempio **Aiuto** → **Segnala un problema…** o **Manta** → **Verifica aggiornamenti…**) si trovano nella palette dei comandi (**Ctrl+Maiusc+P**).

## Che cosa funziona diversamente {#anders}

| Sul Mac | Su Linux |
|---|---|
| Cestino del Finder | Il cestino del desktop, lo stesso di Nemo, Nautilus, Dolphin o Thunar: ciò che Manta vi sposta si può ripristinare lì, e viceversa. Nel cestino, **Rimetti** riporta un elemento alla posizione precedente; se la posizione è occupata, l’elemento resta nel cestino e non viene sostituito nulla. La barra laterale mostra il cestino della tua cartella Inizio; i cestini delle altre unità si svuotano nel gestore file del desktop. |
| Portachiavi | L’archivio password del desktop tramite il Secret Service (per esempio GNOME Keyring o KWallet). Se non ce n’è uno in esecuzione, Manta non salva nulla e chiede la password a ogni connessione. |
| Visualizzazione rapida (Quick Look) | L’anteprima integrata di Manta. Di PDF, video e documenti locali mostra l’immagine prodotta dal generatore di miniature del desktop (la prima pagina o un fotogramma), se ce n’è uno. Non permette di sfogliare né di riprodurre; per questo, Invio apre il programma di default. |
| Volumi in `/Volumes` | In **Dispositivi** compaiono le condivisioni di rete, tutto ciò che è montato in `/media`, `/run/media` e `/mnt`, e le altre partizioni. I supporti rimovibili hanno **Espelli**. |
| **Apri con** | I programmi che il desktop conosce per quel tipo di file (voci desktop, interrogate tramite `gio`). |
| SMB tramite `/Volumes` | SMB tramite GVfs (`gio mount`), come nel gestore file del desktop. Manta usa una condivisione già montata lì; una condivisione montata da Manta viene smontata di nuovo quando ti disconnetti. |
| Spotlight («Questo Mac») | **Questo computer** interroga il database di `locate` (plocate o mlocate): solo i nomi, non i contenuti, e aggiornati solo quanto quel database. Senza `locate`, Manta cerca nella cartella Inizio. |
| Tag | I tag sono conservati insieme al file, nello stesso attributo esteso del Mac (su Linux nello spazio dei nomi `user.`). I file system senza attributi estesi (FAT, exFAT) non conservano i tag. La barra laterale mostra i tag che Manta ha visto sui file. La ricerca di un tag in **Questo computer** percorre la cartella Inizio. Vedi [Tag](05-dateien.md#tags). |
| Copiare e incollare file (⌘C, ⌘V) | Tra Manta e gli altri programmi i file viaggiano come testo: Manta mette i loro percorsi negli appunti, e un testo che indica file esistenti (percorsi o indirizzi `file://`) viene incollato come quei file. |
| Trascinare in altri programmi | Funziona su X11, per file e cartelle locali: copia, oppure sposta tenendo premuto Maiusc. In una sessione Wayland il trascinamento resta nella finestra di Manta. |
| Sandbox di macOS per i plug-in | bubblewrap (`bwrap`). Se manca o non funziona, i plug-in girano senza sandbox, e le impostazioni lo dicono. |
| La finestra della password di macOS per **Apri come amministratore** | polkit: il desktop chiede la password nella propria finestra (`pkexec`). Se polkit manca, Manta lo dice. Vedi [Aprire come amministratore](04-navigation.md#administrator). |
| iCloud Drive, Google Drive, OneDrive, Dropbox | In **Cloud** Manta mostra le cartelle dei programmi di sincronizzazione configurati sul tuo computer: Dropbox (il client ufficiale), OneDrive (il client libero `onedrive`), Nextcloud e un Google Drive che il desktop ha montato tramite i suoi account online. |
| Carico di sistema | CPU e memoria; non c’è il carico della GPU. |
| Log e rapporti di crash in `~/Library/Logs/Manta` | `~/.local/share/Manta/logs` |
| Impostazioni in `~/Library/Application Support/Manta` | `~/.config/Manta` |

## Che cosa non c’è su Linux {#fehlt}

Queste funzioni dipendono da macOS o non sono ancora state realizzate per Linux:

- iCloud Drive e Box (non esiste un client Box per Linux)
- lo stato di sincronizzazione dei singoli file cloud (i contrassegni, «solo nel cloud»), **Scarica ora** e **Rimuovi download**
- Visualizzazione rapida di Apple e, con essa, l’impostazione di ciò che apre la barra spaziatrice; l’anteprima integrata non sfoglia i PDF e non riproduce i video
- nella finestra Informazioni: **Bloccato**, **Nascosto** e il commento di Spotlight
- il plug-in **Strumenti immagine** (le azioni rapide incluse ridimensionano e convertono con ImageMagick)
- le icone dei file del sistema: i file mostrano i simboli propri di Manta
- l’impostazione **Gestore file predefinito** e la relativa domanda all’avvio
- il carico della GPU in Carico di sistema
- appunti per i file nei formati dei gestori file (oggi i percorsi viaggiano come testo)
- il trascinamento di file di un server fuori dalla finestra in altri programmi
- una barra dei menu

## Aggiornamenti {#updates-linux}

Se hai installato Manta come [pacchetto](#paket-linux), le nuove versioni arrivano con gli aggiornamenti del sistema e Manta non le cerca da sé. Il resto di questa sezione riguarda l’AppImage.

Anche su Linux Manta riceve gli aggiornamenti da manta-filemanager.com, da un elenco proprio per Linux. Come vieni a sapere di un aggiornamento e come lo installi è descritto in [Aggiornamenti](17-updates.md). Durante l’installazione Manta scarica la nuova AppImage, ne verifica dimensione, checksum e firma, e sostituisce il file da cui è stato avviato. Sposta il vecchio file nel cestino (o lo elimina, se non è possibile). Poi si riavvia.

Funziona solo se Manta gira come AppImage e può scrivere nella cartella del file; per questo Manta non chiede mai una password. Se l’AppImage si trova in una cartella di sola lettura, spostala in una cartella tua (per esempio `~/Applications`) e avviala da lì. Un aggiornamento per un altro sistema non viene mai installato.

Se compili Manta da te, puoi indicare una tua fonte con la sua chiave pubblica in `~/.config/Manta/update-feed.json`; sostituisce allora quella integrata:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Come gestire una fonte del genere è descritto in `docs/updates.md` nel codice sorgente.

## Che cosa usa Manta del sistema {#voraussetzungen-linux}

Se manca uno di questi programmi, manca solo la funzione indicata.

| Programma | A che cosa serve |
|---|---|
| `gio` e GVfs con le parti SMB e FUSE (`gvfs-backends`, `gvfs-fuse`) | condivisioni SMB, **Apri con**, il cestino dai plug-in e per la vecchia AppImage dopo un aggiornamento |
| `udisksctl` (UDisks), altrimenti `gio` o `umount` | espulsione |
| un Secret Service (es. `gnome-keyring`) | salvare le password |
| i generatori di miniature del desktop, altrimenti `pdftoppm` (poppler-utils) e `ffmpegthumbnailer` | miniature e anteprima di PDF e video |
| `bwrap` (bubblewrap) | sandbox per i plug-in |
| `pkexec` (polkit) e la finestra della password del desktop (un agente polkit) | **Apri come amministratore** |
| `locate` (plocate o mlocate) | la ricerca **Questo computer** |
| `docker`, `kubectl` | container e pod nella barra laterale |
| ImageMagick, `zip`, `unzip`, `xclip` (su Wayland `wl-copy`) | le azioni rapide incluse |
