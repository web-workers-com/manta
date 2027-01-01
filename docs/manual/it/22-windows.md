# Manta su Windows {#windows}

Manta è disponibile anche per Windows: per Windows 10 e Windows 11 su computer con processore Intel/AMD a 64 bit (x64). Questo capitolo spiega come installare Manta su Windows e che cosa cambia rispetto al Mac. Tutti gli altri capitoli restano validi; dove citano un tasto o un termine del Mac, aiuta la [tabella dei tasti](#tasten-windows).

> [!NOTE]
> La versione per Windows è una prima versione. Ciò che ancora le manca è elencato in [Che cosa non c’è su Windows](#fehlt-windows).

## Installare e avviare {#installieren-windows}

Manta per Windows arriva come programma di installazione, `Manta-<versione>-x64-setup.exe`.

1. Fai doppio clic sul programma di installazione.
2. Il programma di installazione non è firmato. Per questo Windows SmartScreen può avvisare: «PC protetto da Windows». Fai clic su **Ulteriori informazioni** e poi su **Esegui comunque**.
3. Segui il programma di installazione. Installa Manta solo per il tuo account utente (in `%LOCALAPPDATA%\Programs\Manta`) e quindi non chiede un amministratore. Crea un collegamento sul desktop solo se selezioni la casella.
4. Avvia Manta dal menu Start, oppure lascia selezionata, nell’ultima pagina, la casella per avviare Manta.

Il programma di installazione è disponibile in inglese, tedesco, spagnolo, francese, italiano e russo. Manta parla tutte e sette le lingue ([Impostazioni](16-einstellungen.md#sprache)).

Per rimuovere Manta usa le impostazioni di Windows, nelle app installate (voce «Manta»). Le tue impostazioni in `%APPDATA%\Manta` restano al loro posto.

> [!IMPORTANT]
> Solo un Manta installato con il programma di installazione può aggiornarsi da solo ([Aggiornamenti](#updates-windows)). Una cartella del programma copiata non può.

## Stile dei simboli: Standard o Apple {#symbolstil-windows}

Su Windows Manta mostra le abbreviazioni con i nomi dei tasti (**Ctrl+Maiusc+P**) e termini neutri («gestore file», «Questo computer», «archivio password»). È lo stile dei simboli **Standard**.

Se preferisci l’aspetto del Mac, passa ad **Apple**: compaiono ⌘ ⇧ ⌥ ⌃ e termini come «Finder» e «Portachiavi».

- **Impostazioni** → **Stile dei simboli**, oppure
- palette dei comandi → **Stile dei simboli: Standard** / **Stile dei simboli: Apple**.

La modifica ha effetto subito e resta dopo il riavvio. Cambia solo ciò che viene mostrato: su Windows le abbreviazioni sono su **Ctrl** in entrambi gli stili.

## Tasti {#tasten-windows}

I simboli del Mac corrispondono a questi tasti su Windows:

| Sul Mac | Su Windows |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Maiusc |
| ⌥ | Alt |
| ⇧⌘P (palette dei comandi) | Ctrl+Maiusc+P |
| ⌃⌘T (**Aggiungi cartella ai Preferiti**) | Ctrl+Alt+B |

⌘ e ⌃ su Windows sono lo stesso tasto. Per questo **Aggiungi cartella ai Preferiti** ha un’abbreviazione propria; altrimenti avrebbe coperto **Nuova scheda**.

Su Windows Manta non ha una barra dei menu. I comandi che questo manuale indica in un menu (per esempio **Aiuto** → **Segnala un problema…** o **Manta** → **Verifica aggiornamenti…**) si trovano nella palette dei comandi (**Ctrl+Maiusc+P**).

## Percorsi {#pfade-windows}

Nei pannelli Manta scrive i percorsi con le barre oblique su tutti i sistemi: `C:\Users\anna` vi compare come `/C:/Users/anna`. Il livello più alto `/` elenca le unità di questo PC.

**Vai al percorso…** accetta entrambe le scritture, quindi anche `C:\Users\anna`, come lo scrivono Esplora file e il terminale.

## Che cosa funziona diversamente {#anders-windows}

| Sul Mac | Su Windows |
|---|---|
| Cestino del Finder | Il Cestino di Windows, lo stesso di Esplora file: ciò che Manta vi sposta si può ripristinare lì, e viceversa. Nel **Cestino** di Manta, **Rimetti** riporta un elemento alla posizione precedente; se la posizione è occupata, l’elemento resta nel cestino e non viene sostituito nulla. **Cestino** nella barra laterale mostra il Cestino dell’unità di sistema; quelli delle altre unità si svuotano in Esplora file. Le unità di rete non hanno un Cestino: lì Manta propone di eliminare, come su un server. |
| Portachiavi | Gestione credenziali di Windows. Le voci di Manta si trovano nel Pannello di controllo, in «Credenziali Windows». |
| Visualizzazione rapida (Quick Look) | L’anteprima integrata di Manta: mostra file di testo e immagini. Per gli altri file (PDF, video) dice di che file si tratta; Invio apre il programma di default. Vedi [Anteprima integrata](06-schnellansicht.md#integrierte-vorschau). |
| Miniature e icone dei file | Provengono da Windows e sono le stesse di Esplora file. PDF, video e documenti hanno una miniatura quando è installato un programma che ne fornisce una a Windows per quel tipo. |
| Volumi in `/Volumes` | In **Dispositivi** compare ogni unità con la sua lettera, con il nome che ha in Esplora file, per esempio `Dati (D:)`; ci sono anche le unità di rete. Chiavette USB, schede di memoria e dischi ottici hanno **Espelli**; per un’unità di rete lo stesso pulsante la disconnette. Windows rifiuta l’espulsione finché un programma ha ancora un file aperto sull’unità. |
| **Apri con** | I programmi che «Apri con» di Esplora file propone per il file, comprese le app del Microsoft Store. |
| SMB tramite `/Volumes` | Su Windows Manta non collega ancora da sé le condivisioni SMB. Collega la condivisione come unità di rete in Esplora file; compare allora in **Dispositivi**. |
| Spotlight («Questo Mac») | **Questo computer** interroga l’indice di Ricerca di Windows, quello in cui cercano il menu Start ed Esplora file: solo i nomi, non i contenuti. Se l’indice non può essere interrogato (il servizio è disattivato), Manta cerca nella cartella Inizio. |
| Tag | I tag sono conservati insieme al file, con lo stesso contenuto del Mac, in un flusso di dati con nome di NTFS. Le unità senza questi flussi (FAT, exFAT) non conservano i tag. La barra laterale mostra i tag che Manta ha visto sui file. La ricerca di un tag in **Questo computer** percorre la cartella Inizio. Vedi [Tag](05-dateien.md#tags). |
| Copiare e incollare file (⌘C, ⌘X, ⌘V) | Manta condivide gli appunti con Esplora file: ciò che copi o tagli in Manta si può incollare in Esplora file, e viceversa. |
| Trascinare in altri programmi | Funziona per file e cartelle locali: in Esplora file, sul desktop o in una finestra di posta. Se copiare o spostare lo decide la destinazione, come per un trascinamento da Esplora file: sposta sulla stessa unità, copia su un’altra; Ctrl e Maiusc cambiano la scelta. |
| iCloud Drive, Google Drive, OneDrive, Dropbox | In **Cloud** Manta mostra le cartelle dei programmi di sincronizzazione configurati sul tuo computer: OneDrive (personale e aziendale), Dropbox, Google Drive per desktop (la sua unità con il nome «Google Drive»), iCloud per Windows (la cartella `iCloudDrive` nella tua cartella utente), Box Drive (la cartella `Box` nello stesso posto) e Nextcloud. |
| Terminale con la tua shell di login | PowerShell: PowerShell 7 (`pwsh`) se è installato, altrimenti Windows PowerShell, presente in ogni Windows. |
| Azioni rapide con `/bin/sh` | Le azioni rapide vengono eseguite con Windows PowerShell. Le azioni incluse usano ciò che Windows offre; i tuoi comandi in `actions.json` vanno scritti per PowerShell. Vedi [Azioni rapide](14-plugins.md#schnellaktionen). |
| Sandbox di macOS per i plug-in | Una protezione propria, con i mezzi di Windows; vedi [La sandbox dei plug-in su Windows](#sandbox-windows). |
| La finestra della password di macOS per **Apri come amministratore** | Il Controllo dell’account utente di Windows chiede se Manta può apportare modifiche al dispositivo. Con un account senza diritti di amministratore chiede le credenziali di un amministratore. Vedi [Aprire come amministratore](04-navigation.md#administrator). |
| Carico di sistema | CPU e memoria; non c’è il carico della GPU. |
| Log e rapporti di crash in `~/Library/Logs/Manta` | `%LOCALAPPDATA%\Manta\logs` |
| Impostazioni in `~/Library/Application Support/Manta` | `%APPDATA%\Manta` |

## La sandbox dei plug-in su Windows {#sandbox-windows}

Anche su Windows i plug-in esterni girano con restrizioni, ma in modo diverso dal Mac e da Linux (vedi [Sicurezza](15-eigene-plugins.md#sicherheit)):

- **Sempre:** il plug-in gira in un job (oggetto processo) tutto suo. Termina quando termina Manta e non raggiunge né gli appunti, né il desktop, né le finestre degli altri programmi.
- **Senza il permesso di modificare i file:** il plug-in gira con livello di integrità basso. Windows gli nega allora ogni scrittura nei tuoi file e nelle tue impostazioni; può scrivere solo nella propria cartella dei dati.
- **Senza il permesso di eseguire altri programmi:** il job ammette un solo processo; il plug-in non può avviare nessun altro programma.

> [!WARNING]
> Ci sono due cose che Windows non può impedire a un plug-in: anche senza il permesso di leggere i tuoi file, un plug-in può leggere tutti i file che puoi leggere tu. E anche senza il permesso di usare la rete, raggiunge la rete. Le impostazioni e il log del plug-in lo dicono. Su Windows, a maggior ragione, installa solo plug-in di cui ti fidi.

I plug-in per Node e Python e gli script per il prompt dei comandi girano così. Windows PowerShell non si avvia né con livello di integrità basso né con un solo processo: un plug-in scritto in questo linguaggio deve dichiarare i permessi `write_files` e `run_programs`.

## Che cosa non c’è su Windows {#fehlt-windows}

Queste funzioni dipendono da macOS o non sono ancora state realizzate per Windows:

- Visualizzazione rapida di Apple e, con essa, l’impostazione di ciò che apre la barra spaziatrice; l’anteprima integrata non sfoglia i PDF e non riproduce i video
- il collegamento di condivisioni SMB in Manta, nemmeno tramite un percorso UNC come `\\server\condivisione`
- lo stato di sincronizzazione dei singoli file cloud (i contrassegni, «solo nel cloud»), **Scarica ora** e **Rimuovi download**
- nella finestra Informazioni: **Bloccato**, **Nascosto** e il commento di Spotlight
- il plug-in **Strumenti immagine** (le azioni rapide incluse ridimensionano e convertono)
- l’impostazione **Gestore file predefinito** e la relativa domanda all’avvio
- il carico della GPU in Carico di sistema
- nel plug-in **Dimensioni cartelle**: lo spazio occupato su disco e il conteggio dei collegamenti fisici una sola volta
- **Espelli** per i dischi rigidi esterni
- nel terminale con PowerShell: la visualizzazione delle azioni sui file ([Azioni sui file nel terminale](11-terminal.md#dateiaktionen)) e il mantenimento di una shell mentre il pannello si trova in un’altra posizione
- il trascinamento di file di un server fuori dalla finestra in altri programmi
- una barra dei menu
- una firma del codice per il programma di installazione (da qui l’avviso di SmartScreen)

## Aggiornamenti {#updates-windows}

Anche su Windows Manta riceve gli aggiornamenti da manta-filemanager.com, da un elenco proprio per Windows. Come vieni a sapere di un aggiornamento e come lo installi è descritto in [Aggiornamenti](17-updates.md). Durante l’installazione Manta scarica il nuovo programma di installazione e ne verifica dimensione, checksum e firma. Poi si chiude; il programma di installazione gira senza finestre, sostituisce i file nella cartella di installazione e riavvia Manta. Non chiede un amministratore. Alla fine il programma di installazione scaricato viene eliminato.

Se il programma di installazione fallisce, si riavvia il Manta ancora installato. Un aggiornamento per un altro sistema non viene mai installato.

Funziona solo con un Manta installato con il programma di installazione. Una cartella del programma copiata o un Manta compilato da te non si aggiornano: scarica allora il programma di installazione dal sito web.

## Che cosa usa Manta del sistema {#system-windows}

| Componente di Windows o programma | A che cosa serve |
|---|---|
| Windows PowerShell (parte di Windows) | il terminale, le azioni rapide, la ricerca **Questo computer**, l’installazione degli aggiornamenti |
| Ricerca di Windows (il servizio di indicizzazione) | la ricerca **Questo computer** |
| Gestione credenziali | salvare le password |
| Controllo dell’account utente | **Apri come amministratore** |
| Cestino | **Sposta nel Cestino**, **Rimetti**, **Svuota il Cestino…** |
| la shell di Windows (come in Esplora file) | miniature, icone dei file, **Apri con**, trascinare in altri programmi |
| `docker`, `kubectl` | container e pod nella barra laterale |
