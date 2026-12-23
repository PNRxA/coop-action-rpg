#!/usr/bin/env bash
# Exports the game for one platform and zips it into dist/.
#
#   GODOT=/path/to/godot scripts/export.sh linux-x86_64|windows-x86_64|macos-universal
#
# Needs:
#   - Godot 4.7.x export templates installed for the editor binary (Editor > Manage Export
#     Templates, or unpack the .tpz into the export_templates/<version>.stable dir; see
#     docs/HOSTING.md / .github/workflows/build.yml),
#   - the release extension for the target platform in target/release
#     (libcoop_client.so / coop_client.dll / universal libcoop_client.dylib),
#   - a loadable extension for the machine running the editor (target/debug or the release
#     one), so the import step registers the Rust classes. If target/debug has none, the
#     host's release library is copied there,
#   - cargo and python3, for the licence texts (scripts/third_party.py).
#
# Output: dist/coop-action-rpg-<platform>.zip (+ the unzipped export in dist/<platform>/).
# Logs:   dist/logs/{import,export}-<platform>.log
set -euo pipefail

PLATFORM="${1:?usage: scripts/export.sh linux-x86_64|windows-x86_64|macos-universal}"
GODOT="${GODOT:-godot}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"
OUT="$DIST/$PLATFORM"
LOGS="$DIST/logs"
NAME="coop-action-rpg"

case "$PLATFORM" in
  linux-x86_64)   PRESET="Linux";   LIB="libcoop_client.so";    BIN="$NAME.x86_64" ;;
  windows-x86_64) PRESET="Windows"; LIB="coop_client.dll";      BIN="$NAME.exe" ;;
  macos-universal) PRESET="macOS";  LIB="libcoop_client.dylib"; BIN="$NAME-macos.zip" ;;
  *) echo "unknown platform: $PLATFORM" >&2; exit 2 ;;
esac

if [[ ! -f "$ROOT/target/release/$LIB" ]]; then
  echo "missing target/release/$LIB (build the release extension for $PLATFORM first)" >&2
  exit 1
fi

# The editor itself must be able to load the extension for the host it runs on.
case "$(uname -s)" in
  Linux)  HOST_LIB="libcoop_client.so" ;;
  Darwin) HOST_LIB="libcoop_client.dylib" ;;
  MINGW*|MSYS*|CYGWIN*) HOST_LIB="coop_client.dll" ;;
  *) HOST_LIB="" ;;
esac
if [[ -n "$HOST_LIB" && ! -f "$ROOT/target/debug/$HOST_LIB" ]]; then
  if [[ -f "$ROOT/target/release/$HOST_LIB" ]]; then
    mkdir -p "$ROOT/target/debug"
    cp "$ROOT/target/release/$HOST_LIB" "$ROOT/target/debug/$HOST_LIB"
    echo "editor: using the release $HOST_LIB for the import step"
  else
    echo "no $HOST_LIB in target/debug or target/release: the editor cannot load the extension" >&2
    exit 1
  fi
fi

rm -rf "$OUT"
mkdir -p "$OUT" "$LOGS"

echo "== licence texts"
# (Not only in $OUT: the .app takes it from here, see coop_client.gdextension.)
NOTICES="$ROOT/target/release/THIRD_PARTY.txt"
rm -f "$NOTICES"
python3 "$ROOT/scripts/third_party.py" game "$PLATFORM" "$NOTICES" --godot "$GODOT"

echo "== import ($PLATFORM)"
# Exit status is not reliable for --import (warnings about first-time imports); the export
# step below and the checks after it are what fail the build.
"$GODOT" --headless --path "$ROOT/godot" --import >"$LOGS/import-$PLATFORM.log" 2>&1 || true
if ! grep -q "coop_client" "$ROOT/godot/.godot/extension_list.cfg" 2>/dev/null; then
  echo "import did not register the extension (godot/.godot/extension_list.cfg); log:" >&2
  tail -n 50 "$LOGS/import-$PLATFORM.log" >&2
  exit 1
fi

echo "== export ($PRESET -> $OUT/$BIN)"
if ! "$GODOT" --headless --path "$ROOT/godot" --export-release "$PRESET" "$OUT/$BIN" \
    >"$LOGS/export-$PLATFORM.log" 2>&1; then
  echo "export failed; log:" >&2
  tail -n 80 "$LOGS/export-$PLATFORM.log" >&2
  exit 1
fi
if grep -E "ERROR|failed" "$LOGS/export-$PLATFORM.log"; then
  echo "export reported errors (see above / $LOGS/export-$PLATFORM.log)" >&2
  exit 1
fi

README_TXT="$OUT/README.txt"
cp "$ROOT/scripts/dist-readme.txt" "$README_TXT"
cp "$NOTICES" "$OUT/THIRD_PARTY.txt"

ZIP="$DIST/$NAME-$PLATFORM.zip"
rm -f "$ZIP"
case "$PLATFORM" in
  macos-universal)
    # Godot already produced a zip containing the .app (with its permissions and ad-hoc
    # signature); add the text files next to it.
    [[ -f "$OUT/$BIN" ]] || { echo "missing $OUT/$BIN" >&2; exit 1; }
    cp "$OUT/$BIN" "$ZIP"
    (cd "$OUT" && zip -q "$ZIP" README.txt THIRD_PARTY.txt)
    # (Not `unzip | grep -q`: grep would stop reading at the first match, and unzip then fails.)
    inside="$(unzip -l "$ZIP")"
    for f in "Contents/Frameworks/$LIB" "Contents/Resources/THIRD_PARTY.txt"; do
      [[ "$inside" == *"$f"* ]] || { echo "$f missing from the .app bundle: $inside" >&2; exit 1; }
    done
    ;;
  *)
    for f in "$BIN" "$NAME.pck" "$LIB"; do
      [[ -f "$OUT/$f" ]] || { echo "missing $OUT/$f after export" >&2; ls -la "$OUT" >&2; exit 1; }
    done
    # A top-level folder inside the zip, so extracting does not spill files.
    STAGE="$DIST/stage/$NAME-$PLATFORM"
    rm -rf "$DIST/stage"
    mkdir -p "$STAGE"
    cp -a "$OUT"/. "$STAGE"/
    [[ "$PLATFORM" == linux-* ]] && chmod +x "$STAGE/$BIN"
    (cd "$DIST/stage" && zip -q -r -X "$ZIP" "$NAME-$PLATFORM")
    rm -rf "$DIST/stage"
    ;;
esac
echo "== done: $ZIP ($(du -h "$ZIP" | cut -f1))"
