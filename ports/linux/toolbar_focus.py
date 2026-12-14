"""Observe keyboard focus from a separate AT-SPI client during toolbar reflow."""
from contextlib import nullcontext
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from atspi_fixture import Atspi, descendants, eventually, example_application
from pointer_fixture import fixture_pointer, visible_snapshot

pid, scale, window, out, *display = sys.argv[1:]
backend = display[0] if display else "x11"
out = Path(out)
app = example_application(int(pid))


def controls():
    nodes = []
    for node in descendants(app):
        role = node.get_role_name()
        if role not in ("label", "static", "push button", "button", "menu item", "menu"):
            continue
        states = node.get_state_set()
        nodes.append(dict(label=node.get_name(), role=role,
                          enabled=states.contains(Atspi.StateType.ENABLED),
                          focused=states.contains(Atspi.StateType.FOCUSED)))
    return nodes


eventually(controls, "No toolbar controls")
history = []
direction = os.getenv("GLASS_TOOLBAR_DIRECTION") == "1"
study = next((s for s in ("direction", "bidi", "captions") if os.getenv(f"GLASS_TOOLBAR_{s.upper()}") == "1"), "focus")
steps = f"toolbar_{study}.steps"
with fixture_pointer(backend, float(scale), window) if direction else nullcontext() as pointer:
    for line in (Path(__file__).parents[1] / steps).read_text().splitlines():
        step, *keys = line.split(":")
        if len(keys) == 2:
            pointer("move", *map(int, keys))
            pointer("press")
            pointer("release")
        elif keys == ["shift-tab"]:
            command = (["wtype", "-M", "shift", "-k", "Tab", "-m", "shift"] if backend == "wayland"
                       else ["xdotool", "key", "shift+Tab"])
            subprocess.run(command, check=True)
        elif keys:
            key = keys[0]
            key = {"space": "space", "enter": "Return"}.get(key, key.capitalize())
            command = ["wtype", "-k", key] if backend == "wayland" else ["xdotool", "key", key]
            subprocess.run(command, check=True)
        time.sleep(.32)
        state = dict(step=step)
        if step in ("start", "all"):
            # First activation and first popup may include shader compilation.
            # Retain both observations without another input or forced repaint.
            visible_snapshot(backend, window, str(out / f"{step}-early.png"))
            state["early"] = controls()
            time.sleep(1)
        visible_snapshot(backend, window, str(out / f"{step}.png"))
        state["controls"] = controls()
        history.append(state)
        (out / "tree.json").write_text(json.dumps(history, indent=2) + "\n")
