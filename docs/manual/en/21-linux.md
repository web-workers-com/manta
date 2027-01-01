# Manta on Linux {#linux}

Manta is also available for Linux: as an AppImage for computers with a 64-bit Intel/AMD processor (x86_64) and glibc 2.36 or later, built and checked for Linux Mint 22 and Ubuntu 24.04 with X11. This chapter explains how to start Manta there and what differs from the Mac. All other chapters still apply; where they name a Mac key or a Mac term, the [table of keys](#tasten-linux) helps.

## Installing and starting {#installieren-linux}

There are two ways: as a **package** from Manta's package source, so that new versions arrive with your system's updates; or as an **AppImage**, a single file that updates itself.

### As a package {#paket-linux}

Debian 12 or later, Ubuntu 24.04 or later, Linux Mint 22 or later:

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

Manta is then in the applications menu. In a terminal the command is `manta-filemanager`; it takes folders and files as arguments. The package source is signed, and your system checks the signature with every installation and update. openSUSE asks the first time whether to trust the key.

### As an AppImage {#appimage-linux}

The AppImage is a single file. Nothing is installed.

1. Put `Manta-<version>-x86_64.AppImage` into a folder you own, for example `~/Applications`.
2. Make the file executable: in the file manager through the file's properties (permissions), or with `chmod +x Manta-*.AppImage` in a terminal.
3. Double-click it.

Manta takes folders and files as arguments: `./Manta-<version>-x86_64.AppImage ~/Documents` opens the folder; a file is shown in its folder.

The AppImage bundles no libraries: Manta loads X11, xkbcommon and OpenGL from the system, like every desktop program. It doesn't run on systems with a glibc older than 2.36 (Ubuntu 22.04, for example). Some features use programs of the system when they are there; see [What Manta uses from the system](#voraussetzungen-linux).

> [!IMPORTANT]
> Keep the AppImage in a folder you may write to. Only then can Manta update itself ([Updates](#updates-linux)).

## Symbol style: Standard or Apple {#symbolstil}

On Linux, Manta shows shortcuts with key names (**Ctrl+Shift+P**) and neutral terms ("file manager", "This Computer", "password store"). That is the symbol style **Standard**.

If you would like it to look like on the Mac, switch to **Apple**: then ⌘ ⇧ ⌥ ⌃ and terms such as "Finder" and "Keychain" appear.

- **Settings** → **Symbol style**, or
- command palette → **Symbol Style: Standard** / **Symbol Style: Apple**.

The change takes effect immediately and survives a restart. It only changes what is shown: on Linux the shortcuts themselves are on **Ctrl** in both styles.

## Keys {#tasten-linux}

The Mac's symbols stand for these keys on Linux:

| On the Mac | On Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P (command palette) | Ctrl+Shift+P |
| ⌃⌘T (**Add Folder to Favorites**) | Ctrl+Alt+B |

⌘ and ⌃ are the same key on Linux. That is why **Add Folder to Favorites** has a shortcut of its own; otherwise it would have hidden **New Tab**.

Manta has no menu bar on Linux. Commands this manual names in a menu (for example **Help** → **Report an Issue…** or **Manta** → **Check for Updates…**) are in the command palette (**Ctrl+Shift+P**).

## What works differently {#anders}

| On the Mac | On Linux |
|---|---|
| The Finder's Trash | The desktop's trash, the same one as in Nemo, Nautilus, Dolphin or Thunar: what Manta puts there can be restored there, and the other way round. In the Trash, **Put Back** returns an item to its old place; if the place is taken, it stays in the trash and nothing is replaced. The sidebar shows the trash of your home folder; the trashes of other drives are emptied in the desktop's file manager. |
| Keychain | The desktop's password store through the Secret Service (GNOME Keyring or KWallet, for example). If none is running, Manta stores nothing and asks for the password with every connection. |
| Quick Look | Manta's built-in preview. For local PDFs, videos and documents it shows the picture the desktop's thumbnailer makes (the first page or a still), if there is one. It can't page through or play; for that, Return opens the default program. |
| Volumes under `/Volumes` | **Devices** lists network shares, whatever is mounted under `/media`, `/run/media` and `/mnt`, and other partitions. Removable media have **Eject**. |
| **Open With** | The programs the desktop knows for the file type (desktop entries, asked through `gio`). |
| SMB via `/Volumes` | SMB via GVfs (`gio mount`), as in the desktop's file manager. Manta uses a share that is already mounted there; a share Manta mounted is unmounted again when you disconnect. |
| Spotlight ("This Mac") | **This Computer** asks the `locate` database (plocate or mlocate): names only, no contents, and only as current as that database. Without `locate`, Manta searches the home folder. |
| Tags | Tags are kept at the file, in the same extended attribute as on the Mac (on Linux in the `user.` namespace). File systems without extended attributes (FAT, exFAT) can't keep tags. The sidebar shows the tags Manta has seen on files. A search for a tag on **This Computer** walks the home folder. See [Tags](05-dateien.md#tags). |
| Copying and pasting files (⌘C, ⌘V) | Between Manta and other programs, files travel as text: Manta puts their paths on the clipboard, and text that names existing files (paths or `file://` URLs) is pasted as those files. |
| Dragging into other programs | Works on X11, for local files and folders: copy, or move while holding Shift. In a Wayland session the drag stays inside Manta's window. |
| The macOS plugin sandbox | bubblewrap (`bwrap`). If it is missing or doesn't work, plugins run without a sandbox, and Settings says so. |
| The macOS password dialog for **Open as Administrator** | polkit: the desktop asks for the password in its own dialog (`pkexec`). If polkit is missing, Manta says so. See [Open as Administrator](04-navigation.md#administrator). |
| iCloud Drive, Google Drive, OneDrive, Dropbox | Under **Cloud**, Manta shows the folders of the sync programs set up on your computer: Dropbox (the official client), OneDrive (the open-source `onedrive` client), Nextcloud, and a Google Drive the desktop has mounted through its online accounts. |
| System Load | CPU and memory; there is no GPU load. |
| Log and crash reports in `~/Library/Logs/Manta` | `~/.local/share/Manta/logs` |
| Settings in `~/Library/Application Support/Manta` | `~/.config/Manta` |

## What isn't there on Linux {#fehlt}

These features depend on macOS or haven't been built for Linux yet:

- iCloud Drive and Box (there is no Box client for Linux)
- the sync state of single cloud files (the badges, "only in the cloud"), **Download Now** and **Remove Download**
- Apple's Quick Look, and with it the setting for what Space opens; the built-in preview doesn't page through PDFs and doesn't play videos
- in the Info window: **Locked**, **Hidden** and the Spotlight comment
- the **Image Tools** plugin (the bundled Quick Actions resize and convert with ImageMagick)
- file icons from the system: files show Manta's own symbols
- the **Default file manager** setting and the question about it at launch
- the GPU load in System Load
- a file clipboard in the file managers' own formats (today file paths travel as text)
- dragging server files out of the window into other programs
- a menu bar

## Updates {#updates-linux}

If you installed Manta as a [package](#paket-linux), new versions arrive with your system's updates, and Manta doesn't look for them itself. The rest of this section is about the AppImage.

On Linux, too, Manta gets its updates from manta-filemanager.com, from a list of its own for Linux. How you hear about an update and install it is described in [Updates](17-updates.md). When installing, Manta downloads the new AppImage, checks its size, checksum and signature, and replaces the file it was started from. It moves the old file to the trash (or deletes it if that isn't possible). Then it restarts.

This only works when Manta runs as an AppImage and may write to the file's folder; Manta never asks for a password for it. If the AppImage is in a read-only folder, move it to a folder you own (`~/Applications`, for example) and start it from there. An update for another system is never installed.

If you build Manta yourself, you can enter a source of your own with its public key in `~/.config/Manta/update-feed.json`; it then replaces the built-in one:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

How to run such a source is described in `docs/updates.md` in the source code.

## What Manta uses from the system {#voraussetzungen-linux}

If one of these programs is missing, only the feature next to it is missing.

| Program | What for |
|---|---|
| `gio` and GVfs with its SMB and FUSE parts (`gvfs-backends`, `gvfs-fuse`) | SMB shares, **Open With**, the trash from plugins and for the old AppImage after an update |
| `udisksctl` (UDisks), else `gio` or `umount` | ejecting |
| a Secret Service (e.g. `gnome-keyring`) | storing passwords |
| the desktop's thumbnailers, else `pdftoppm` (poppler-utils) and `ffmpegthumbnailer` | thumbnails and the built-in preview for PDFs and videos |
| `bwrap` (bubblewrap) | sandbox for plugins |
| `pkexec` (polkit) and the desktop's password dialog (a polkit agent) | **Open as Administrator** |
| `locate` (plocate or mlocate) | the **This Computer** search |
| `docker`, `kubectl` | containers and pods in the sidebar |
| ImageMagick, `zip`, `unzip`, `xclip` (`wl-copy` on Wayland) | the bundled Quick Actions |
