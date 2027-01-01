# Manta on Windows {#windows}

Manta is also available for Windows: for Windows 10 and Windows 11 on computers with a 64-bit Intel/AMD processor (x64). This chapter explains how to install Manta there and what differs from the Mac. All other chapters still apply; where they name a Mac key or a Mac term, the [table of keys](#tasten-windows) helps.

> [!NOTE]
> The Windows edition is a first version. What it still lacks is listed under [What isn't there on Windows](#fehlt-windows).

## Installing and starting {#installieren-windows}

Manta for Windows comes as an installer, `Manta-<version>-x64-setup.exe`.

1. Double-click the installer.
2. The installer isn't code-signed. Windows SmartScreen may therefore say "Windows protected your PC". Click **More info**, then **Run anyway**.
3. Follow the installer. It installs Manta for your user account only (into `%LOCALAPPDATA%\Programs\Manta`), so it doesn't ask for an administrator. It creates a desktop shortcut only if you tick the box.
4. Start Manta from the Start menu – or leave the box for launching Manta ticked on the last page.

The installer is available in English, German, Spanish, French, Italian and Russian. Manta itself speaks all seven languages ([Settings](16-einstellungen.md#sprache)).

To remove Manta, use the Windows settings for installed apps (the entry "Manta"). Your settings in `%APPDATA%\Manta` are left in place.

> [!IMPORTANT]
> Only a Manta that was installed with the installer can update itself ([Updates](#updates-windows)). A copied program folder can't.

## Symbol style: Standard or Apple {#symbolstil-windows}

On Windows, Manta shows shortcuts with key names (**Ctrl+Shift+P**) and neutral terms ("file manager", "This Computer", "password store"). That is the symbol style **Standard**.

If you would like it to look like on the Mac, switch to **Apple**: then ⌘ ⇧ ⌥ ⌃ and terms such as "Finder" and "Keychain" appear.

- **Settings** → **Symbol style**, or
- command palette → **Symbol Style: Standard** / **Symbol Style: Apple**.

The change takes effect immediately and survives a restart. It only changes what is shown: on Windows the shortcuts themselves are on **Ctrl** in both styles.

## Keys {#tasten-windows}

The Mac's symbols stand for these keys on Windows:

| On the Mac | On Windows |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P (command palette) | Ctrl+Shift+P |
| ⌃⌘T (**Add Folder to Favorites**) | Ctrl+Alt+B |

⌘ and ⌃ are the same key on Windows. That is why **Add Folder to Favorites** has a shortcut of its own; otherwise it would have hidden **New Tab**.

Manta has no menu bar on Windows. Commands this manual names in a menu (for example **Help** → **Report an Issue…** or **Manta** → **Check for Updates…**) are in the command palette (**Ctrl+Shift+P**).

## Paths {#pfade-windows}

In the panes, Manta writes paths with forward slashes on every system: `C:\Users\anna` appears there as `/C:/Users/anna`. The top level `/` lists the drives of this PC.

**Go to Path…** takes both spellings, so `C:\Users\anna` works too, the way Explorer and the terminal write it.

## What works differently {#anders-windows}

| On the Mac | On Windows |
|---|---|
| The Finder's Trash | The Windows Recycle Bin, the same one as in Explorer: what Manta puts there can be restored there, and the other way round. In Manta's **Trash**, **Put Back** returns an item to its old place; if the place is taken, it stays in the Recycle Bin and nothing is replaced. **Trash** in the sidebar shows the Recycle Bin of the system drive; the bins of other drives are emptied in Explorer. Network drives have no Recycle Bin: there Manta offers to delete instead, as on a server. |
| Keychain | The Windows Credential Manager. Manta's entries are listed in the Control Panel under "Windows Credentials". |
| Quick Look | Manta's built-in preview: it shows text files and images. For other files (PDFs, videos) it says what the file is; Return opens the default program. See [Built-in preview](06-schnellansicht.md#integrierte-vorschau). |
| Thumbnails and file icons | Come from Windows and are the same as in Explorer. PDFs, videos and documents have a thumbnail when a program is installed that gives Windows one for that type. |
| Volumes under `/Volumes` | **Devices** lists every drive with its letter, named as in Explorer, for example `Data (D:)`; network drives are listed too. USB sticks, memory cards and discs have **Eject**; for a network drive the same button disconnects it. Windows refuses to eject while a program still has a file open on the drive. |
| **Open With** | The programs Explorer's own "Open with" offers for the file, apps from the Microsoft Store included. |
| SMB via `/Volumes` | On Windows, Manta doesn't connect SMB shares itself yet. Connect the share as a network drive in Explorer; it then appears under **Devices**. |
| Spotlight ("This Mac") | **This Computer** asks the index of Windows Search, the one the Start menu and Explorer search in: names only, no contents. If the index can't be asked (the service is off), Manta searches the home folder. |
| Tags | Tags are kept at the file, with the same contents as on the Mac, in a named data stream of NTFS. Drives without such streams (FAT, exFAT) can't keep tags. The sidebar shows the tags Manta has seen on files. A search for a tag on **This Computer** walks the home folder. See [Tags](05-dateien.md#tags). |
| Copying and pasting files (⌘C, ⌘X, ⌘V) | Manta shares the clipboard with Explorer: what you copy or cut in Manta can be pasted in Explorer, and the other way round. |
| Dragging into other programs | Works for local files and folders: into Explorer, onto the desktop or into a mail window. Whether it copies or moves is decided by the target, as for a drag from Explorer: move on the same drive, copy to another one; Ctrl and Shift change it. |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Under **Cloud**, Manta shows the folders of the sync programs set up on your computer: OneDrive (personal and business), Dropbox, Google Drive for desktop (its drive with the name "Google Drive"), iCloud for Windows (the `iCloudDrive` folder in your user folder), Box Drive (the `Box` folder there) and Nextcloud. |
| Terminal with your login shell | PowerShell: PowerShell 7 (`pwsh`) if it is installed, otherwise the Windows PowerShell every Windows has. |
| Quick Actions with `/bin/sh` | Quick Actions run with Windows PowerShell. The bundled actions use what Windows brings along; write your own commands in `actions.json` for PowerShell. See [Quick Actions](14-plugins.md#schnellaktionen). |
| The macOS plugin sandbox | A protection of its own with the means Windows has; see [The plugin sandbox on Windows](#sandbox-windows). |
| The macOS password dialog for **Open as Administrator** | Windows User Account Control asks whether Manta may make changes to the device. With an account without administrator rights it asks for an administrator's sign-in. See [Open as Administrator](04-navigation.md#administrator). |
| System Load | CPU and memory; there is no GPU load. |
| Log and crash reports in `~/Library/Logs/Manta` | `%LOCALAPPDATA%\Manta\logs` |
| Settings in `~/Library/Application Support/Manta` | `%APPDATA%\Manta` |

## The plugin sandbox on Windows {#sandbox-windows}

External plugins run restricted on Windows too, but differently from the Mac and Linux (see [Security](15-eigene-plugins.md#sicherheit)):

- **Always:** the plugin runs in a job of its own. It ends when Manta ends, and it can't reach the clipboard, the desktop or other programs' windows.
- **Without the permission to change files:** the plugin runs at low integrity. Windows then refuses every write to your files and settings; it can only write to its own data folder.
- **Without the permission to run other programs:** the job allows one process only; the plugin can't start another program.

> [!WARNING]
> Windows can't keep a plugin from two things: even without the permission to read your files, a plugin can read every file you can read. And even without the permission to use the network, it reaches the network. Settings and the plugin's log say so. On Windows in particular, only install plugins you trust.

Plugins for Node and Python and scripts for the command prompt run this way. Windows PowerShell starts neither at low integrity nor with a single process: a plugin written in it has to declare the permissions `write_files` and `run_programs`.

## What isn't there on Windows {#fehlt-windows}

These features depend on macOS or haven't been built for Windows yet:

- Apple's Quick Look, and with it the setting for what Space opens; the built-in preview doesn't page through PDFs and doesn't play videos
- connecting SMB shares in Manta, not by a UNC path such as `\\server\share` either
- the sync state of single cloud files (the badges, "only in the cloud"), **Download Now** and **Remove Download**
- in the Info window: **Locked**, **Hidden** and the Spotlight comment
- the **Image Tools** plugin (the bundled Quick Actions resize and convert)
- the **Default file manager** setting and the question about it at launch
- the GPU load in System Load
- in the **Folder Sizes** plugin: the size on disk, and counting hard links only once
- **Eject** for external hard disks
- in the terminal with PowerShell: showing file actions ([File actions in the terminal](11-terminal.md#dateiaktionen)) and keeping a shell while the pane is at another place
- dragging server files out of the window into other programs
- a menu bar
- a code signature for the installer (hence the SmartScreen message)

## Updates {#updates-windows}

On Windows, too, Manta gets its updates from manta-filemanager.com, from a list of its own for Windows. How you hear about an update and install it is described in [Updates](17-updates.md). When installing, Manta downloads the new installer and checks its size, checksum and signature. Then it quits; the installer runs without windows, replaces the files in the installation folder and starts Manta again. It doesn't ask for an administrator. Afterwards the downloaded installer is deleted.

If the installer fails, the Manta that is still installed starts again. An update for another system is never installed.

This only works with a Manta that was installed with the installer. A copied program folder or a Manta you built yourself doesn't update itself: download the installer from the website then.

## What Manta uses from the system {#system-windows}

| Part of Windows, or program | What for |
|---|---|
| Windows PowerShell (part of Windows) | the terminal, Quick Actions, the **This Computer** search, installing updates |
| Windows Search (the indexing service) | the **This Computer** search |
| Credential Manager | storing passwords |
| User Account Control | **Open as Administrator** |
| Recycle Bin | **Move to Trash**, **Put Back**, **Empty Trash…** |
| the Windows shell (as in Explorer) | thumbnails, file icons, **Open With**, dragging into other programs |
| `docker`, `kubectl` | containers and pods in the sidebar |
