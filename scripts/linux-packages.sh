#!/bin/sh
# Makes the Linux packages and the package repositories from a finished
# AppImage, in a container (packaging/linux/packages). Nothing is compiled:
# the packages carry the AppImage's program.
#
#   scripts/linux-packages.sh [dist/Manta-<version>-x86_64.AppImage]
#     -> dist/linux-packages/
#          manta-filemanager_<version>_amd64.deb      Debian 12+, Ubuntu 24.04+, Mint 22+
#          manta-filemanager-<version>-1.x86_64.rpm   Fedora, openSUSE
#          repo/                                      what goes to /packages/ on the website:
#            manta-filemanager.asc                      the public key
#            manta-filemanager.sources, apt/            the apt repository
#            manta-filemanager.repo, rpm/               the dnf/zypper repository
#          manta-linux-repo.tar.gz                    repo/ as one file (for the GitHub release)
#
# The repositories list this version only; older packages stay on the server.
#
# Environment:
#   MANTA_REPO_KEY       file with the private signing key (scripts/repo-key.sh makes one);
#                        without it only the two packages are made, unsigned
#   REPO_TEST_KEY=1      the key is a throwaway one: don't compare it with
#                        packaging/linux/repo-key.asc
#   MANTA_PACKAGES_URL   where repo/ will be (default https://manta-filemanager.com/packages)
#   MANTA_VERSION        the version (default: from the AppImage's name)
set -eu
cd "$(dirname "$0")/.."
APPIMAGE=${1:-$(ls -t dist/Manta-*-x86_64.AppImage 2>/dev/null | head -n 1)}
[ -f "$APPIMAGE" ] || { echo "packages: no AppImage (scripts/linux-appimage.sh makes one)" >&2; exit 2; }
VERSION=${MANTA_VERSION:-$(basename "$APPIMAGE" | sed -n 's/^Manta-\(.*\)-x86_64\.AppImage$/\1/p')}
case "$VERSION" in
    [0-9]*.[0-9]*.[0-9]*) ;;
    *) echo "packages: no version in the name $APPIMAGE" >&2; exit 2 ;;
esac
URL=${MANTA_PACKAGES_URL:-https://manta-filemanager.com/packages}
OUT=dist/linux-packages
rm -rf "$OUT"
mkdir -p "$OUT"
IMAGE=manta-linux-packages
docker build -q -t "$IMAGE" packaging/linux/packages > /dev/null
set --
if [ -n "${MANTA_REPO_KEY:-}" ]; then
    [ -s "$MANTA_REPO_KEY" ] || { echo "packages: $MANTA_REPO_KEY is missing or empty" >&2; exit 2; }
    set -- -v "$(cd "$(dirname "$MANTA_REPO_KEY")" && pwd)/$(basename "$MANTA_REPO_KEY")":/key/private.asc:ro
fi
docker run --rm --init --user "$(id -u):$(id -g)" -e HOME=/tmp -e REPO_TEST_KEY="${REPO_TEST_KEY:-}" \
    -v "$PWD":/work -w /work "$@" "$IMAGE" \
    sh packaging/linux/packages/build.sh "$APPIMAGE" "$VERSION" "$URL"
if [ -d "$OUT/repo" ]; then
    tar -C "$OUT/repo" --owner=0 --group=0 -czf "$OUT/manta-linux-repo.tar.gz" .
fi
ls -l "$OUT"
