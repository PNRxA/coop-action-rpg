#!/usr/bin/env bash
# Performance harness: runs fixed scenes against the RELEASE extension and reports frame-time
# distribution, per-system CPU time, allocations, draw calls (windowed only), nodes, memory,
# zone load / composition / save times. See docs/PERFORMANCE.md.
#
#   scripts/perf.sh                       # every headless scene, 3 runs each, median table
#   scripts/perf.sh hub-idle combat-solo  # chosen scenes (or groups: headless, windowed, net, budget,
#                                         # presets = the graphics presets' scenes, weather = the hub and a fight in each)
#   scripts/perf.sh --reps=5 --out=DIR    # runs per scene, where JSON + logs go
#   scripts/perf.sh --check budget        # fail if a scene breaks scripts/perf-budgets.txt
#   scripts/perf.sh --list
#
# Options: --no-build (use the existing target/release build), --reps=N (default 3),
# --out=DIR (default a temporary directory), --check (compare medians with the budgets),
# --debug-lib (use target/debug instead, for comparisons).
#
# The Godot editor binary always loads `linux.debug.*` from coop_client.gdextension, so the
# harness runs a mirror of godot/ (symlinks + a copied import cache, target/perf-project) whose
# .gdextension points at target/release/libcoop_client.so. Headless scenes use --fixed-fps 60:
# every frame is 1/60 s of game time and runs as fast as the CPU allows, so the frame interval
# is the CPU cost of a frame. Windowed scenes (xvfb + software OpenGL) add draw calls and
# texture memory; their frame times include software rasterisation and are not GPU numbers.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
REPS=3
BUILD=1
CHECK=0
LIBDIR=release
OUT=""
WANT=()

