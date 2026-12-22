"""The UI kit's manifest: `godot/assets/ui/kit/kit.json`, the 9-slice margins of the shared pieces every
screen is built from (see docs/UI.md). The pieces themselves are drawn in `redraw/ui_frames.py`."""
from __future__ import annotations

import json
import os

from redraw import ui_frames


def build(out_root):
    d = os.path.join(out_root, "ui", "kit")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "kit.json"), "w") as f:
        json.dump({"nine_slice": ui_frames.nine_slice(kit=True)}, f, indent=1, sort_keys=True)
        f.write("\n")
