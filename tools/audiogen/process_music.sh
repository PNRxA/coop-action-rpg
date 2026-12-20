#!/usr/bin/env bash
# raw/music/<name>.mp3 -> godot/assets/audio/music/<name>.ogg : trim leading/trailing silence,
# loudness-normalise to -16 LUFS (true peak -1.5 dB), 44.1 kHz stereo OGG Vorbis q6.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"; OUT="$ROOT/godot/assets/audio/music"; mkdir -p "$OUT"
for f in "$ROOT"/raw/music/*.mp3; do n=$(basename "$f" .mp3)
  ffmpeg -y -loglevel error -i "$f" -af "silenceremove=start_periods=1:start_threshold=-60dB,areverse,silenceremove=start_periods=1:start_threshold=-60dB,areverse,loudnorm=I=-16:TP=-1.5:LRA=11" -ar 44100 -ac 2 -c:a libvorbis -q:a 6 "$OUT/$n.ogg"
  echo "done $n"; done
