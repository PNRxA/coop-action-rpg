#!/usr/bin/env bash
# An 8 s clip (1280x720, H.264, 30 fps) of a walk through Rootwound Terrace, the same in every mood.
#
#   clip.sh MOOD OUT.mp4        MOOD: now a b c d; - for builds without `--mood=`
#
# clip.dev sets the character down, clip.txt holds the keys. START: seconds of the recording
# before the clip.  CAP_FRESH=1 takes a new copy of the built extension.
set -uo pipefail
. "$(dirname "$0")/common.sh"
[ $# = 2 ] || { sed -n '2,8p' "$0"; exit 2; }
MOOD="$1" OUT="$2" START="${START:-7}" LEN="${LEN:-8}"
make_project
d="$(mktemp -d "$SCRATCH/run.XXXXXX")"
fresh_user "$d"
FLAG=(); [ "$MOOD" = - ] || FLAG=(--mood="$MOOD")
CAP_TIMEOUT="${CAP_TIMEOUT:-900}" run_game "$d" "$d/log" --resolution 1280x720 --write-movie "$d/clip.avi" -- \
  "${FIXED[@]}" --zone=rootwound "${FLAG[@]}" --exec="$TOOLS/clip.dev" --input-script="$TOOLS/clip.txt"
cp "$d/log" "$SCRATCH/clip.log"
[ -s "$d/clip.avi" ] || { tail -30 "$d/log" >&2; die "no recording (log: $SCRATCH/clip.log)"; }
mkdir -p "$(dirname "$OUT")"
# (The recording has the game's own 640x360 pixels or the window's; either way whole pixels.)
ffmpeg -v error -y -i "$d/clip.avi" -ss "$START" -t "$LEN" -an \
  -vf "fps=30,scale=1280:720:flags=neighbor,format=yuv420p" \
  -c:v libx264 -preset slow -crf "${CRF:-17}" -movflags +faststart "$OUT" || die "ffmpeg failed"
[ -n "${KEEP:-}" ] && cp "$d/clip.avi" "$KEEP"
rm -rf "$d"
ls -l "$OUT"
