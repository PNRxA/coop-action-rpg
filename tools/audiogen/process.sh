#!/usr/bin/env bash
# Post-process raw/<cat>/<name>.mp3 -> godot/assets/audio/sfx/<cat>/<name>.(wav|ogg)
# Short SFX: trim silence (-50 dB), peak-normalise to -1 dBFS, 44.1 kHz mono 16-bit WAV.
# world/*_loop (ambience): no trimming (keeps loop seam), peak -12 dBFS, stereo OGG Vorbis.
# other *_loop: no trimming, peak -1 dBFS, mono WAV (set loop mode in Godot import).
# Optional args: only process these names (e.g. player/slash_01).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/godot/assets/audio/sfx"
peak() { ffmpeg -hide_banner -nostats -i "$1" -af volumedetect -f null - 2>&1 | sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB/\1/p'; }
if [ $# -gt 0 ]; then files=(); for n in "$@"; do files+=("$ROOT/raw/$n.mp3"); done; else files=("$ROOT"/raw/*/*.mp3); fi
for f in "${files[@]}"; do
  rel="${f#$ROOT/raw/}"; name="${rel%.mp3}"
  [[ "$name" == music/* || "$name" == parts/* ]] && continue
  mkdir -p "$OUT/$(dirname "$name")"
  if [[ "$name" == world/*_loop ]]; then
    g=$(python3 -c "print(-12 - ($(peak "$f")))")
    ffmpeg -y -loglevel error -i "$f" -af "volume=${g}dB" -ar 44100 -ac 2 -c:a libvorbis -q:a 5 "$OUT/$name.ogg"
  elif [[ "$name" == *_loop ]]; then
    g=$(python3 -c "print(-1 - ($(peak "$f")))")
    ffmpeg -y -loglevel error -i "$f" -af "volume=${g}dB" -ac 1 -ar 44100 -c:a pcm_s16le "$OUT/$name.wav"
  else
    tmp="$(mktemp --suffix=.wav)"
    # -6 dB first: a loud MP3 decodes past full scale and would clip in the 16-bit temp file.
    ffmpeg -y -loglevel error -i "$f" -af "silenceremove=start_periods=1:start_threshold=-50dB,areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse,volume=-6dB" -ac 1 -ar 44100 -c:a pcm_s16le "$tmp"
    g=$(python3 -c "print(-1 - ($(peak "$tmp")))")
    ffmpeg -y -loglevel error -i "$tmp" -af "volume=${g}dB" -ac 1 -ar 44100 -c:a pcm_s16le "$OUT/$name.wav"
    rm -f "$tmp"
  fi
  echo "done $name"
done
