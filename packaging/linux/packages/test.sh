#!/bin/sh
# Runs as root in a fresh container; started by scripts/linux-packages-test.sh.
# The repositories are in /packages: the source files point there instead of
# to the website, everything else is what a user gets.
set -eu
N=manta-filemanager
local_url() { sed 's#https://manta-filemanager.com/packages#file:///packages#g' "/packages/$1"; }
if command -v apt-get > /dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    local_url $N.sources > /etc/apt/sources.list.d/$N.sources
    apt-get update
    apt-get install -y --no-install-recommends $N
    dpkg -V $N
    # Only for the start test, not for Manta.
    apt-get install -y --no-install-recommends xvfb xdotool imagemagick libgl1-mesa-dri fonts-dejavu-core
    remove() { apt-get purge -y $N; }
elif command -v dnf > /dev/null; then
    local_url $N.repo > /etc/yum.repos.d/$N.repo
    dnf install -y --setopt=install_weak_deps=False $N
    rpm -V $N
    dnf install -y --setopt=install_weak_deps=False xorg-x11-server-Xvfb xdotool ImageMagick mesa-dri-drivers dejavu-sans-fonts
    remove() { dnf remove -y $N; }
elif command -v zypper > /dev/null; then
    local_url $N.repo > /etc/zypp/repos.d/$N.repo
    zypper --non-interactive --gpg-auto-import-keys refresh
    zypper --non-interactive install --no-recommends $N
    rpm -V $N
    zypper --non-interactive install --no-recommends xorg-x11-server-Xvfb xdotool ImageMagick Mesa-dri dejavu-fonts util-linux
    remove() { zypper --non-interactive remove $N; }
else
    echo "no known package manager" >&2
    exit 1
fi
exe=$(readlink -f "$(command -v $N)")
[ -f "$(dirname "$exe")/installed-as-package" ] || { echo "no package marker next to $exe" >&2; exit 1; }
missing=$(ldd "$exe" | grep 'not found' || true)
[ -z "$missing" ] || { echo "missing: $missing" >&2; exit 1; }

useradd -m tester 2> /dev/null || true
cat > /tmp/run.sh <<'RUN'
set -eu
export HOME=/home/tester XDG_RUNTIME_DIR=/tmp/run-tester DISPLAY=:99 LANG=C.UTF-8
mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
Xvfb :99 -screen 0 1400x900x24 -nolisten tcp > /dev/null 2>&1 &
sleep 2
manta-filemanager "$HOME" > "/tmp/manta.log" 2>&1 &
pid=$!
sleep 12
import -window root /tmp/screen.png || true
kill -0 $pid || { echo "Manta has ended:" >&2; cat /tmp/manta.log >&2; exit 1; }
[ -n "$(xdotool search --onlyvisible --class manta | head -n 1)" ] || { echo "no window" >&2; exit 1; }
kill $pid
RUN
setpriv --reuid "$(id -u tester)" --regid "$(id -g tester)" --clear-groups sh /tmp/run.sh
cp /tmp/screen.png "/out/$TAG.png" 2> /dev/null || true
cp /tmp/manta.log "/out/$TAG-manta.log" 2> /dev/null || true

remove
for f in /usr/bin/$N /usr/lib/$N /usr/share/applications/$N.desktop; do
    [ ! -e "$f" ] && [ ! -L "$f" ] || { echo "$f is still there after removing" >&2; exit 1; }
done
echo "installed, started and removed ($(. /etc/os-release; echo "$PRETTY_NAME"))"
