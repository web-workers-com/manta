#!/usr/bin/env python3
"""Writes the files for winget (Windows) and the AUR (Arch Linux) for a published release.

    python3 scripts/package-manifests.py            version from Cargo.toml
    python3 scripts/package-manifests.py 0.5.6

      -> dist/manifests/winget/manifests/m/MantaFilemanager/Manta/<version>/*.yaml
         dist/manifests/aur/PKGBUILD, .SRCINFO

Both only name files of the GitHub release and their SHA-256, which are read from that
release. Nothing is submitted: a pull request to microsoft/winget-pkgs and a push to
aur.archlinux.org are made by a person with an account there (docs/packages.md).
Python 3 standard library only.
"""
import hashlib
import json
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "https://github.com/web-workers-com/manta"
SITE = "https://manta-filemanager.com/"
WINGET_ID = "MantaFilemanager.Manta"
WINGET_SCHEMA = "1.28.0"
# The AppId of packaging/windows/manta.iss, as Windows lists the installed program.
APP_ID = "{8E6B0B5C-4D0E-4C6A-9E57-6F1E7C2B3A41}"
AUR = "manta-filemanager-bin"

SHORT = {
    "en-US": "Dual-pane file manager for local folders, servers and cloud storage",
    "de-DE": "Dateimanager mit zwei Bereichen für lokale Ordner, Server und Cloud-Speicher",
}
LONG = {
    "en-US": "Manta shows two folders side by side: on this computer, on servers (SFTP, FTP, WebDAV), "
             "in S3 storage and in containers. With tabs, a command palette, a built-in terminal, "
             "Git status, sync and plugins.",
    "de-DE": "Manta zeigt zwei Ordner nebeneinander: auf diesem Computer, auf Servern (SFTP, FTP, "
             "WebDAV), in S3-Speichern und in Containern. Mit Tabs, Befehlspalette, eingebautem "
             "Terminal, Git-Status, Abgleich und Plugins.",
}


def die(msg):
    sys.exit(f"package-manifests: {msg}")


def fetch(url):
    try:
        with urllib.request.urlopen(url, timeout=120) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        die(f"{url}: {e.code} (is this version published?)")
    except urllib.error.URLError as e:
        die(f"{url}: {e.reason}")


def release_date(version):
    api = "https://api.github.com/repos/web-workers-com/manta/releases/tags/v" + version
    return json.loads(fetch(api))["published_at"][:10]


def winget(version, out):
    setup = f"Manta-{version}-x64-setup.exe"
    url = f"{REPO}/releases/download/v{version}/{setup}"
    sha = fetch(url + ".sha256").decode().split()[0].upper()
    if not re.fullmatch(r"[0-9A-F]{64}", sha):
        die(f"{setup}.sha256 has no SHA-256")
    folder = out / "winget/manifests/m/MantaFilemanager/Manta" / version
    folder.mkdir(parents=True, exist_ok=True)

    def write(name, kind, body):
        schema = f"https://aka.ms/winget-manifest.{kind}.{WINGET_SCHEMA}.schema.json"
        text = (f"# yaml-language-server: $schema={schema}\n\n"
                f"PackageIdentifier: {WINGET_ID}\nPackageVersion: {version}\n{body}"
                f"ManifestType: {kind}\nManifestVersion: {WINGET_SCHEMA}\n")
        (folder / name).write_text(text, encoding="utf-8", newline="\n")

    write(f"{WINGET_ID}.yaml", "version", "DefaultLocale: en-US\n")
    write(f"{WINGET_ID}.installer.yaml", "installer", f"""\
MinimumOSVersion: 10.0.0.0
InstallerType: inno
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
UpgradeBehavior: install
ProductCode: '{APP_ID}_is1'
ReleaseDate: {release_date(version)}
Installers:
- Architecture: x64
  InstallerUrl: {url}
  InstallerSha256: {sha}
""")

    def locale(code, extra=""):
        return f"""\
PackageLocale: {code}
Publisher: manta-filemanager.com
PublisherUrl: {SITE}
PublisherSupportUrl: {REPO}/issues
PackageName: Manta
PackageUrl: {SITE}{"" if code == "de-DE" else "en/"}
License: MIT
LicenseUrl: {REPO}/blob/main/LICENSE
ShortDescription: {SHORT[code]}
Description: '{LONG[code]}'
{extra}ReleaseNotesUrl: {SITE}changelog/{"" if code == "de-DE" else "en/"}
"""

    tags = "Moniker: manta-filemanager\nTags:\n" + "".join(
        f"- {t}\n" for t in ("dual-pane", "file-manager", "ftp", "s3", "sftp", "webdav"))
    write(f"{WINGET_ID}.locale.en-US.yaml", "defaultLocale", locale("en-US", tags))
    write(f"{WINGET_ID}.locale.de-DE.yaml", "locale", locale("de-DE"))
    print(f"winget: {folder.relative_to(ROOT)}")


