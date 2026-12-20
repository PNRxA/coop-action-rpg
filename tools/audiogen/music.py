#!/usr/bin/env python3
"""Regenerate a music track by name (see music_prompts.json): music.py <name> [...]
Sends no API key: in the Claude Code cloud environment the proxy injects it; elsewhere set
ELEVENLABS_API_KEY and it is sent as xi-api-key (caller-supplied). Writes raw/music/<name>.mp3."""
import json, os, sys, urllib.request, urllib.error
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
URL = "https://api.elevenlabs.io/v1/music?output_format=mp3_44100_128"
spec = json.load(open(os.path.join(HERE, "music_prompts.json")))
for n in sys.argv[1:]:
    s = spec[n]
    body = {"prompt": s["prompt"], "music_length_ms": s["length_ms"], "force_instrumental": True, "model_id": "music_v1"}
    h = {"Content-Type": "application/json"}
    if os.environ.get("ELEVENLABS_API_KEY"): h["xi-api-key"] = os.environ["ELEVENLABS_API_KEY"]
    try:
        with urllib.request.urlopen(urllib.request.Request(URL, json.dumps(body).encode(), h), timeout=600) as r: data = r.read()
    except urllib.error.HTTPError as e:
        sys.exit(f"{n}: HTTP {e.code}: {e.read()[:500].decode(errors='replace')}")
    out = os.path.join(ROOT, "raw", "music", n + ".mp3"); os.makedirs(os.path.dirname(out), exist_ok=True)
    open(out, "wb").write(data); print(f"{n}: {len(data)} bytes")
