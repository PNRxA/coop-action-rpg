#!/usr/bin/env bash
# The same scenes in the real game with the current art and with the redrawn slice.
#   GODOT=/path/to/godot tools/artgen/bakeoff/ingame/capture.sh WORKDIR
# Needs `cargo build -p coop-client` and xvfb. Works on two copies of godot/ in WORKDIR; the
# repository's own godot/ is not touched. Writes previews-tmp/bakeoff/ingame/<scene>_*.png.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../../.." && pwd)
WORK=$(mkdir -p "$1" && cd "$1" && pwd); GODOT=${GODOT:-godot}
for t in current redrawn; do
  rm -rf "$WORK/$t"; mkdir -p "$WORK/$t"
  cp -r "$ROOT/godot" "$WORK/$t/godot"; ln -s "$ROOT/target" "$WORK/$t/target"
done
cp -r "$ROOT/previews-tmp/bakeoff/assets/." "$WORK/redrawn/godot/assets/"
for t in current redrawn; do (cd "$WORK/$t" && "$GODOT" --headless --path godot --import >"$WORK/$t/import.log" 2>&1) & done; wait

shoot() { # tree scene args...
  local t=$1 scene=$2 out="$WORK/shots/$2/$1" ud="$WORK/ud_$1_$2"; shift 2
  rm -rf "$out" "$ud"; mkdir -p "$out" "$ud/godot/app_userdata/coop-action-rpg/characters"
  cp "$HERE/wanderer.json" "$HERE/last.txt" "$ud/godot/app_userdata/coop-action-rpg/characters/"
  (cd "$WORK/$t" && XDG_DATA_HOME=$ud XDG_CONFIG_HOME=$ud XDG_CACHE_HOME=$ud timeout 100 \
    xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --audio-driver Dummy \
    --fixed-fps 60 --path godot -- --solo "$@" --input-script="$HERE/$scene.txt" --input-shots="$out" >"$out/log.txt" 2>&1)
}
for t in current redrawn; do
  shoot $t walk --zone=mossgate_walk --invulnerable --hit-mul=0.05 &
  shoot $t brute --zone=mossgate_walk --enemies=stonehorn --invulnerable &
  wait
  shoot $t hub --zone=hub &
  shoot $t boss --zone=shardcrown_arena --invulnerable &
  wait
done
python3 "$HERE/pair.py" "$WORK/shots"
