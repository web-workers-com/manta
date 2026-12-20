#!/bin/sh
# Runs a command in the Linux build environment (packaging/linux/Dockerfile).
#
#   scripts/linux-docker.sh cargo check --workspace
#   scripts/linux-docker.sh cargo build -p manta
#
# Runs with your own user id, so that target/ does not belong to root.
# Cargo's cache is in target/.cargo-home (ignored by git).
#
# In the container the user gets an entry in /etc/passwd (name "manta"):
# ssh, bash and the tests around the terminal need a name and a home for the
# id. --init reaps finished child processes; otherwise they stay as zombies
# and tests see them as "still running".
set -eu
cd "$(dirname "$0")/.."
IMAGE=manta-linux-build
docker build -q -t "$IMAGE" packaging/linux >/dev/null
STATE=target/.cargo-home
mkdir -p "$STATE/xdg-run"
chmod 700 "$STATE/xdg-run"
printf 'root:x:0:0:root:/root:/bin/bash\nmanta:x:%s:%s:Manta:/work/%s:/bin/bash\n' \
    "$(id -u)" "$(id -g)" "$STATE" > "$STATE/passwd"
printf 'root:x:0:\nmanta:x:%s:\n' "$(id -g)" > "$STATE/group"
# LINUX_FUSE=1 gives the container what two groups of tests need:
# - /dev/fuse and CAP_SYS_ADMIN for GVfs, which shows mounted SMB shares
#   through FUSE (crates/vfs/tests/smb_samba.rs);
# - namespaces and pivot_root for bubblewrap, the plugin sandbox
#   (crates/plugin/src/sandbox): Docker's AppArmor and seccomp profiles
#   forbid both.
# This loosens the container's isolation, so only on request.
FUSE=
if [ "${LINUX_FUSE:-}" = 1 ]; then
    FUSE="--device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined --security-opt seccomp=unconfined --security-opt systempaths=unconfined"
fi
# LINUX_DOCKER_SOCKET=1 passes the machine's Docker socket through, for the
# tests of the Docker support against real containers. They start and remove
# their own containers on the machine, so only on request.
SOCKET=
if [ "${LINUX_DOCKER_SOCKET:-}" = 1 ] && [ -S /var/run/docker.sock ]; then
    SOCKET="-v /var/run/docker.sock:/var/run/docker.sock --group-add $(stat -c %g /var/run/docker.sock) -e MANTA_TEST_CONTAINERS=1"
fi
# shellcheck disable=SC2086
exec docker run --rm --init $FUSE $SOCKET ${LINUX_DOCKER_ARGS:-} \
    --user "$(id -u):$(id -g)" \
    -v "$PWD":/work -w /work \
    -v "$PWD/$STATE/passwd":/etc/passwd:ro \
    -v "$PWD/$STATE/group":/etc/group:ro \
    -e CARGO_HOME="/work/$STATE" \
    -e HOME="/work/$STATE" \
    -e USER=manta -e LOGNAME=manta \
    -e XDG_RUNTIME_DIR="/work/$STATE/xdg-run" \
    -e CARGO_TERM_COLOR=never \
    -e SMOKE_WAIT -e SMOKE_BIN -e SMOKE_LANG -e SMOKE_PRE -e SMOKE_KEYS -e SMOKE_SCREEN \
    "$IMAGE" "$@"
