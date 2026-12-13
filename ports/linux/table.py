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
    for name, args in steps():
        if len(args) == 1:
            send("key", args[0].capitalize())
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
        nodes = [dict(role=n.get_role_name(), label=n.get_name(),
                      selected=n.get_state_set().contains(Atspi.StateType.SELECTED))
                 for n in descendants(table) if n.get_name()]
        record(out, history, name, nodes=nodes, focused=table.get_state_set().contains(Atspi.StateType.FOCUSED))


if __name__ == "__main__":
    pid, scale, window, out = sys.argv[1:]
    replay(int(pid), float(scale), window, Path(out))
