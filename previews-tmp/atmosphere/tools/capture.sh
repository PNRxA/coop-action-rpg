#!/usr/bin/env bash
# The same frozen moment of the game in several looks.
#
#   capture.sh [options] SCENE [moods...]     moods: now a b c d (default: all five)
#     -o DIR        where SCENE_MOOD.png go (default $SCRATCH/out)
#     --no-mood     don't send `mood X` (for builds without the command)
#     --step=N      frames run after each `mood` (default 1: the look switches on the next frame)
#     --relaunch    one launch per mood
#     --probe=N,G   instead: N pictures, G frames apart, from the moment on (SCENE_pNN.png)
#
# SCENE is scenes/SCENE.dev: console commands that lead to the moment; a first line
# `#! --zone=... ` holds launch flags. CAP_FRESH=1 takes a new copy of the built extension.
set -uo pipefail
. "$(dirname "$0")/common.sh"
OUT="$SCRATCH/out" MOOD=1 STEP=1 RELAUNCH=0 PROBE="" ARGS=()
while [ $# -gt 0 ]; do
  case "$1" in
    -o) OUT="$2"; shift ;;
    --no-mood) MOOD=0 ;;
    --step=*) STEP="${1#*=}" ;;
    --relaunch) RELAUNCH=1 ;;
    --probe=*) PROBE="${1#*=}" ;;
    -h | --help) sed -n '2,14p' "$0"; exit 0 ;;
    -*) die "unknown option $1" ;;
    *) ARGS+=("$1") ;;
  esac
  shift
done
[ "${#ARGS[@]}" -gt 0 ] || die "which scene? ($(cd "$TOOLS/scenes" && ls *.dev | sed 's/\.dev//' | tr '\n' ' '))"
SCENE="${ARGS[0]}"
MOODS=("${ARGS[@]:1}")
[ "${#MOODS[@]}" -gt 0 ] || MOODS=(now a b c d)
SRC="$TOOLS/scenes/$SCENE.dev"
[ -f "$SRC" ] || die "no $SRC"
mkdir -p "$OUT"
make_project
read -ra FLAGS <<<"$(sed -n '1s/^#! *//p' "$SRC")"

one_run() { # moods...
  local d; d="$(mktemp -d "$SCRATCH/run.XXXXXX")"
  fresh_user "$d"
  {
    cat "$SRC"
    echo "pause on"
    echo "where"
    if [ -n "$PROBE" ]; then
      local i n="${PROBE%,*}" g="${PROBE#*,}"
      for ((i = 0; i < n; i++)); do
        printf 'wait 0.05\nshot %s_p%02d\nstep %d\nwait %s\n' "$SCENE" "$i" "$g" \
          "$(awk "BEGIN{print $g/60+0.05}")"
      done
    else
      for m in "$@"; do
        [ "$MOOD" = 1 ] && echo "mood $m"
        [ "$STEP" -gt 0 ] && echo "step $STEP"
        awk "BEGIN{print \"wait \" $STEP/60+0.15}"
        echo "shot ${SCENE}_$m"
      done
    fi
    echo "wait 0.1"
    echo "quit"
  } >"$d/run.dev"
  run_game "$d" "$d/log" --resolution 1280x720 -- "${FIXED[@]}" "${FLAGS[@]}" --exec="$d/run.dev"
  local shots="$d/xdg/data/godot/app_userdata/coop-action-rpg/screenshots"
  cp "$d/log" "$OUT/$SCENE.log"
  if ! compgen -G "$shots/*.png" >/dev/null; then
    tail -30 "$d/log" >&2; die "no pictures (log: $d/log)"
  fi
  cp "$shots"/*.png "$OUT/"
  ls "$shots"/*.png | xargs -n1 basename | sed "s#^#$OUT/#"
  rm -rf "$d"
}
if [ "$RELAUNCH" = 1 ]; then for m in "${MOODS[@]}"; do one_run "$m"; done
else one_run "${MOODS[@]}"; fi
grep -aE '^\[dev\].*(unknown|expected|gave up|no such|can.t)' "$OUT/$SCENE.log" >&2 || true
