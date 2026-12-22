# Packages and package repositories

Besides the downloads, Manta comes through package managers. The package is called
`manta-filemanager`, and so is the command on Linux (`manta` belongs to another program on Arch).

| Where | What | Who publishes |
|---|---|---|
| manta-filemanager.com/packages/apt | Debian 12+, Ubuntu 24.04+, Mint 22+ | every stable release, by itself |
| manta-filemanager.com/packages/rpm | Fedora, openSUSE | every stable release, by itself |
| winget (`MantaFilemanager.Manta`) | Windows | a pull request per version, by hand (the first one is in review) |
| AUR (`manta-filemanager-bin`) | Arch, Manjaro | a push per version, by hand (not there yet) |

## deb, rpm and the repositories

`scripts/linux-packages.sh` takes the program out of the finished AppImage, so every form carries
the same build. The program is in `/usr/lib/manta-filemanager`, next to the file
`installed-as-package`. By that file Manta knows that a package manager updates it
(`crates/updater/src/linux.rs`): it doesn't look for updates, and Settings says where they come from.

The job `linux-packages` of `release.yml` builds them, installs them in fresh containers
(`scripts/linux-packages-test.sh`: Debian, Ubuntu, Fedora, openSUSE) and adds them to the GitHub
release. The repositories list the newest version only.

### The signing key

One OpenPGP key signs both repositories and the rpm. It isn't the key of the in-app updates.

1. `scripts/repo-key.sh` makes it, once. It never overwrites one.
2. The private key (`~/.config/manta/repo-signing-key.asc`) goes into the GitHub secret
   `MANTA_REPO_GPG_KEY` and into a backup.
3. The public key (`packaging/linux/repo-key.asc`) is committed.

Whoever set up the package source trusts exactly this key. If it is lost, everyone has to set up
the source again.

### Trying it out

```sh
scripts/linux-appimage.sh
MANTA_REPO_KEY=<file with a private key> REPO_TEST_KEY=1 scripts/linux-packages.sh
scripts/linux-packages-test.sh
```

## winget and AUR

After a release:

```sh
python3 scripts/package-manifests.py     # → dist/manifests/winget and dist/manifests/aur
```

It reads the release's files and checksums from GitHub. Nothing is submitted by the script.

- **winget:** check with `winget validate --manifest <folder>`, then a pull request to
  [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) with the folder
  `manifests/m/MantaFilemanager/Manta/<version>`. The first one is
  [#514417](https://github.com/microsoft/winget-pkgs/pull/514417). winget starts the program on a
  clean Windows: it must not need anything Windows doesn't bring, such as `VCRUNTIME140.dll`
  ([cross-platform.md](cross-platform.md)). Manta also updates itself on Windows; both use
  the same installer and get along.
- **AUR:** test with `makepkg -si` on Arch, then push `PKGBUILD` and `.SRCINFO` to
  the AUR's git repository `manta-filemanager-bin` (over SSH, with the key of the AUR account). The
  first push creates the package. In December 2026 the AUR took no new accounts, so the package
  isn't there yet.
