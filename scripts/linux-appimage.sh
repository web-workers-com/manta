#!/bin/sh
# Builds Manta's AppImage in the container: optimised release build, icon,
# desktop entry. Nothing is installed on the machine.
#
#   scripts/linux-appimage.sh    -> dist/Manta-<Version>-x86_64.AppImage
#                                   dist/Manta-<Version>-x86_64.AppImage.sha256
#
# The content: usr/bin/manta, the desktop entry (packaging/linux/manta.desktop)
# and the icon in the usual sizes. No libraries are bundled: Manta is linked
# statically except for glibc and loads X11, xkbcommon and OpenGL from the
# system at run time, like every desktop program.
set -eu
cd "$(dirname "$0")/.."
mkdir -p dist
exec scripts/linux-docker.sh sh -euc '
    # Embed the screenshots of the manual as WebP (about a third smaller); without
    # cwebp in the image the build stops instead of silently using PNG.
    MANTA_REQUIRE_CWEBP=1 cargo build --release -p manta
    VERSION=$(cargo metadata --no-deps --format-version 1 |
        python3 -c "import json,sys; print(next(p[\"version\"] for p in json.load(sys.stdin)[\"packages\"] if p[\"name\"] == \"manta\"))")
    APPDIR=target/appimage/Manta.AppDir
    rm -rf target/appimage
    mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/licenses/manta"
    install -m 755 target/release/manta "$APPDIR/usr/bin/manta"
    install -m 755 packaging/linux/AppRun "$APPDIR/AppRun"
    install -m 644 packaging/linux/manta.desktop "$APPDIR/usr/share/applications/manta.desktop"
    install -m 644 LICENSE "$APPDIR/usr/share/licenses/manta/LICENSE"
    desktop-file-validate "$APPDIR/usr/share/applications/manta.desktop"
    ln -s usr/share/applications/manta.desktop "$APPDIR/manta.desktop"
    for size in 16 32 48 64 128 256 512; do
        dir="$APPDIR/usr/share/icons/hicolor/${size}x${size}/apps"
        mkdir -p "$dir"
        convert crates/app/assets/app-icon.png -resize "${size}x${size}" "$dir/manta.png"
    done
    ln -s usr/share/icons/hicolor/256x256/apps/manta.png "$APPDIR/manta.png"
    ln -s manta.png "$APPDIR/.DirIcon"
    OUT="dist/Manta-$VERSION-x86_64.AppImage"
    # Fixed timestamps and owners: the same build gives the same image.
    mksquashfs "$APPDIR" target/appimage/manta.squashfs -root-owned -noappend \
        -comp zstd -Xcompression-level 19 -b 1M -mkfs-time 0 -all-time 0 -quiet -no-progress
    cat /usr/local/share/appimage-runtime-x86_64 target/appimage/manta.squashfs > "$OUT"
    chmod 755 "$OUT"
    (cd dist && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256")
    echo "Runtime (type2-runtime): $(sha256sum /usr/local/share/appimage-runtime-x86_64 | cut -d" " -f1)"
    ls -l "$OUT"
    cat "$OUT.sha256"
'
