"""Change the material without changing the sampled backdrop, then reflow the same toolbar."""
from pathlib import Path
import subprocess
import sys
import time

from pointer_fixture import fixture_pointer, visible_snapshot


def run(scale, window, folder):
    def key(*keys):
        for k in keys:
            subprocess.run(["xdotool", "key", k], check=True)
            time.sleep(.15)

    def frame(name):
        time.sleep(.5)
        visible_snapshot("x11", window, folder / (name + ".png"))

    with fixture_pointer("x11", scale, window) as pointer:
        def click(x, y):
            pointer("move", x, y)
            pointer("press")
            pointer("release")
            pointer("move", 6, 360, delay=.25)

        frame("start")
        click(77, 63)
        key("s", "Down", "Down", "Return")
        frame("sunrise")
        click(33, 296)
        frame("clear")
        click(484, 296)
        frame("frosted")
        click(477, 335)
        frame("opaque")
        click(477, 335)
        click(494, 63)
        frame("inline")
        subprocess.run(["xdotool", "windowsize", "--sync", window, str(round(300*scale)),
                        str(round(380*scale))], check=True)
        time.sleep(.5)
        click(33, 296)
        frame("compact-clear")
        click(261, 296)
        frame("compact-frosted")
        click(270, 63)
        frame("menu")
        key("Down", "Right", "Down", "Return")
        frame("overflow")


if __name__ == "__main__":
    _, _, scale, window, folder = sys.argv
    run(float(scale), window, Path(folder))
