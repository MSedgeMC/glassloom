"""Record command availability, selection and focus on isolated X11 and Sway desktops."""
import json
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
app.set_cache_mask(Atspi.Cache.NONE)
history = []


def controls():
    rows = []
    for node in descendants(app):
        name = node.get_name()
        role = node.get_role_name()
        if role not in ("menu item", "menu", "push button", "button", "text", "entry", "slider", "separator", "toolbar"):
            continue
        state = node.get_state_set()
        row = dict(name=name, role=role, enabled=state.contains(Atspi.StateType.ENABLED),
                   focused=state.contains(Atspi.StateType.FOCUSED))
        if role in ("text", "entry") and (text := node.get_text_iface()):
            row["value"] = Atspi.Text.get_text(text, 0, -1)
            if Atspi.Text.get_n_selections(text):
                span = Atspi.Text.get_selection(text, 0)
                row["selection"] = [span.start_offset, span.end_offset]
        rows.append(row)
    return rows


def sample(step):
    time.sleep(1.1 if step in ("start", "notebook") else .35)
    visible_snapshot(backend, window, out / f"{step}.png")
    history.append(dict(step=step, controls=controls()))
    (out / "tree.json").write_text(json.dumps(history, indent=2) + "\n")


def key(code):
    *mods, key = code.split("-")
    name = {"enter":"Return", "escape":"Escape", "tab":"Tab"}.get(key, key.capitalize() if len(key)>1 else key)
    if backend == "wayland":
        cmd = ["wtype"]
        for mod in mods:
            cmd.extend(["-M", mod])
        cmd.extend(["-k", name])
        for mod in reversed(mods):
            cmd.extend(["-m", mod])
    else:
        cmd = ["xdotool", "key", "+".join([*mods, name])]
    subprocess.run(cmd, check=True)


eventually(controls, "No notebook controls")
with fixture_pointer(backend, float(scale), window) as pointer:
    pointer("move", 710, 300)
    for line in (Path(__file__).parents[1] / "notebook.steps").read_text().splitlines():
        step, *args = line.split(":")
        if len(args) == 1:
            key(args[0])
        elif args:
            pointer("move", *map(int, args[:2]))
            pointer("press")
            if len(args) == 4:
                pointer("move", *map(int, args[2:]))
            pointer("release")
            pointer("move", 710, 300)
        sample(step)