def aur(version, out):
    deb = f"manta-filemanager_{version}_amd64.deb"
    url = f"{REPO}/releases/download/v{version}/{deb}"
    sha = hashlib.sha256(fetch(url)).hexdigest()
    # Arch's names for the requirements of the deb (packaging/linux/packages/build.sh).
    depends = ["glibc", "gcc-libs", "zlib", "libglvnd", "libx11", "libxcursor", "libxi",
               "libxkbcommon", "libxkbcommon-x11", "hicolor-icon-theme"]
    optional = [("bubblewrap", "sandbox for plugins"),
                ("ffmpegthumbnailer", "thumbnails of videos"),
                ("glib2", "Open With and the trash of plugins"),
                ("gnome-keyring", "storing passwords"),
                ("gvfs-smb", "SMB shares"),
                ("imagemagick", "Quick Actions for images"),
                ("plocate", "search on the whole computer"),
                ("poppler", "previews of PDFs")]
    folder = out / "aur"
    folder.mkdir(parents=True, exist_ok=True)
    opt = "\n".join(f"            '{n}: {why}'" for n, why in optional).strip()
    (folder / "PKGBUILD").write_text(f"""\
# Maintainer: Sven Reichert <sven@manta-filemanager.com>
pkgname={AUR}
pkgver={version}
pkgrel=1
pkgdesc='{SHORT["en-US"]}'
arch=('x86_64')
url='{SITE}'
license=('MIT')
depends=({" ".join(f"'{d}'" for d in depends)})
optdepends=({opt})
provides=('manta-filemanager')
conflicts=('manta-filemanager')
options=('!strip' '!debug')
source=("{REPO}/releases/download/v${{pkgver}}/manta-filemanager_${{pkgver}}_amd64.deb")
sha256sums=('{sha}')

package() {{
  bsdtar -xf data.tar.xz -C "$pkgdir"
  install -Dm644 "$pkgdir/usr/share/doc/manta-filemanager/copyright" \\
    "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}}
""", encoding="utf-8", newline="\n")
    lines = [f"pkgbase = {AUR}", f"\tpkgdesc = {SHORT['en-US']}", f"\tpkgver = {version}",
             "\tpkgrel = 1", f"\turl = {SITE}", "\tarch = x86_64", "\tlicense = MIT"]
    lines += [f"\tdepends = {d}" for d in depends]
    lines += [f"\toptdepends = {n}: {why}" for n, why in optional]
    lines += ["\tprovides = manta-filemanager", "\tconflicts = manta-filemanager",
              "\toptions = !strip", "\toptions = !debug", f"\tsource = {url}",
              f"\tsha256sums = {sha}", "", f"pkgname = {AUR}", ""]
    (folder / ".SRCINFO").write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(f"aur: {folder.relative_to(ROOT)}")


def main():
    args = sys.argv[1:]
    only = {a[2:] for a in args if a in ("--winget", "--aur")} or {"winget", "aur"}
    rest = [a for a in args if a not in ("--winget", "--aur")]
    if len(rest) > 1:
        die("usage: package-manifests.py [--winget] [--aur] [version]")
    version = rest[0] if rest else re.search(
        r'^version = "(.*)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        die(f"{version} is no stable version")
    out = ROOT / "dist/manifests"
    if "winget" in only:
        winget(version, out)
    if "aur" in only:
        aur(version, out)


main()
