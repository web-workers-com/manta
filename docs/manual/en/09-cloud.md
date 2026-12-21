# Cloud Storage {#cloud}

Manta shows iCloud Drive, Google Drive, OneDrive, Dropbox and other cloud storage that your Mac already syncs. You can see which files are only in the cloud, download them, or remove the local download again.

> [!NOTE]
> This chapter describes the Mac. On Linux and Windows, Manta also shows the folders of the sync programs under **Cloud**, but without the sync badges and without **Download Now** and **Remove Download**. Which folders Manta finds there is listed in [Manta on Linux](21-linux.md#anders) and [Manta on Windows](22-windows.md#anders-windows).

![Cloud section in the sidebar and sync badges in the list](images/cloud-sidebar-badges.png)

## How Manta reaches cloud storage {#prinzip}

Manta does **not** sign in to Google, Microsoft or Dropbox itself. It uses the folders that the providers' official apps create on your Mac:

- **iCloud Drive** is built into macOS.
- **Google Drive**, **OneDrive**, **Dropbox**, **Box** and others create their folders in `~/Library/CloudStorage` once you've installed their app and signed in there.

To Manta these are normal folders on your Mac. Whatever you do in Manta – copy, rename, delete – the provider's app then syncs with the cloud.

## Set up Google Drive {#google-drive}

1. Download **Google Drive for desktop** from Google and install it.
2. Sign in to the Google Drive app with your Google account.
3. **Google Drive** appears under **Cloud** in the sidebar by itself – Manta notices new folders in `~/Library/CloudStorage`. If it doesn't, click the circular arrow next to **Cloud**.

Set up OneDrive and Dropbox the same way: install the provider's app, sign in, done.

> [!NOTE]
> Manta has **no Google sign-in of its own**. Without Google Drive for desktop you won't see Google Drive in Manta.

As long as there's no Google Drive folder, **Cloud** shows a **Connect Google Drive…** row. Click it for the setup steps and the link **Get Google Drive for desktop** (<https://www.google.com/drive/download/>). **Don't Show Again** hides the hint; **Settings › General › Cloud** brings it back.

## The Cloud section in the sidebar {#seitenleiste}

The **Cloud** section sits between **Locations** and **Devices**. Each cloud storage found gets its own row with the provider's icon. If a provider appears more than once (two Google accounts, your company's OneDrive and shared libraries), the account follows in grey; otherwise the tooltip shows it with the path:

