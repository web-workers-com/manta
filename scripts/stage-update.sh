#!/usr/bin/env bash
# Stages a signed update for Linux or Windows (see docs/updates.md). macOS has its
# own script, scripts/publish-update.sh: an update there is a signed app bundle.
#
#   scripts/stage-update.sh linux   dist/Manta-<version>-x86_64.AppImage
#   scripts/stage-update.sh windows dist/Manta-<version>-x64-setup.exe
#
# Every system has its own feed with its own app id, so a release signed for one
# system never verifies on another:
#
#   linux    https://manta-filemanager.com/updates/linux/update.json
#            app id com.manta-filemanager.manta.linux
#   windows  https://manta-filemanager.com/updates/windows/update.json
#            app id com.manta-filemanager.manta.windows
#
# 1. reads release-notes/<version>.en.md and .de.md
# 2. fetches the live feed of that system (+ .sig) and adds/replaces this version,
#    keeping the newest N; without a live feed it starts a new one
# 3. signs the entry (absolute URL next to the feed) and the manifest, and checks
#    both with the public key the app embeds
# 4. writes everything to dist/update-staging-<system>/:
#      <file>                       the release itself, goes next to the feed
#      update.json, update.json.sig the feed
#      latest.json                  stable releases only: {version, file, url,
#                                   latest_url, size, sha256, published} for the website
#      release/                     the same files under the names they have in the
#                                   GitHub release, which is one flat folder:
#                                   update-<system>.json, update-<system>.json.sig,
#                                   latest-<system>.json
#
# Nothing is uploaded from here: .github/workflows/release.yml adds release/ and the
# file to the GitHub release, and the maintainer's infrastructure copies them to
# manta-filemanager.com.
#
# Environment:
#   MANTA_UPDATE_KEY       private key (default ~/.config/manta/update-signing-key)
#   MANTA_UPDATE_PUBKEY_FILE  public key to check with (default packaging/update-public-key.txt)
#   MANTA_UPDATE_URL       public feed URL (default: the system's feed above)
#   MANTA_DOWNLOAD_URL     public download folder (default https://manta-filemanager.com/download/)
#   MANTA_UPDATE_NEW_FEED  1 = start a new feed when the live one can't be fetched
#   MANTA_UPDATE_KEEP      how many releases the feed keeps (default 10)
#   MANTA_VERSION          the version (default: from Cargo.toml)
#   MANTA_RELEASE_NOTES_DIR  release notes folder (default release-notes/)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

say()  { printf '\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

SYSTEM=${1:-}
FILE=${2:-}
case "$SYSTEM" in
    linux)   LATEST_NAME=Manta-x86_64.AppImage ;;
    windows) LATEST_NAME=Manta-x64-setup.exe ;;
    *) die "usage: scripts/stage-update.sh linux|windows FILE" ;;
esac
[ -f "$FILE" ] || die "no such file: $FILE"
APP_ID=com.manta-filemanager.manta.$SYSTEM

FEED_URL=${MANTA_UPDATE_URL:-https://manta-filemanager.com/updates/$SYSTEM/update.json}
case "$FEED_URL" in
    https://*/update.json) ;;
    *) die "MANTA_UPDATE_URL must be https://…/update.json (got $FEED_URL)" ;;
esac
DOWNLOAD_URL=${MANTA_DOWNLOAD_URL:-https://manta-filemanager.com/download/}
case "$DOWNLOAD_URL" in https://*/) ;; *) die "MANTA_DOWNLOAD_URL must be https://…/ (trailing slash)" ;; esac
KEEP=${MANTA_UPDATE_KEEP:-10}
[[ "$KEEP" =~ ^[1-9][0-9]*$ ]] || die "MANTA_UPDATE_KEEP must be a positive number"

KEY=${MANTA_UPDATE_KEY:-$HOME/.config/manta/update-signing-key}
[ -f "$KEY" ] || die "no signing key at $KEY (MANTA_UPDATE_KEY)"
PUBKEY_FILE=${MANTA_UPDATE_PUBKEY_FILE:-$ROOT/packaging/update-public-key.txt}
[ -s "$PUBKEY_FILE" ] || die "no public key ($PUBKEY_FILE): the app would not accept updates"

VERSION=${MANTA_VERSION:-$(sed -n '/^\[workspace.package\]/,/^\[/ s/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)}
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "invalid version $VERSION"
case "$VERSION" in *-*) CHANNEL=beta ;; *) CHANNEL=stable ;; esac
NAME=$(basename "$FILE")
case "$NAME" in *"$VERSION"*) ;; *) die "$NAME does not carry the version $VERSION" ;; esac