# name | groups | frames | warmup | launch flags (after --)
SCENES="
title|headless budget|600|120|
hub-idle|headless budget|1200|180|--solo --zone=hub --bot --route=
hub-crowd8|headless budget|1200|30|--solo --zone=hub --bot --route= --cosmetics-test=crowd=8,pets
hub-crowd30|headless budget|1200|30|--solo --zone=hub --bot --route= --cosmetics-test=crowd=30,pets
combat-solo|headless budget|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable
combat-elite|headless|2400|300|--solo --bot --fight --zone=crucible_hall --respawn=6 --hit-mul=3 --invulnerable --all-elite
boss1|headless budget|2400|420|--solo --bot --fight --zone=shardcrown_arena --hit-mul=25 --invulnerable
boss2|headless|2400|420|--solo --bot --fight --zone=wraith_arena --hit-mul=25 --invulnerable
boss3|headless|2400|420|--solo --bot --fight --zone=sough_arena --hit-mul=10 --invulnerable
boss4|headless budget|2400|420|--solo --bot --fight --zone=false_harbour --hit-mul=10 --invulnerable
combat-tide|headless budget|2400|300|--solo --bot --fight --zone=bell_deeps --respawn=6 --hit-mul=3 --invulnerable
boss5|headless budget|2400|420|--solo --bot --fight --zone=great_balance --hit-mul=10 --invulnerable
combat-eaves|headless budget|2400|300|--solo --bot --fight --zone=clock_case --respawn=6 --hit-mul=3 --invulnerable
boss6|headless budget|2400|420|--solo --bot --fight --zone=last_shutter --hit-mul=10 --invulnerable
giant|headless budget|6000|900|--solo --zone=lowest_landing --giant-bot --giant-call --giant-coins=1000 --giant-beaten --giant-in=1 --giant-level=66 --invulnerable
combat-dusk|headless budget|2400|300|--solo --bot --fight --zone=long_plumb --respawn=6 --hit-mul=3 --invulnerable
ranged-storm|headless budget|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weapon=sling --shot-storm=96
event|headless budget|2400|600|--solo --bot --fight --zone=mossgate_walk --hit-mul=2 --invulnerable --world-event=vigil@mossgate_walk:10:600
sounding|headless budget|3000|3000|--solo --bot --fight --zone=windbreak_gallery --sounding-bot=9 --hit-mul=8 --invulnerable
zone-hop|headless budget|1400|60|--solo --bot --route= --invulnerable --exit-tour
lodge-full|headless budget|1200|420|--solo --zone=hub --lodge-decorate=full
lamps-none|headless|600|420|--solo --zone=rootwound --invulnerable --rare=off
lamps-eight|headless budget|600|420|--solo --zone=rootwound --invulnerable --rare=off --lamp-parade=8
w-hub-idle|windowed|900|180|--solo --zone=hub --bot --route=
w-lamps-none|windowed|600|180|--solo --zone=rootwound --invulnerable --rare=off
w-lamps-eight|windowed|600|180|--solo --zone=rootwound --invulnerable --rare=off --lamp-parade=8
w-weather-clear|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=clear
w-weather-rain|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=rain
w-weather-spores|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=spores
w-weather-ash|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=ash
w-weather-mist|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=mist
w-weather-glass|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=glass
w-weather-draught|windowed weather|900|180|--solo --zone=hub --bot --route= --weather=draught
w-combat-weather-clear|windowed weather|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weather=clear
w-combat-weather-rain|windowed weather|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weather=rain
w-combat-weather-mist|windowed weather|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weather=mist
w-combat-weather-draught|windowed weather|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weather=draught
combat-weather|headless budget weather|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weather=rain --weather-slot=5
w-hub-crowd30|windowed|900|30|--solo --zone=hub --bot --route= --cosmetics-test=crowd=30,pets
w-combat-solo|windowed|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable
w-boss1|windowed|900|420|--solo --bot --fight --zone=shardcrown_arena --hit-mul=25 --invulnerable
w-combat-tide|windowed|900|300|--solo --bot --fight --zone=bell_deeps --respawn=6 --hit-mul=3 --invulnerable
w-boss4|windowed|900|420|--solo --bot --fight --zone=false_harbour --hit-mul=10 --invulnerable
w-combat-dusk|windowed|900|300|--solo --bot --fight --zone=long_plumb --respawn=6 --hit-mul=3 --invulnerable
w-boss5|windowed|900|420|--solo --bot --fight --zone=great_balance --hit-mul=10 --invulnerable
w-combat-eaves|windowed|900|300|--solo --bot --fight --zone=clock_case --respawn=6 --hit-mul=3 --invulnerable
w-boss6|windowed|900|420|--solo --bot --fight --zone=last_shutter --hit-mul=10 --invulnerable
w-giant|windowed|900|900|--solo --zone=lowest_landing --giant-bot --giant-call --giant-coins=1000 --giant-beaten --giant-in=1 --giant-level=66 --invulnerable
w-sounding|windowed|900|3000|--solo --bot --fight --zone=windbreak_gallery --sounding-bot=9 --hit-mul=8 --invulnerable
net-crowd30|net|1200|300|@crowd 30
net-coop8|net|1200|300|@coop8
net-giant30|net|4000|2600|@crowd 30 lowest_landing
combat-magic|headless budget|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --weapon=censer
town-band|net budget|1200|600|@band --zone=hub --route= --cosmetics-test=crowd=30,pets
boss5-party|net budget|1200|420|@party --zone=great_balance --bot --fight --hit-mul=4 --invulnerable
lit-party8|net budget|2400|420|@party8 --zone=false_harbour --afterlit --bot --fight --hit-mul=2 --invulnerable
lit5-party8|net|2400|420|@party8 --zone=great_balance --afterlit --bot --fight --hit-mul=2 --invulnerable
hub-idle-low|headless budget presets|1200|180|--solo --zone=hub --bot --route= --graphics=low
hub-idle-medium|headless presets|1200|180|--solo --zone=hub --bot --route= --graphics=medium
combat-solo-low|headless budget presets|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --graphics=low
combat-solo-medium|headless presets|2400|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --graphics=medium
w-hub-idle-low|windowed presets|900|180|--solo --zone=hub --bot --route= --graphics=low
w-hub-idle-medium|windowed presets|900|180|--solo --zone=hub --bot --route= --graphics=medium
w-combat-solo-low|windowed presets|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --graphics=low
w-combat-solo-medium|windowed presets|900|300|--solo --bot --fight --zone=breathing_hall --respawn=6 --hit-mul=3 --invulnerable --graphics=medium
"
GROUPS_ALL="headless windowed net budget presets weather all"

