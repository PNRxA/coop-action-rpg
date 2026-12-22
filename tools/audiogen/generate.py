#!/usr/bin/env python3
"""Regenerate ElevenLabs sound effects by name.

Usage: generate.py <name> [<name> ...]   e.g.  generate.py player/slash_01 ui/ui_confirm
       generate.py --all
Writes raw MP3s to <staging>/raw/<category>/<name>.mp3 (then run process.sh).

Auth: this script sends NO API key. In the Claude Code cloud environment the network
proxy injects it. Elsewhere set ELEVENLABS_API_KEY yourself; it is then sent as the
xi-api-key header (the caller is responsible for supplying it).
"""
import json, os, sys, urllib.request
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
URL = "https://api.elevenlabs.io/v1/sound-generation?output_format=mp3_44100_128"

def gen(name, spec):
    body = {"text": spec["text"], "duration_seconds": spec["duration"],
            "prompt_influence": spec.get("influence", 0.5)}
    if spec.get("loop"):
        body["loop"] = True
    headers = {"Content-Type": "application/json", "Accept": "audio/mpeg"}
    key = os.environ.get("ELEVENLABS_API_KEY")
    if key:
        headers["xi-api-key"] = key
    req = urllib.request.Request(URL, json.dumps(body).encode(), headers)
    with urllib.request.urlopen(req, timeout=120) as r:
        data = r.read()
        cost = int(r.headers.get("character-cost") or 0)
    out = os.path.join(ROOT, "raw", name + ".mp3")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "wb") as f:
        f.write(data)
    print(f"{name}: {len(data)} bytes, {cost} credits -> {out}", flush=True)
    return cost

def main():
    book = json.load(open(os.path.join(HERE, "prompts.json")))
    spec = book["sounds"] | book.get("parts", {})
    names = list(spec) if sys.argv[1:] == ["--all"] else sys.argv[1:]
    if not names:
        sys.exit(__doc__)
    total = 0
    for n in names:
        if n not in spec:
            sys.exit(f"unknown sound: {n}")
        total += gen(n, spec[n])
    print(f"total: {total} credits")

if __name__ == "__main__":
    main()
