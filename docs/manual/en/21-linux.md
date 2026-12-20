# Manta on Linux {#linux}

Manta also runs on Linux (built and checked for Linux Mint 22 and Ubuntu 24.04 with X11, 64-bit Intel/AMD). This chapter explains how to start it there and what differs from the Mac. All other chapters still apply; where they name a Mac key or a Mac term, the [table of keys](#tasten-linux) helps.

> [!NOTE]
> The Linux version is a separate port and does not come from Manta's author. Please don't report its bugs to the original project.

## Installing and starting {#installieren-linux}

Manta for Linux is a single file, an **AppImage**.

1. Put `Manta-…-x86_64.AppImage` into a folder you own, for example `~/Applications`.
2. Make the file executable: right-click → **Properties** → **Permissions** → **Allow executing file as program**, or `chmod +x Manta-*.AppImage` in a terminal.
3. Double-click it.

Manta takes folders and files as arguments: `./Manta-….AppImage ~/Documents` opens the folder; a file is shown in its folder.

Manta needs nothing beyond what a desktop already has (X11, OpenGL, a font). Some features use programs of the system when they are there; see [What Manta uses from the system](#voraussetzungen-linux).

## Symbol style: Standard or Apple {#symbolstil}

On Linux, Manta shows shortcuts with key names (**Ctrl+Shift+P**) and neutral terms ("file manager", "This Computer", "password store"). That is the symbol style **Standard**.

If you would like it to look like on the Mac, switch to **Apple**: then ⌘ ⇧ ⌥ ⌃ and terms such as "Finder" and "Keychain" appear.

- **Settings** → **Symbol style**, or
- command palette → **Symbol Style: Standard** / **Symbol Style: Apple**.

The change takes effect immediately and survives a restart. It only changes what is shown: on Linux the shortcuts themselves are on **Ctrl** in both styles.

## Keys {#tasten-linux}

This manual writes shortcuts with the Mac's symbols. On Linux:

| In the manual | On Linux |
|---|---|
| ⌘ | Ctrl |
| ⌃ | Ctrl |
| ⇧ | Shift |
| ⌥ | Alt |
| ⇧⌘P (command palette) | Ctrl+Shift+P |
| ⌃⌘T (Add to Favorites) | Ctrl+Alt+B |

⌘ and ⌃ are the same key on Linux. That is why **Add to Favorites** has a shortcut of its own; otherwise it would have hidden **New Tab**.

## What works differently {#anders}

| On the Mac | On Linux |
|---|---|
| The Finder's Trash | The desktop's trash (the same one as in Nemo or Nautilus). New: **Put Back** returns an item to its old place. If the place is taken, it stays in the trash. |
| Keychain | The desktop's password store (GNOME Keyring, KWallet, KeePassXC). If none is running, Manta asks for the password with every connection and stores nothing. |
| Quick Look | Manta's own quick view. For PDFs, videos and documents it shows the first page or a still; to page through or play, Return opens the default program. |
| Volumes under `/Volumes` | Mounted drives, data partitions and network shares under **Devices**, with **Eject** for removable media. |
| **Open With** | The programs the desktop knows for the file type. |
| SMB via `/Volumes` | SMB via GVfs, as in the desktop's file manager. Manta also uses shares mounted there. |
| Spotlight ("This Mac") | **This Computer** asks the `locate` database: names only, at most a day old. Without `locate`, Manta searches the home folder. |
| The macOS plugin sandbox | bubblewrap (`bwrap`). Without it, plugins run without a sandbox, and Settings says so. |
| Dragging into other programs | Works on X11: copy, or move while holding Shift. |
| OneDrive, Dropbox, Google Drive | Manta shows the folders of the sync programs set up on your computer (Dropbox, `onedrive`, Nextcloud, a Google Drive mounted by the desktop). |
| System load | CPU and memory; there is no GPU load. |

## What isn't there on Linux {#fehlt}

These features depend on macOS and are hidden on Linux:

- Finder tags, iCloud Drive and Box
- **Locked**, **Hidden** and the Spotlight comment in the Info window
- the sync state of single cloud files ("only in the cloud") and **Download Now**
- the **Image Tools** plugin (the quick actions resize and convert with ImageMagick)
- **Report a Bug** and **Suggest an Idea** (the forms belong to the original project)
- file icons from macOS

## Updates {#updates-linux}

On Linux, too, Manta gets its updates from manta-filemanager.com: it downloads the new AppImage, checks its size, checksum and signature, and replaces the file it was started from. This only works when Manta runs as an AppImage and may write to its folder. An update for the Mac is never downloaded.

If you build Manta yourself, you can enter a source of your own in `~/.config/Manta/update-feed.json`; it then replaces the built-in one:

```json
{
  "feed_url": "https://example.org/manta-linux/update.json",
  "public_key": "…"
}
```

How to run such a source is described in `docs/updates.md` in the source code.

## What Manta uses from the system {#voraussetzungen-linux}

If one of these programs is missing, only the feature next to it is missing; Manta then says what is missing.

| Program | What for |
|---|---|
| `gio`, `gvfs-backends`, `gvfs-fuse` | SMB shares, ejecting, trash from plugins |
| a Secret Service (e.g. `gnome-keyring`) | storing passwords |
| `pdftoppm` (poppler-utils), `ffmpegthumbnailer` | thumbnails for PDFs and videos |
| `bwrap` (bubblewrap) | sandbox for plugins |
| `locate` (plocate) | the **This Computer** search |
| `docker`, `kubectl` | containers and pods in the sidebar |
| ImageMagick, `zip`, `unzip`, `xclip` | the bundled quick actions |

Most of them are already installed on Linux Mint.
