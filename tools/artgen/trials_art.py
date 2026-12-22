"""Lantern Trials props (docs/TRIALS.md): drawn in redraw/trial_props.py (bell, pressure plate, lantern,
altar) and redraw/hub_furniture.py (the Trial Gate). Their cells and rows are in layout.json; what is
left here is which cell edges they may touch (verify.py)."""

PROPS = {}

# Everything stands on the bottom row of its cell (the anchor).
EDGE_OK = {k: ("bottom",) for k in ("trial_bell", "trial_plate", "trial_lantern", "trial_altar")}
EDGE_OK["trial_plate"] = ("bottom", "left", "right")
