<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="packaging/icon/manta/wordmark/manta-wordmark-a-dark@2x.png">
    <img src="packaging/icon/manta/wordmark/manta-wordmark-a@2x.png" alt="Manta" width="300">
  </picture>
</p>

<p align="center">
  <strong>A fast multi-pane file manager and remote file client for macOS, Linux and Windows, written in Rust.</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-blue.svg" alt="Licence: MIT"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey.svg" alt="Platforms: macOS, Linux, Windows">
  <img src="https://img.shields.io/badge/Rust-stable-orange.svg?logo=rust" alt="Rust">
  <a href="https://github.com/web-workers-com/manta/releases"><img src="https://img.shields.io/github/v/release/web-workers-com/manta" alt="Latest release"></a>
</p>

<p align="center">
  <a href="#macos"><strong>macOS</strong></a> ·
  <a href="#linux"><strong>Linux</strong></a> ·
  <a href="#windows"><strong>Windows</strong></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="https://manta-filemanager.com/">Website</a> ·
  <a href="https://manta-filemanager.com/manual/en/">Manual</a> ·
  <a href="docs/plugins.md">Plugins</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

![Manta in dark mode with three panes: a Google Drive folder with sync badges, a Docker container with a terminal below it, and a Git repository with the Git panel open; the status bar shows a running copy and CPU, GPU and RAM load](docs/images/readme-full.png)

Manta brings your computer, servers, containers and cloud folders into one window, with as many
panes as you need. It runs on **macOS, Linux and Windows** and is free and open source: no ads,
no tracking, no account. Manta collects no usage data; it only goes online for the connections
you open yourself and to check for updates.

## Choose your system

