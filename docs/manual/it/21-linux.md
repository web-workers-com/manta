# Manta su Linux {#linux}

Manta funziona anche su Linux (compilato e verificato per Linux Mint 22 e Ubuntu 24.04 con X11, Intel/AMD a 64 bit). Questo capitolo spiega come avviarlo e che cosa cambia rispetto al Mac. Tutti gli altri capitoli restano validi; dove citano un tasto o un termine del Mac, aiuta la [tabella dei tasti](#tasten-linux).

> [!NOTE]
> La versione per Linux è un port separato e non proviene dall’autore di Manta. Non segnalare i suoi errori al progetto originale.

## Installare e avviare {#installieren-linux}

Manta per Linux è un singolo file, una **AppImage**.

1. Metti `Manta-…-x86_64.AppImage` in una cartella tua, per esempio `~/Applicazioni`.
2. Rendi il file eseguibile: clic destro → **Proprietà** → **Permessi** → consenti l’esecuzione del file come programma, oppure `chmod +x Manta-*.AppImage` in un terminale.
3. Fai doppio clic.

Manta accetta cartelle e file come argomenti: `./Manta-….AppImage ~/Documenti` apre la cartella; un file viene mostrato nella sua cartella.

Manta non richiede altro che ciò che un desktop ha già (X11, OpenGL, un font). Alcune funzioni usano programmi del sistema, se presenti; vedi [Che cosa usa Manta del sistema](#voraussetzungen-linux).

## Stile dei simboli: Standard o Apple {#symbolstil}

Su Linux Manta mostra le abbreviazioni con i nomi dei tasti (**Ctrl+Maiusc+P**) e termini neutri («gestore di file», «Questo computer», «archivio delle password»). È lo stile dei simboli **Standard**.

Se preferisci l’aspetto del Mac, passa ad **Apple**: compaiono ⌘ ⇧ ⌥ ⌃ e termini come «Finder» e «Portachiavi».

- **Impostazioni** → **Stile dei simboli**, oppure
- palette dei comandi → **Stile dei simboli: Standard** / **Stile dei simboli: Apple**.

La modifica ha effetto subito e resta dopo il riavvio. Cambia solo ciò che viene mostrato: su Linux le abbreviazioni sono su **Ctrl** in entrambi gli stili.

## Tasti {#tasten-linux}

Questo manuale scrive le abbreviazioni con i simboli del Mac. Su Linux:

| Nel manuale | Su Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maiusc |
| ⌥ | Alt |
| ⇧⌘P (palette dei comandi) | Ctrl+Maiusc+P |
| ⌃⌘T (aggiungi ai preferiti) | Ctrl+Alt+B |

⌘ e ⌃ su Linux sono lo stesso tasto. Per questo l’aggiunta ai preferiti ha un’abbreviazione propria; altrimenti avrebbe coperto il nuovo pannello.

## Che cosa funziona diversamente {#anders}

| Sul Mac | Su Linux |
|---|---|
| Cestino del Finder | Il cestino del desktop (lo stesso di Nemo o Nautilus). Novità: **Rimetti** riporta un elemento alla posizione precedente. Se la posizione è occupata, resta nel cestino. |
| Portachiavi | L’archivio delle password del desktop (GNOME Keyring, KWallet, KeePassXC). Se non ce n’è uno, Manta chiede la password a ogni connessione e non salva nulla. |
| Quick Look | L’anteprima rapida di Manta. Di PDF, video e documenti mostra la prima pagina o un fotogramma; per sfogliare o riprodurre, Invio apre il programma di default. |
| Volumi in `/Volumes` | Unità montate, partizioni dati e condivisioni di rete in **Dispositivi**, con **Espelli** per i supporti rimovibili. |
| **Apri con** | I programmi che il desktop conosce per quel tipo di file. |
| SMB tramite `/Volumes` | SMB tramite GVfs, come nel gestore di file del desktop. Manta usa anche le condivisioni montate lì. |
| Spotlight («Questo Mac») | **Questo computer** interroga il database di `locate`: solo nomi, vecchio al massimo di un giorno. Senza `locate`, Manta cerca nella cartella Inizio. |
| Sandbox di macOS per i plug-in | bubblewrap (`bwrap`). Senza, i plug-in girano senza sandbox, e le impostazioni lo dicono. |
| Trascinare in altri programmi | Funziona su X11: copia, oppure sposta tenendo premuto Maiusc. |
| OneDrive, Dropbox, Google Drive | Manta mostra le cartelle dei programmi di sincronizzazione configurati sul tuo computer (Dropbox, `onedrive`, Nextcloud, un Google Drive montato dal desktop). |
| Carico di sistema | CPU e memoria; non c’è il carico della GPU. |

## Che cosa non c’è su Linux {#fehlt}

Queste funzioni dipendono da macOS e su Linux sono nascoste:

- tag del Finder, iCloud Drive e Box
- **Bloccato**, **Invisibile** e il commento di Spotlight nella finestra Informazioni
- lo stato di sincronizzazione dei singoli file cloud («solo nel cloud») e lo scaricamento immediato
- il plug-in degli strumenti per immagini (le azioni rapide ridimensionano e convertono con ImageMagick)
- la segnalazione di errori e idee (i moduli appartengono al progetto originale)
- le icone dei file di macOS

## Aggiornamenti {#updates-linux}

Anche su Linux Manta riceve gli aggiornamenti da manta-filemanager.com: scarica la nuova AppImage, ne verifica dimensione, checksum e firma, e sostituisce il file da cui è stato avviato. Funziona solo se Manta gira come AppImage e può scrivere nella sua cartella. Un aggiornamento per il Mac non viene mai scaricato.

Se compili Manta da te, puoi indicare una tua fonte in `~/.config/Manta/update-feed.json`; sostituisce allora quella integrata:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

Come gestire una fonte del genere è descritto in `docs/updates.md` nel codice sorgente.

## Che cosa usa Manta del sistema {#voraussetzungen-linux}

Se manca uno di questi programmi, manca solo la funzione indicata; Manta dice allora che cosa manca.

| Programma | A che cosa serve |
|---|---|
| `gio`, `gvfs-backends`, `gvfs-fuse` | condivisioni SMB, espulsione, cestino dai plug-in |
| un Secret Service (es. `gnome-keyring`) | salvare le password |
| `pdftoppm` (poppler-utils), `ffmpegthumbnailer` | miniature di PDF e video |
| `bwrap` (bubblewrap) | sandbox per i plug-in |
| `locate` (plocate) | la ricerca **Questo computer** |
| `docker`, `kubectl` | container e pod nella barra laterale |
| ImageMagick, `zip`, `unzip`, `xclip` | le azioni rapide incluse |

La maggior parte è già installata su Linux Mint.
