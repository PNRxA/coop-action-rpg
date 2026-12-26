#!/usr/bin/env bash
# Long soak runs for leaks and stability (release library; see docs/PERFORMANCE.md).
#
#   scripts/soak.sh solo [SECS]     # the monkey alone for SECS of game time (default 3600),
#                                   # hopping zones and outfits every 45 s
#   scripts/soak.sh coop [SECS]     # four monkeys in one world, real time (default 1800 s):
#                                   # zone hops, outfits, a world event every 2 min, a trade
#   scripts/soak.sh churn [CYCLES]  # the relay under join / leave churn (default 600 cycles)
#
# Options (before the mode): --no-build, --out=DIR. Every client logs `[perf-soak]` lines
# (RSS, nodes, orphan nodes, objects, resources, texture memory) every 30 s of game time; the
# summary prints first / peak / last of each and the growth over the second half of the run
# (warm-up excluded). Uses the release-library mirror of the project that scripts/perf.sh makes.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
BUILD=1
OUT=""
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) BUILD=0; shift ;;
    --out=*) OUT="${1#--out=}"; shift ;;
    *) break ;;
  esac
done
MODE="${1:-solo}"
ARG="${2:-}"
[ -n "$OUT" ] || OUT="$(mktemp -d "${TMPDIR:-/tmp}/soak.XXXXXX")"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

if [ "$BUILD" = 1 ]; then
  cargo build --release -p coop-client -p coop-server || exit 1
  cargo build --release -p coop-server --example churn || exit 1
fi
# The release mirror (scripts/perf.sh builds it; reuse its function by running no scene).
PROJ="$ROOT/target/perf-project-release"
if [ ! -f "$PROJ/coop_client.gdextension" ]; then
  GODOT="$GODOT" bash "$ROOT/scripts/perf.sh" --no-build --reps=0 title >/dev/null 2>&1
fi
SERVER="$ROOT/target/release/coop-server"

PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done; }
trap cleanup EXIT

client() { # name log args...
  local name="$1" log="$2"; shift 2
  local x="$OUT/xdg-$name"
  mkdir -p "$x/data" "$x/config" "$x/cache"
  XDG_DATA_HOME="$x/data" XDG_CONFIG_HOME="$x/config" XDG_CACHE_HOME="$x/cache" \
    "$GODOT" --headless --path "$PROJ" "$@" >"$log" 2>&1
}

summary() { # log...
  python3 - "$@" <<'PY'
import re, sys
for path in sys.argv[1:]:
    rows = []
    for line in open(path, errors="replace"):
        if "[perf-soak]" in line:
            rows.append(dict(re.findall(r"(\w+)=([0-9.]+)", line)))
    if not rows:
        print(f"{path}: no [perf-soak] lines")
        continue
    half = rows[len(rows) // 2:]
    print(f"{path.rsplit('/', 1)[-1]}: {len(rows)} samples over {float(rows[-1]['t']):.0f} s")
    for k in ["rss_mb", "static_mb", "nodes", "orphans", "objects", "resources", "texture_mb"]:
        v = [float(r[k]) for r in rows if k in r]
        h = [float(r[k]) for r in half if k in r]
        if v:
            print(f"  {k:<10} first {v[0]:>8.1f}  peak {max(v):>8.1f}  last {v[-1]:>8.1f}  "
                  f"second half {h[0]:>8.1f} -> {h[-1]:>8.1f} (min {min(h):.1f})")
PY
}

case "$MODE" in
  solo)
    SECS="${ARG:-3600}"
    client solo "$OUT/solo.log" --fixed-fps 60 -- --solo --monkey="$SECS" --monkey-seed=7 --soak-hop=45 \
      --perf-soak=30 --profile=soak
    grep -h "\[monkey\] done\|\[monkey\] BAD" "$OUT/solo.log" | tail -3
    grep -cE "ERROR|panicked" "$OUT/solo.log" | sed 's/^/errors: /'
    grep -h "leaked\|still in use" "$OUT/solo.log" | head -3
    summary "$OUT/solo.log"
    ;;
  coop)
    SECS="${ARG:-1800}"
    PORT=$((30000 + RANDOM % 20000))
    "$SERVER" --bind 127.0.0.1 --port "$PORT" --data "$OUT/worlds" --sim-flags=--world-event=vigil@mossgate_walk:120:90 >"$OUT/server.log" 2>&1 &
    SP=$!; PIDS+=("$SP")
    sleep 0.5
    ( while kill -0 "$SP" 2>/dev/null; do
        echo "[server] t=$SECONDS rss_kb=$(awk '/VmRSS/{print $2}' "/proc/$SP/status" 2>/dev/null) cpu_ticks=$(awk '{print $14+$15}' "/proc/$SP/stat" 2>/dev/null)"
        sleep 30
      done ) >"$OUT/server-rss.log" &
    PIDS+=($!)
    cps=()
    for i in 1 2 3 4; do
      client "c$i" "$OUT/c$i.log" -- --connect="ws://127.0.0.1:$PORT" --world=soak --name="Soak$i" \
        --monkey="$SECS" --monkey-seed=$((i * 11)) --soak-hop=$((50 + i * 10)) --trade-test \
        --world-event=vigil@mossgate_walk:120:90 --perf-soak=30 --profile="soak$i" &
      cps+=($!)
      sleep 2
    done
    wait "${cps[@]}"
    for i in 1 2 3 4; do
      echo "client $i: $(grep -h "\[monkey\] done" "$OUT/c$i.log" | tail -1)"
      echo "  errors: $(grep -cE "ERROR|panicked" "$OUT/c$i.log"), hops: $(grep -c "soak: hop" "$OUT/c$i.log"), trades: $(grep -c "\[trade\] done" "$OUT/c$i.log"), events joined: $(grep -c "\[event\]" "$OUT/c$i.log")"
    done
    summary "$OUT"/c[1-4].log
    echo "server RSS (KiB) every 30 s: $(awk -F'rss_kb=' '{split($2,a," "); printf "%s ", a[1]}' "$OUT/server-rss.log")"
    ;;
  churn)
    CYCLES="${ARG:-600}"
    PORT=$((30000 + RANDOM % 20000))
    "$SERVER" --bind 127.0.0.1 --port "$PORT" --data "$OUT/worlds" --sim-flags=--world-event=vigil@mossgate_walk:120:90 >"$OUT/server.log" 2>&1 &
    SP=$!; PIDS+=("$SP")
    sleep 0.5
    "$ROOT/target/release/examples/churn" "ws://127.0.0.1:$PORT" "$CYCLES" 24 "$SP" | tee "$OUT/churn.log"
    exit "${PIPESTATUS[0]}"
    ;;
  *) echo "unknown mode $MODE (solo | coop | churn)"; exit 2 ;;
esac
echo "== logs: $OUT"
