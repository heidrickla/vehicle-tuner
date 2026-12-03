#!/usr/bin/env bash
# Builds the phone app with its relay pairings built in and installs it over adb: the adapter's
# session (pixel-obd) and the sensor stream's (pixel-sensors; SENSOR_RELAY_NAME= builds without it).
# The tokens are read from the relay add-on's own store, as console-bridge's tools/fetch-cli-token.sh
# reads the CLI token. They live only in gradle's environment: never printed, never written here,
# and the build and gradle's project cache (whose execution history records task inputs) go outside
# the checkout, so no file in the tree holds it.
#   tools/install-phone-app.sh            build and install
#   tools/install-phone-app.sh --no-install
#   tools/install-phone-app.sh --unpaired   build only, with no pairing, for installs away from home
#                                           (Dropbox, Play testing); it keeps the phone's pairings
# The relay's address and ssh login come from the environment or tools/install-phone-app.env
# (gitignored; copy tools/install-phone-app.env.example).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=/dev/null
[ -f "$here/tools/install-phone-app.env" ] && . "$here/tools/install-phone-app.env"
name=${RELAY_NAME:-pixel-obd}
sensor_name=${SENSOR_RELAY_NAME-pixel-sensors}
relay=${RELAY:-}
relay_ssh=${RELAY_SSH:-}
relay_ssh_key=${RELAY_SSH_KEY:-}
token_store=${RELAY_TOKEN_STORE:-/addon_configs/local_console_relay/tokens.json}
out=${LOCALAPPDATA:-$HOME/.cache}/vehicle-tuner/token-build
install=1
paired=1
# Gradle itself refuses any token in a build marked unpaired (android/build.gradle.kts).
mark=
case ${1:-} in
  "") ;;
  --no-install) install=0 ;;
  --unpaired) install=0; paired=0; mark=-Punpaired; out=${LOCALAPPDATA:-$HOME/.cache}/vehicle-tuner/unpaired-build ;;
  *) echo "usage: $0 [--no-install | --unpaired]" >&2; exit 2 ;;
esac

# The token build must sit outside the checkout.
unix_out=$out
command -v cygpath >/dev/null && unix_out=$(cygpath -u "$out")
case "$(realpath -m "$unix_out")/" in
  "$(realpath "$here")"/*) echo "the token build $out is inside the checkout; nothing built" >&2; exit 2 ;;
esac
case $name in *[!a-z0-9-]*|"") echo "bad relay name: $name" >&2; exit 2 ;; esac
case $sensor_name in *[!a-z0-9-]*) echo "bad sensor relay name: $sensor_name" >&2; exit 2 ;; esac
[ "$sensor_name" = "$name" ] && { echo "the sensor session needs a name of its own, not $name" >&2; exit 2; }
if [ "$paired" = 1 ] && { [ -z "$relay" ] || [ -z "$relay_ssh" ]; }; then
  echo "set RELAY and RELAY_SSH, or copy tools/install-phone-app.env.example to tools/install-phone-app.env" >&2
  exit 2
fi

# One token from the relay's store, checked; nothing about it is printed but its length.
fetch() {
  local t
  t=$(ssh ${relay_ssh_key:+-i "$relay_ssh_key"} -o BatchMode=yes "$relay_ssh" \
    "python3 -c 'import json; print(json.load(open(\"$token_store\"))[\"phones\"].get(\"$1\", \"\"))'")
  case $t in
    *[!0-9a-f]*) echo "the relay's token for $1 is not hex; nothing built" >&2; return 1 ;;
  esac
  if [ ${#t} -ne 64 ]; then
    echo "the relay holds no token for $1 (length ${#t}); mint one with: swcon pair $1 --save-token <file>" >&2
    return 1
  fi
  printf '%s' "$t"
}
token=
sensor_token=
if [ "$paired" = 1 ]; then
  token=$(fetch "$name")
  if [ -n "$sensor_name" ]; then sensor_token=$(fetch "$sensor_name"); fi
else
  relay= name= sensor_name=
fi

if [ "$install" = 1 ] && ! adb get-state >/dev/null 2>&1; then
  echo "no phone on adb; pair wireless debugging first (adb pair <phone>:<port>)" >&2
  exit 1
fi

root=$out
command -v cygpath >/dev/null && root=$(cygpath -w "$out")
gradlew="$here/android/gradlew"
[ -f "$here/android/gradlew.bat" ] && command -v cygpath >/dev/null && gradlew="$here/android/gradlew.bat"
RELAY=$relay RELAY_NAME=$name RELAY_TOKEN=$token SENSOR_RELAY_NAME=$sensor_name SENSOR_RELAY_TOKEN=$sensor_token "$gradlew" -p "$here/android" :app:assembleDebug "-PbuildRoot=$root" --project-cache-dir "$root/.gradle" --no-configuration-cache --no-build-cache -q ${mark:+"$mark"}
unset token sensor_token
apk="$out/app/outputs/apk/debug/app-debug.apk"
if [ "$paired" = 0 ]; then
  # Both token fields must be empty in what was compiled, or the APK is not one to share.
  config=$(find "$out/app/generated/source/buildConfig" -name BuildConfig.java)
  for field in RELAY_TOKEN SENSOR_RELAY_TOKEN; do
    if ! grep -q "String $field = \"\";" "$config"; then
      echo "$field is not empty in $config; do not share $apk" >&2
      exit 1
    fi
  done
  echo "built $apk with no pairing; installed over a paired build it keeps the phone's pairings"
  exit 0
fi
echo "built $apk, paired as $name${sensor_name:+ and $sensor_name} with $relay"
[ "$install" = 1 ] && adb install -r "$apk"
exit 0