| Your system | Install | Everything about it |
|---|---|---|
| **macOS** 11+, Apple silicon | [Download Manta.dmg](https://manta-filemanager.com/download/Manta.dmg) | [→ macOS](#macos) |
| **Linux** x86-64 | [Debian, Ubuntu, Mint](#debian-ubuntu-linux-mint) · [Fedora](#fedora) · [openSUSE](#opensuse-tumbleweed) · [AppImage](#appimage-every-other-distribution) | [→ Linux](#linux) |
| **Windows** 10+, x64 | [Download the installer](https://manta-filemanager.com/download/Manta-x64-setup.exe) | [→ Windows](#windows) |

All versions are under [Releases](https://github.com/web-workers-com/manta/releases).

## Features

Manta uses what each system offers: its trash, its password store, its "Open With". Where a
feature exists on one system only, the list says so. Shortcuts are given as on the Mac; on Linux
and Windows ⌘ is Ctrl, ⌥ is Alt and ⇧ is Shift.

**Panes and views**
- Any number of panes side by side, each with tabs, history, a breadcrumb path bar, filter,
  sorting and hidden files; panes, tabs and widths come back at the next launch; the
  mouse's thumb buttons go back and forward
- Four views per pane: Icons (with thumbnails), List, Columns and Gallery
- Command palette (⇧⌘P) with every action and its shortcut, Go to Path (⇧⌘G), and a full
  menu bar generated from the same commands
- Local folders refresh by themselves when other apps change them
- Drives, USB sticks and network drives in the sidebar, removable ones with an eject button

![Manta in light mode with two local panes side by side and the sidebar with Favorites, Locations, Devices and Servers](docs/images/readme-overview.png)

**Servers, containers and cloud**
- SFTP (password, key or ssh-agent; host keys checked against `~/.ssh/known_hosts`), FTP and
  FTPS (explicit TLS)
- WebDAV over HTTPS or HTTP (Basic and Digest sign-in, Nextcloud / ownCloud presets,
  resumable downloads, server-side copy)
- SMB shares: connected by Manta on macOS (NetFS) and Linux (GVfs); on Windows, network drives
  connected in Explorer show up under Devices
- Amazon S3 and S3-compatible storage (Cloudflare R2, MinIO, Backblaze B2, Wasabi,
  DigitalOcean Spaces, Hetzner)
- Docker containers and Kubernetes pods as folders, through the `docker` / `kubectl` CLIs;
  start, restart and stop Docker containers from the sidebar
- The folders of Google Drive, OneDrive, Dropbox, Box, iCloud Drive and others, as far as the
  provider's app syncs them on your system; on macOS also with download state and "Download
  now" / "Remove download"
- Free space in the status bar: the disk, a server's disk (SFTP, SMB) or the WebDAV quota
- Passwords, key passphrases and S3 secret keys are kept in the system's password store: the
  macOS Keychain, the Secret Service on Linux, the Windows Credential Manager

**Files**
- Background transfer queue for copy, move and delete across all backends, with progress,
  conflict policies, pause and resume; transfers survive network drops and restarts and
  continue each file where it stopped
- Drag and drop between panes and to and from other apps (copy by default)
- Archives as folders: zip, tar and compressed tars open right in the pane (read-only);
  Compress… creates zip, tar.gz, tar.xz or tar.zst
- Move to the system's trash or Recycle Bin, with Put Back; a quick view with Space (Apple's
  Quick Look on macOS, Manta's own preview on Linux and Windows)
- New Folder (⇧⌘N) and New File (⌥⌘N), also in the context menu (right-click a folder to
  create inside it); click a selected item again to rename it in place
- Undo (⌘Z) and Redo (⇧⌘Z) for Move to Trash, rename and new items
- Folder compare and sync, folder sizes (kept across restarts, updated live), a Disk Usage
  treemap, batch rename with a live preview and Undo, duplicate finder

**Built-in tools**
- A terminal below each pane that follows the pane in both directions, locally, in
  containers and over SSH
- Git status badges, Markdown preview, Quick Actions (your own shell commands for the
  selection), Project Info (scripts of Laravel, npm, Cargo, Make … projects), System
  Load in the status bar and, on macOS, Image Tools
- A plugin system: write your own plugins in any language ([Plugins](#plugins))

**On your system**
- Key names (Ctrl+Shift+P) and neutral terms on Linux and Windows, or the Mac's symbols and terms
  if you prefer them (Settings → Symbol style)
- On macOS Manta can become the default file manager ("Show in Finder" in other apps opens Manta)
- Light and dark appearance with accent colours, and a UI in seven languages: English,
  German, Simplified Chinese, Spanish, French, Italian and Russian
- Signed, verified in-app updates ([docs/updates.md](docs/updates.md))

The [user manual](https://manta-filemanager.com/manual/en/) describes every feature
(source: [docs/manual/en/](docs/manual/en/)); keyboard shortcuts are in
[its shortcuts chapter](docs/manual/en/18-tastenkuerzel.md).

## macOS

macOS 11 (Big Sur) or later on a Mac with Apple silicon (M1 or later).

### Install on macOS

1. Download [Manta.dmg](https://manta-filemanager.com/download/Manta.dmg) and open it.
2. Drag **Manta** onto **Applications** and start it from there (only then can Manta update
   itself and become your default file manager).
3. macOS blocks the first launch once; the next section shows how to open Manta anyway.

### First launch on macOS

Manta is not notarized by Apple, so macOS blocks the first launch with a message such as
"“Manta” Not Opened". To open it anyway:

1. Click **Done** in the message (not "Move to Trash").
2. Open **System Settings** → **Privacy & Security**.
3. Scroll down to the **Security** section, where there is a note about Manta.
4. Click **Open Anyway** and confirm with your password or Touch ID.

On macOS versions before macOS 15, Control-click Manta in Finder and choose **Open** instead.
You only need to do this once. See
[Getting Started](docs/manual/en/01-erste-schritte.md#gatekeeper) in the manual.

### Updates on macOS

Manta looks for a new version itself and installs it when you agree.

### Build on macOS

You need Rust via [rustup](https://rustup.rs/) and the Xcode Command Line Tools
(`xcode-select --install`). `cargo run -p manta` starts Manta from the source
([more](#building-from-source)). To build `Manta.app` and a drag-to-install disk image:

```sh
scripts/build-release.sh        # → dist/Manta.app and dist/Manta-<version>.dmg
```

It builds for Apple silicon by default (`MANTA_ARCHS=arm64`; `universal`, `x86_64` and
`native` are also accepted). Without a Developer ID the app is self-signed or ad-hoc signed
and not notarized. Signing, notarization, all build variables, the app icon and releasing
updates are described in [docs/development.md](docs/development.md) and
[docs/updates.md](docs/updates.md).

[Back to your system](#choose-your-system)

## Linux

x86-64 with glibc 2.36 or later. Built and checked for Ubuntu 24.04 and Linux Mint 22 with X11.
Install the package if there is one for your distribution, otherwise take the
[AppImage](#appimage-every-other-distribution).

![Manta on Linux in light mode: a project folder, a Docker container with a terminal below it, and a Git repository with the Git panel open](docs/images/readme-linux.png)

### Debian, Ubuntu, Linux Mint

Debian 12, Ubuntu 24.04, Linux Mint 22 or later:

```sh
sudo wget -O /etc/apt/sources.list.d/manta-filemanager.sources https://manta-filemanager.com/packages/manta-filemanager.sources
sudo apt update
sudo apt install manta-filemanager
```

### Fedora

```sh
sudo curl -fsSLo /etc/yum.repos.d/manta-filemanager.repo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo dnf install manta-filemanager
```

### openSUSE Tumbleweed

```sh
sudo zypper addrepo https://manta-filemanager.com/packages/manta-filemanager.repo
sudo zypper install manta-filemanager
```

### AppImage: every other distribution

One file, nothing is installed. Keep it in a folder you can write to, so that Manta can
update it:

```sh
wget https://manta-filemanager.com/download/Manta-x86_64.AppImage
chmod +x Manta-x86_64.AppImage
./Manta-x86_64.AppImage
```

### Updates on Linux

A package is updated with the rest of the system (`apt`, `dnf`, `zypper`); the package source is
signed. The AppImage looks for a new version itself and replaces its file when you agree. The
package's command in a terminal is `manta-filemanager`.

### What is different on Linux

Manta uses the desktop's own services: the freedesktop trash with Put Back, the Secret Service
as password store, thumbnails through the desktop's thumbnailers, SMB through GVfs, "Open
With" from the desktop entries, drag and drop to other programs on X11, bubblewrap as plugin
sandbox, system load from `/proc`, `locate` for the search on this computer, tags in
extended attributes, crash reports next to the log file.

Not there yet: paging through PDFs and playing videos in the quick view, sync badges for cloud
folders, the Image Tools plugin, the GPU load, and Manta as the default file manager. More in the
manual: [Manta on Linux](docs/manual/en/21-linux.md) ([Deutsch](docs/manual/de/21-linux.md)).

### Build on Linux

```sh
scripts/linux-appimage.sh         # → dist/Manta-<version>-x86_64.AppImage (built in Docker)
scripts/linux-appimage-test.sh    # start test in a fresh Ubuntu 24.04 container
scripts/linux-packages.sh         # deb and rpm from the AppImage (docs/packages.md)
scripts/linux-check.sh            # cargo fmt, clippy and all tests, in Docker
scripts/mac-check.sh              # clippy for the macOS build, from Linux (no Mac needed)
```

Nothing is installed on your machine: the Rust toolchain, the libraries and the test servers
(sshd, Apache, vsftpd, Samba, an S3 server, GNOME Keyring) live in the image described by
`packaging/linux/Dockerfile`; `scripts/linux-docker.sh <command>` runs any command in it.

The Linux version builds on the port [dfroeleke](https://github.com/dfroeleke) offered in
[issue 13](https://github.com/web-workers-com/manta/issues/13); its decisions and tests are in
[docs/linux-port.md](docs/linux-port.md) (in German). How the packages are made is in
[docs/packages.md](docs/packages.md).

[Back to your system](#choose-your-system)

## Windows

Windows 10 or later, x64.

![Manta on Windows in dark mode: a project folder, a Docker container and a Git repository with the Git panel open](docs/images/readme-windows.png)

### Install on Windows

1. Download and run the [installer](https://manta-filemanager.com/download/Manta-x64-setup.exe).
   It installs Manta for your user account only, no administrator is needed.
2. The installer is not code-signed, so SmartScreen may say "Windows protected your PC": click
   **More info**, then **Run anyway**.

### Updates on Windows

Manta looks for a new version itself and runs the new installer when you agree.

### What is different on Windows

Manta uses the services of Windows: the Recycle Bin with Put Back, the Credential Manager as
password store, thumbnails and icons from the shell, "Open With" from the shell's own list,
the clipboard and drag and drop shared with Explorer, the Windows Search index for the search
on this computer, tags in NTFS streams, PowerShell in the terminal and in Quick Actions,
crash reports next to the log file.

Plugins run at low integrity in a job object. Windows can't keep a plugin from reading files or
from the network the way macOS and Linux do.

Not there yet: connecting SMB shares in Manta (connect them as a network drive in Explorer),
paging through PDFs and playing videos in the quick view, sync badges for cloud folders, ejecting
external hard disks, the Image Tools plugin, the GPU load, and Manta as the default file manager.
More in the manual: [Manta on Windows](docs/manual/en/22-windows.md)
([Deutsch](docs/manual/de/22-windows.md)).

### Build on Windows

```powershell
pwsh scripts/windows-installer.ps1         # → dist\Manta-<version>-x64-setup.exe
pwsh scripts/windows-installer.ps1 -Fast   # the same from a quicker build, to try the installer
```

This needs the Rust toolchain (`x86_64-pc-windows-msvc`), a Perl for the bundled OpenSSL and
Inno Setup 6.

[Back to your system](#choose-your-system)

## Building from source

What you need is in the section of your system: [macOS](#build-on-macos), [Linux](#build-on-linux),
[Windows](#build-on-windows). On macOS and Windows:

```sh
git clone https://github.com/web-workers-com/manta.git
cd manta
cargo run -p manta              # debug build
cargo run -p manta --release    # optimised build
```

On Linux `scripts/linux-docker.sh cargo build -p manta` builds in Docker, with every library in the
image. What differs in the code between the systems is in
[docs/cross-platform.md](docs/cross-platform.md).

## Project structure

A Cargo workspace; the app is the `manta` package in `crates/app`.

| Crate | Purpose |
|---|---|
| [`crates/app`](crates/app) | The egui/eframe GUI (binary `manta`) |
| [`crates/core`](crates/core) | Shared types and the virtual file system abstraction (`Vfs` trait, `VfsPath`) |
| [`crates/vfs`](crates/vfs) | Backends: local, SFTP, FTP/FTPS, WebDAV, SMB (mounted by the system), S3, Google Drive, Docker / Kubernetes, read-only archives, synced cloud folders |
| [`crates/ops`](crates/ops) | File operations across backends: transfer queue, compare and sync |
| [`crates/plugin`](crates/plugin) | Plugin system: contract, plugin host, external plugin processes, localisation helpers |
| [`crates/plugin-protocol`](crates/plugin-protocol) | Message types and a small stdio loop for writing Manta plugins in Rust |
| [`crates/plugin-git`](crates/plugin-git) | Built-in Git plugin |
| [`crates/plugin-terminal`](crates/plugin-terminal) | Built-in Terminal plugin |
| [`crates/plugin-foldersize`](crates/plugin-foldersize) | Built-in Folder Sizes plugin (size walker, Disk Usage treemap) |
| [`crates/plugin-rename`](crates/plugin-rename) | Built-in Batch Rename plugin |
| [`crates/plugin-markdown`](crates/plugin-markdown) | Built-in Markdown Preview plugin |
| [`crates/plugin-quickactions`](crates/plugin-quickactions) | Built-in Quick Actions plugin |
| [`crates/plugin-projectinfo`](crates/plugin-projectinfo) | Built-in Project Info plugin |
| [`crates/plugin-duplicates`](crates/plugin-duplicates) | Built-in Duplicates plugin |
| [`crates/plugin-imagetools`](crates/plugin-imagetools) | Built-in Image Tools plugin |
| [`crates/plugin-sysstats`](crates/plugin-sysstats) | Built-in System Load plugin |
| [`crates/updater`](crates/updater) | Self-update engine: signed feed, download, verification, installing on each system (no UI) |
| [`crates/update-upload`](crates/update-upload) | `manta-update-upload`: uploads release files over FTPS with Manta's own FTP backend |

Other folders: `docs/` (developer docs and the [user manual](docs/manual/) in seven
languages), `examples/` (example plugins), `packaging/` (icons and what the Mac, Linux and Windows packages need),
`plugins/` (plugin registry), `release-notes/` and `scripts/` (build, test, publish,
translation tools).
More detail: [docs/development.md](docs/development.md).

## Plugins

Plugins add badges to file names, chips to the path bar, commands to the palette and context
menu, items to the status bar and panels below a pane or in a right sidebar. External plugins
are a folder with a `plugin.toml` and a program in any language that speaks JSON lines over
stdin/stdout. They run in a sandbox (on Windows with [weaker limits](#what-is-different-on-windows)), start
switched off and Manta asks before the first start. Settings › Plugins › Discover installs
community plugins (download checked against the directory's SHA-256); double-clicking a
`.mantaplugin` file installs it too.

- Tutorial and protocol reference: [docs/plugins.md](docs/plugins.md)
- Examples: [examples/plugins/](examples/plugins/)

## Translations

The UI and the manual are available in English, German, Simplified Chinese, Spanish, French,
Italian and Russian. Every UI string lives in a string catalog: source tables
`(key, English, German)` in `crates/app/src/i18n/catalog/` and `crates/plugin-*/src/i18n.rs`,
plus one translation table per further language (`zh`, `es`, `fr`, `it`, `ru`).

```sh
python3 scripts/i18n/skeleton.py        # add new keys to every translation table (marked // TODO)
python3 scripts/i18n/check.py           # check all languages (must report 0 problems)
python3 scripts/i18n/check.py fr        # one language
python3 scripts/i18n/check.py --stats   # coverage per language
```

[docs/i18n/glossary.md](docs/i18n/glossary.md) lists the short UI terms in all seven
languages; it is generated from the catalogs. The rules for adding strings are in
[CONTRIBUTING.md](CONTRIBUTING.md#translations).

## Testing

```sh
scripts/test.sh          # unit and UI tests, no external services
scripts/test.sh full     # everything, including Docker, S3, SSH, Git and terminal integration tests
MANTA_RENDER_DIR=target/renders scripts/test.sh full    # also writes UI screenshots (needs a GPU)
```

Integration tests skip themselves when the service they need (Docker, `minio`, `sshd`, a
local Kubernetes context) is not available. Details: [docs/development.md](docs/development.md#tests).

## Contributing

Contributions are welcome: bug reports, translations, plugins and code. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first.

## Security

Please don't report security vulnerabilities in public issues. See [SECURITY.md](SECURITY.md).

## Licence

Manta is released under the [MIT licence](LICENSE).

## Acknowledgements

Manta is built on many open-source projects, among them [egui](https://github.com/emilk/egui)
and eframe, the [Phosphor](https://phosphoricons.com/) icons, `ssh2`, `suppaftp`, rustls,
`pulldown-cmark` and `syntect`. The licence notices of every linked crate are in
[docs/third-party-licenses.md](docs/third-party-licenses.md) (in the app: Help → Third-Party
Licences).
