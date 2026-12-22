"""The one place that says which pose table the paper doll is drawn and measured with.

`rig.all_frames()` reads the active table, and everything uses that: `parts.py`,
`characters.py`, NPC composition, previews and `verify.py`. To move the doll to the redrawn poses,
change ACTIVE here, regenerate all variants (`generate.py characters npc_art cos_catalog`) and
check them together: a half-migrated doll does not line up.
"""
from __future__ import annotations

import importlib

import rig

SETS = {"current": "poses_current", "redrawn": "poses_redrawn"}
ACTIVE = "current"


def table(name=None):
    """{animation: [Pose, ...]} of the named set (default: the active one), checked against
    `rig.ANIMS`."""
    t = importlib.import_module(SETS[name or ACTIVE]).POSES
    for anim, frames, _, _ in rig.ANIMS:
        assert len(t[anim]) == frames, f"{name or ACTIVE}: {anim} has {len(t[anim])} poses, not {frames}"
    return t
