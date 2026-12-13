"""Drive the linked range example in one HWND, retaining all three UIA elements."""
import argparse
from contextlib import nullcontext
from pathlib import Path
import time
import traceback

from comtypes import COMError
from appearance import dark_apps
from components import Ranges
from desktop import desktop

SLIDER = "Glass strength"
STEPPER = "Fine adjustment"
GAUGE = "Current strength"


def replay(exe, out):
    with desktop(exe, out, arguments=["--study"]) as (capture, key, click, pointer, _):
        def frame(name):
            return capture(name, "Glass ranges", 1, witness_pixels=[((8, 8), (56, 143, 163))])

        hwnd = frame("initial")
        ranges = Ranges(hwnd, out, SLIDER, STEPPER, GAUGE)
        ranges.record("initial")

        def observe(name):
            if frame(name) != hwnd:
                raise RuntimeError("Example window was replaced")
            ranges.record(name)

        def blocked(name):
            # Drivers can decline a write or dispatch it to the read-only node.
            # In both cases the application must remain unchanged.
            try:
                ranges.set(name, 90)
            except COMError:
                time.sleep(.2)

        key(hwnd, 9)
        ranges.record("tab")
        pointer(hwnd, 180, 77, 2)
        try:
            pointer(hwnd, 105, 77, 0)
            key(hwnd, ord("D"))
            observe("disabled-slider")
        finally:
            pointer(hwnd, 305, 77, 4)
        blocked(SLIDER)
        click(hwnd, 280, 77)
        observe("blocked-slider")

        ranges.nodes[STEPPER].SetFocus()
        key(hwnd, ord("D"))
        key(hwnd, 0x26)
        ranges.record("keyboard")
        pointer(hwnd, 350, 70, 2)
        try:
            key(hwnd, ord("S"))
            observe("disabled-stepper")
            # Re-enable with the button still down, well past the first repeat.
            key(hwnd, ord("S"))
            time.sleep(.65)
            ranges.record("stopped")
        finally:
            pointer(hwnd, 350, 70, 4)
        key(hwnd, ord("S"))
        blocked(STEPPER)
        click(hwnd, 350, 82)
        observe("blocked-stepper")
        ranges.nodes[SLIDER].SetFocus()
        key(hwnd, ord("S"))
        ranges.set(STEPPER, 48)
        blocked(GAUGE)
        observe("linked")

        pointer(hwnd, 180, 77, 2)
        try:
            pointer(hwnd, 255, 77, 0)
            key(hwnd, 0x1B)
            pointer(hwnd, 105, 77, 0)
        finally:
            pointer(hwnd, 105, 77, 4)
        observe("escape")
        ranges.set(SLIDER, 48)
        pointer(hwnd, 8, 8, 0)

        # The host stays at 96 DPI. Only GPUI in the example receives
        # WM_DPICHANGED. Send hardware pointer coordinates in physical pixels.
        for digit, dpi in [("2", 120), ("3", 144), ("4", 192), ("1", 96)]:
            key(hwnd, ord(digit), settle=.5)
            observe(f"{dpi}-middle")
            factor = dpi / 96
            x, y = round(180 * factor), round(77 * factor)
            pointer(hwnd, x, y, 2)
            try:
                pointer(hwnd, round(255 * factor), y, 0)
                observe(f"{dpi}-high")
                pointer(hwnd, round(105 * factor), y, 0)
            finally:
                pointer(hwnd, round(105 * factor), y, 4)
            observe(f"{dpi}-low")
            click(hwnd, round(350 * factor), round(70 * factor))
            ranges.record(f"{dpi}-increment")
            ranges.set(STEPPER, 48)
            pointer(hwnd, 8, 8, 0)
            observe(f"{dpi}-restored")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    errors = []
    for theme in ("light", "dark"):
        with dark_apps() if theme == "dark" else nullcontext():
            print(theme, flush=True)
            try:
                replay(args.exe, args.out / theme)
            except Exception:
                errors.append(theme)
                traceback.print_exc()
    if errors:
        raise RuntimeError(f"Failed native replays: {errors}")
