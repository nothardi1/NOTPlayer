#!/bin/bash
# usage: sign-apk.sh <unsigned.apk> <signed.apk>
# Signs with the project's permanent key, ANDROID_KEY, which the admin page makes
# (docs/admin/key.js). Without it, with a new key that is thrown away.
set -e
tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
if [ -n "$ANDROID_KEY" ]; then
  key="$(tr -d ' \r\n' <<< "$ANDROID_KEY")"
  base64 -d <<< "${key%%.*}" > "$work/key"
  base64 -d <<< "${key#*.}" > "$work/cert"
  with=(--key "$work/key" --cert "$work/cert")
else
  echo "::warning::No signing key set, using a temporary one. Phones will ask to uninstall the old version before each update. See README."
  keytool -genkeypair -keystore "$work/key" -alias t -keyalg RSA -keysize 2048 -validity 10000 -storepass temporary -keypass temporary -dname "CN=NOTPlayer"
  with=(--ks "$work/key" --ks-pass pass:temporary)
fi
"$tools/zipalign" -p -f 4 "$1" "$work/aligned.apk"
"$tools/apksigner" sign "${with[@]}" --out "$2" "$work/aligned.apk"
"$tools/apksigner" verify --min-sdk-version 26 --print-certs "$2" | grep -E "certificate (DN|SHA-256)"
