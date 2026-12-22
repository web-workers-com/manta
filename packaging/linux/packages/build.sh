#!/bin/sh
# Runs in the container of packaging/linux/packages/Dockerfile; started by
# scripts/linux-packages.sh, which describes what comes out.
#
#   build.sh APPIMAGE VERSION BASE_URL     (paths below /work)
#
# /key/private.asc is the repositories' signing key; without it only the two
# unsigned packages are made.
set -eu
APPIMAGE=$1
VERSION=$2
BASE_URL=$3
NAME=manta-filemanager
SRC=/work/packaging/linux
OUT=/work/dist/linux-packages
T=$(mktemp -d)
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(date +%s)}

# --- The program out of the AppImage: a squashfs behind the runtime. ---------
# The runtime is an ELF file; the squashfs starts where its sections end.
OFFSET=$(readelf -hW "/work/$APPIMAGE" | awk -F: '
    /Start of section headers/ { split($2, a, " "); start = a[1] }
    /Size of section headers/  { split($2, a, " "); size = a[1] }
    /Number of section headers/ { split($2, a, " "); n = a[1] }
    END { print start + size * n }')
unsquashfs -q -n -o "$OFFSET" -d "$T/app" "/work/$APPIMAGE" > /dev/null
[ -x "$T/app/usr/bin/manta" ] || { echo "packages: no program in $APPIMAGE" >&2; exit 1; }

# --- The files, the same for every package. ----------------------------------
# The program has a folder of its own: next to it lies the file by which Manta
# knows that a package manager updates it (crates/updater/src/linux.rs). The
# command is manta-filemanager; "manta" belongs to another program on Arch.
R=$T/root
LIB=$R/usr/lib/$NAME
mkdir -p "$LIB" "$R/usr/bin" "$R/usr/share/applications" "$R/usr/share/doc/$NAME"
install -m 755 "$T/app/usr/bin/manta" "$LIB/manta"
printf 'Installed by a package manager, which also updates Manta.\n' > "$LIB/installed-as-package"
ln -s "../lib/$NAME/manta" "$R/usr/bin/$NAME"
sed -e "s/^Exec=manta /Exec=$NAME /" -e "s/^Icon=manta\$/Icon=$NAME/" \
    "$SRC/manta.desktop" > "$R/usr/share/applications/$NAME.desktop"
grep -q "^Exec=$NAME %U" "$R/usr/share/applications/$NAME.desktop"
grep -q "^Icon=$NAME\$" "$R/usr/share/applications/$NAME.desktop"
desktop-file-validate "$R/usr/share/applications/$NAME.desktop"
for png in "$T"/app/usr/share/icons/hicolor/*/apps/manta.png; do
    size=$(basename "$(dirname "$(dirname "$png")")")
    mkdir -p "$R/usr/share/icons/hicolor/$size/apps"
    install -m 644 "$png" "$R/usr/share/icons/hicolor/$size/apps/$NAME.png"
done
install -m 644 /work/LICENSE "$R/usr/share/doc/$NAME/copyright"
gzip -9n < /work/docs/third-party-licenses.md > "$R/usr/share/doc/$NAME/third-party-licenses.md.gz"
find "$R" -type d -exec chmod 755 {} +
find "$R" -type f ! -perm -u+x -exec chmod 644 {} +

# The oldest glibc the program runs with, from the program itself.
GLIBC=$(objdump -T "$LIB/manta" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1 | cut -d_ -f2)
[ -n "$GLIBC" ] || { echo "packages: no glibc version found" >&2; exit 1; }
SUMMARY="Dual-pane file manager for local folders, servers and cloud storage"
# A pre-release sorts before its release in both systems: 1.2.3~beta.1.
PKGVER=$(printf '%s' "$VERSION" | sed 's/-/~/')

# --- deb ---------------------------------------------------------------------
DEB="${NAME}_${PKGVER}_amd64.deb"
D=$T/deb
cp -a "$R" "$D"
mkdir -p "$D/DEBIAN"
cat > "$D/DEBIAN/control" <<EOF
Package: $NAME
Version: $PKGVER
Architecture: amd64
Maintainer: Sven Reichert <sven@manta-filemanager.com>
Installed-Size: $(du -sk "$R" | cut -f1)
Section: utils
Priority: optional
Homepage: https://manta-filemanager.com/
Depends: libc6 (>= $GLIBC), libgcc-s1, zlib1g, libegl1, libgl1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: libglib2.0-bin, gvfs-backends, gvfs-fuse, bubblewrap, xdg-utils
Suggests: gnome-keyring, poppler-utils, ffmpegthumbnailer, plocate, imagemagick, zip, unzip, xclip, wl-clipboard
Description: $SUMMARY
 Manta shows two folders side by side: on this computer, on servers (SFTP,
 FTP, WebDAV, SMB), in S3 storage and in containers. With tabs, a command
 palette, a built-in terminal, Git status, sync and plugins.
EOF
(cd "$D" && find usr -type f -exec md5sum {} + > DEBIAN/md5sums)
mkdir -p "$OUT"
dpkg-deb --root-owner-group -Zxz --build "$D" "$OUT/$DEB" > /dev/null

# --- rpm ---------------------------------------------------------------------
# Requirements by library name: they have the same names in Fedora and openSUSE.
RPM="$NAME-$PKGVER-1.x86_64.rpm"
cat > "$T/$NAME.spec" <<EOF
Name: $NAME
Version: $PKGVER
Release: 1
Summary: $SUMMARY
License: MIT
URL: https://manta-filemanager.com/
Vendor: manta-filemanager.com
AutoReqProv: no
Requires: libc.so.6(GLIBC_$GLIBC)(64bit)
Requires: libgcc_s.so.1()(64bit), libz.so.1()(64bit)
Requires: libEGL.so.1()(64bit), libGL.so.1()(64bit)
Requires: libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libXcursor.so.1()(64bit), libXi.so.6()(64bit)
Requires: libxkbcommon.so.0()(64bit), libxkbcommon-x11.so.0()(64bit)
Recommends: bubblewrap, xdg-utils, /usr/bin/gio
%description
Manta shows two folders side by side: on this computer, on servers (SFTP,
FTP, WebDAV, SMB), in S3 storage and in containers. With tabs, a command
palette, a built-in terminal, Git status, sync and plugins.
%install
cp -a "$R/." "%{buildroot}/"
%files
/usr/bin/$NAME
/usr/lib/$NAME
/usr/share/applications/$NAME.desktop
/usr/share/icons/hicolor/*/apps/$NAME.png
%doc /usr/share/doc/$NAME
EOF
# The program stays as it was built: no stripping, no debug package.
rpmbuild -bb --quiet --target x86_64 \
    --define "_topdir $T/rpmbuild" --define "_rpmdir $T/rpms" \
    --define "debug_package %{nil}" --define "__os_install_post %{nil}" \
    --define "_build_id_links none" --define "_binary_payload w19.zstdio" \
    --define "_docdir /usr/share/doc" \
    "$T/$NAME.spec"
cp "$T/rpms/x86_64/$RPM" "$OUT/$RPM"

if [ ! -f /key/private.asc ]; then
    echo "packages: no signing key, so no repositories (only the packages)"
    exit 0
fi

# --- The signing key ---------------------------------------------------------
export GNUPGHOME=$T/gnupg
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --import /key/private.asc
FPR=$(gpg --batch --with-colons --list-secret-keys | awk -F: '/^fpr:/ { print $10; exit }')
[ -n "$FPR" ] || { echo "packages: no private key in the key file" >&2; exit 1; }
if [ -z "${REPO_TEST_KEY:-}" ]; then
    # Users have the key of packaging/linux/repo-key.asc: another one would
    # lock them out of every update.
    WANT=$(gpg --batch --with-colons --show-keys "$SRC/repo-key.asc" | awk -F: '/^fpr:/ { print $10; exit }')
    [ "$FPR" = "$WANT" ] || { echo "packages: the key is $FPR, packaging/linux/repo-key.asc is $WANT" >&2; exit 1; }
fi
sign() { gpg --batch --yes --quiet --local-user "$FPR" --digest-algo SHA512 "$@"; }

REPO=$OUT/repo
mkdir -p "$REPO/rpm" "$REPO/apt/pool" "$REPO/apt/dists/stable/main/binary-amd64"
gpg --batch --armor --export "$FPR" > "$REPO/$NAME.asc"

# --- dnf / zypper ------------------------------------------------------------
rpm --define "__gpg /usr/bin/gpg" --define "_gpg_name $FPR" --define "_gpg_digest_algo sha512" --addsign "$OUT/$RPM" > /dev/null
rpm --root "$T/rpmdb" --initdb
rpm --root "$T/rpmdb" --import "$REPO/$NAME.asc"
rpm --root "$T/rpmdb" -K "$OUT/$RPM" | grep -q 'digests signatures OK' \
    || { echo "packages: the rpm's signature is not valid" >&2; exit 1; }
cp "$OUT/$RPM" "$REPO/rpm/"
createrepo_c --quiet --general-compress-type=gz "$REPO/rpm"
sign --armor --detach-sign --output "$REPO/rpm/repodata/repomd.xml.asc" "$REPO/rpm/repodata/repomd.xml"
cat > "$REPO/$NAME.repo" <<EOF
[$NAME]
name=Manta
baseurl=$BASE_URL/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$BASE_URL/$NAME.asc
EOF

# --- apt ---------------------------------------------------------------------
cp "$OUT/$DEB" "$REPO/apt/pool/"
cd "$REPO/apt"
BIN=dists/stable/main/binary-amd64
apt-ftparchive packages pool > "$BIN/Packages"
gzip -9nk "$BIN/Packages"
# By hash: a client that reads the old Release during an upload still finds
# the lists that belong to it.
mkdir -p "$BIN/by-hash/SHA256"
for f in Packages Packages.gz; do
    cp "$BIN/$f" "$BIN/by-hash/SHA256/$(sha256sum "$BIN/$f" | cut -d' ' -f1)"
done
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=Manta \
    -o APT::FTPArchive::Release::Label=Manta \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
    release dists/stable | grep -v 'by-hash/' > "$T/Release"
mv "$T/Release" dists/stable/Release
sign --clearsign --output dists/stable/InRelease dists/stable/Release
sign --armor --detach-sign --output dists/stable/Release.gpg dists/stable/Release
# The source with the key inside: one file to download.
{
    printf 'Types: deb\nURIs: %s/apt\nSuites: stable\nComponents: main\nArchitectures: amd64\nSigned-By:\n' "$BASE_URL"
    sed -e 's/^$/./' -e 's/^/ /' "$REPO/$NAME.asc"
} > "$REPO/$NAME.sources"
echo "packages: repositories signed with $FPR"
