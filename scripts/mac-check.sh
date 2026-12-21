#!/bin/sh
# Checks the macOS build from Linux, without a Mac: clippy for
# aarch64-apple-darwin over the whole workspace, with the warnings as errors
# (what the macOS job of .github/workflows/ci.yml runs first). It finds what
# only macOS compiles: code behind cfg(target_os = "macos"), and what is
# unused there because another system's code is its only caller.
#
#   scripts/mac-check.sh    -> target/mac-clippy.log. Exit 0: clean.
#
# Nothing is linked and no test runs: that stays with the macOS runner. The
# C parts of the dependencies (ring, OpenSSL) can't be compiled for macOS
# here, and clippy doesn't need them: scripts/lib/stand-in/cc and ar write
# empty object files in their place.
#
# Needs: rustup target add aarch64-apple-darwin, perl and make (OpenSSL's
# build writes its headers with them).
# MANTA_MAC_TARGET_DIR names the build folder (default target/mac-check).
set -eu
cd "$(dirname "$0")/.."
TARGET=aarch64-apple-darwin
rustup target list --installed 2>/dev/null | grep -qx "$TARGET" \
    || { echo "mac-check: run 'rustup target add $TARGET' first"; exit 2; }
STAND_IN="$(pwd)/scripts/lib/stand-in"
mkdir -p target
export CC_aarch64_apple_darwin="$STAND_IN/cc"
export CXX_aarch64_apple_darwin="$STAND_IN/cc"
export AR_aarch64_apple_darwin="$STAND_IN/ar"
export CARGO_TARGET_DIR="${MANTA_MAC_TARGET_DIR:-target/mac-check}"
if cargo clippy --workspace --all-targets --target "$TARGET" --message-format short \
       -- -D warnings > target/mac-clippy.log 2>&1; then
    echo "mac-check: clippy for $TARGET is clean"
else
    grep -E '^(error|warning: unused)|^crates/' target/mac-clippy.log | head -n 40
    echo "mac-check: FAILED (target/mac-clippy.log)"
    exit 1
fi