- iCloud Drive (always first when it's turned on)
- Google Drive (with several accounts: Google Drive *name@gmail.com*)
- OneDrive *Personal* or OneDrive *your company's name*, OneDrive *Shared Libraries*
- Dropbox, Box and more (Nextcloud, Proton Drive, Synology Drive, for example)

A click opens the storage in the active pane.

## iCloud Drive as in the Finder {#icloud-apps}

iCloud Drive looks in Manta the way it does in the Finder: the top folder shows your folders and files **and** your apps' folders – for example **Obsidian**, **Pages**, **Numbers** or **Shortcuts**. Manta shows the same app folders as the Finder (apps that share their documents in iCloud Drive and have some there). Each app folder shows its app's icon when the app is installed on your Mac (setting **File icons from macOS**).

The path bar starts with the **iCloud Drive** chip; in an app folder the app's name follows, e.g. **iCloud Drive › Obsidian › Vault**. The folder names macOS uses on disk (`~/Library/Mobile Documents/com~apple~CloudDocs`, `iCloud~md~obsidian/Documents`) only show up when you edit the path.

An app folder belongs to its app: you can't rename, move or delete it – Manta tells you so if you try. What's inside it you change as usual.

## Free space {#freier-speicher}

At the bottom of the status bar, after the number of items, Manta shows how much space is left, e.g. "12 items · 18 GB available". The tooltip also shows the total size, if known.

| Where | What "available" means |
|---|---|
| Folders on your Mac | free space on the disk – as in the Finder, so including space macOS frees up when needed |
| iCloud Drive | what's still free in your iCloud storage |
| Google Drive (own connection) | what's still free in your Google storage; nothing in shared drives |
| SFTP, SMB | free space on the server |
| WebDAV (e.g. Nextcloud) | your quota on the server, if it reports one |

Google Drive for desktop, OneDrive and Dropbox keep their files on your Mac; there Manta shows the disk's free space. S3, FTP and containers don't report free space – then the figure is missing. After copying, moving or deleting, the value is read again.


## What the badges mean {#abzeichen}

In cloud folders Manta shows the sync state: in the list as an icon at the right end of the Name column, in the Icons view as a round badge at the icon's top right. The tooltip says it in words (e.g. "Only in the cloud – not downloaded").

| Badge | Meaning | Possible actions |
|---|---|---|
| (none) | Downloaded and up to date | Remove Download |
| Cloud with a down arrow | Only in the cloud, not on this Mac | Download Now |
| Cloud with an exclamation mark | Downloaded, but there's a newer version in the cloud | Download Now, Remove Download |
| Circle with a down arrow | Downloading | – |
| Cloud with an up arrow (blue, pulsing) | Uploading, or waiting to be uploaded – e.g. right after copying into Google Drive | – |
| Red exclamation mark in a circle | Upload error: the provider couldn't upload the item; the tooltip gives its reason (e.g. "Upload error: storage full") | – |

After you copy into a cloud folder, the provider's app uploads in the background. While it does, the status bar also says "Google Drive is uploading 2 items" (red on errors). iCloud Drive may also report the progress ("Uploading… 42%" in the tooltip); Google Drive, OneDrive and Dropbox only report "uploading". Files that providers never upload (`.DS_Store`, Office lock files `~$…`) get no badge.

Reading the state doesn't download anything, so you can browse large cloud folders without your Mac fetching everything.

Manta reads the state from file attributes (the `SF_DATALESS` flag and macOS's `NSURLUbiquitousItem…` values, which iCloud Drive and the File Provider apps report) and refreshes it every few seconds while the folder is visible.

## Download files from the cloud {#jetzt-laden}

1. Select files or folders that are only in the cloud.
2. Right-click → **Download Now**.

Folders are downloaded with everything inside. The badge changes to "downloading" and disappears when everything is there.

If you open or copy a file that's only in the cloud, macOS downloads it automatically anyway.

## Free up space {#download-entfernen}

1. Select downloaded files or folders.
2. Right-click → **Remove Download**.

The files stay in the cloud and visible in Manta, but no longer take up space on your Mac.

> [!IMPORTANT]
> **Remove Download** works reliably for **iCloud Drive**. For Google Drive, OneDrive, Dropbox and others the provider's app decides whether to allow it. If it refuses, Manta tells you. Then use **Finder**: right-click → **Remove Download** – Finder is allowed to do this, other apps aren't.

## Google Drive for experts: your own OAuth client {#experte}

Manta also contains a Google Drive connection of its own (Drive API) that is **hidden**: Manta doesn't ship an OAuth client for it. Only if you can't use Google Drive for desktop and have a client of your own:

1. In the Google Cloud Console, create an OAuth client of type **Desktop app** and enable the Google Drive API.
2. Open **Settings › General › Cloud › Expert: Your Own Google OAuth Client**, enter the client ID and client secret and click **Save**.
3. The Connect dialog now has a **Google Drive** type. If you leave **Account** empty, Manta opens the browser to sign in when you connect.

**Remove** takes Google Drive out of the Connect dialog again. The client is kept in `~/Library/Application Support/Manta/gdrive-client.json`.

## Deleting in cloud folders {#loeschen}

> [!IMPORTANT]
> Cloud folders are folders on your Mac. **⌘⌫** moves items in them to the **Trash**, as everywhere else (see [Delete](05-dateien.md#loeschen) and [Trash](07-favoriten-seitenleiste.md#papierkorb)); **⌥⌘⌫** deletes permanently after asking. The provider's app then syncs the deletion **to the cloud and to all your devices**. Depending on the provider, the file stays in the trash on its website for a while.

If you only want to save space, use **Remove Download** instead of deleting.

## Limitations {#grenzen}

- Manta only shows cloud storage your Mac already syncs. It doesn't work without the provider's app.
- **Remove Download** for third-party providers only where their app allows it (otherwise in Finder).
- How fast changes reach the cloud is up to the provider's app, not Manta.
