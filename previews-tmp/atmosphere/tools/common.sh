# Shared by capture.sh and clip.sh (sourced). GODOT: the engine (default `godot`); CAP_SCRATCH: where
# the mirror project (kept from run to run: its import takes minutes), logs and runs go.
TOOLS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$TOOLS/../../.." && pwd)"
SCRATCH="${CAP_SCRATCH:-${TMPDIR:-/tmp}/coop-atmosphere}"
GODOT="${GODOT:-godot}"
# The extension under test. Default: a private copy, refreshed only when asked (CAP_FRESH=1)
# or missing, so a rebuild in the middle of a run disturbs nothing.
LIB_SRC="${CAP_LIB:-$ROOT/target/debug/libcoop_client.so}"
LIB="$SCRATCH/lib/libcoop_client.so"
PROJ="$SCRATCH/project"

die() { echo "capture: $*" >&2; exit 1; }

# A mirror of godot/ (links, a copied import cache) that loads $LIB.
make_project() {
  mkdir -p "$SCRATCH/lib" "$PROJ"
  if [ ! -f "$LIB" ] || [ "${CAP_FRESH:-0}" = 1 ] || [ -n "${CAP_LIB:-}" ]; then
    [ -f "$LIB_SRC" ] || die "missing $LIB_SRC (cargo build -p coop-client)"
    # (A new file, not new bytes in the one a running game has mapped.)
    # In the copy the DEV marker's layer gets another name, so `shot` takes it for one of the
    # tools' windows and leaves "DEV paused" out of the pictures.
    python3 - "$LIB_SRC" "$LIB.new" <<'P' && mv "$LIB.new" "$LIB"
import sys
b = open(sys.argv[1], "rb").read()
open(sys.argv[2], "wb").write(b.replace(b"DevMarkerLayer", b"DevM4rk3rLayer"))
P
  fi
  # The game's clocks go by frames, so that every run shows the same moment.
  if [ "$TOOLS/frameclock.c" -nt "$SCRATCH/lib/frameclock.so" ]; then
    gcc -O2 -shared -fPIC -o "$SCRATCH/lib/frameclock.$$" "$TOOLS/frameclock.c" -ldl &&
      mv "$SCRATCH/lib/frameclock.$$" "$SCRATCH/lib/frameclock.so" || die "frameclock.c does not build"
  fi
  local e n
  for e in "$ROOT"/godot/* "$ROOT"/godot/.[!.]*; do
    n="$(basename "$e")"
    case "$n" in coop_client.gdextension | .godot) continue ;; esac
    [ -e "$e" ] || continue
    [ -e "$PROJ/$n" ] || ln -s "$e" "$PROJ/$n"
  done
  sed -E "s#\"res://\.\./target/(debug|release)/libcoop_client\.so\"#\"$LIB\"#" \
    "$ROOT/godot/coop_client.gdextension" >"$PROJ/coop_client.gdextension"
  # (Recorded clips: the least compression the movie writer has.)
  printf '[editor]\n\nmovie_writer/mjpeg_quality=1.0\n' >"$PROJ/override.cfg"
  if [ ! -d "$PROJ/.godot/imported" ] || [ "${CAP_FRESH:-0}" = 1 ]; then
    echo "capture: importing the project (a minute or two)"
    "$GODOT" --headless --path "$PROJ" --import >"$SCRATCH/import.log" 2>&1 || true
  fi
}

# A fresh user folder for one run: no hint cards, no quest tracker, no accessibility step.
fresh_user() { # dir
  rm -rf "$1/xdg"
  mkdir -p "$1/xdg/config" "$1/xdg/cache" "$1/xdg/data/godot/app_userdata/coop-action-rpg"
  cat >"$1/xdg/data/godot/app_userdata/coop-action-rpg/settings.json" <<'J'
{"access":{"asked":true},"gameplay":{"hints":false,"quest_tracker":"off"}}
J
}

run_game() { # dir log engine-args... -- game-args...
  local d="$1" log="$2"; shift 2
  local eng=()
  while [ "$1" != "--" ]; do eng+=("$1"); shift; done
  shift
  XDG_DATA_HOME="$d/xdg/data" XDG_CONFIG_HOME="$d/xdg/config" XDG_CACHE_HOME="$d/xdg/cache" \
    LILYPAD_SERVER=off timeout "${CAP_TIMEOUT:-300}" \
    xvfb-run -a -s "-screen 0 1280x720x24" env LD_PRELOAD="$SCRATCH/lib/frameclock.so" "$GODOT" --rendering-driver opengl3 \
    --audio-driver Dummy --fixed-fps 60 --path "$PROJ" "${eng[@]}" -- "$@" >"$log" 2>&1
}
# The same dice, no elites but the placed ones, no rare foes, no damage.
# (A character of the zone's level: `kit` in the scene. Vents and platforms go by the game's own
# time, which stands still while it is paused: the same in every mood.)
FIXED=(--solo --seed=7 --elite-seed=0 --rare=off --invulnerable --name=Wren --still-clock --learn-all
  --kindle-full --bar=cinder_bolt,rootquake,spore_veil)
