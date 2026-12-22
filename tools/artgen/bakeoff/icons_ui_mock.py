"""A 320x180 mock of the HUD and an inventory window, drawn the way the client draws them:
nine-slices stretch (nearest), bar fills tile across and stretch down, empty slots are multiplied by
the theme's border colour. Files missing under the given root come from godot/assets."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import kit
from font import glyph
from kit import hx

TEXT, DIM, ACCENT = (235, 235, 224), (158, 163, 178), (255, 214, 102)
SLOT_TINT = (0.36, 0.38, 0.48)            # theme COL_PANEL_BORDER, applied to an empty slot
GRID = ["weapon_01", "weapon_02", "weapon_03", "weapon_07", "potion_health", "potion_mana",
        "mat_moss", "mat_crystal", "mat_amber", "mat_shell", "ore_copper", "meal_fish"]
QUICK = ["ability_cinder_bolt", "ability_gyre_cut", "ability_rime_thistle"]


class Mock:
    def __init__(self, root, w=320, h=180):
        self.root = root
        self.a = np.zeros((h, w, 4), dtype=np.uint8)
        with open(os.path.join(kit.CURRENT, "ui", "ui.json")) as f:
            self.cells = {i["id"]: i["atlas"] for i in json.load(f)["icons"]["items"]}
        self.sheet = self.load("ui/icons.png")

    def load(self, rel):
        path = os.path.join(self.root, rel)
        if not os.path.exists(path):
            path = os.path.join(kit.CURRENT, rel)
        with Image.open(path) as im:
            return np.array(im.convert("RGBA"))

    def blit(self, src, x, y):
        h, w = src.shape[:2]
        x0, y0 = max(x, 0), max(y, 0)
        x1, y1 = min(x + w, self.a.shape[1]), min(y + h, self.a.shape[0])
        s = src[y0 - y:y1 - y, x0 - x:x1 - x].astype(np.float32)
        d = self.a[y0:y1, x0:x1]
        k = s[..., 3:4] / 255.0
        d[..., :3] = (s[..., :3] * k + d[..., :3] * (1 - k)).astype(np.uint8)
        d[..., 3] = 255

    def nine(self, name, x, y, w, h, m, tint=None):
        """m: left, top, right, bottom. The start margin wins when a box is smaller than both."""
        src = self.load(f"ui/{name}.png")

        def axis(n, size, a, b):
            i = np.arange(n)
            mid = a + ((i - a + 0.5) * (size - a - b) / max(n - a - b, 1)).astype(int)
            return np.where(i < a, i, np.where(i >= n - b, size - (n - i), mid))
        out = src[axis(h, src.shape[0], m[1], m[3])][:, axis(w, src.shape[1], m[0], m[2])]
        if tint:
            out = out.copy()
            out[..., :3] = (out[..., :3] * np.array(tint)).astype(np.uint8)
        self.blit(out, x, y)

    def text(self, s, x, y, col=TEXT, outline=False):
        for ch in s:
            g = glyph(ch, "bold" if outline else "regular")
            pts = np.argwhere(g)
            if outline:
                for dy in (-1, 0, 1):
                    for dx in (-1, 0, 1):
                        for gy, gx in pts:
                            self.a[y + gy + dy, x + gx + dx] = hx("1a1426")
            for gy, gx in pts:
                self.a[y + gy, x + gx, :3] = col
            x += 8 if outline else 6

    def icon(self, name, x, y):
        c, r = self.cells[name]
        self.blit(self.sheet[r * 16:r * 16 + 16, c * 16:c * 16 + 16], x, y)

    def bar(self, fill, x, y, w, h, frac):
        self.nine("bar_frame", x, y, w, h, (3, 3, 3, 3))
        t = self.load(f"ui/bar_fill_{fill}.png")
        fw, fh = int(w * frac) - 4, h - 4
        rows = ((np.arange(fh) + 0.5) * t.shape[0] / fh).astype(int)
        self.blit(t[rows][:, np.arange(fw) % t.shape[1]], x + 2, y + 2)


def _backdrop(m):
    """Flat cave bands behind the HUD, so plates and icons sit on dark and on mid tones."""
    h, w = m.a.shape[:2]
    m.a[:] = hx("2b2239")
    s = kit.Spr(w, h)
    s.put(s.blob([(0, 60), (60, 74), (110, 58), (150, 90), (130, 180), (-10, 190)]), hx("3a4050"))
    s.put(s.blob([(-10, 128), (40, 118), (90, 134), (140, 126), (330, 150), (340, 200), (-10, 200)]), hx("352a48"))
    s.put(s.blob([(-10, 160), (60, 152), (150, 164), (330, 158), (340, 200), (-10, 200)]), hx("1d1730"))
    m.blit(s.rgba, 0, 0)


def _hero(m, x, y):
    """The player's head and shoulders inside the 22x22 portrait opening."""
    try:
        import cos_preview
        sheet, _ = cos_preview.compose(cos_preview.mannequin())
        cell = cos_preview.cell(sheet, 0, 0)
    except (ImportError, OSError, KeyError):
        return
    with open(os.path.join(kit.CURRENT, "characters", "anim.json")) as f:
        ax, ay = json.load(f).get("anchor", (24, 44))
    ox, oy = int(ax) - 11, int(ay) - 38
    m.blit(cell[max(oy, 0):oy + 22, ox:ox + 22], x, y + max(-oy, 0))