NOTES_DIR=${MANTA_RELEASE_NOTES_DIR:-$ROOT/release-notes}
NOTES_EN="$NOTES_DIR/$VERSION.en.md"
NOTES_DE="$NOTES_DIR/$VERSION.de.md"
for f in "$NOTES_EN" "$NOTES_DE"; do
    [ -s "$f" ] || die "release notes missing: $f"
done

# Windows runners call it python.
PYTHON=$(command -v python3 || command -v python) || die "python3 not found"
STAGING="$ROOT/dist/update-staging-$SYSTEM"
rm -rf "$STAGING"
mkdir -p "$STAGING/release"
say "Staging Manta $VERSION for $SYSTEM ($CHANNEL), feed $FEED_URL"

# ---------------------------------------------------------------- existing feed
# Whatever comes back is used only after its Ed25519 signature verifies with the
# key (manta-update-sign refuses anything else).
fetch() {
    curl -sS -L --max-time 60 -o "$2" -w '%{http_code}' -H 'Cache-Control: no-cache' "$1" 2>/dev/null || echo 000
}
EXISTING=()
code=$(fetch "$FEED_URL" "$STAGING/.live.json")
case "$code" in
    200)
        [ "$(fetch "$FEED_URL.sig" "$STAGING/.live.json.sig")" = 200 ] \
            || die "the live feed has no update.json.sig; fix or remove the live update.json first"
        say "Merging into the live feed ($(grep -c '"version"' "$STAGING/.live.json" || true) release(s))"
        EXISTING=(--existing "$STAGING/.live.json" --existing-sig "$STAGING/.live.json.sig")
        ;;
    404|410)
        say "No live feed yet; starting a new update.json"
        ;;
    *)
        [ "${MANTA_UPDATE_NEW_FEED:-0}" = 1 ] \
            || die "could not fetch $FEED_URL (HTTP $code). Set MANTA_UPDATE_NEW_FEED=1 to start a new feed (drops older entries)"
        warn "could not fetch $FEED_URL (HTTP $code); starting a new update.json"
        ;;
esac

# ---------------------------------------------------------------- sign
cp "$FILE" "$STAGING/$NAME"
SIGN=(cargo run -q -p manta-updater --bin manta-update-sign --)
# `--zip` names the release file, whatever its format; `min_macos` is part of the
# feed's format and ignored outside macOS.
"${SIGN[@]}" manifest --key "$KEY" --zip "$STAGING/$NAME" --version "$VERSION" \
    --app-id "$APP_ID" --url "${FEED_URL%/update.json}/$NAME" --channel "$CHANNEL" \
    --notes-en "$NOTES_EN" --notes-de "$NOTES_DE" --keep "$KEEP" --out "$STAGING" \
    ${EXISTING[@]+"${EXISTING[@]}"}
rm -f "$STAGING/.live.json" "$STAGING/.live.json.sig"
# Check with the public key the app embeds (catches a key mismatch before users do).
"${SIGN[@]}" verify --pubkey "$PUBKEY_FILE" --manifest "$STAGING/update.json" --zip "$STAGING/$NAME"
grep -q "\"app_id\": \"$APP_ID\"" "$STAGING/update.json" || die "update.json is not for $APP_ID"

cp "$STAGING/update.json" "$STAGING/release/update-$SYSTEM.json"
cp "$STAGING/update.json.sig" "$STAGING/release/update-$SYSTEM.json.sig"

# ---------------------------------------------------------------- download folder
if [ "$CHANNEL" = stable ]; then
    "$PYTHON" -I - "$STAGING/latest.json" "$VERSION" "$NAME" "$LATEST_NAME" "$DOWNLOAD_URL" "$STAGING/$NAME" <<'PY'
import datetime, hashlib, json, os, sys
out, version, name, latest, base, path = sys.argv[1:]
sha = hashlib.sha256()
with open(path, "rb") as f:
    for chunk in iter(lambda: f.read(1 << 20), b""):
        sha.update(chunk)
doc = {
    "version": version,
    "file": name,
    "url": base + name,
    "latest_url": base + latest,
    "size": os.path.getsize(path),
    "sha256": sha.hexdigest(),
    "published": datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z"),
}
with open(out, "w") as f:
    json.dump(doc, f, indent=2)
    f.write("\n")
PY
    cp "$STAGING/latest.json" "$STAGING/release/latest-$SYSTEM.json"
else
    say "$CHANNEL release: no latest.json (the website keeps showing the last stable version)"
fi

say "Staged in $STAGING"
ls -l "$STAGING" "$STAGING/release"