scene_names() { echo "$SCENES" | awk -F'|' 'NF>3{print $1}'; }
field() { echo "$SCENES" | awk -F'|' -v s="$1" -v f="$2" '$1==s{print $f}'; }
in_group() { [ "$2" = all ] && return 0; case " $(field "$1" 2) " in *" $2 "*) return 0 ;; esac; return 1; }

for a in "$@"; do
  case "$a" in
    -h | --help) sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    --list) echo "$SCENES" | awk -F'|' 'NF>3{printf "  %-14s %-18s %5s frames  %s\n", $1, $2, $3, $5}'; exit 0 ;;
    --no-build) BUILD=0 ;;
    --reps=*) REPS="${a#--reps=}" ;;
    --out=*) OUT="${a#--out=}" ;;
    --check) CHECK=1 ;;
    --debug-lib) LIBDIR=debug ;;
    -*) echo "unknown option $a"; exit 2 ;;
    *) WANT+=("$a") ;;
  esac
done
[ "${#WANT[@]}" -eq 0 ] && WANT=(headless)
SELECTED=()
for s in $(scene_names); do
  for w in "${WANT[@]}"; do
    if [ "$w" = "$s" ] || { [[ " $GROUPS_ALL " == *" $w "* ]] && in_group "$s" "$w"; }; then
      SELECTED+=("$s"); break
    fi
  done
done
[ "${#SELECTED[@]}" -gt 0 ] || { echo "no scene selected (see --list)"; exit 2; }

if [ "$BUILD" = 1 ]; then
  if [ "$LIBDIR" = release ]; then
    cargo build --release -p coop-client -p coop-server || exit 1
    cargo build --release -p coop-server --example crowd || exit 1
  else
    cargo build -p coop-client -p coop-server --example crowd || exit 1
  fi
fi
# PERF_LIB=<path>: measure another build of the library (e.g. a saved baseline).
LIB="${PERF_LIB:-$ROOT/target/$LIBDIR/libcoop_client.so}"
[ -f "$LIB" ] || { echo "missing $LIB"; exit 1; }
SERVER_BIN="$ROOT/target/release/coop-server"
[ -x "$SERVER_BIN" ] || SERVER_BIN="$ROOT/target/debug/coop-server"
CROWD_BIN="$ROOT/target/release/examples/crowd"
[ -x "$CROWD_BIN" ] || CROWD_BIN="$ROOT/target/debug/examples/crowd"

