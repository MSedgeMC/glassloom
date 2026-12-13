"""Drive the public table and inspect the live AT-SPI rows after every edit."""
from pathlib import Path
import subprocess
import sys
import time

from atspi_fixture import Atspi, descendants, eventually, example_application
from pointer_fixture import snapshot

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from table_replay import record, steps


def replay(pid, scale, window, out):
    app = example_application(pid)
    table = eventually(lambda: next((n for n in descendants(app) if n.get_name() == "Releases"), None),
                       "Missing table")

    def background():
        pixel = subprocess.check_output(["import", "-window", window, "-crop", "1x1+8+8",
                                         "-depth", "8", "rgb:-"])
        return len(pixel) == 3 and max(abs(a-b) for a,b in zip(pixel, (56, 143, 163))) <= 2

    eventually(background, "Missing painted table")

    def send(*args):
        subprocess.run(["xdotool", *args], check=True)
        time.sleep(.08)

    history = []
    # Exercise pointer capture outside the track and Shift selection separately
    # from the cross-platform reference sequence.
    extra = [("thumb-top", [551, 240, 551, 75]), ("thumb-bottom", [551, 150, 551, 320]),
             ("range", ["shift+Up"]), ("unextend", ["shift+Down"])]
    for name, args in [*steps(), *extra]:
        if len(args) == 1:
            send("key", args[0] if "+" in args[0] else args[0].capitalize())
        elif args:
            x, y, *end = [round(int(n) * scale) for n in args]
            send("mousemove", "--window", window, str(x), str(y))
            send("mousedown", "1")
            try:
                if end:
                    send("mousemove", "--window", window, str(end[0]), str(end[1]))
            finally:
                send("mouseup", "1")
        time.sleep(.22)
        snapshot("x11", window, str(out / (name + ".png")))
        views = list(descendants(table))
        nodes = [dict(role=n.get_role_name(), label=n.get_name(),
                      selected=n.get_state_set().contains(Atspi.StateType.SELECTED))
                 for n in views if n.get_name()]
        focus = [n.get_name() for n in views if n.get_state_set().contains(Atspi.StateType.FOCUSED)]
        details = {}
        if name == "next":
            selected = next(n for n in views if n.get_role_name() == "table row" and n.get_name() == "Cascade")
        if name in ("next", "numeric", "reverse", "restored"):
            def top(node):
                return node.get_component_iface().get_extents(Atspi.CoordType.WINDOW).y

            details["retained"] = [selected.get_name(), top(selected) - top(table)]
        record(out, history, name, nodes=nodes, focus=focus, **details)


if __name__ == "__main__":
    pid, scale, window, out = sys.argv[1:]
    replay(int(pid), float(scale), window, Path(out))
