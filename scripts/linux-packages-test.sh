#!/bin/sh
# Installs Manta from the package repositories in dist/linux-packages/repo the
# way a user does, in fresh containers, starts it on a virtual screen and
# removes it again.
#
#   scripts/linux-packages-test.sh                   all systems
#   scripts/linux-packages-test.sh fedora:latest     only this one
#
# Checked per system: the source file and the signatures are accepted, all
# requirements exist there, the program starts and shows its window, it knows
# that it is a package, and removing it leaves nothing behind.
# The logs and screenshots are in target/packages-test/.
set -eu
cd "$(dirname "$0")/.."
REPO=dist/linux-packages/repo
[ -d "$REPO" ] || { echo "packages-test: no $REPO (scripts/linux-packages.sh with a key makes it)" >&2; exit 2; }
[ $# -gt 0 ] || set -- debian:12 debian:13 ubuntu:24.04 fedora:latest opensuse/tumbleweed
OUT=target/packages-test
mkdir -p "$OUT"
chmod 777 "$OUT"
pids=""
for image in "$@"; do
    tag=$(printf '%s' "$image" | tr '/:' '--')
    docker run --rm --init -e TAG="$tag" \
        -v "$PWD/$REPO":/packages:ro -v "$PWD/$OUT":/out \
        -v "$PWD/packaging/linux/packages/test.sh":/test.sh:ro \
        "$image" sh /test.sh > "$OUT/$tag.log" 2>&1 &
    pids="$pids $!:$tag"
done
bad=0
for p in $pids; do
    if wait "${p%%:*}"; then
        echo "ok      ${p#*:}: $(tail -n 1 "$OUT/${p#*:}.log")"
    else
        echo "FAILED  ${p#*:} ($OUT/${p#*:}.log):"
        tail -n 15 "$OUT/${p#*:}.log"
        bad=1
    fi
done
exit $bad