def mock_hud(root):
    m = Mock(root)
    _backdrop(m)
    # player frame (positions of hud.rs)
    m.nine("hud_plate", 2, 2, 166, 40, (6, 6, 6, 6))
    m.blit(m.load("ui/hud_portrait_back.png"), 8, 8)
    _hero(m, 8, 8)
    m.blit(m.load("ui/hud_portrait.png"), 4, 4)
    m.nine("level_badge", 7, 29, 24, 11, (4, 4, 4, 4))
    m.text("12", 11, 30, ACCENT, outline=True)
    m.text("Wren", 39, 5, TEXT, outline=True)
    m.bar("hp", 38, 15, 124, 9, 0.7)
    m.bar("mana", 38, 25, 124, 7, 0.7)
    m.bar("xp", 38, 34, 124, 5, 0.7)
    for i in range(5):
        m.blit(m.load(f"ui/health_pip_{'full' if i < 3 else 'empty'}.png"), 6 + i * 13, 46)
    # quick slots
    for i, name in enumerate(QUICK):
        m.blit(m.load("ui/ability_slot.png"), 6 + i * 25, 150)
        m.icon(name, 9 + i * 25, 153)
    m.blit(m.load("ui/ability_slot.png"), 81, 150)
    m.icon("potion_health", 84, 153)
    # tooltip
    m.nine("tooltip", 6, 80, 122, 44, (4, 4, 4, 4))
    m.text("Lantern Amber", 11, 86, ACCENT)
    m.text("Warm to the touch.", 11, 97, TEXT)
    m.text("Material  x14", 11, 108, DIM)
    # inventory window
    m.nine("tab_active", 180, 6, 44, 14, (4, 4, 4, 2))
    m.text("Bag", 193, 10, ACCENT)
    m.nine("tab_inactive", 225, 6, 44, 14, (4, 4, 4, 2))
    m.text("Skills", 229, 11, DIM)
    m.nine("panel", 174, 19, 142, 157, (6, 6, 6, 6))
    m.text("Satchel", 183, 27, ACCENT)
    m.text("12/15", 278, 27, DIM)
    for i in range(15):
        x, y = 183 + (i % 5) * 25, 38 + (i // 5) * 25
        m.nine("slot_selected" if i == 8 else "slot", x, y, 24, 24, (6, 6, 6, 6),
               SLOT_TINT if i >= 12 else None)
        if i < 12:
            m.icon(GRID[i], x + 4, y + 4)
    m.text("What shall it be?", 183, 118, TEXT)
    for i, (kind, label, col) in enumerate((("normal", "Use", TEXT), ("hover", "Drop", (255, 255, 255)),
                                            ("pressed", "Sort", TEXT))):
        m.nine(f"button_{kind}", 183 + i * 42, 132, 40, 16, (5, 5, 5, 5))
        m.text(label, 183 + i * 42 + (40 - 6 * len(label)) // 2, 136 + (kind == "pressed"), col)
    m.text("Coins 1240", 183, 156, DIM)
    return m.a
