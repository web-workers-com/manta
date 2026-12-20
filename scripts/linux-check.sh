#!/bin/sh
# The three checks for Linux in the container, with all server tests: SMB
# through GVfs (needs FUSE), S3 as a must, then Docker against real
# containers (starts and removes its own containers on this machine).
#
#   scripts/linux-check.sh            fmt, clippy, all tests
#   scripts/linux-check.sh --quick    without FUSE and the Docker socket (the
#                                     SMB and Docker tests against real
#                                     servers are left out)
#
# Output: target/linux-clippy.log, target/linux-test.log. Exit 0: all green.
set -u
cd "$(dirname "$0")/.."
mkdir -p target
QUICK=${1:-}
if [ "$QUICK" != --quick ]; then
    export LINUX_FUSE=1
fi
export LINUX_DOCKER_ARGS="${LINUX_DOCKER_ARGS:-} -e MANTA_S3_TEST_REQUIRE=1"
bad=0
scripts/linux-docker.sh cargo fmt --all --check || { echo "fmt: FAILED"; bad=1; }
scripts/linux-docker.sh cargo clippy --workspace --all-targets -- -D warnings \
    > target/linux-clippy.log 2>&1 || { echo "clippy: FAILED (target/linux-clippy.log)"; bad=1; }
scripts/linux-docker.sh cargo test --workspace --no-fail-fast \
    > target/linux-test.log 2>&1 || { echo "test: FAILED (target/linux-test.log)"; bad=1; }
# The Docker tests against real containers run on their own: otherwise
# MANTA_TEST_CONTAINERS would also apply to the app's UI tests, which work
# with simulated containers and would then ask the real Docker service.
if [ "$QUICK" != --quick ]; then
    LINUX_DOCKER_SOCKET=1 scripts/linux-docker.sh cargo test -p manta-vfs --test docker \
        >> target/linux-test.log 2>&1 || { echo "docker-test: FAILED (target/linux-test.log)"; bad=1; }
fi
grep -E "^test result" target/linux-test.log |
    awk '{p+=$4; f+=$6; i+=$8} END {print "Tests: " p " passed, " f " failed, " i " ignored"}'
grep -E "^test .* FAILED" target/linux-test.log
grep -E "^(skipping|skipped)|test skipped" target/linux-test.log | sort | uniq -c
exit $bad
