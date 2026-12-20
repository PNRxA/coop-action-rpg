# audiogen — ElevenLabs SFX/music regeneration

- `prompts.json` — every SFX: prompt text, duration, prompt_influence, loop flag, suggested game event.
- `generate.py <category/name> ...` (or `--all`) — regenerate SFX to `raw/<category>/<name>.mp3`.
- `process.sh [names...]` — trim silence, peak-normalise (-1 dBFS; world ambience -12 dBFS), write WAV (mono 16-bit 44.1 kHz) / OGG into `godot/assets/audio/sfx/`.
- `music_prompts.json`, `music.py <name>`, `process_music.sh` — same for music (`/v1/music`, music_v1, instrumental) into `godot/assets/audio/music/` (-16 LUFS OGG).
- `check.py` — mechanical sanity stats (format, duration, peak/RMS, active fraction, spectral centroid). Not a substitute for listening.

Auth: the scripts send no API key. In the Claude Code cloud environment the network proxy injects it.
Elsewhere the caller must supply an `xi-api-key` header — set `ELEVENLABS_API_KEY` and the scripts send it.
Never commit a key.

Licensing: all audio here was generated with ElevenLabs on a paid plan (Starter), which grants commercial-use rights per ElevenLabs' terms at generation time. Prompts name no existing game, soundtrack or artist.
Generation is non-deterministic: rerunning a name produces a new take, not the same file.
