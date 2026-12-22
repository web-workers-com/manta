#!/bin/sh
# Makes the signing key of the Linux package repositories, once.
#
#   scripts/repo-key.sh    -> ~/.config/manta/repo-signing-key.asc   the private key: secret
#                             packaging/linux/repo-key.asc           the public key: commit it
#
# The private key goes into the GitHub secret MANTA_REPO_GPG_KEY of
# web-workers-com/manta (used by .github/workflows/release.yml) and into a
# backup. Everyone who set up Manta's package source trusts exactly this key:
# with a new one they would have to set it up again. That is why the key has no
# expiry date, and why this script never overwrites one.
set -eu
cd "$(dirname "$0")/.."
PRIVATE=${MANTA_REPO_KEY:-$HOME/.config/manta/repo-signing-key.asc}
PUBLIC=packaging/linux/repo-key.asc
for f in "$PRIVATE" "$PUBLIC"; do
    [ ! -e "$f" ] || { echo "repo-key: $f is already there, nothing done" >&2; exit 1; }
done
umask 077
mkdir -p "$(dirname "$PRIVATE")"
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill gpg-agent 2>/dev/null || true; rm -rf "$GNUPGHOME"' EXIT
# RSA 4096: every rpm and apt that can run Manta can check it.
gpg --batch --quiet --passphrase '' --quick-generate-key \
    'Manta package repository' rsa4096 sign never
gpg --batch --quiet --armor --export-secret-keys > "$PRIVATE"
gpg --batch --quiet --armor --export > "$PUBLIC"
chmod 644 "$PUBLIC"
echo "private key: $PRIVATE (GitHub secret MANTA_REPO_GPG_KEY, and a backup)"
echo "public key:  $PUBLIC (commit it)"
gpg --batch --with-colons --list-keys | awk -F: '/^fpr:/ { print "fingerprint: " $10; exit }'
