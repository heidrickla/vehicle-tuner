#!/usr/bin/env bash
# Checks that the gradle build itself refuses a pairing token wherever the build or its project
# cache could put it in the checkout, with the shared build cache on, and in a build marked
# unpaired. The token is a throwaway made here, never a relay token, and is never printed. The
# android project is copied into a scratch checkout first, so even a broken guard writes nothing
# into this tree.
#   tools/check-token-guard.sh     exit 0 when every case holds, 1 when one does not
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/checkout" "$tmp/outside"
tar -C "$here" --exclude=build --exclude=.gradle --exclude=.kotlin --exclude=local.properties \
  -cf - android | tar -C "$tmp/checkout" -xf -
throwaway=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
[ ${#throwaway} -eq 64 ] || { echo "could not make a throwaway token" >&2; exit 1; }

win() { if command -v cygpath >/dev/null; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
project=$tmp/checkout/android
gradlew="$project/gradlew"
[ -f "$project/gradlew.bat" ] && command -v cygpath >/dev/null && gradlew="$project/gradlew.bat"
outside=$(win "$tmp/outside")

# Files under a directory that hold the throwaway; only a count leaves this function.
holding() { grep -rlF "$throwaway" "$1" 2>/dev/null | wc -l | tr -d ' '; }

# gradle with the throwaway as both tokens (or none); output goes to a log, never the screen.
build() {
  local token=$1; shift
  RELAY_TOKEN=$token SENSOR_RELAY_TOKEN=$token "$gradlew" -p "$(win "$project")" \
    :app:generateDebugBuildConfig --no-daemon "${cache:---no-build-cache}" --no-configuration-cache -q "$@" \
    >"$tmp/gradle.log" 2>&1
}

failed=0
refused() {
  local name=$1 why=$2; shift 2
  if build "$throwaway" "$@"; then
    echo "FAIL $name: gradle built with a token; $(holding "$tmp/checkout") files in the checkout hold it"; failed=1
  elif ! grep -qF "$why" "$tmp/gradle.log"; then
    echo "FAIL $name: gradle failed, but not with the guard's refusal"; failed=1
  elif [ "$(holding "$tmp/checkout")" != 0 ] || [ "$(holding "$tmp/outside")" != 0 ]; then
    echo "FAIL $name: refused, but a file holds the token"; failed=1
  else
    echo "ok $name: refused, and no file holds the token"
  fi
}

refused "no -PbuildRoot" "inside the checkout" --project-cache-dir "$outside\\cache"
refused "the project cache in the checkout" "inside the checkout" "-PbuildRoot=$outside"
refused "neither moved" "inside the checkout"
cache=--build-cache refused "the build cache on" "with the build cache on" "-PbuildRoot=$outside" --project-cache-dir "$outside\\cache"
refused "-Punpaired" "set in an unpaired build" "-PbuildRoot=$outside" --project-cache-dir "$outside\\cache" -Punpaired

# Controls: the guard lets a token build outside the checkout through, and its token lands
# there (so the file search can see one); an in-tree build with no token still works.
if build "$throwaway" "-PbuildRoot=$outside" --project-cache-dir "$outside\\cache" \
  && [ "$(holding "$tmp/outside")" != 0 ] && [ "$(holding "$tmp/checkout")" = 0 ]; then
  echo "ok both outside: built, the token only outside the checkout"
else
  echo "FAIL both outside: the build or the search did not do what it should"; failed=1
fi
if build ""; then
  echo "ok no token: built in the checkout"
else
  echo "FAIL no token: an unpaired in-tree build failed"; failed=1
fi
exit $failed
