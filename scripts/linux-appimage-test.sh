#!/bin/sh
# Start test of the AppImage in a fresh Ubuntu 24.04 without development packages.
#
#   scripts/linux-appimage-test.sh [dist/Manta-….AppImage]
#     -> target/smoke/appimage-de.png, appimage-en.png, appimage.log
#
# The container only gets run-time packages every desktop already has (X11,
# OpenGL, a font), plus Xvfb and tools for the screenshot. No compiler, no
# -dev packages, no Rust. Manta runs there as a normal user. Without FUSE in
# the container the AppImage unpacks itself (APPIMAGE_EXTRACT_AND_RUN=1);
# with SMOKE_FUSE=1 it is mounted as on a desktop.
set -eu
cd "$(dirname "$0")/.."
IMAGE=${1:-$(ls -t dist/Manta-*-x86_64.AppImage | head -1)}
[ -f "$IMAGE" ] || { echo "no AppImage: $IMAGE" >&2; exit 2; }
mkdir -p target/smoke
FUSE=""
RUNENV="-e APPIMAGE_EXTRACT_AND_RUN=1"
PKG=""
NAME=appimage
if [ "${SMOKE_FUSE:-}" = 1 ]; then
    FUSE="--device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined"
    RUNENV=""
    PKG="fuse3"
    NAME=appimage-fuse
fi
# shellcheck disable=SC2086
exec docker run --rm --init $FUSE $RUNENV \
    -e NAME="$NAME" -e PKG="$PKG" -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
    -v "$(pwd)/$IMAGE":/opt/Manta.AppImage:ro \
    -v "$(pwd)/target/smoke":/out \
    ubuntu:24.04 sh -euc '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq >/dev/null
    apt-get install -y -qq --no-install-recommends \
        xvfb xdotool imagemagick locales \
        libgl1 libegl1 libgl1-mesa-dri libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 \
        libxkbcommon0 libxkbcommon-x11-0 fonts-dejavu-core $PKG >/dev/null 2>&1
    locale-gen de_DE.UTF-8 en_US.UTF-8 >/dev/null
    echo "development packages in the container: $(dpkg -l | grep -cE "^ii +(gcc|g\+\+|rustc|cargo|make|lib[^ ]*-dev)[: ]" || true)"
    mkdir -p /home/tester/Dokumente/Urlaub /home/tester/Bilder
    echo "Hallo" > /home/tester/Dokumente/Notiz.txt
    echo "Liste" > /home/tester/Dokumente/Einkauf.md
    chown -R "$HOST_UID:$HOST_GID" /home/tester /out
    cat > /tmp/run.sh <<"RUN"
set -eu
export HOME=/home/tester XDG_RUNTIME_DIR=/tmp/run-tester DISPLAY=:99
mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
Xvfb :99 -screen 0 1400x900x24 -nolisten tcp >/dev/null 2>&1 &
sleep 2
ok=0
for lang in de_DE en_US; do
    short=$(echo "$lang" | cut -c1-2)
    LANG=$lang.UTF-8 LC_ALL=$lang.UTF-8 /opt/Manta.AppImage /home/tester/Dokumente >"/out/$NAME-$short.log" 2>&1 &
    PID=$!
    sleep 14
    if [ "$short" = de ]; then
        W=$(xdotool search --onlyvisible --class manta | head -1)
        xdotool windowfocus "$W"; xdotool key ctrl+shift+p; sleep 2
        import -window root "/out/$NAME-de-palette.png"
        xdotool key Escape; sleep 1
    fi
    import -window root "/out/$NAME-$short.png"
    if kill -0 $PID 2>/dev/null; then
        echo "AppImage ($lang): running, screenshot target/smoke/$NAME-$short.png"
        echo "  mounted through FUSE: $(grep -c /tmp/.mount_ /proc/mounts || true), unpacked itself: $(ls -d /tmp/appimage_extracted_* 2>/dev/null | wc -l)"
        pkill -x manta || true; kill $PID 2>/dev/null || true
    else
        echo "AppImage ($lang): has ended, see target/smoke/$NAME-$short.log" >&2
        ok=1
    fi
    sleep 2
done
ls -la "$HOME/.config/Manta" 2>/dev/null | head -20
exit $ok
RUN
    exec setpriv --reuid "$HOST_UID" --regid "$HOST_GID" --clear-groups sh /tmp/run.sh
'
