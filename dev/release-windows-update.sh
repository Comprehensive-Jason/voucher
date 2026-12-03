#!/usr/bin/env bash
# Signs a release's Windows installer with Voucher's update key and attaches
# the signature and latest.json, the file the Windows app reads to find an
# update. The key never leaves this machine: Actions builds the installer, and
# only an installer signed here (for this exact version) will install itself
# on a PC. The key and its password are read from VOUCHER_UPDATER_KEY and
# VOUCHER_UPDATER_PASSWORD_FILE, or ~/.config/voucher/windows-updater.key and
# windows-updater.password beside it.
#
#   dev/release-windows-update.sh v0.1.1
#
# Run it once the tag's Release workflow has attached the Windows installer;
# dev/release-android.sh runs it at its end.
set -euo pipefail

tag="${1:?usage: dev/release-windows-update.sh vX.Y.Z}"
version="${tag#v}"
root="$(git rev-parse --show-toplevel)"
key="${VOUCHER_UPDATER_KEY:-$HOME/.config/voucher/windows-updater.key}"
password="${VOUCHER_UPDATER_PASSWORD_FILE:-$HOME/.config/voucher/windows-updater.password}"
[[ -f "$key" && -f "$password" ]] || { echo "No update key at $key (and its password beside it); a Windows update must be signed." >&2; exit 1; }

repo="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
installer="Voucher_${version}_x64-setup.exe"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

gh release download "$tag" --pattern "$installer" --dir "$work" 2> /dev/null \
  || { echo "$tag has no $installer yet; run this again once its Release workflow finishes." >&2; exit 1; }

# The signature names the version, so the app refuses this installer if a
# latest.json ever announces it as another version.
(cd "$root/apps/voucher" && TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat "$password")" \
  npx tauri signer sign --app-version "$version" --private-key-path "$key" "$work/$installer" > /dev/null)

SIGNATURE="$(cat "$work/$installer.sig")" \
URL="https://github.com/$repo/releases/download/$tag/$installer" \
VERSION="$version" \
node -e '
  const { SIGNATURE, URL, VERSION } = process.env;
  const latest = {
    version: VERSION,
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature: SIGNATURE, url: URL } },
  };
  require("fs").writeFileSync(process.argv[1], JSON.stringify(latest, null, 2) + "\n");
' "$work/latest.json"

gh release upload "$tag" "$work/$installer.sig" "$work/latest.json" --clobber
echo "Signed $installer and attached latest.json to $tag."
