#!/usr/bin/env bash
# make release-full VERSION=<version> RELEASE_CHANNEL=test|real: the whole release from this Mac, in one go.
# The macOS installer is built here, the Windows installer on the Windows build machine
# (release-build-windows-remote), then both are published. The installers already in the release folder are
# removed first, so both that go out are built from the commit this repository is at now, never one left from an
# earlier build. The update key's password is read once (keychain item RELEASE_KEY_KEYCHAIN, else asked for) and
# serves all three steps. The Windows machine is reached as release-build-windows-remote describes.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
load_conf
require_version
case "${RELEASE_CHANNEL:-}" in
  test|real) ;;
  *) die "say which feed: RELEASE_CHANNEL=test or RELEASE_CHANNEL=real. Nothing was built." ;;
esac
[ -z "$(git -C "$ROOT" status --porcelain)" ] || die "this checkout has changes; a release is built from a clean commit. Nothing was built."

OUT="${RELEASE_OUT_DIR:-$ROOT/target/release-out/$VERSION}"
NOTES="${RELEASE_NOTES_FILE:-$OUT/notes.md}"
[ -s "$NOTES" ] || die "no release notes at $NOTES; write them there or set RELEASE_NOTES_FILE. Nothing was built."

if [ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD+x}" ]; then
  if [ -n "${RELEASE_KEY_KEYCHAIN:-}" ]; then
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$("${RELEASE_SECURITY_TOOL:-security}" find-generic-password -a "${USER:-$(id -un)}" -s "$RELEASE_KEY_KEYCHAIN" -w 2>/dev/null)" \
      || die "the keychain item $RELEASE_KEY_KEYCHAIN could not be read. Nothing was built."
  else
    printf 'Password for the update key: ' >&2
    IFS= read -rs TAURI_SIGNING_PRIVATE_KEY_PASSWORD < /dev/tty || true
    printf '\n' >&2
  fi
fi
TAURI_SIGNING_PRIVATE_KEY="${TAURI_SIGNING_PRIVATE_KEY:-$HOME/ordin-update.key}"
export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD RELEASE_CHANNEL VERSION

# Installers from an earlier build must not ride along with this one.
if [ -d "$OUT" ]; then
  find "$OUT" -maxdepth 1 -type f ! -name notes.md -delete
  note "cleared earlier installers from $OUT (notes.md kept)"
fi

COMMIT="$(git -C "$ROOT" rev-parse --short HEAD)"
note "1/3 macOS installer, built here from $COMMIT (the gate is checked first)"
PUBLISH=0 "$(dirname "$0")/release.sh"
note "2/3 Windows installer, built on the Windows build machine from $COMMIT"
"$(dirname "$0")/build-windows-remote.sh"
note "3/3 publishing $VERSION to the $RELEASE_CHANNEL feed"
"$(dirname "$0")/publish.sh"
note "released $VERSION ($RELEASE_CHANNEL feed) from $COMMIT"
