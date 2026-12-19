#!/usr/bin/env bash
# Builds the signed phone and watch APKs for a version tag and attaches them
# to its GitHub release, as voucher-phone-<version>.apk and
# voucher-watch-<version>.apk, so an updater such as Obtainium can follow each
# one with a filter. The signing key never leaves this machine: it is read from
# the properties file the Gradle builds name (VOUCHER_SIGNING_PROPERTIES, or
# ~/.config/voucher/android-signing.properties).
#
#   dev/release-android.sh v0.1.0
#
# Run it on a checkout of the tagged commit, after pushing the tag. The tag's
# Release workflow attaches the Ledger and the Windows installer to the same
# release; whichever finishes first creates it.
set -euo pipefail

tag="${1:?usage: dev/release-android.sh vX.Y.Z}"
root="$(git rev-parse --show-toplevel)"
cd "$root"

version="$(node -p 'require("./apps/voucher/src-tauri/tauri.conf.json").version')"
[[ "$tag" == "v$version" ]] || { echo "Tag $tag doesn't match the app version $version (tauri.conf.json)." >&2; exit 1; }
[[ -z "$(git status --porcelain)" ]] || { echo "The checkout has uncommitted changes." >&2; exit 1; }
git fetch -q origin "refs/tags/$tag:refs/tags/$tag" || { echo "Push $tag to origin first." >&2; exit 1; }
[[ "$(git rev-parse HEAD)" == "$(git rev-parse "$tag^{commit}")" ]] || { echo "HEAD isn't $tag; check it out first." >&2; exit 1; }

signing="${VOUCHER_SIGNING_PROPERTIES:-$HOME/.config/voucher/android-signing.properties}"
[[ -f "$signing" ]] || { echo "No signing properties at $signing; a release must be signed." >&2; exit 1; }

android="apps/voucher/src-tauri/gen/android"

[[ -n "${JAVA_HOME:-}" ]] && export PATH="$JAVA_HOME/bin:$PATH"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export NDK_HOME="${NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
apksigner="$tools/apksigner"

(cd apps/voucher && npx tauri android build --apk)
(cd "$android" && ./gradlew -q :wear:assembleRelease)

phone="$android/app/build/outputs/apk/universal/release/app-universal-release.apk"
watch="$android/wear/build/outputs/apk/release/wear-release.apk"
cert() { "$apksigner" verify --print-certs "$1" | sed -n 's/.*certificate SHA-256 digest: //p' | head -1; }
phone_cert="$(cert "$phone")"
watch_cert="$(cert "$watch")"
[[ -n "$phone_cert" && "$phone_cert" == "$watch_cert" ]] || { echo "The phone and watch APKs aren't signed with the same key." >&2; exit 1; }
# The watch finds the phone by this capability, which only a release build can lose (res/raw/keep.xml).
resources="$("$tools/aapt2" dump resources "$phone")"
[[ "$resources" == *array/android_wear_capabilities*voucher_phone* ]] || { echo "The phone APK lost its voucher_phone capability, so the watch couldn't find it." >&2; exit 1; }

out="$(mktemp -d)"
cp "$phone" "$out/voucher-phone-$version.apk"
cp "$watch" "$out/voucher-watch-$version.apk"

if gh release view "$tag" > /dev/null 2>&1; then
  gh release upload "$tag" "$out"/*.apk --clobber
else
  gh release create "$tag" "$out"/*.apk --verify-tag --generate-notes
fi
echo "Attached to $tag, signed with $phone_cert:"
ls -l "$out"

# The Windows update's signature and latest.json, if Actions has attached the installer by now.
"$root/dev/release-windows-update.sh" "$tag" || echo "Run dev/release-windows-update.sh $tag once the Windows installer is attached."