# The release mirror of the project (see the header).
PROJ="$ROOT/target/perf-project-$([ -n "${PERF_LIB:-}" ] && echo custom || echo "$LIBDIR")"
mkdir -p "$PROJ"
"$GODOT" --headless --path godot --import >/dev/null 2>&1 || true
for e in godot/* godot/.[!.]*; do
  n="$(basename "$e")"
  case "$n" in coop_client.gdextension | .godot) continue ;; esac
  [ -e "$PROJ/$n" ] || ln -s "$ROOT/$e" "$PROJ/$n"
done
rm -rf "$PROJ/.godot" && cp -r godot/.godot "$PROJ/.godot"
sed -E "s#\"res://\.\./target/(debug|release)/libcoop_client\.so\"#\"$LIB\"#" \
  godot/coop_client.gdextension >"$PROJ/coop_client.gdextension"

if [ -n "$OUT" ]; then mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"; else OUT="$(mktemp -d "${TMPDIR:-/tmp}/perf.XXXXXX")"; fi
echo "== perf: ${SELECTED[*]} ($REPS runs each, $LIBDIR library) -> $OUT"

PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done; }
trap cleanup EXIT

run_godot() { # mode dir log args... (the same foes roll elite in every run; `title` is the title)
  local mode="$1" d="$2" log="$3"; shift 3
  local xdg="$d/xdg"
  mkdir -p "$xdg/data" "$xdg/config" "$xdg/cache"
  # (Still and clear, unless a scene is about the weather.)
  case " $* " in *" --weather="*) ;; *) set -- "$@" --weather=clear ;; esac
  if [ "$mode" = windowed ]; then
    XDG_DATA_HOME="$xdg/data" XDG_CONFIG_HOME="$xdg/config" XDG_CACHE_HOME="$xdg/cache" \
      timeout 900 xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --audio-driver Dummy \
      --resolution 1280x720 --path "$PROJ" "$@" --elite-seed=0 --no-access-step >"$log" 2>&1
  else
    XDG_DATA_HOME="$xdg/data" XDG_CONFIG_HOME="$xdg/config" XDG_CACHE_HOME="$xdg/cache" \
      timeout 900 "$GODOT" --headless "${PACE[@]}" --path "$PROJ" "$@" --elite-seed=0 --no-access-step >"$log" 2>&1
  fi
}

wait_for() { # file pattern seconds
  for _ in $(seq $(($3 * 5))); do grep -q -- "$2" "$1" 2>/dev/null && return 0; sleep 0.2; done
  return 1
}

run_scene() { # scene rep
  local s="$1" r="$2" d="$OUT/$1/run$2"
  mkdir -p "$d"
  local frames warm flags mode
  frames=$(field "$s" 3); warm=$(field "$s" 4); flags=$(field "$s" 5)
  mode=headless
  in_group "$s" windowed && mode=windowed
  local H=(--perf-harness="$s" --perf-frames="$frames" --perf-warmup="$warm" --perf-out="$d/summary.json" --perf-quit)
  local t0 t1
  t0=$(date +%s%N)
  case "$flags" in
    "@crowd "*)
      local port=$((30000 + RANDOM % 20000))
      # "@crowd N [ZONE]": at the landing they call Old Fathom.
      local n zone _ play=(--bot --fight --hit-mul=9)
      read -r _ n zone <<<"$flags"; zone="${zone:-rootwound}"
      [ "$zone" != lowest_landing ] || play=(--giant-bot --giant-level=66 --no-access-step)
      NO_COLOR=1 RUST_LOG=info,zone=debug "$SERVER_BIN" --bind 127.0.0.1 --port "$port" --data "$d/worlds" --sim-flags="--rare=off --giant-in=2" >"$d/server.log" 2>&1 &
      local sp=$!; PIDS+=("$sp"); sleep 0.5
      PACE=()
      run_godot headless "$d" "$d/game.log" -- --connect="ws://127.0.0.1:$port" --world=crowd --zone="$zone" \
        "${play[@]}" --invulnerable --profile=perf "${H[@]}" &
      local gp=$!
      wait_for "$d/game.log" "zone welcome: zone=$zone" 60
      "$CROWD_BIN" "ws://127.0.0.1:$port" "$n" 70 "$sp" "zone=$zone" >"$d/crowd.txt" 2>&1 &
      local cp=$!
      wait "$gp"; kill "$cp" 2>/dev/null; wait "$cp" 2>/dev/null; kill "$sp" 2>/dev/null; wait "$sp" 2>/dev/null
      ;;
    "@coop8")
      local port=$((30000 + RANDOM % 20000)) pids=() i
      "$SERVER_BIN" --bind 127.0.0.1 --port "$port" --data "$d/worlds" --sim-flags="--respawn=12 --rare=off" >"$d/server.log" 2>&1 &
      local sp=$!; PIDS+=("$sp"); sleep 0.5
      PACE=()
      local C=(--connect="ws://127.0.0.1:$port" --world=eight --zone=rootwound --bot --fight --hit-mul=9 --invulnerable --respawn=12)
      for i in 1 2 3 4 5 6 7 8; do
        local extra=()
        # P1 (who came first) and P8 are measured.
        [ "$i" = 1 ] && extra=("${H[@]}")
        [ "$i" = 8 ] && extra=(--perf-harness="$s-p8" --perf-frames="$frames" --perf-warmup="$warm" --perf-out="$d/summary-p8.json" --perf-quit)
        run_godot headless "$d" "$d/p$i.log" -- "${C[@]}" --name="P$i" --profile="e8-$i" "${extra[@]}" &
        pids+=($!)
        wait_for "$d/p$i.log" "zone welcome: zone=rootwound" 60
      done
      wait "${pids[0]}" "${pids[7]}"
      for i in "${pids[@]}"; do kill "$i" 2>/dev/null; done
      for i in "${pids[@]}"; do wait "$i" 2>/dev/null; done
      kill "$sp" 2>/dev/null; wait "$sp" 2>/dev/null
      ;;
    "@band "* | "@party "* | "@party8 "*)
      # The first client is measured, in real time. band: it stands among 30 dressed puppets while five
      # others play together to a beat; party: a boss fought by a blade and all three focuses; party8: by two of each.
      local port=$((30000 + RANDOM % 20000)) pids=() i extra
      "$SERVER_BIN" --bind 127.0.0.1 --port "$port" --data "$d/worlds" --sim-flags="${flags#* } --rare=off" >"$d/server.log" 2>&1 &
      local sp=$!; PIDS+=("$sp"); sleep 0.5
      PACE=()
      local C=(--connect="ws://127.0.0.1:$port" --world=many) kinds=()
      if [ "${flags%% *}" = @band ]; then
        kinds=(--bot --music-bot=lute --music-bot=fiddle --music-bot=drum --music-bot=bars --music-bot=whistle)
      else
        kinds=(--weapon=1 --weapon=wisplamp --weapon=spindle --weapon=censer)
        [ "${flags%% *}" = @party8 ] && kinds+=("${kinds[@]}")
      fi
      for i in "${!kinds[@]}"; do
        # shellcheck disable=SC2206
        extra=(${flags#* } "${kinds[$i]}")
        [ "$i" = 0 ] && extra+=("${H[@]}")
        if [ "$i" != 0 ] && [ "${flags%% *}" = @band ]; then
          extra=(--zone=hub "${kinds[$i]}" --music-beat=3 --music-notes=100000)
        fi
        run_godot headless "$d" "$d/p$i.log" -- "${C[@]}" --name="P$i" --profile="p$i" "${extra[@]}" &
        pids+=($!)
        wait_for "$d/p$i.log" "zone welcome: zone=" 60
      done
      wait "${pids[0]}"
      for i in "${pids[@]}"; do pkill -P "$i" 2>/dev/null; kill "$i" 2>/dev/null; done
      for i in "${pids[@]}"; do wait "$i" 2>/dev/null; done
      kill "$sp" 2>/dev/null; wait "$sp" 2>/dev/null
      ;;
    *)
      PACE=(--fixed-fps 60)
      # shellcheck disable=SC2086
      run_godot "$mode" "$d" "$d/game.log" -- $flags ${PERF_EXTRA:-} --profile=perf "${H[@]}"
      ;;
  esac
  t1=$(date +%s%N)
  echo "$(((t1 - t0) / 1000000))" >"$d/wall_ms"
  if [ ! -s "$d/summary.json" ]; then
    echo "   $s run $r: no summary (see $d/game.log)"; return 1
  fi
  grep -E "ERROR|panicked" "$d"/*.log | head -3 | sed 's/^/   /'
  return 0
}

FAILED=0
for s in "${SELECTED[@]}"; do
  for r in $(seq "$REPS"); do
    run_scene "$s" "$r" || FAILED=1
  done
done

BARGS=()
[ "$CHECK" = 1 ] && BARGS=(--budgets="$ROOT/scripts/perf-budgets.txt")
python3 "$ROOT/scripts/perf_report.py" "$OUT" "${BARGS[@]}" --json="$OUT/medians.json" "${SELECTED[@]}"
rc=$?
echo "== logs and JSON: $OUT"
[ "$FAILED" = 0 ] && exit "$rc"
exit 1
