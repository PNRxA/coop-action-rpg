"""Helpers to assemble tinted characters from the generated sheets (preview + tests)."""
from __future__ import annotations

import os

import numpy as np
from PIL import Image

import parts as P
import rig


def load_sheet(root, layer, n):
    return np.array(Image.open(os.path.join(root, "characters", layer, f"{layer}_{n:02d}.png")).convert("RGBA"))


def tint(sheet, rgb):
    out = sheet.astype(np.float32).copy()
    out[..., :3] *= np.array(rgb[:3], dtype=np.float32) / 255.0
    return out.clip(0, 255).astype(np.uint8)


def over(dst, src):
    """Alpha-composite src over dst (both HxWx4 uint8)."""
    a = src[..., 3:4].astype(np.float32) / 255.0
    out = dst.astype(np.float32)
    out[..., :3] = src[..., :3] * a + out[..., :3] * (1 - a)
    out[..., 3:4] = np.maximum(out[..., 3:4], src[..., 3:4])
    return out.astype(np.uint8)


def compose(root, cfg):
    """cfg: dict layer -> (variant_number or None, tint rgb or None). Returns full composited sheet."""
    sheet = None
    for layer in P.LAYERS:
        if layer not in cfg or cfg[layer][0] is None:
            continue
        n, col = cfg[layer]
        s = load_sheet(root, layer, n)
        if col is not None:
            s = tint(s, col)
        sheet = s if sheet is None else over(sheet, s)
    return sheet


def cell(sheet, row, col):
    c = rig.CELL
    return sheet[row * c:(row + 1) * c, col * c:(col + 1) * c]
