"""Drive a fresh Preferences window through keyboard input and UI Automation."""
from pathlib import Path
import sys

from desktop import desktop
from library_workflows import operate

keys = {"space": 0x20, "tab": 0x09, "up": 0x26, "right": 0x27}
trace = Path(__file__).resolve().parents[1] / "preferences-focus.steps"
with desktop(Path(sys.argv[1]), Path(sys.argv[2]), inspect_controls=True) as (capture, key, *_):
    for line in trace.read_text().splitlines():
        step, title, count, action = line.split(":")
        if action == "ax-switch":
            operate(window, "focus", "Button", "Show notification previews on the lock screen")
        elif action == "ax-volume":
            operate(window, "focus", "Slider", "Alert volume")
        elif action == "ax-set":
            operate(window, "range", "Slider", "Alert volume", "0.8")
        elif action:
            *mods, name = action.split("-")
            key(window, keys[name] if name in keys else ord(name.upper()), shift="shift" in mods)
        window = capture(step, title, int(count), witness_pixels=[((4, 20), (242, 244, 245))])
